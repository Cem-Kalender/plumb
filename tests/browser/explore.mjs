// 004 US2 (T034): semantic zoom, picking, the folder and document views, following links,
// crossfade picking and navigation (contracts/html.md "Test obligations", rows 2, 4 and 6;
// spec US2). Invoicing, both viewports: mouse on the laptop, taps on the phone. US7 (T062):
// the invoicing view written with `--no-text`.
//
// Every expectation below is written by hand from the files of tests/fixtures/invoicing:
// - `rules/` holds 6 documents (all of type `rule`); incoming counts, distinct linking
//   documents read from the frontmatter `refs` and section markers of the corpus:
//   credit-notes ← proc-credit-note (1); invoice-content ← proc-invoice-issuing,
//   proc-customer-onboarding (2); late-interest ← proc-customer-onboarding, proc-dunning (2);
//   payment-terms ← proc-customer-onboarding, proc-invoice-approval, proc-dunning,
//   rule-reminders, rule-late-interest (5); reminders ← proc-dunning (1); retention ←
//   proc-archiving (1). `rules` is linked with definitions, procedures and regulations (3).
// - `def-invoice` (definitions/invoice.md) declares no reference; 8 documents name it under
//   `uses-term` (soft) in their frontmatter: credit-note, due-date (definitions),
//   customer-onboarding, invoice-approval, invoice-issuing (procedures), credit-notes,
//   invoice-content, payment-terms (rules). Its fields: `defines` = invoice, invoice date.
// - `rule-payment-terms` refers to def-due-date and def-invoice (`uses-term`, frontmatter),
//   reg-late-payment-act (`requires`, hard, section standard-term) and def-grace-period
//   (`uses-term`, section grace-period); it is required (hard) by the 5 documents above.

const rules = {
  stats: '6 documents (6 rule) · linked with 3 other folders',
  rows: [
    ['Correct invoices with credit notes', 'credit-notes.md', '1 ←'],
    ['Include the required invoice content', 'invoice-content.md', '2 ←'],
    ['Charge interest on late payments', 'late-interest.md', '2 ←'],
    ['Apply our standard payment terms', 'payment-terms.md', '5 ←'],
    ['Send payment reminders', 'reminders.md', '1 ←'],
    ['Keep invoice records', 'retention.md', '1 ←'],
  ],
};
const invoice = {
  tip: ['Invoice', 'definitions/invoice.md · 8 links to it'],
  crumbs: 'definitions/invoice.md',
  crumbButtons: ['definitions'],
  fields: [['defines', 'invoice, invoice date']],
  body: 'An invoice is a document we issue to a customer requesting payment for goods or services delivered. The invoice date is the issue date printed on it.',
  strong: ['invoice', 'invoice date'],
  // hard first (none), then by label
  from: [
    ['Apply our standard payment terms', 'rules/payment-terms.md', 'uses-term'],
    ['Approve an invoice before sending', 'procedures/invoice-approval.md', 'uses-term'],
    ['Correct invoices with credit notes', 'rules/credit-notes.md', 'uses-term'],
    ['Credit note', 'definitions/credit-note.md', 'uses-term'],
    ['Due date', 'definitions/due-date.md', 'uses-term'],
    ['Include the required invoice content', 'rules/invoice-content.md', 'uses-term'],
    ['Issue an invoice', 'procedures/invoice-issuing.md', 'uses-term'],
    ['Onboard a new business customer', 'procedures/customer-onboarding.md', 'uses-term'],
  ],
  near: ['def-invoice', 'rule-payment-terms', 'proc-invoice-approval', 'rule-credit-notes', 'def-credit-note', 'def-due-date', 'rule-invoice-content', 'proc-invoice-issuing', 'proc-customer-onboarding'],
};
const terms = {
  rels: [
    'Links to (4)',
    ['Late Payment in Commercial Transactions Act', 'regulations/late-payment-act.md', 'requires'],
    ['Due date', 'definitions/due-date.md', 'uses-term'],
    ['Grace period', 'definitions/grace-period.md', 'uses-term'],
    ['Invoice', 'definitions/invoice.md', 'uses-term'],
    'Linked from (5)',
    ['Approve an invoice before sending', 'procedures/invoice-approval.md', 'requires'],
    ['Charge interest on late payments', 'rules/late-interest.md', 'requires'],
    ['Chase unpaid invoices', 'procedures/dunning.md', 'requires'],
    ['Onboard a new business customer', 'procedures/customer-onboarding.md', 'requires'],
    ['Send payment reminders', 'rules/reminders.md', 'requires'],
  ],
};

const T0 = 1.5, T1 = 2.3;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const near = (a, b, eps = 0.5) => Math.abs(a - b) <= eps;

// The panel as the reader sees it.
function panel(page) {
  return page.evaluate(() => {
    const d = document.getElementById('drawer');
    const body = document.getElementById('dbody');
    const q = s => body.querySelector(s);
    return {
      open: d.classList.contains('open'),
      selected: __plumbView.selected(),
      crumbs: document.getElementById('crumbs').textContent,
      crumbButtons: [...document.querySelectorAll('#crumbs button')].map(b => b.textContent),
      kind: q('.kind')?.textContent ?? null,
      name: q('h2')?.textContent ?? null,
      id: q('.docid')?.textContent ?? null,
      stats: q('.folderstats')?.textContent ?? null,
      button: q('.btn')?.textContent ?? null,
      fields: [...body.querySelectorAll('.fields dt')].map(dt => [dt.textContent, dt.nextElementSibling.textContent]),
      body: q('.doc')?.textContent ?? null,
      strong: [...body.querySelectorAll('.doc strong')].map(e => e.textContent),
      rels: [...body.querySelectorAll('.rel')].flatMap(r => [r.querySelector('h3').textContent, ...[...r.querySelectorAll('.row')].map(x => [x.querySelector('.t div').textContent, x.querySelector('.t small').textContent, x.querySelector('.n').textContent])]),
      scrollTop: body.scrollTop,
    };
  });
}

const hook = (page, f, ...args) => page.evaluate(f, ...args);
const docIndex = (page, id) => hook(page, id => __plumbView.documents().findIndex(d => d.id === id), id);
const groupIndex = (page, name) => hook(page, name => __plumbView.groups().findIndex(g => g.name === name), name);
const docScreen = (page, i) => hook(page, i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, i);
const groupScreen = (page, i) => hook(page, i => { const g = __plumbView.groups()[i]; return __plumbView.toScreen(g.x, g.y); }, i);
const view = page => hook(page, () => ({ k: __plumbView.zoom(), fit: __plumbView.fitZoom(), t: __plumbView.translate(), level: __plumbView.level() }));

async function press(page, v, x, y) {
  if (v.touch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await new Promise(r => setTimeout(r, 120));
}
// Tap or click an element of the panel (scrolled into the panel's view first).
async function pressEl(page, v, handle) {
  await handle.evaluate(e => e.scrollIntoView({ block: 'center' }));
  await new Promise(r => setTimeout(r, 80));
  const b = await handle.boundingBox();
  await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
}
// Zoom with the wheel at (x, y) to `target` times the fit zoom. (In the phone emulation the
// browser scales wheel deltas by 1 / DPR, so the remaining factor is measured and sent again.)
async function wheelTo(page, x, y, target) {
  await page.mouse.move(x, y);
  for (let i = 0; i < 40; i++) {
    const s = await view(page);
    const deltaY = -Math.log((target * s.fit) / s.k) / 0.0015;
    if (Math.abs(deltaY) < 1e-4) break;
    await page.mouse.wheel({ deltaY });
    await new Promise(r => setTimeout(r, 80));
  }
}
// Drag by (dx, dy) from (x, y): the mouse on the laptop, one finger on the phone.
async function dragBy(page, v, x, y, dx, dy) {
  const n = 10;
  if (v.touch) {
    const cdp = await page.createCDPSession();
    const at = i => [{ x: x + (dx * i) / n, y: y + (dy * i) / n, id: 1 }];
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) });
    for (let i = 1; i <= n; i++) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(i) });
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await cdp.detach();
  } else {
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= n; i++) await page.mouse.move(x + (dx * i) / n, y + (dy * i) / n);
    await page.mouse.up();
  }
  await new Promise(r => setTimeout(r, 100));
}
async function pressSel(page, v, sel) {
  const b = await (await page.$(sel)).boundingBox();
  await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
}
const settle = () => new Promise(r => setTimeout(r, 650));

// Deviation 17 (contracts/html.md): the graph area an open panel leaves uncovered, written by
// hand from the page geometry: below the bar (its measured bottom); on the laptop (width > 640) left of the
// 480 px side panel, on the phone above the bottom sheet (62 % of the height).
// The bar's bottom is measured (deviation 19: it grows when its texts wrap).
let barBottom = 56;
const measureBar = page => page.evaluate(() => document.querySelector('.bar').getBoundingClientRect().bottom).then(b => { barBottom = b; });
const uncovered = v => v.vp.width > 640
  ? { x0: 0, x1: v.vp.width - 480, y0: barBottom, y1: v.vp.height }
  : { x0: 0, x1: v.vp.width, y0: barBottom, y1: v.vp.height - 0.62 * v.vp.height };
// Where an opened group's circle is: its centre inside the uncovered area, and the share of the
// circle's area inside it (sampled on a 41 × 41 grid).
async function groupInView(page, v, i) {
  await measureBar(page);
  const u = uncovered(v);
  return page.evaluate((i, u) => {
    const h = window.__plumbView, g = h.groups()[i], [cx, cy] = h.toScreen(g.x, g.y), r = g.r * h.zoom();
    let all = 0, inside = 0;
    for (let a = -20; a <= 20; a++) for (let b = -20; b <= 20; b++) {
      const x = cx + (r * a) / 20, y = cy + (r * b) / 20;
      if ((a * a + b * b) > 400) continue;
      all++;
      if (x >= u.x0 && x <= u.x1 && y >= u.y0 && y <= u.y1) inside++;
    }
    return { centre: cx >= u.x0 && cx <= u.x1 && cy >= u.y0 && cy <= u.y1, share: inside / all, at: [cx, cy, r] };
  }, i, u);
}
async function checkGroupInView(ctx, page, v, tag, i) {
  await settle();
  const g = await groupInView(page, v, i);
  ctx.check(`${tag}: the opened circle is in sight (centre and most of it beside the panel)`, g.centre && g.share > 0.5, g);
}
async function checkDocInView(ctx, page, v, tag, i) {
  await settle();
  await measureBar(page);
  const u = uncovered(v);
  const [x, y] = await page.evaluate(i => { const h = window.__plumbView, d = h.documents()[i]; return h.toScreen(d.x, d.y); }, i);
  ctx.check(`${tag}: the opened dot is in sight (beside the panel)`, x >= u.x0 && x <= u.x1 && y >= u.y0 && y <= u.y1, { x, y, u });
}

export default async function explore(ctx) {
  for (const v of ctx.viewports) {
    const file = ctx.view('invoicing');
    const page = await ctx.newPage(v);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.goto(file.url, { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    await ctx.sleep(300);
    const tag = `explore ${v.name}`;
    const W = v.vp.width, H = v.vp.height;

    // Row 2: circles at load, no list.
    const s0 = await view(page);
    let p = await panel(page);
    ctx.check(`${tag}: group level at load, no panel, no list`, s0.level === 0 && !p.open && p.name === null, { s0, p });
    // The closed panel leaves nothing at the window's edge (deviation 15: no shadow strip).
    const closedLook = () => page.evaluate(() => { const c = getComputedStyle(document.getElementById('drawer')); return [c.visibility, c.boxShadow]; });
    ctx.check(`${tag}: the closed panel is hidden, without shadow`, same(await closedLook(), ['hidden', 'none']), await closedLook());

    // Row 4: click the rules circle → folder view.
    const gRules = await groupIndex(page, 'rules');
    const [rx, ry] = await groupScreen(page, gRules);
    await press(page, v, rx, ry);
    p = await panel(page);
    ctx.check(`${tag}: click on the rules circle selects it`, same(p.selected, { kind: 'group', index: gRules }), p.selected);
    ctx.check(`${tag}: folder view kind, name, breadcrumb`, p.open && p.kind === 'Folder' && p.name === 'rules' && p.crumbs === 'rules' && p.crumbButtons.length === 0, p);
    ctx.check(`${tag}: folder stats line`, p.stats === rules.stats, p.stats);
    ctx.check(`${tag}: folder rows in path order with file name, label, incoming count`, same(p.rels, ['Documents', ...rules.rows]), p.rels);
    ctx.check(`${tag}: zoom button`, p.button === 'Zoom in on this folder', p.button);
    await checkGroupInView(ctx, page, v, tag, gRules);
    ctx.check(`${tag}: the zoom is kept when the circle fits`, (await view(page)).k === s0.k);
    await ctx.shot(page, `explore-folder-${v.name}`);

    // Deviation 18 (laptop): a tooltip next to the open panel lies above it, not under it.
    if (!v.touch) {
      const [gx0, gy0] = await groupScreen(page, gRules);
      await dragBy(page, v, gx0, gy0, Math.round(W - 480 - 20 - gx0), 0);
      const [hx, hy] = (await groupScreen(page, gRules)).map(Math.round);
      await page.mouse.move(hx - 1, hy);
      await page.mouse.move(hx, hy);
      await ctx.sleep(80);
      const t = await page.evaluate(() => {
        const tip = document.getElementById('tip'), r = tip.getBoundingClientRect(), d = document.getElementById('drawer').getBoundingClientRect();
        // The tooltip takes no pointer events, so hit testing cannot see it: both are fixed
        // children of <body> (one stacking context), so the larger z-index is drawn on top.
        const ts = getComputedStyle(tip), ds = getComputedStyle(document.getElementById('drawer'));
        const onTop = tip.parentElement === document.body && document.getElementById('drawer').parentElement === document.body
          && ts.position === 'fixed' && ds.position === 'fixed' && Number(ts.zIndex) > Number(ds.zIndex);
        return { shown: !tip.hidden, overDrawer: r.right > d.left, onTop, z: [ts.zIndex, ds.zIndex], r: [r.left, r.right] };
      });
      ctx.check(`${tag}: a tooltip reaching over the open panel is drawn above it`, t.shown && t.overDrawer && t.onTop, t);
      await ctx.shot(page, `explore-tooltip-over-panel-${v.name}`);
      await page.mouse.move(2, H - 2);
    }

    // The zoom button flies to the group at the document level.
    await pressEl(page, v, await page.$('#zoomg'));
    await settle();
    const sz = await view(page);
    ctx.check(`${tag}: "Zoom in on this folder" → documents dominate`, sz.level >= 0.5 && sz.k / sz.fit >= T1 + 0.3 - 1e-9, sz);
    await ctx.shot(page, `explore-zoomed-${v.name}`);

    // Esc closes the panel.
    await page.keyboard.press('Escape');
    await ctx.sleep(350);   /* the panel slides out (0.22 s) before the buttons under it are free */
    p = await panel(page);
    ctx.check(`${tag}: Esc closes the panel`, !p.open && p.selected === null, p);
    ctx.check(`${tag}: once closed the panel is hidden, without shadow`, same(await closedLook(), ['hidden', 'none']), await closedLook());

    // Show everything restores the fitted zoom and position.
    await pressSel(page, v, '#zfit');
    await settle();
    let sf = await view(page);
    ctx.check(`${tag}: show everything restores fitZoom()`, near(sf.k, sf.fit, 1e-9) && near(sf.t[0], s0.t[0], 0.01) && near(sf.t[1], s0.t[1], 0.01), { sf, s0 });

    // Wheel zoom around the pointer: the point under the pointer stays where it is (the
    // pointer is at whole pixels, as the browser reports it).
    const dInv = await docIndex(page, 'def-invoice');
    const [fx, fy] = await docScreen(page, dInv);
    const ix = Math.round(fx), iy = Math.round(fy);
    await page.mouse.move(ix, iy);
    if (v.touch) {
      await wheelTo(page, ix, iy, Math.exp(1.2));
    } else {
      await page.mouse.wheel({ deltaY: -400 });
      await ctx.sleep(60);
      await page.mouse.wheel({ deltaY: -400 });
      await ctx.sleep(60);
    }
    const sw = await view(page);
    const [ix2, iy2] = await docScreen(page, dInv);
    const r = sw.k / sf.k;
    ctx.check(`${tag}: wheel zooms ${v.touch ? '' : 'by exp(-deltaY · 0.0015) '}around the pointer`, near(r, Math.exp(1.2), 1e-6) && near(ix2 - ix, (fx - ix) * r, 0.01) && near(iy2 - iy, (fy - iy) * r, 0.01), { ratio: r, at: [ix2, iy2], was: [fx, fy] });
    ctx.check(`${tag}: documents dominate after zooming in`, sw.level >= 0.5, sw.level);

    // Hover a dot (laptop) → tooltip.
    if (!v.touch) {
      await page.mouse.move(ix + 1, iy);
      await page.mouse.move(ix, iy);
      await ctx.sleep(60);
      const tip = await page.evaluate(() => { const t = document.getElementById('tip'); return { shown: !t.hidden, b: t.querySelector('b')?.textContent, span: t.querySelector('span')?.textContent }; });
      ctx.check(`${tag}: hover a dot → tooltip with label, path and count`, tip.shown && tip.b === invoice.tip[0] && tip.span === invoice.tip[1], tip);
      await ctx.shot(page, `explore-hover-${v.name}`);
    }

    // Click the dot → document view.
    await press(page, v, ix, iy);
    await checkDocInView(ctx, page, v, tag, dInv);
    p = await panel(page);
    ctx.check(`${tag}: click on a dot selects the document`, same(p.selected, { kind: 'doc', index: dInv }), p.selected);
    ctx.check(`${tag}: document view kind, label, ID`, p.open && p.kind === 'definition' && p.name === 'Invoice' && p.id === 'def-invoice', p);
    ctx.check(`${tag}: document breadcrumb back to its folder`, p.crumbs === invoice.crumbs && same(p.crumbButtons, invoice.crumbButtons), p);
    ctx.check(`${tag}: fields grid`, same(p.fields, invoice.fields), p.fields);
    ctx.check(`${tag}: rendered body text`, p.body === invoice.body && same(p.strong, invoice.strong), { body: p.body, strong: p.strong });
    ctx.check(`${tag}: no "Links to", "Linked from (8)" with types`, same(p.rels, ['Linked from (8)', ...invoice.from]), p.rels);
    ctx.check(`${tag}: opened at the top`, p.scrollTop === 0, p.scrollTop);
    // The selection highlights exactly the document and its linked documents: the labels drawn
    // are those of the neighbourhood (the selected one always), and every visible dot is drawn
    // bright exactly when it is in the neighbourhood. Zoomed out a little (still at the document
    // level) and moved by a drag into the middle of the area beside the panel, so that more
    // dots are visible; neither changes the selection.
    const freeX = W > 640 ? (W - Math.min(480, W)) / 2 : W / 2, freeY = W > 640 ? H / 2 : (barBottom + H * 0.38) / 2;
    const [px, py] = await docScreen(page, dInv);
    if (Math.abs(freeX - px) + Math.abs(freeY - py) > 10) await dragBy(page, v, 60, 200, freeX - px, freeY - py);
    await wheelTo(page, freeX, freeY, 2.35);
    await page.mouse.move(2, H - 2);
    await ctx.sleep(80);
    const hl = await page.evaluate(() => {
      const h = __plumbView, docs = h.documents();
      const cv = document.getElementById('c'), c2 = cv.getContext('2d'), dpr = cv.width / innerWidth;
      const d = document.getElementById('drawer').getBoundingClientRect();
      const visible = (x, y) => x > 4 && y > 60 && x < innerWidth - 4 && y < innerHeight - 60 && !(x >= d.left && x <= d.right && y >= d.top && y <= d.bottom);
      const dots = docs.map(doc => {
        const [x, y] = h.toScreen(doc.x, doc.y);
        if (!visible(x, y)) return null;
        const px = c2.getImageData(Math.round(x * dpr), Math.round(y * dpr), 1, 1).data;
        return [doc.id, Math.max(px[0], px[1], px[2])];
      }).filter(Boolean);
      return { labels: h.labels().map(l => l.text), dots, level: h.level(), selected: h.selected() };
    });
    const nearLabels = new Set(['Invoice', ...invoice.from.map(r => r[0])]);
    ctx.check(`${tag}: labels drawn are the selected document and its neighbours`, hl.labels.includes('Invoice') && hl.labels.every(l => nearLabels.has(l)), hl.labels);
    const wrong = hl.dots.filter(([id, lum]) => invoice.near.includes(id) !== lum > 120);
    ctx.check(`${tag}: exactly the neighbourhood is highlighted (${hl.dots.length} visible dots)`, hl.level === 1 && hl.dots.length >= 4 && hl.dots.some(([id]) => invoice.near.includes(id)) && hl.dots.some(([id]) => !invoice.near.includes(id)) && wrong.length === 0 && same(hl.selected, { kind: 'doc', index: dInv }), hl);
    await ctx.shot(page, `explore-document-${v.name}`);

    // Follow a "Linked from" row → flies to that document and shows it at the top.
    const dTerms = await docIndex(page, 'rule-payment-terms');
    const rowHandle = await page.$$('#dbody .rel .row');
    await pressEl(page, v, rowHandle[0]);
    await settle();
    p = await panel(page);
    ctx.check(`${tag}: "Linked from" row → that document is selected`, same(p.selected, { kind: 'doc', index: dTerms }), p.selected);
    ctx.check(`${tag}: its view at the top`, p.name === 'Apply our standard payment terms' && p.kind === 'rule' && p.id === 'rule-payment-terms' && p.scrollTop === 0, p);
    ctx.check(`${tag}: its links, hard first then by label`, same(p.rels, terms.rels), p.rels);
    const sl = await view(page);
    const [tx2, ty2] = await docScreen(page, dTerms);
    const areaW = v.vp.width > 640 ? W - Math.min(480, W) : W, areaB = v.vp.width > 640 ? H : H - H * 0.62;
    ctx.check(`${tag}: flew to it (zoom ≥ 3.5 × fit, centred in the free area)`, sl.k / sl.fit >= T1 + 1.2 - 1e-9 && near(tx2, areaW / 2, 1) && near(ty2, (barBottom + areaB) / 2, 1), { k: sl.k / sl.fit, at: [tx2, ty2] });
    await ctx.shot(page, `explore-followed-${v.name}`);

    // Breadcrumb folder button → folder view.
    await pressEl(page, v, await page.$('#crumbs button'));
    p = await panel(page);
    ctx.check(`${tag}: breadcrumb folder button → folder view`, same(p.selected, { kind: 'group', index: gRules }) && p.name === 'rules' && p.kind === 'Folder' && p.scrollTop === 0, p);

    // Crossfade picking: the same screen point picks the group just below the midpoint of the
    // crossfade and the document just above.
    await page.keyboard.press('Escape');
    await ctx.sleep(350);
    await pressSel(page, v, '#zfit');
    await settle();
    let [cx, cy] = await docScreen(page, dInv);
    const gDefs = await groupIndex(page, 'definitions');
    const mid = T0 + (T1 - T0) * 0.5;
    await wheelTo(page, cx, cy, mid - 0.02);
    const below = await view(page);
    await press(page, v, cx, cy);
    p = await panel(page);
    ctx.check(`${tag}: just below the midpoint (level ${below.level.toFixed(3)}) the group is picked`, below.level < 0.5 && same(p.selected, { kind: 'group', index: gDefs }), { level: below.level, sel: p.selected });
    await checkGroupInView(ctx, page, v, tag, gDefs);
    await page.keyboard.press('Escape');
    await ctx.sleep(350);
    // Opening the group may have moved it into sight: the dot's new place.
    [cx, cy] = (await docScreen(page, dInv)).map(Math.round);
    await wheelTo(page, cx, cy, mid + 0.02);
    const above = await view(page);
    await press(page, v, cx, cy);
    p = await panel(page);
    ctx.check(`${tag}: just above the midpoint (level ${above.level.toFixed(3)}) the document is picked`, above.level >= 0.5 && same(p.selected, { kind: 'doc', index: dInv }), { level: above.level, sel: p.selected });
    await page.keyboard.press('Escape');
    await ctx.sleep(350);

    // + and − zoom by 1.5 around the centre.
    const a0 = await view(page);
    await pressSel(page, v, '#zin');
    const a1 = await view(page);
    const cxW = W / 2, cyH = H / 2;
    ctx.check(`${tag}: + zooms by 1.5 around the centre`, near(a1.k / a0.k, 1.5, 1e-9) && near(a1.t[0], cxW - (cxW - a0.t[0]) * 1.5, 1e-6) && near(a1.t[1], cyH - (cyH - a0.t[1]) * 1.5, 1e-6), { a0, a1 });
    await pressSel(page, v, '#zout');
    const a2 = await view(page);
    ctx.check(`${tag}: − zooms out by 1.5 around the centre`, near(a2.k, a0.k, 1e-9) && near(a2.t[0], a0.t[0], 1e-6) && near(a2.t[1], a0.t[1], 1e-6), { a0, a2 });

    // Zoom bounds 0.4–40 × fit.
    for (let i = 0; i < 12; i++) await pressSel(page, v, '#zin');
    const zmax = await view(page);
    for (let i = 0; i < 24; i++) await pressSel(page, v, '#zout');
    const zmin = await view(page);
    ctx.check(`${tag}: zoom bounded by 40 × and 0.4 × fit`, near(zmax.k, 40 * zmax.fit, 1e-9) && near(zmin.k, 0.4 * zmin.fit, 1e-9), { max: zmax.k / zmax.fit, min: zmin.k / zmin.fit });

    // Fit, then a click on empty space closes the panel.
    await pressSel(page, v, '#zfit');
    await settle();
    sf = await view(page);
    ctx.check(`${tag}: show everything again restores fitZoom()`, near(sf.k, sf.fit, 1e-9), sf);
    const [gx, gy] = await groupScreen(page, gRules);
    await press(page, v, gx, gy);
    p = await panel(page);
    ctx.check(`${tag}: panel open before the empty click`, p.open, p);
    const empty = await page.evaluate(() => {
      const h = __plumbView, gs = h.groups();
      const d = document.getElementById('drawer').getBoundingClientRect();
      const barBottom = document.querySelector('.bar').getBoundingClientRect().bottom;
      for (let y = Math.max(80, Math.ceil(barBottom) + 10); y < innerHeight - 80; y += 10) {
        for (let x = 20; x < innerWidth - 20; x += 10) {
          if (x >= d.left && y >= d.top) continue;
          const free = gs.every(g => { const [cx, cy] = h.toScreen(g.x, g.y); const r = g.r * h.zoom(); return Math.hypot(cx - x, cy - y) > r + 6; });
          if (free) return [x, y];
        }
      }
      return null;
    });
    if (ctx.check(`${tag}: an empty point exists`, empty !== null)) {
      await press(page, v, empty[0], empty[1]);
      p = await panel(page);
      ctx.check(`${tag}: click on empty space closes the panel`, !p.open && p.selected === null, { p, empty });
    }
    ctx.check(`${tag}: no script error`, errors.length === 0, errors);
    await page.close();
    await identity(ctx, v);
    await nonFolder(ctx, v);
    await noText(ctx, v);
  }
}

// US7 (T062, FR-034; contracts/html.md "Panel"): the invoicing view written with `--no-text`.
// The document view of `def-invoice` (opened from the definitions folder's row "Invoice") shows
// its kind, label, ID, fields and links as with text (hand-written above: `invoice`), and in
// place of the body the line "The text was left out of this view."
async function noText(ctx, v) {
  const file = ctx.view('invoicing', ['--no-text']);
  ctx.check(`explore ${v.name} --no-text: the report says text false`, file.report?.result?.text === false, file.report?.result);
  const page = await ctx.newPage(v);
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);
  const tag = `explore ${v.name} --no-text`;
  const gDefs = await groupIndex(page, 'definitions');
  const [x, y] = await groupScreen(page, gDefs);
  await press(page, v, x, y);
  const rows = await page.$$('#dbody .row');
  const labels = await Promise.all(rows.map(r => r.evaluate(e => e.querySelector('.t div').textContent)));
  const at = labels.indexOf('Invoice');
  if (!ctx.check(`${tag}: the definitions folder lists Invoice`, at >= 0, labels)) { await page.close(); return; }
  await pressEl(page, v, rows[at]);
  await settle();
  const p = await panel(page);
  const dInv = await docIndex(page, 'def-invoice');
  ctx.check(`${tag}: document view of def-invoice`, same(p.selected, { kind: 'doc', index: dInv }) && p.kind === 'definition' && p.name === 'Invoice' && p.id === 'def-invoice', p);
  ctx.check(`${tag}: fields shown`, same(p.fields, invoice.fields), p.fields);
  ctx.check(`${tag}: links shown`, same(p.rels, ['Linked from (8)', ...invoice.from]), p.rels);
  ctx.check(`${tag}: the line "The text was left out of this view." in place of the body`, p.body === 'The text was left out of this view.' && p.strong.length === 0, p.body);
  await ctx.shot(page, `explore-no-text-${v.name}`);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Two groups named "(top level)": the root folder's (key `dir`, value '') and a real folder
// named `(top level)`. Breadcrumbs and group lookups use the group's identity, never its name.
// Hand-written from tests/fixtures/view-edge (root files alone.md "Alone", index.md "Start here",
// untyped.md "Loose page", the label from its heading) and the added `(top level)/real.md`.
async function identity(ctx, v) {
  const file = ctx.view('view-edge-top-level');
  const page = await ctx.newPage(v);
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);
  const tag = `explore ${v.name} group identity`;
  const groups = await page.evaluate(() => __plumbView.groups().map((g, i) => [i, g.name, g.members]));
  const tops = groups.filter(g => g[1] === '(top level)');
  // Sorted by (name, key, value): the root folder (value '') before the folder `(top level)`.
  ctx.check(`${tag}: two groups named (top level), root first`, tops.length === 2 && tops[0][2] === 3 && tops[1][2] === 1, groups);
  if (tops.length !== 2) { await page.close(); return; }
  const [root, real] = [tops[0][0], tops[1][0]];
  const rowsOf = () => page.evaluate(() => [...document.querySelectorAll('#dbody .row')].map(r => [r.querySelector('.t div').textContent, r.querySelector('.t small').textContent]));

  async function openCircle(i) {
    const [x, y] = await groupScreen(page, i);
    await press(page, v, x, y);
    await checkGroupInView(ctx, page, v, tag, i);
    return panel(page);
  }
  let p = await openCircle(root);
  ctx.check(`${tag}: the root circle opens the root folder`, same(p.selected, { kind: 'group', index: root }) && p.name === '(top level)' && p.crumbs === '(top level)' && p.crumbButtons.length === 0, p);
  ctx.check(`${tag}: its rows are the root files`, same(await rowsOf(), [['Alone', 'alone.md'], ['Start here', 'index.md'], ['Loose page', 'untyped.md']]), await rowsOf());
  await pressEl(page, v, (await page.$$('#dbody .row'))[0]);
  await settle();
  p = await panel(page);
  ctx.check(`${tag}: a root file's breadcrumb starts with its group`, p.id === 'note-alone' && p.crumbs === '(top level)/alone.md' && same(p.crumbButtons, ['(top level)']), p);
  await pressEl(page, v, await page.$('#crumbs button'));
  p = await panel(page);
  ctx.check(`${tag}: that breadcrumb opens the root folder, not the folder named (top level)`, same(p.selected, { kind: 'group', index: root }), p.selected);

  await page.keyboard.press('Escape');
  await ctx.sleep(350);
  await pressSel(page, v, '#zfit');
  await settle();
  p = await openCircle(real);
  ctx.check(`${tag}: the other circle opens the folder named (top level)`, same(p.selected, { kind: 'group', index: real }) && p.crumbs === '(top level)' && same(await rowsOf(), [['In a folder named top level', 'real.md']]), { p, rows: await rowsOf() });
  await pressEl(page, v, (await page.$$('#dbody .row'))[0]);
  await settle();
  p = await panel(page);
  ctx.check(`${tag}: its document's breadcrumb`, p.id === 'note-real-top' && p.crumbs === '(top level)/real.md' && same(p.crumbButtons, ['(top level)']), p);
  // An ordered list written from 3 starts at 3 (the block tree's start number).
  const ol = await page.evaluate(() => [...document.querySelectorAll('#dbody .doc ol')].map(o => [o.start, [...o.children].map(li => li.textContent)]));
  ctx.check(`${tag}: an ordered list keeps its start number`, same(ol, [[3, ['third step', 'fourth step']]]), ol);
  await pressEl(page, v, await page.$('#crumbs button'));
  p = await panel(page);
  ctx.check(`${tag}: that breadcrumb opens the folder named (top level), not the root`, same(p.selected, { kind: 'group', index: real }), p.selected);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// US5 page parts of the panel (T053, T056; contracts/html.md "Panel"): groups that are not
// folders. Hand-written from tests/fixtures/view-nist (`group_by = ["family", "dir"]`, withdrawn
// documents excluded): group QX shows 10 documents in path order (byte order: `qx-17-1.md`
// before `qx-17.md`), types in that order: 6 enhancement (qx-17-1, 17-2, 17-3, 18-1, 18-2,
// 19-1), 3 control (qx-17, 18, 19), 1 family (families/qx.md); QX is linked with WK only. And
// from the `view-edge` variant `family` (`group_by = "family"`): the explicit `(no family)` group,
// whose first member by path is `(no family)/one.md` "Ohne Familie".
async function nonFolder(ctx, v) {
  const cases = [
    {
      corpus: 'view-nist', group: 'QX', kind: 'family', crumbs: 'family/QX',
      stats: '10 documents (6 enhancement, 3 control, 1 family) · linked with 1 other group',
      firstRow: ['Automated Review', 'controls/qx/qx-17-1.md'],
      firstId: 'enh-qx-17-1', tip: ['QX', '10 documents · click to open the group'],
    },
    {
      corpus: 'view-edge-family', group: '(no family)', kind: 'Group', crumbs: 'family/(no family)',
      stats: null,
      firstRow: ['Ohne Familie', '(no family)/one.md'],
      firstId: 'guide-one', tip: ['(no family)', '47 documents · click to open the group'],
    },
  ];
  for (const c of cases) {
    const file = ctx.view(c.corpus);
    const page = await ctx.newPage(v);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.goto(file.url, { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    await ctx.sleep(300);
    const tag = `explore ${v.name} ${c.corpus} group ${c.group}`;
    const gi = await groupIndex(page, c.group);
    const [x, y] = await groupScreen(page, gi);
    if (!v.touch) {
      await page.mouse.move(x + 1, y);
      await page.mouse.move(x, y);
      await ctx.sleep(60);
      const tip = await page.evaluate(() => [...document.querySelectorAll('#tip b, #tip span')].map(e => e.textContent));
      ctx.check(`${tag}: hover tooltip names the group and says "group"`, same(tip, c.tip), tip);
    }
    await press(page, v, x, y);
    await checkGroupInView(ctx, page, v, tag, gi);
    let p = await panel(page);
    ctx.check(`${tag}: folder view of a non-folder group: kind, name, breadcrumb`, same(p.selected, { kind: 'group', index: gi }) && p.kind === c.kind && p.name === c.group && p.crumbs === c.crumbs && p.crumbButtons.length === 0, p);
    ctx.check(`${tag}: zoom button says group`, p.button === 'Zoom in on this group', p.button);
    if (c.stats) ctx.check(`${tag}: stats line`, p.stats === c.stats, p.stats);
    ctx.check(`${tag}: rows show the path (not the file name)`, same(p.rels[1], [...c.firstRow, p.rels[1]?.[2]]), p.rels.slice(0, 3));
    await ctx.shot(page, `explore-${c.corpus}-group-${v.name}`);
    await pressEl(page, v, (await page.$$('#dbody .row'))[0]);
    await settle();
    p = await panel(page);
    ctx.check(`${tag}: a member's breadcrumb is key / group, the group a button`, p.id === c.firstId && p.crumbs === c.crumbs && same(p.crumbButtons, [c.group]), p);
    await ctx.shot(page, `explore-${c.corpus}-document-${v.name}`);
    await pressEl(page, v, await page.$('#crumbs button'));
    p = await panel(page);
    ctx.check(`${tag}: that button opens the group`, same(p.selected, { kind: 'group', index: gi }), p.selected);
    ctx.check(`${tag}: no script error`, errors.length === 0, errors);
    await page.close();
  }
}
