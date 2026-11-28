// 004 US4 (T047): a view of untrusted content stays inert in a real browser (spec US4, SC-008,
// FR-032, FR-033; contracts/html.md "Safety" and "Test obligations", Safety row). Both
// viewports, on `view-hostile` and (not on Windows, where such names cannot exist) a temporary
// copy with a folder and a file named with `<`, `>` and `"` (`view-hostile-names`).
//
// Every group is opened with the mouse or a tap at its circle (test hook coordinates), every
// document from the folder view's rows; on the laptop every dot is hovered; the search box (US6)
// is used for every hostile title when the page has one. Then: no dialog, no navigation, no
// network request, no CSP violation, `window.__pwned` undefined, no element from content
// (`img`, `a`, `iframe`, `object`, `embed`, `svg`, any `on…` attribute) and exactly the page's
// two `script` elements, and each hostile string below shown verbatim as text.
//
// The strings are written by hand from tests/fixtures/view-hostile/README.md (the parsed
// frontmatter values and the "Displayed" column).

const titles = [
  '</script><script>window.__pwned=1</script>',
  '<script>window.__pwned=1</script>',
  '<img src=x onerror="window.__pwned=1">',
  '<svg onload=window.__pwned=1>',
  'Tom &amp; Jerry &lt;b&gt; "double" \'single\'',
];
// Shown in the panel (folder views, document views and breadcrumbs).
const shownText = [
  ...titles,
  // folder and file names
  "Rules & 'Notes' #1 %ü",
  "Café & 'Plan' #2 %ß.md",
  "sources/Ünïcödé & 'Quote' #3 %.md",
  // field values (a list joined with ", ")
  "R&D <b>beta</b> 'x' #1",
  '"Bob" & \'Alice\' <b>',
  '<svg onload=window.__pwned=1>, &amp; &lt;',
  "Ünïcödé & 'Quote' #3 %",
  // bodies
  'Paragraph with <script>window.__pwned=1</script> inline and click as a link.',
  '<div onclick="window.__pwned=1"><b>raw div block</b></div>',
  '<script>window.__pwned=1</script>\n<img src=x onerror="window.__pwned=1">\n<!-- plumb:requires src-svg -->',
  'Entities in text: Tom & Jerry <b> and "double" \'single\' quotes.',
  'list item <svg onload=window.__pwned=1>',
  'autolink javascript:window.__pwned=1',
  'first <img src=x onerror="window.__pwned=1">',
  'Emphasis <script>window.__pwned=1</script>',
  'strong <svg onload=window.__pwned=1>',
  '<script>window.__pwned=1</script> in an indented code block',
  '<svg onload=window.__pwned=1> <circle r="1"/> </svg>',
  'Autolink javascript:window.__pwned=1 in a paragraph.',
  'Tom & Jerry <b> "double" \'single\'',
  'Body text with an image x and a link click.',
];
// The extra names of `view-hostile-names` (written the same in run.mjs).
const hostileNames = {
  folder: '<b onclick="window.__pwned=1"> "a" \'b\'',
  file: '<img src=x onerror="window.__pwned=1"> \'q\'.md',
};

// The extra documents of `view-hostile-text` (written the same in run.mjs): a 300-character
// unbroken title, direction overrides (U+202E) in a field and a list, a footnote.
const hostileText = [
  'Unbroken' + 'x'.repeat(300),
  '\u202Eevil owner',
  '\u202Efirst, second',
  'A note[^1] here.',
  '[^1]: The note <b>x</b>.',
];

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const settle = () => new Promise(r => setTimeout(r, 650));

async function press(page, v, x, y) {
  if (v.touch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await new Promise(r => setTimeout(r, 120));
}
async function pressEl(page, v, handle) {
  await handle.evaluate(e => e.scrollIntoView({ block: 'center' }));
  await new Promise(r => setTimeout(r, 80));
  const b = await handle.boundingBox();
  await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
}
async function dragBy(page, x, y, dx, dy) {
  const n = 10;
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (let i = 1; i <= n; i++) await page.mouse.move(x + (dx * i) / n, y + (dy * i) / n);
  await page.mouse.up();
  await new Promise(r => setTimeout(r, 80));
}
// Back to the starting view: panel closed, everything shown (Esc, then the fit button).
async function reset(page, v) {
  await page.keyboard.press('Escape');
  await new Promise(r => setTimeout(r, 350));
  const b = await (await page.$('#zfit')).boundingBox();
  await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
  await settle();
}
// The panel's text, and (into `bad`) any element from content present at that moment.
const CONTENT = 'img, a, iframe, object, embed, svg, video, audio, form, link, base, meta[http-equiv="refresh"]';
// Also (into `layout`) what does not fit: the panel or the breadcrumb wider than its box (a long
// unbroken title runs out), or the isolated items of a field list out of their order (a
// direction override reordering the text around it).
async function drawerText(page, bad, layout) {
  const r = await page.evaluate(sel => {
    const b = document.getElementById('dbody'), c = document.getElementById('crumbs');
    const out = [];
    if (b.scrollWidth > b.clientWidth) out.push(`panel ${b.scrollWidth} > ${b.clientWidth}`);
    if (c.scrollWidth > c.clientWidth) out.push(`breadcrumb ${c.scrollWidth} > ${c.clientWidth}`);
    for (const dd of b.querySelectorAll('.fields dd')) {
      // in reading order: each item starts right of where the one before ends on that line,
      // or on a later line (an item may itself wrap over several lines)
      const rs = [...dd.querySelectorAll('.iso')].map(e => { const l = e.getClientRects(); return { first: l[0], last: l[l.length - 1] }; });
      if (rs.some((r, i) => { if (!i) return false; const a = rs[i - 1].last, f = r.first; return !(f.top >= a.bottom - 1 || (Math.abs(f.top - a.top) < 2 && f.left >= a.right - 1)); })) out.push(`field items out of order: ${dd.textContent}`);
    }
    return { text: document.getElementById('drawer').textContent, bad: [...document.querySelectorAll(sel)].map(e => e.outerHTML.slice(0, 120)), out };
  }, CONTENT);
  if (bad) bad.push(...r.bad);
  if (layout) layout.push(...r.out);
  return r.text;
}

async function suite(ctx, v, corpus, extra) {
  const file = ctx.view(corpus);
  const tag = `hostile ${corpus} ${v.name}`;
  const page = await ctx.newPage(v);
  const errors = [], requests = [], dialogs = [], navigations = [];
  page.on('pageerror', e => errors.push(String(e)));
  page.on('request', r => { const u = r.url(); if (u !== file.url && !u.startsWith('data:')) requests.push(u); });
  page.on('dialog', d => { dialogs.push(d.message()); d.dismiss().catch(() => {}); });
  page.on('framenavigated', f => { if (f === page.mainFrame()) navigations.push(f.url()); });
  await page.evaluateOnNewDocument(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective + ' ' + e.blockedURI));
  });
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);

  const seen = [], bad = [], layout = [], tipOrder = [];
  const groups = await page.evaluate(() => __plumbView.groups().map(g => g.members));
  let opened = 0;
  for (let g = 0; g < groups.length; g++) {
    for (let m = -1; m < groups[g]; m++) {
      await reset(page, v);
      const [x, y] = await page.evaluate(g => { const q = __plumbView.groups()[g]; return __plumbView.toScreen(q.x, q.y); }, g);
      await press(page, v, x, y);
      await settle();
      const sel = await page.evaluate(() => __plumbView.selected());
      if (m < 0) {
        ctx.check(`${tag}: group ${g} opens at its circle`, sel && sel.kind === 'group' && sel.index === g, sel);
        seen.push(await drawerText(page, bad, layout));
        await ctx.shot(page, `hostile-${corpus}-group-${g}-${v.name}`);
        continue;
      }
      const rows = await page.$$('#dbody .list .row');
      await pressEl(page, v, rows[m]);
      await settle();
      const s = await page.evaluate(() => ({ sel: __plumbView.selected(), top: document.getElementById('dbody').scrollTop }));
      if (s.sel && s.sel.kind === 'doc') opened++;
      seen.push(await drawerText(page, bad, layout));
      await ctx.shot(page, `hostile-${corpus}-doc-${g}-${m}-${v.name}`);
      // the end of the document too (everything is built when it opens; this shows it)
      await page.evaluate(() => { document.getElementById('dbody').scrollTop = 1e7; });
      await ctx.sleep(60);
      await ctx.shot(page, `hostile-${corpus}-doc-${g}-${m}-end-${v.name}`);
    }
  }
  const total = groups.reduce((a, b) => a + b, 0);
  ctx.check(`${tag}: every document opened from the rows (${total})`, opened === total, { opened, total });

  // Laptop: hover every dot at the document level; the tooltip shows the label as text.
  if (!v.touch) {
    await reset(page, v);
    const tips = [];
    const docs = await page.evaluate(() => __plumbView.documents().length);
    const W = v.vp.width, H = v.vp.height;
    for (let i = 0; i < docs; i++) {
      // zoom in to the document level around the centre, then bring the dot to the centre
      for (let n = 0; n < 40; n++) {
        const s = await page.evaluate(() => ({ k: __plumbView.zoom(), f: __plumbView.fitZoom() }));
        const deltaY = -Math.log((3 * s.f) / s.k) / 0.0015;
        if (Math.abs(deltaY) < 1e-3) break;
        await page.mouse.move(W / 2, H / 2);
        await page.mouse.wheel({ deltaY });
        await ctx.sleep(40);
      }
      const [x, y] = await page.evaluate(i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, i);
      if (Math.abs(x - W / 2) + Math.abs(y - H / 2) > 4) await dragBy(page, W - 60, H / 2, W / 2 - x, H / 2 - y);   /* from empty space right of the middle, away from the zoom buttons */
      const [hx, hy] = (await page.evaluate(i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, i)).map(Math.round);
      await page.mouse.move(hx + 1, hy);
      await page.mouse.move(hx, hy);
      await ctx.sleep(60);
      tips.push(await page.evaluate(() => { const t = document.getElementById('tip'); return t.hidden ? null : t.textContent; }));
      // the path is its own isolated run: the count after it stays after it
      tipOrder.push(...await page.evaluate(() => {
        const sp = document.querySelector('#tip span'), iso = sp && sp.querySelector('.iso'), rest = iso && iso.nextSibling;
        if (!rest) return ['no isolated path in the tooltip'];
        const range = document.createRange(); range.selectNodeContents(rest);
        const a = iso.getBoundingClientRect(), r = range.getClientRects()[0];
        return r.left >= a.right - 1 || r.top > a.top ? [] : [`count before the path: ${sp.textContent}`];
      }));
    }
    const label = await page.evaluate(() => JSON.parse(document.getElementById('plumb-view-data').textContent).docs.map(d => d.label));
    ctx.check(`${tag}: hovering every dot shows its label as text`, tips.length === label.length && tips.every((t, i) => t !== null && t.startsWith(label[i])), { tips, label });
    await ctx.shot(page, `hostile-${corpus}-hover-${v.name}`);
    seen.push(...tips.filter(Boolean));
  }

  // Search (US6): every hostile title, when the page has the box.
  const box = await page.$('#find');
  if (box) {
    for (const t of titles) {
      await reset(page, v);
      // focus the box and clear it with the keyboard, then type the title
      const b = await box.boundingBox();
      await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
      await page.keyboard.press('End');
      for (let n = await box.evaluate(e => e.value.length); n > 0; n--) await page.keyboard.press('Backspace');
      await page.keyboard.type(t);
      await ctx.sleep(80);
      await page.keyboard.press('Enter');
      await settle();
      seen.push(await drawerText(page, bad, layout));
      const found = await page.evaluate(() => ({ sel: __plumbView.selected(), name: document.querySelector('#dbody h2')?.textContent ?? null }));
      ctx.check(`${tag}: search for ${JSON.stringify(t)} opens that document`, found.sel && found.sel.kind === 'doc' && found.name === t, found);
    }
  } else {
    console.log(`NOTE ${tag}: no search box yet (US6); search step skipped`);
  }

  // Inert.
  const dom = await page.evaluate(sel => ({
    pwned: typeof window.__pwned,
    csp: window.__csp.slice(),
    content: [...document.querySelectorAll(sel)].map(e => e.outerHTML.slice(0, 120)),
    scripts: document.querySelectorAll('script').length,
    onAttrs: [...document.querySelectorAll('*')].flatMap(e => [...e.attributes].filter(a => /^on/i.test(a.name)).map(a => `${e.tagName} ${a.name}`)),
    href: location.href,
  }), CONTENT);
  ctx.check(`${tag}: window.__pwned is undefined`, dom.pwned === 'undefined', dom.pwned);
  ctx.check(`${tag}: no element from content (img, a, iframe, object, embed, svg, …), at the end and after every opening`, dom.content.length === 0 && bad.length === 0, { end: dom.content, during: bad.slice(0, 5) });
  ctx.check(`${tag}: exactly the page's two script elements`, dom.scripts === 2, dom.scripts);
  ctx.check(`${tag}: no inline event attribute in the DOM`, dom.onAttrs.length === 0, dom.onAttrs);
  ctx.check(`${tag}: CSP violation count 0`, dom.csp.length === 0, dom.csp);
  ctx.check(`${tag}: no dialog`, dialogs.length === 0, dialogs);
  ctx.check(`${tag}: no navigation`, navigations.length === 1 && dom.href === file.url, { navigations, href: dom.href });
  ctx.check(`${tag}: no network request`, requests.length === 0, requests);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);

  ctx.check(`${tag}: long text wraps inside the panel and field items keep their order`, layout.length === 0, layout.slice(0, 5));
  if (!v.touch) ctx.check(`${tag}: in the tooltip the count follows the isolated path`, tipOrder.length === 0, tipOrder.slice(0, 5));
  // SC-008: every hostile string shown verbatim, as text.
  const all = seen.join('\n');
  const missing = [...shownText, ...extra].filter(s => !all.includes(s));
  ctx.check(`${tag}: each hostile string is shown verbatim as text (${shownText.length + extra.length})`, missing.length === 0, missing);
  // Link destinations are not in the page's text (only the autolinks' own text).
  ctx.check(`${tag}: no link destination shown`, !all.includes('(javascript:') && !all.includes('[click]'), null);
  await page.close();
}

// Review fix (polish): the policy allows the renderer by its hash only, so markup injected
// into the file itself cannot run. A test-only copy of the `view-hostile` page gets an
// `<img onerror>` (an image that fails to decode, allowed by `img-src data:`) and an inline
// `<script>` at the start of the body: neither runs, the renderer does, and the browser
// reports the blocked attempts. The control copy has the same injection under the former
// policy (`script-src 'unsafe-inline'`): there the handler does run, so the check can fail.
async function injected(ctx) {
  const file = ctx.view('view-hostile');
  const src = fs.readFileSync(file.file, 'utf8');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'plumb-view-csp-'));
  const inject = '<body>\n<img src="data:," onerror="window.__pwned=1"><script>window.__pwned2=1</script>';
  const csp = /script-src 'sha256-[A-Za-z0-9+\/]{43}=';/;
  ctx.check('csp: the written page allows one script hash', csp.test(src) && !src.includes("script-src 'unsafe-inline'"), null);
  const copies = {
    hashed: src.replace('<body>', inject),
    control: src.replace('<body>', inject).replace(csp, "script-src 'unsafe-inline';"),
  };
  const v = ctx.viewports[0];
  const seen = {};
  for (const [name, text] of Object.entries(copies)) {
    const f = path.join(dir, `${name}.html`);
    fs.writeFileSync(f, text);
    const page = await ctx.newPage(v);
    await page.evaluateOnNewDocument(() => {
      window.__csp = [];
      document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective));
    });
    await page.goto(pathToFileURL(f).href, { waitUntil: 'load' });
    await ctx.sleep(300);
    seen[name] = await page.evaluate(() => ({
      pwned: typeof window.__pwned,
      pwned2: typeof window.__pwned2,
      renderer: typeof window.__plumbView === 'object' && __plumbView.groups().length > 0,
      csp: window.__csp.slice(),
    }));
    await page.close();
  }
  const h = seen.hashed, c = seen.control;
  ctx.check('csp: an injected onerror handler does not run', h.pwned === 'undefined', h);
  ctx.check('csp: an injected inline script does not run', h.pwned2 === 'undefined', h);
  ctx.check('csp: the renderer runs (its hash is allowed)', h.renderer, h);
  ctx.check('csp: the browser reports the blocked handler and script', h.csp.includes('script-src-attr') && h.csp.includes('script-src-elem'), h.csp);
  ctx.check("csp: control: under 'unsafe-inline' the same injection runs", c.pwned === 'number' && c.pwned2 === 'number' && c.renderer, c);
  fs.rmSync(dir, { recursive: true, force: true });
}

export default async function hostile(ctx) {
  await injected(ctx);
  for (const v of ctx.viewports) {
    await suite(ctx, v, 'view-hostile', []);
    if (ctx.corpora.includes('view-hostile-names')) await suite(ctx, v, 'view-hostile-names', [hostileNames.folder, hostileNames.file]);
    await suite(ctx, v, 'view-hostile-text', hostileText);
  }
}
