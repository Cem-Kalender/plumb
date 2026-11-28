// 004 US2 (T035): drag and pinch, from the prototype's reference/drag-test.mjs, now with
// assertions (contracts/html.md "Test obligations", row 6; FR-021, FR-022). Invoicing, both
// viewports: mouse drags on the laptop, one-finger touch drags on the phone (CDP touch events).
//
// Expectations, by hand from contracts/html.md "Levels of detail and picking": a press followed
// by more than 3 px of movement pans by exactly the movement and never opens or changes a panel
// (from empty space, from a circle at the group level, from a dot at the document level, with
// the panel closed and with a folder view open); a pinch zooms by the ratio of the finger
// distances around their midpoint (the phone's two fingers, the laptop's trackpad as ctrl+wheel
// with factor exp(-deltaY · 0.0015)); zoom stays within 0.4–40 × fitZoom().

const DX = 200, DY = 80;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const near = (a, b, eps) => Math.abs(a - b) <= eps;
const sleep = ms => new Promise(r => setTimeout(r, ms));

const state = page => page.evaluate(() => {
  const h = window.__plumbView;
  return {
    k: h.zoom(), fit: h.fitZoom(), t: h.translate(), level: h.level(), selected: h.selected(),
    open: document.getElementById('drawer').classList.contains('open'),
    panel: document.getElementById('dbody').textContent,
  };
});

async function touch(cdp, type, points) {
  await cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
}

// Drag by (dx, dy) from (x, y) in 10 steps.
async function drag(page, v, x, y, dx, dy) {
  const n = 10;
  if (v.touch) {
    const cdp = await page.createCDPSession();
    await touch(cdp, 'touchStart', [[x, y]]);
    for (let i = 1; i <= n; i++) await touch(cdp, 'touchMove', [[x + (dx * i) / n, y + (dy * i) / n]]);
    await touch(cdp, 'touchEnd', []);
    await cdp.detach();
  } else {
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= n; i++) await page.mouse.move(x + (dx * i) / n, y + (dy * i) / n);
    await page.mouse.up();
  }
  await sleep(150);
}

// Two fingers from distance d0 to d1, horizontally around (cx, cy), in 10 steps.
async function pinch(page, cx, cy, d0, d1) {
  const cdp = await page.createCDPSession();
  const at = d => [[cx - d / 2, cy], [cx + d / 2, cy]];
  await touch(cdp, 'touchStart', at(d0));
  for (let i = 1; i <= 10; i++) await touch(cdp, 'touchMove', at(d0 + ((d1 - d0) * i) / 10));
  await touch(cdp, 'touchEnd', []);
  await cdp.detach();
  await sleep(150);
}

// A trackpad pinch: Chrome sends wheel events with ctrlKey.
async function trackpadPinch(page, x, y, deltaY) {
  const cdp = await page.createCDPSession();
  await cdp.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY, modifiers: 2 });
  await cdp.detach();
  await sleep(100);
}

// A point of the canvas with no circle within 6 px (group level), clear of the bar, the zoom
// buttons and an open panel.
const emptyPoint = page => page.evaluate(() => {
  const h = window.__plumbView, gs = h.groups();
  const d = document.getElementById('drawer');
  const r = d.classList.contains('open') ? d.getBoundingClientRect() : null;
  /* below the bar, whose height depends on its rows (the search box has its own row on phones) */
  const barBottom = document.querySelector('.bar').getBoundingClientRect().bottom;
  for (let y = Math.max(90, Math.ceil(barBottom) + 10); y < innerHeight * 0.36; y += 10) {
    for (let x = 20; x < innerWidth - 20; x += 10) {
      if (r && x >= r.left && y >= r.top) continue;
      if (gs.every(g => { const [cx, cy] = h.toScreen(g.x, g.y); return Math.hypot(cx - x, cy - y) > g.r * h.zoom() + 6; })) return [x, y];
    }
  }
  return null;
});

export default async function dragSuite(ctx) {
  for (const v of ctx.viewports) {
    const file = ctx.view('invoicing');
    const page = await ctx.newPage(v);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.goto(file.url, { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    await ctx.sleep(300);
    const tag = `drag ${v.name}`;
    const W = v.vp.width, H = v.vp.height;

    // Checks one drag: moved by exactly (DX, DY), zoom, selection and panel unchanged.
    async function checkDrag(label, x, y) {
      const a = await state(page);
      await drag(page, v, x, y, DX, DY);
      const b = await state(page);
      const moved = [b.t[0] - a.t[0], b.t[1] - a.t[1]];
      ctx.check(`${tag}: drag from ${label} moves by (${DX}, ${DY})`, near(moved[0], DX, 1) && near(moved[1], DY, 1) && b.k === a.k, { moved, k: [a.k, b.k], from: [x, y] });
      ctx.check(`${tag}: drag from ${label} opens or changes no panel`, b.open === a.open && same(b.selected, a.selected) && b.panel === a.panel, { before: [a.open, a.selected], after: [b.open, b.selected] });
      return b;
    }

    // 1. Empty space, group level, panel closed.
    const e = await emptyPoint(page);
    if (ctx.check(`${tag}: an empty point exists`, e !== null)) await checkDrag('empty space', e[0], e[1]);

    const fit = async () => { await page.evaluate(() => document.getElementById('zfit').click()); await sleep(650); };

    // 2. On a circle (its centre), group level.
    await fit();
    const circle = () => page.evaluate(() => { const h = window.__plumbView, gs = h.groups(); const i = gs.findIndex(g => g.name === 'definitions'); return h.toScreen(gs[i].x, gs[i].y); });
    let [cx, cy] = await circle();
    let s = await checkDrag('a circle', cx, cy);
    ctx.check(`${tag}: still the group level`, s.level === 0, s.level);

    // 3. A click without movement on the circle opens it (the counterpart of 2).
    await fit();
    [cx, cy] = await circle();
    if (v.touch) await page.touchscreen.tap(cx, cy); else await page.mouse.click(cx, cy);
    await sleep(650);   /* the opened circle may fly into sight (deviation 17) */
    s = await state(page);
    ctx.check(`${tag}: a press without movement on the circle opens its folder view`, s.open && s.selected?.kind === 'group', s.selected);
    // ... and a drag from another circle (or, when none is beside the panel, from empty space)
    // with that folder view open changes nothing in it: a release there would otherwise open
    // that circle (or close the panel).
    const other = await page.evaluate(phone => {
      const h = window.__plumbView, gs = h.groups();
      const barBottom = document.querySelector('.bar').getBoundingClientRect().bottom;
      const free = (x, y) => y > Math.max(70, barBottom + 10) && (phone ? y < innerHeight * 0.36 : y < innerHeight - 70 && x < innerWidth - 480) && x > 10;
      for (const g of gs) {
        if (g.name === 'definitions') continue;
        const [x, y] = h.toScreen(g.x, g.y);
        if (free(x, y)) return [x, y, g.name];
      }
      return null;
    }, v.touch);
    if (other) await checkDrag(`the ${other[2]} circle, folder view open`, other[0], other[1]);
    else {
      const p = await emptyPoint(page);
      if (ctx.check(`${tag}: an empty point beside the panel`, p !== null)) await checkDrag('empty space, folder view open', p[0], p[1]);
    }
    await page.keyboard.press('Escape');
    await sleep(350);

    // 4. On a dot at the document level: zoom with the wheel around def-invoice first.
    const dot = () => page.evaluate(() => { const h = window.__plumbView, ds = h.documents(); const d = ds.find(x => x.id === 'def-invoice'); return h.toScreen(d.x, d.y); });
    await fit();
    let [dx, dy] = await dot();
    // Bring the dot into the upper part of the canvas (a drag from empty space), then zoom in
    // around it.
    const e2 = await emptyPoint(page);
    await drag(page, v, e2[0], e2[1], Math.round(W * 0.2 - dx), Math.round(H * 0.2 - dy));
    [dx, dy] = await dot();
    await page.mouse.move(Math.round(dx), Math.round(dy));
    for (let i = 0; i < 40; i++) {
      const z = await state(page);
      if (z.k / z.fit >= 3) break;
      await page.mouse.wheel({ deltaY: -200 });
      await sleep(40);
    }
    s = await state(page);
    ctx.check(`${tag}: at the document level`, s.level === 1, s.level);
    [dx, dy] = await dot();
    s = await checkDrag('a dot', dx, dy);
    ctx.check(`${tag}: no document selected by the drag`, s.selected === null, s.selected);
    // The counterpart: a press without movement on the dot opens the document.
    [dx, dy] = await dot();
    if (v.touch) await page.touchscreen.tap(dx, dy); else await page.mouse.click(dx, dy);
    await sleep(150);
    s = await state(page);
    ctx.check(`${tag}: a press without movement on the dot opens the document`, s.open && s.selected?.kind === 'doc', s.selected);
    await page.keyboard.press('Escape');
    await sleep(350);
    await ctx.shot(page, `drag-document-level-${v.name}`);

    // 5. Pinch zoom around the midpoint.
    await fit();
    const mx = Math.round(W / 2), my = Math.round(H / 2);
    const world = async () => page.evaluate((mx, my) => { const h = window.__plumbView, [tx, ty] = h.translate(), k = h.zoom(); return [(mx - tx) / k, (my - ty) / k]; }, mx, my);
    if (v.touch) {
      const a = await state(page), wa = await world();
      await pinch(page, mx, my, 100, 200);
      const b = await state(page), wb = await world();
      ctx.check(`${tag}: two-finger pinch zooms by the distance ratio`, near(b.k / a.k, 2, 0.02), { ratio: b.k / a.k });
      ctx.check(`${tag}: around the midpoint`, near(wa[0], wb[0], 2 / b.k) && near(wa[1], wb[1], 2 / b.k), { wa, wb });
      ctx.check(`${tag}: the pinch opens no panel`, !b.open && b.selected === null, b.selected);
      await pinch(page, mx, my, 40, 360);
      await pinch(page, mx, my, 40, 360);
      await pinch(page, mx, my, 40, 360);
      const c = await state(page);
      ctx.check(`${tag}: pinch zoom stops at 40 × fit`, near(c.k / c.fit, 40, 1e-9), c.k / c.fit);
      await pinch(page, mx, my, 360, 40);
      await pinch(page, mx, my, 360, 40);
      await pinch(page, mx, my, 360, 40);
      await pinch(page, mx, my, 360, 40);
      const d = await state(page);
      ctx.check(`${tag}: pinch zoom stops at 0.4 × fit`, near(d.k / d.fit, 0.4, 1e-9), d.k / d.fit);
      ctx.check(`${tag}: pinches open no panel`, !d.open && d.selected === null, d.selected);
    } else {
      const a = await state(page), wa = await world();
      await trackpadPinch(page, mx, my, -100);
      const b = await state(page), wb = await world();
      ctx.check(`${tag}: trackpad pinch (ctrl+wheel) zooms by exp(0.15)`, near(b.k / a.k, Math.exp(0.15), 1e-9), { ratio: b.k / a.k });
      ctx.check(`${tag}: around the pointer`, near(wa[0], wb[0], 1e-6) && near(wa[1], wb[1], 1e-6), { wa, wb });
      for (let i = 0; i < 30; i++) await trackpadPinch(page, mx, my, -400);
      const c = await state(page);
      ctx.check(`${tag}: zoom stops at 40 × fit`, near(c.k / c.fit, 40, 1e-9), c.k / c.fit);
      for (let i = 0; i < 30; i++) await trackpadPinch(page, mx, my, 400);
      const d = await state(page);
      ctx.check(`${tag}: zoom stops at 0.4 × fit`, near(d.k / d.fit, 0.4, 1e-9), d.k / d.fit);
    }
    ctx.check(`${tag}: no script error`, errors.length === 0, errors);
    await page.close();
  }
}
