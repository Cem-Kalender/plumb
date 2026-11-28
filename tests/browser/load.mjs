// 004 US1 (T024): the page loads offline and shows the group level (contracts/html.md "Test
// obligations", rows 1, 2 and 9; SC-010; FR-031; the empty view). Both viewports.
// Expectations are written by hand from the fixtures (see the comments at each table).

// invoicing, no configuration (crates/plumb-core/tests/expected/view-invoicing.json, T012):
// groups in group order with member counts and the label of the top document (procedures: every
// member has 0 incoming links, so no subtitle, deviation 10). The regulations subtitle is
// "Late Payment in Commercial Transactions Act" trimmed to 34 characters at a word: the first 33
// are "Late Payment in Commercial Transa", the partial word is dropped, then "…".
const invoicing = {
  groups: [
    ['definitions', 5, 'Invoice'],
    ['procedures', 6, ''],
    ['regulations', 3, 'Late Payment in Commercial…'],
    ['rules', 6, 'Apply our standard payment terms'],
  ],
  // The 4 linked folder pairs (group indices as above): definitions–procedures 7,
  // definitions–rules 9, procedures–rules 10, regulations–rules 6.
  lines: [[0, 1], [0, 3], [1, 3], [2, 3]],
  largestDot: 'def-invoice',
  meta: '20 documents in 4 folders · 38 links',
  title: 'Knowledge graph',
};

// view-nist with its [view] table (tests/fixtures/view-nist/README.md, T009): grouped by
// `family` (every document has one, so `dir` is never used), the 5 withdrawn documents hidden.
// Groups `QX` (10) and `WK` (9); tops ctl-qx-17 "Account Review" (4) and ctl-wk-54 "Audit Log
// Storage" (4, tie with fam-wk, smaller ID); one group line (weight 3). Every group is a value
// of `family`, so the meta line says "family values"; the level and legend texts say "groups"
// (deviation 5).
const nist = {
  groups: [
    ['QX', 10, 'Account Review'],
    ['WK', 9, 'Audit Log Storage'],
  ],
  lines: [[0, 1]],
  title: 'Control catalogue',
  meta: '19 documents in 2 family values · 23 links · hiding 5 documents: status = withdrawn',
  level: 'Showing groups · zoom in for documents',
  legend: 'Circle: a group, sized by its documents · line: links between groups',
};

// view-edge variants (tests/fixtures/view-edge/README.md "Variants"): `family` has the explicit
// `(no family)` group of 47 documents among 5 groups (not all values of one key: "groups");
// `hide-ref-types` drops the 7 `see-also` links (16 − 7 = 9) and keeps the 8 folders.
const edgeMeta = {
  'view-edge-family': '52 documents in 5 groups · 16 links · (no family): 47 documents',
  'view-edge-hide-ref-types': '52 documents in 8 folders · 9 links · hiding reference types: see-also',
};

const forbiddenWords = ['stale', 'acknowledg', 'escalat', 'plumb.lock', 'changed'];

async function open(ctx, v, file) {
  const page = await ctx.newPage(v);
  const requests = [];
  await page.setRequestInterception(true);
  page.on('request', r => {
    const u = r.url();
    if (u !== file.url && !u.startsWith('data:')) requests.push(u);
    r.continue();
  });
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.evaluateOnNewDocument(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective + ' ' + e.blockedURI));
  });
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);
  return { page, requests, errors };
}

async function common(ctx, v, name, file) {
  const { page, requests, errors } = await open(ctx, v, file);
  const tag = `${name} ${v.name}`;
  ctx.check(`${tag}: no network request`, requests.length === 0, requests);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  const csp = await page.evaluate(() => window.__csp);
  ctx.check(`${tag}: no CSP violation`, csp.length === 0, csp);
  const s = await page.evaluate(() => {
    const h = window.__plumbView;
    return {
      level: h.level(),
      zoom: h.zoom(),
      fit: h.fitZoom(),
      groups: h.groups(),
      scr: h.groups().map(g => [h.toScreen(g.x - g.r, g.y - g.r), h.toScreen(g.x + g.r, g.y + g.r)]),
      W: innerWidth,
      H: innerHeight,
      canvas: !!document.querySelector('canvas#c'),
      list: [...document.querySelectorAll('#drawer.open, #dbody .row')].length,
      bg: getComputedStyle(document.body).backgroundColor,
      fonts: [...document.fonts].map(f => [f.family.replace(/"/g, ''), f.status]),
      serif: document.fonts.check('16px "Source Serif 4"'),
      inter: document.fonts.check('600 13.5px Inter'),
      faces: [...document.styleSheets].flatMap(sh => [...sh.cssRules]).filter(r => r instanceof CSSFontFaceRule).map(r => r.style.getPropertyValue('src').slice(0, 30)),
      light: [...document.styleSheets].flatMap(sh => [...sh.cssRules]).filter(r => r instanceof CSSMediaRule && /prefers-color-scheme/.test(r.conditionText)).length,
      pageScroll: [document.documentElement.scrollHeight - innerHeight, document.documentElement.scrollWidth - innerWidth],
      title: document.title,
      meta: document.getElementById('meta').textContent,
      levelText: document.getElementById('level').textContent,
      legend: document.getElementById('legend').textContent,
      header: document.querySelector('.bar').textContent,
      own: ['.bar', '.zoom', '#more', '.dhead', '#empty', 'noscript'].map(q => document.querySelector(q)?.textContent || '').join(' ')
        + ' ' + [...document.querySelectorAll('[aria-label]')].map(e => e.getAttribute('aria-label')).join(' '),
      dataKeys: (() => {
        const keys = new Set();
        const walk = x => { if (Array.isArray(x)) x.forEach(walk); else if (x && typeof x === 'object') for (const [k, y] of Object.entries(x)) { keys.add(k); walk(y); } };
        walk(JSON.parse(document.getElementById('plumb-view-data').textContent));
        return [...keys];
      })(),
      notShown: (() => { const e = document.getElementById('notshown'); return e.hidden ? null : e.textContent; })(),
    };
  });
  // Row 2: a knowledge graph, circles at load, no list.
  ctx.check(`${tag}: canvas, group level at load`, s.canvas && s.level === 0 && s.zoom === s.fit, { level: s.level });
  ctx.check(`${tag}: no list or panel at load`, s.list === 0, { list: s.list });
  const inside = s.scr.every(([[x0, y0], [x1, y1]]) => x0 >= 0 && y0 >= 0 && x1 <= s.W && y1 <= s.H);
  ctx.check(`${tag}: the whole graph is inside the canvas`, inside, s.scr);
  ctx.check(`${tag}: the page does not scroll`, s.pageScroll[0] <= 0 && s.pageScroll[1] <= 0, s.pageScroll);
  // Row 9: one dark look, embedded faces.
  ctx.check(`${tag}: body background #0d1017`, s.bg === 'rgb(13, 16, 23)', s.bg);
  const loaded = f => s.fonts.some(([fam, st]) => fam === f && st === 'loaded');
  ctx.check(`${tag}: Inter and Source Serif 4 loaded`, loaded('Inter') && loaded('Source Serif 4') && s.serif && s.inter, s.fonts);
  ctx.check(`${tag}: both faces from data: URLs`, s.faces.length === 2 && s.faces.every(f => f.startsWith('url("data:font/woff2;base64,')), s.faces);
  ctx.check(`${tag}: no light-mode rule`, s.light === 0);
  // Row 1: no maintenance state in the page's own texts or the data's keys.
  const own = s.own.toLowerCase();
  const words = forbiddenWords.filter(w => own.includes(w));
  ctx.check(`${tag}: no maintenance wording in the page's texts`, words.length === 0, words);
  const keys = s.dataKeys.filter(k => forbiddenWords.some(w => k.toLowerCase().includes(w)));
  ctx.check(`${tag}: no maintenance keys in the data`, keys.length === 0, keys);
  return { page, s, tag };
}

function checkGroups(ctx, tag, s, labels, want) {
  const got = s.groups.map(g => [g.name, g.members]);
  ctx.check(`${tag}: group names and member counts`, JSON.stringify(got) === JSON.stringify(want.map(([n, m]) => [n, m])), got);
  // Each circle's label, and its subtitle when the circle is wider than 50 px on screen.
  const bad = [];
  want.forEach(([name, , top], i) => {
    const l = labels.find(x => x.text === name);
    const wide = s.groups[i].r * s.zoom > 50;
    const sub = wide ? top : '';
    if (!l || l.sub !== sub) bad.push({ name, want: sub, got: l && l.sub, wide });
  });
  ctx.check(`${tag}: circle labels and subtitles`, bad.length === 0, bad);
}

export default async function load(ctx) {
  for (const v of ctx.viewports) {
    // invoicing
    {
      const file = ctx.view('invoicing');
      const { page, s, tag } = await common(ctx, v, 'invoicing', file);
      const h = await page.evaluate(() => ({ labels: __plumbView.labels(), lines: __plumbView.groupLines(), docs: __plumbView.documents() }));
      checkGroups(ctx, tag, s, h.labels, invoicing.groups);
      ctx.check(`${tag}: title and meta line`, s.title === invoicing.title && s.header.includes(invoicing.title) && s.header.includes(invoicing.meta), s.header);
      ctx.check(`${tag}: no "Not shown" line`, s.notShown === null, s.notShown);
      // SC-010: sizes compare as the member counts; the most linked document; the linked folders.
      // A circle covers its members' dots (layout R2, as the prototype), so a folder of 5
      // documents with large dots (definitions, 29.2) can be as large as one of 6 small ones
      // (procedures 28.4, rules 29.1): the areas follow the member counts where the counts
      // clearly differ (by half or more), here regulations (3) against all others.
      const area = s.groups.map(g => g.r * g.r);
      const ordered = s.groups.every((g, i) => s.groups.every((q, j) => !(g.members >= 1.5 * q.members) || area[i] > area[j]));
      ctx.check(`${tag}: circle areas ordered as clearly different member counts`, ordered, s.groups.map(g => [g.name, g.members, g.r]));
      const largest = h.docs.reduce((a, d) => (d.r > a.r ? d : a));
      ctx.check(`${tag}: the largest dot is ${invoicing.largestDot}`, largest.id === invoicing.largestDot && h.docs.filter(d => d.r === largest.r).length === 1, largest);
      const pairs = h.lines.map(l => [l.a, l.b]);
      ctx.check(`${tag}: the drawn group lines are the linked folder pairs`, JSON.stringify(pairs) === JSON.stringify(invoicing.lines), pairs);
      await ctx.shot(page, `load-invoicing-${v.name}`);
      await page.close();
    }
    // view-nist: configured title
    {
      const file = ctx.view('view-nist');
      const { page, s, tag } = await common(ctx, v, 'view-nist', file);
      const labels = await page.evaluate(() => __plumbView.labels());
      const lines = await page.evaluate(() => __plumbView.groupLines().map(l => [l.a, l.b]));
      checkGroups(ctx, tag, s, labels, nist.groups);
      ctx.check(`${tag}: configured title in <title> and header`, s.title === nist.title && s.header.trim().startsWith(nist.title), { title: s.title, header: s.header });
      ctx.check(`${tag}: meta line`, s.meta === nist.meta, s.meta);
      ctx.check(`${tag}: level and legend say "groups"`, s.legend === nist.legend && s.levelText === nist.level, { level: s.levelText, legend: s.legend });
      ctx.check(`${tag}: one group line between QX and WK`, JSON.stringify(lines) === JSON.stringify(nist.lines), lines);
      await ctx.shot(page, `load-view-nist-${v.name}`);
      await page.close();
    }
    // view-edge: a finding that hides nothing → complete, no "Not shown" line.
    {
      const file = ctx.view('view-edge');
      const { page, s, tag } = await common(ctx, v, 'view-edge', file);
      ctx.check(`${tag}: report complete, no "Not shown" line`, file.report?.complete === true && s.notShown === null, s.notShown);
      await page.close();
    }
    // FR-031: the incomplete view says so in one neutral line (hand-derived counts, as T021).
    {
      const file = ctx.view('validate-broken');
      const { page, s, tag } = await common(ctx, v, 'validate-broken', file);
      const want = 'Not shown: 7 documents and 10 references with validation findings (run plumb validate)';
      ctx.check(`${tag}: the "Not shown" line`, s.notShown === want, s.notShown);
      await ctx.shot(page, `load-validate-broken-${v.name}`);
      await page.close();
    }
    // The empty view.
    {
      const file = ctx.view('empty');
      const { page, tag } = await common(ctx, v, 'empty', file);
      const e = await page.evaluate(() => ({ shown: !document.getElementById('empty').hidden, text: document.getElementById('empty').textContent, meta: document.getElementById('meta').textContent }));
      ctx.check(`${tag}: the empty-view message`, e.shown && e.text === 'This knowledge base has no documents to show.', e);
      ctx.check(`${tag}: meta line of the empty view`, e.meta === '0 documents in 0 folders · 0 links', e.meta);
      await ctx.shot(page, `load-empty-${v.name}`);
      await page.close();
    }
  }
  for (const v of ctx.viewports) {
    // US5: the `(no …)` count and the hidden reference types in the header.
    for (const [name, meta] of Object.entries(edgeMeta)) {
      const file = ctx.view(name);
      const { page, s, tag } = await common(ctx, v, name, file);
      ctx.check(`${tag}: meta line`, s.meta === meta, s.meta);
      await page.close();
    }
    // The all-excluded variant (`[view] exclude` matching all 52 documents): the empty view
    // says why.
    {
      const file = ctx.view('view-edge-all-excluded');
      const { page, tag } = await common(ctx, v, 'view-edge-all-excluded', file);
      const e = await page.evaluate(() => ({ shown: !document.getElementById('empty').hidden, what: document.getElementById('empty-what').textContent, why: document.getElementById('empty-why').hidden ? null : document.getElementById('empty-why').textContent, meta: document.getElementById('meta').textContent }));
      ctx.check(`${tag}: the empty view says all documents are excluded`, e.shown && e.what === 'This knowledge base has no documents to show.' && e.why === 'All documents are hidden by [view] exclude.', e);
      ctx.check(`${tag}: meta line`, e.meta === '0 documents in 0 folders · 0 links · hiding 52 documents: status != archived', e.meta);
      await ctx.shot(page, `load-all-excluded-${v.name}`);
      await page.close();
    }
  }
}
