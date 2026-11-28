// 004 US7 (T063): interactivity of the 2,000-file view (SC-007, FR-036; contracts/html.md "Test
// obligations", row "Performance"). The generated corpus `plumb-fixtures generate --seed 1
// --files 2000`, both viewports: wheel on the laptop and the phone, mouse drags on the laptop,
// one-finger touch drags on the phone.
//
// The scripted sequence: 40 wheel zoom steps (20 in from the fitted view, through the crossfade
// to the document level, then 20 out again), 20 drags at the group level, 20 drags at the
// document level, and a fly-to ("Show everything"). The redraw durations are read from
// `__plumbView.frames()` (the last 512 redraws; the sequence stays below that, checked).
//
// Bounds (research R11, lead decision): with PLUMB_REFERENCE_HW=1 the strict SC-007 bounds,
// no redraw over 50 ms and a median under 16 ms; otherwise the numbers are printed and the suite
// fails only when a single redraw takes longer than 100 ms.
//
// Picking: at the document level, a click (tap) on an isolated dot selects exactly that document
// within one frame (checked in the next animation frame after the click).

const T0 = 1.5, T1 = 2.3;
const RING = 512;
const sleep = ms => new Promise(r => setTimeout(r, ms));
const hookState = page => page.evaluate(() => ({ k: __plumbView.zoom(), fit: __plumbView.fitZoom(), level: __plumbView.level(), n: __plumbView.frames().length }));

// Drag by (dx, dy) from (x, y) in 6 moves: the mouse on the laptop, one finger on the phone.
async function dragBy(page, v, x, y, dx, dy) {
  const n = 6;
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
  await sleep(30);
}

// Twenty drags back and forth over the free area (below the bar, above the buttons).
async function drags(page, v) {
  const W = v.vp.width, H = v.vp.height;
  const x = W / 2, y = H / 2, d = Math.min(W, H) / 5;
  for (let i = 0; i < 20; i++) {
    const s = i % 2 ? -1 : 1;
    await dragBy(page, v, x - (s * d) / 2, y - (s * d) / 4, s * d, (s * d) / 2);
  }
}

const median = xs => { const s = xs.slice().sort((a, b) => a - b); const m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const r2 = x => Math.round(x * 100) / 100;

export default async function perf(ctx) {
  const file = ctx.view('gen-2000');
  for (const v of ctx.viewports) {
    const tag = `perf ${v.name}`;
    const page = await ctx.newPage(v);
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    await page.goto(file.url, { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    await sleep(400);
    const W = v.vp.width, H = v.vp.height;
    const s0 = await hookState(page);
    ctx.check(`${tag}: 2,000 documents, group level at load`, (await page.evaluate(() => __plumbView.documents().length)) === 2000 && s0.level === 0, s0);

    // 40 wheel zoom steps around the centre: 20 in, 20 out. (In the phone emulation the browser
    // scales wheel deltas by 1 / DPR, so the phone zooms half as far per step.)
    await page.mouse.move(W / 2, H / 2);
    let deepest = 0;
    for (let i = 0; i < 20; i++) {
      await page.mouse.wheel({ deltaY: -120 });
      await sleep(16);
      deepest = Math.max(deepest, (await hookState(page)).level);
    }
    const sIn = await hookState(page);
    for (let i = 0; i < 20; i++) {
      await page.mouse.wheel({ deltaY: 120 });
      await sleep(16);
    }
    const sOut = await hookState(page);
    ctx.check(`${tag}: the wheel steps pass through both levels`, deepest === 1 && sIn.k / sIn.fit > T1 && sOut.level === 0, { deepest, kIn: sIn.k / sIn.fit, out: sOut.level });

    // 20 drags at the group level (fitted view), then 20 at the document level (3 × fit).
    await page.click('#zfit');
    await sleep(600);
    const sg = await hookState(page);
    await drags(page, v);
    ctx.check(`${tag}: drags at the group level`, sg.level === 0 && (await hookState(page)).level === 0, sg);
    await page.click('#zfit');
    await sleep(600);
    await page.mouse.move(W / 2, H / 2);
    for (let i = 0; i < 40; i++) {
      const s = await hookState(page);
      const deltaY = -Math.log((3 * s.fit) / s.k) / 0.0015;
      if (Math.abs(deltaY) < 1e-3) break;
      await page.mouse.wheel({ deltaY });
      await sleep(16);
    }
    const sd = await hookState(page);
    await drags(page, v);
    ctx.check(`${tag}: drags at the document level`, sd.level === 1 && (await hookState(page)).level === 1, sd);

    // A fly-to: "Show everything" from the document level (450 ms).
    const nBefore = (await hookState(page)).n;
    await page.click('#zfit');
    await sleep(700);
    const sf = await hookState(page);
    ctx.check(`${tag}: the fly-to ran (several redraws) back to the fitted view`, sf.n - nBefore >= 5 && Math.abs(sf.k - sf.fit) < 1e-9, { frames: sf.n - nBefore, k: sf.k / sf.fit });

    // The frame times of the whole sequence (after load).
    const frames = (await page.evaluate(() => __plumbView.frames())).slice(s0.n);
    ctx.check(`${tag}: the sequence fits the frame ring buffer (${frames.length + s0.n} < ${RING} redraws)`, frames.length + s0.n < RING, frames.length + s0.n);
    const max = Math.max(...frames), med = median(frames);
    console.log(`  ${tag}: ${frames.length} redraws, max ${r2(max)} ms, median ${r2(med)} ms, p95 ${r2(frames.slice().sort((a, b) => a - b)[Math.floor(frames.length * 0.95)])} ms${ctx.referenceHw ? ' (reference hardware)' : ''}`);
    ctx.check(`${tag}: frames recorded for the sequence`, frames.length >= 100 && frames.every(Number.isFinite), frames.length);
    if (ctx.referenceHw) {
      ctx.check(`${tag}: SC-007 no redraw over 50 ms (max ${r2(max)} ms)`, max <= 50, { max });
      ctx.check(`${tag}: SC-007 median redraw under 16 ms (median ${r2(med)} ms)`, med <= 16, { med });
    } else {
      ctx.check(`${tag}: no redraw over 100 ms (max ${r2(max)} ms)`, max <= 100, { max });
    }

    // Picking within one frame: at 3 × fit, an isolated dot (no other dot within 12 px on screen)
    // near the centre of the area beside the closed panel; a click on its centre selects it.
    await page.mouse.move(W / 2, H / 2);
    for (let i = 0; i < 40; i++) {
      const s = await hookState(page);
      const deltaY = -Math.log((3 * s.fit) / s.k) / 0.0015;
      if (Math.abs(deltaY) < 1e-3) break;
      await page.mouse.wheel({ deltaY });
      await sleep(16);
    }
    const target = await page.evaluate(W => {
      const h = __plumbView, docs = h.documents().map((d, i) => { const [x, y] = h.toScreen(d.x, d.y); return { i, x: Math.round(x), y: Math.round(y), rx: x, ry: y }; });
      const inside = docs.filter(d => d.x > 40 && d.x < W - 80 && d.y > 120 && d.y < innerHeight - 120);
      const isolated = inside.filter(d => docs.every(o => o.i === d.i || Math.hypot(o.rx - d.x, o.ry - d.y) > 12));
      isolated.sort((a, b) => Math.hypot(a.x - W / 2, a.y - innerHeight / 2) - Math.hypot(b.x - W / 2, b.y - innerHeight / 2));
      return isolated[0] || null;
    }, W);
    // Hover picking (laptop) at 3 × fit among dense dots: at 80 pointer positions (next to dots,
    // at offsets that cross the cells of the picking grid, and on a coarse raster) the tooltip
    // names the document the contract's rule picks: the nearest dot within max(8, r · rs + 3)
    // px, rs = clamp(sqrt(k / kFit) · 0.9, 0.7, 2.4), the lower index on a tie; no tooltip when
    // no dot is that near.
    if (!v.touch) {
      const probe = await page.evaluate(W => {
        const h = __plumbView, k = h.zoom(), rs = Math.max(0.7, Math.min(2.4, Math.sqrt(k / h.fitZoom()) * 0.9));
        const docs = h.documents().map((d, i) => { const [x, y] = h.toScreen(d.x, d.y); return { i, x, y, r: d.r }; });
        const pts = [];
        const ok = (x, y) => x > 20 && x < W - 20 && y > 80 && y < innerHeight - 80;
        const offs = [[0, 0], [5, 3], [-7, 2], [9, -9], [-12, -4], [3, 14]];
        for (const d of docs) { if (pts.length >= 50) break; if (ok(d.x, d.y) && d.i % 7 === 0) { const o = offs[pts.length % offs.length]; pts.push([Math.round(d.x + o[0]), Math.round(d.y + o[1])]); } }
        for (let gx = 1; gx <= 6; gx++) for (let gy = 1; gy <= 5; gy++) pts.push([Math.round((W * gx) / 7), Math.round(80 + ((innerHeight - 160) * gy) / 6)]);
        return pts.map(([x, y]) => {
          let best = -1, bd = Infinity;
          for (const d of docs) { const dd = Math.hypot(d.x - x, d.y - y); if (dd < Math.max(8, d.r * rs + 3) && dd < bd) { bd = dd; best = d.i; } }
          return { x, y, want: best };
        });
      }, W);
      const paths = await page.evaluate(() => JSON.parse(document.getElementById('plumb-view-data').textContent).docs.map(d => d.path));
      const wrong = [];
      for (const p of probe) {
        await page.mouse.move(p.x, p.y);
        const tip = await page.evaluate(() => { const t = document.getElementById('tip'); return t.hidden ? null : t.querySelector('span').textContent.split(' · ')[0]; });
        const want = p.want < 0 ? null : paths[p.want];
        if (tip !== want) wrong.push({ ...p, tip, want });
      }
      ctx.check(`${tag}: hover picks the nearest dot at ${probe.length} pointer positions (${probe.filter(p => p.want >= 0).length} on a dot)`, probe.length >= 60 && probe.some(p => p.want < 0) && wrong.length === 0, wrong.slice(0, 5));
      await page.mouse.move(W / 2, 30);
    }
    if (ctx.check(`${tag}: an isolated dot near the centre`, target !== null)) {
      if (v.touch) await page.touchscreen.tap(target.x, target.y);
      else await page.mouse.click(target.x, target.y);
      const sel = await page.evaluate(() => new Promise(r => requestAnimationFrame(() => r(__plumbView.selected()))));
      ctx.check(`${tag}: a click picks the dot under the pointer within one frame`, sel && sel.kind === 'doc' && sel.index === target.i, { sel, target });
      await sleep(700);
      await ctx.shot(page, `perf-picked-${v.name}`);
    }
    ctx.check(`${tag}: no script error`, errors.length === 0, errors);
    await page.close();
  }
}
