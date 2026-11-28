// Review fixes (004 polish): what the open panel and the header bar may cover.
//
// 1. With the panel open, the zoom buttons and the legend stay visible: beside the side panel
//    (laptop 1280×700, 900×700, phone landscape 844×390), above the bottom sheet (phone
//    390×844); the bar's title, meta line, search box and not-shown line stay left of the side
//    panel, wrapped, never cut (as the bar rule of US6).
// 2. No canvas label is drawn under the header bar: with the view panned so that circles and
//    dots lie just below and under the bar, every label's box starts below the bar's bottom
//    edge (label boxes are at least 11.5 px text: the top is at most y − 7.75).
// 3. Picking with a captured pointer outside the canvas: a press at the left edge, moved 3 px
//    out of the window (not a drag) and released there, picks the largest dot just outside the
//    picking grid's former cut-off, as a scan of every document does.
//
// Corpora: `view-nist` (long meta line, family groups) and `validate-broken` (not-shown line).

const extra = [
  { name: 'w900', touch: false, vp: { width: 900, height: 700, deviceScaleFactor: 1 } },
  { name: 'landscape', touch: true, vp: { width: 844, height: 390, deviceScaleFactor: 2, isMobile: true, hasTouch: true } },
];

async function press(page, v, x, y) {
  if (v.touch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
}

async function open(ctx, v, corpus) {
  const page = await ctx.newPage(v);
  await page.goto(ctx.view(corpus).url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);
  return page;
}

async function covered(ctx, v, corpus) {
  const page = await open(ctx, v, corpus);
  const tag = `overlap ${corpus} ${v.name}`;
  const [x, y] = await page.evaluate(() => { const g = __plumbView.groups()[0]; return __plumbView.toScreen(g.x, g.y); });
  await press(page, v, x, y);
  await ctx.sleep(700);
  const r = await page.evaluate(() => {
    const box = e => { const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom, w: b.width, h: b.height }; };
    const d = document.getElementById('drawer');
    const items = {};
    for (const id of ['title', 'meta', 'find', 'notshown', 'legend', 'zin', 'zout', 'zfit']) {
      const e = document.getElementById(id);
      if (e && !e.hidden && e.getClientRects().length) items[id] = { ...box(e), cut: e.scrollWidth > e.clientWidth + 1 };
    }
    return { open: d.classList.contains('open'), drawer: box(d), items, W: innerWidth, H: innerHeight };
  });
  ctx.check(`${tag}: the panel is open`, r.open, null);
  const sheet = r.W <= 640;
  const bad = Object.entries(r.items).filter(([, b]) => (sheet ? b.b > r.drawer.t + 0.5 : b.r > r.drawer.l + 0.5) || b.l < 0 || b.t < 0 || b.w === 0 || b.cut);
  ctx.check(`${tag}: bar items, zoom buttons and legend ${sheet ? 'above the sheet' : 'left of the panel'}, visible and not cut`, bad.length === 0, { drawer: r.drawer, bad });
  await ctx.shot(page, `overlap-${corpus}-${v.name}`);
  await page.close();
}

async function labelsBelowBar(ctx, v) {
  const page = await open(ctx, v, 'view-nist');
  const tag = `overlap labels ${v.name}`;
  const bar = () => page.evaluate(() => document.querySelector('.bar').getBoundingClientRect().bottom);
  const cases = [], setupMiss = [];
  // group level and document level: pan so each group's centre (its name) or its top edge
  // (the name above the circle at the document level) lies a few px under the bar's edge
  for (const level of ['groups', 'documents']) {
    if (level === 'documents') {
      for (let n = 0; n < 40; n++) {
        const s = await page.evaluate(() => ({ k: __plumbView.zoom(), f: __plumbView.fitZoom() }));
        const deltaY = -Math.log((3 * s.f) / s.k) / 0.0015;
        if (Math.abs(deltaY) < 1e-3 || v.touch) break;
        await page.mouse.move(v.vp.width / 2, v.vp.height / 2);
        await page.mouse.wheel({ deltaY });
        await ctx.sleep(40);
      }
      if (v.touch) {
        // zoom in with the + button (1.5× per press) up to 3 times the fit
        for (let n = 0; n < 6; n++) {
          const s = await page.evaluate(() => __plumbView.zoom() / __plumbView.fitZoom());
          if (s >= 2.9) break;
          const b = await (await page.$('#zin')).boundingBox();
          await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
          await ctx.sleep(80);
        }
      }
    }
    const groups = await page.evaluate(() => __plumbView.groups().length);
    for (let g = 0; g < groups; g++) {
      for (const off of [-12, -4, 4, 12]) {
        const edge = await bar();
        const target = await page.evaluate((g, level) => {
          const q = __plumbView.groups()[g];
          const [x, y] = __plumbView.toScreen(q.x, level === 'groups' ? q.y : q.y - q.r);
          return [x, y];
        }, g, level);
        const dy = Math.round(edge + off - target[1]), dx = Math.round(v.vp.width / 3 - target[0]);
        // drag over the canvas, away from the bar, the zoom buttons and the legend
        const sx = dx < 0 ? v.vp.width - 30 : 30, sy = dy < 0 ? v.vp.height - 120 : edge + 40;
        if (v.touch) {
          const cdp = await page.createCDPSession();
          const t = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
          await t('touchStart', [[sx, sy]]);
          for (let i = 1; i <= 10; i++) await t('touchMove', [[sx + (dx * i) / 10, sy + (dy * i) / 10]]);
          await t('touchEnd', []);
          await cdp.detach();
        } else {
          await page.mouse.move(sx, sy);
          await page.mouse.down();
          for (let i = 1; i <= 10; i++) await page.mouse.move(sx + (dx * i) / 10, sy + (dy * i) / 10);
          await page.mouse.up();
        }
        await ctx.sleep(120);
        const open = await page.evaluate(() => document.getElementById('drawer').classList.contains('open'));
        if (open) { await page.keyboard.press('Escape'); await ctx.sleep(300); }
        const labels = await page.evaluate(() => __plumbView.labels());
        const e2 = await bar();
        const now = await page.evaluate((g, level) => {
          const q = __plumbView.groups()[g];
          return __plumbView.toScreen(q.x, level === 'groups' ? q.y : q.y - q.r)[1];
        }, g, level);
        if (Math.abs(now - (e2 + off)) > 1.5) setupMiss.push({ level, g, off, at: now, edge: e2 });
        cases.push({ level, g, off, edge: e2, under: labels.filter(l => l.y - 7.75 < e2).map(l => [l.text, Math.round(l.y)]), shown: labels.length });
      }
    }
  }
  ctx.check(`${tag}: set-up: each circle centre (groups) or top edge (documents) placed at its offset from the bar`, setupMiss.length === 0, setupMiss.slice(0, 4));
  const under = cases.filter(c => c.under.length);
  ctx.check(`${tag}: no label box starts above the bar's bottom edge (${cases.length} positions)`, under.length === 0, under.slice(0, 4));
  ctx.check(`${tag}: labels are drawn in those positions`, cases.some(c => c.shown > 0), null);
  await ctx.shot(page, `overlap-labels-${v.name}`);
  await page.close();
}

async function pickOutside(ctx, v) {
  const page = await open(ctx, v, 'view-nist');
  const tag = `overlap pick ${v.name}`;
  // the document level, 3 times the fit
  for (let n = 0; n < 40; n++) {
    const s = await page.evaluate(() => ({ k: __plumbView.zoom(), f: __plumbView.fitZoom() }));
    const deltaY = -Math.log((3 * s.f) / s.k) / 0.0015;
    if (Math.abs(deltaY) < 1e-3) break;
    await page.mouse.move(v.vp.width / 2, v.vp.height / 2);
    await page.mouse.wheel({ deltaY });
    await ctx.sleep(40);
  }
  // the dot with the largest pick radius (it sets the grid's cell size c)
  const info = await page.evaluate(() => {
    const k = __plumbView.zoom(), f = __plumbView.fitZoom(), rs = Math.max(0.7, Math.min(2.4, Math.sqrt(k / f) * 0.9));
    const ds = __plumbView.documents();
    let best = 0;
    ds.forEach((d, i) => { if (d.r > ds[best].r) best = i; });
    const c = Math.max(8, ds[best].r * rs + 3);
    return { i: best, c, level: __plumbView.level() };
  });
  // pan so that the dot's centre is 1 px beyond the cut-off (-c - 1), vertically in the middle
  const [x0, y0] = await page.evaluate(i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, info.i);
  const dx = Math.round(-info.c - 1 - x0), dy = Math.round(v.vp.height / 2 - y0);
  const sx = v.vp.width / 2, sy = v.vp.height / 2 + 120;
  await page.mouse.move(sx, sy);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) await page.mouse.move(sx + (dx * i) / 10, sy + (dy * i) / 10);
  await page.mouse.up();
  await ctx.sleep(120);
  const [x, y] = await page.evaluate(i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, info.i);
  // nearer dots would win the pick: none may lie closer to the release point
  const release = [-2, y];
  const nearer = await page.evaluate((i, rx, ry, own) => __plumbView.documents().map((d, j) => { const [a, b] = __plumbView.toScreen(d.x, d.y); return [j, Math.hypot(a - rx, b - ry)]; }).filter(([j, dd]) => j !== i && dd <= own), info.i, release[0], release[1], Math.hypot(x - release[0], y - release[1]));
  const setup = info.level >= 0.5 && x < -info.c && x > -info.c - 3 && Math.hypot(x - release[0], y - release[1]) < info.c && nearer.length === 0;
  ctx.check(`${tag}: set-up: the largest dot lies just beyond the former cut-off, within reach of a release 2 px outside`, setup, { info, x, y, nearer: nearer.length });
  // press 1 px inside the left edge, move 3 px out (not a drag), release outside
  await page.mouse.move(1, y);
  await page.mouse.down();
  await page.mouse.move(-2, y);
  await page.mouse.up();
  await ctx.sleep(300);
  const sel = await page.evaluate(() => __plumbView.selected());
  ctx.check(`${tag}: the release outside the canvas picks that dot (as a scan of every document)`, sel && sel.kind === 'doc' && sel.index === info.i, { sel, want: info.i });
  await page.close();
}

export default async function overlap(ctx) {
  const vps = [...ctx.viewports, ...extra];
  for (const v of vps) {
    for (const corpus of ['view-nist', 'validate-broken']) await covered(ctx, v, corpus);
    await labelsBelowBar(ctx, v);
  }
  await pickOutside(ctx, ctx.viewports[0]);
}
