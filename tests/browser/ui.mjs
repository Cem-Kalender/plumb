// 004 US3 (T042): comfortable on a laptop and a phone (spec US3, FR-028, FR-029;
// contracts/html.md "Panel" (Scrolling), deviations 17 and 19, "Test obligations" row 8), ported
// from reference/ui-test.mjs. Scrollbars are shown (run.mjs). Real input only: the mouse wheel
// on the laptop, touch swipes (CDP `Input.dispatchTouchEvent`, see `touchSwipe`) and taps on
// the phone.
//
// Corpora: `view-edge` (the `long/` folder of 40 documents and the long `long/handbook.md`),
// the generated 2,000-file view (its largest folder, `procedures/`, holds several hundred
// documents) and invoicing (short folders: no page scroll, top on open, controls).
//
// Expectations written by hand from the contract: the side panel is `min(480px, 100vw)` wide on
// the right above 640 px, a bottom sheet from 38 % of the height at or below; the scrollbar is
// 12 px; the hint "Scroll for more ↓" shows while more than 8 px remain below; the page never
// scrolls; panel scrolling never changes `zoom()` or `translate()`; every newly opened folder or
// document starts at `scrollTop = 0`. The area an open panel leaves uncovered is below the bar
// (its measured height, deviation 19) and left of the side panel or above the sheet; a circle
// too big for it is shown with the fit's 8 % padding (`0.84 ×` the smaller side), centred.

const near = (a, b, eps = 0.5) => Math.abs(a - b) <= eps;
const settle = () => new Promise(r => setTimeout(r, 650));
const HINT = 'Scroll for more ↓';

// Everything the checks read, in one snapshot.
function state(page) {
  return page.evaluate(() => {
    const b = document.getElementById('dbody'), d = document.getElementById('drawer'), dr = d.getBoundingClientRect();
    const more = document.getElementById('more'), mr = more.getBoundingClientRect(), ms = getComputedStyle(more);
    const de = document.documentElement;
    return {
      open: d.classList.contains('open'),
      selected: __plumbView.selected(),
      name: b.querySelector('h2')?.textContent ?? null,
      top: b.scrollTop, sh: b.scrollHeight, ch: b.clientHeight,
      bar: b.offsetWidth - b.clientWidth,
      drawer: { l: dr.left, t: dr.top, r: dr.right, b: dr.bottom, w: dr.width },
      vw: innerWidth, vh: innerHeight,
      pageX: Math.max(de.scrollWidth, document.body.scrollWidth) - innerWidth,
      pageY: Math.max(de.scrollHeight, document.body.scrollHeight) - innerHeight,
      winScroll: [scrollX, scrollY],
      more: !more.hidden && ms.display !== 'none' && ms.visibility !== 'hidden' && mr.height > 0,
      moreText: more.textContent,
      moreIn: mr.left >= dr.left - 0.5 && mr.right <= dr.right + 0.5 && near(mr.bottom, dr.bottom, 1),
      k: __plumbView.zoom(), t: __plumbView.translate(),
    };
    function near(a, c, e) { return Math.abs(a - c) <= e; }
  });
}

async function press(page, v, x, y) {
  if (v.touch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await new Promise(r => setTimeout(r, 120));
}
async function pressSel(page, v, sel) {
  const b = await (await page.$(sel)).boundingBox();
  await press(page, v, b.x + b.width / 2, b.y + b.height / 2);
}
// Tap or click an element of the panel that is in the panel's visible part.
async function pressVisible(page, v, handle) {
  const b = await handle.boundingBox();
  await press(page, v, b.x + Math.min(40, b.width / 2), b.y + b.height / 2);
}
// One-finger drag (phone) or mouse drag (laptop) by (dx, dy) from (x, y).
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
// One finger swipe from (x, y0) to (x, y1), paced in real time at `speed` px/s (a move every
// 16 ms), through CDP `Input.dispatchTouchEvent`: the same touchstart/touchmove/touchend
// sequence a touchscreen delivers, which the page's own scrolling (and fling) acts on.
// `hold`: the finger rests 120 ms before it lifts, so no fling follows (the swipe scrolls by
// about its length); otherwise it lifts while moving and the list flings on.
// (Not `Input.synthesizeScrollGesture` with `gestureSourceType: 'touch'`: in Chrome on Linux
// its touch moves reach the page as pointer moves without touchmove events and never scroll a
// scroll box, plain or not, while on macOS they do.)
async function touchSwipe(page, x, y0, y1, speed, hold) {
  const cdp = await page.createCDPSession();
  const n = Math.max(4, Math.round(Math.abs(y1 - y0) / speed / 0.016));
  const at = i => [{ x, y: y0 + ((y1 - y0) * i) / n, id: 1 }];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) });
  for (let i = 1; i <= n; i++) {
    await new Promise(r => setTimeout(r, 16));
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(i) });
  }
  if (hold) await new Promise(r => setTimeout(r, 120));
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await cdp.detach();
}
// The panel body's visible part, less a margin: [centre x, top y, bottom y].
async function bodySpan(page) {
  return page.evaluate(() => { const r = document.getElementById('dbody').getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + 30), Math.round(r.bottom - 30)]; });
}
// Scroll the panel body with the real device: wheel ticks over it (laptop) or swipes of `len`
// px on it (phone; the finger lands on the panel, len/2 from its middle or nearer its edge, may
// leave it on the way, and rests before it lifts: no fling). `down` > 0 scrolls towards the end.
async function devScroll(page, v, times, down = 1, len = 500) {
  if (v.touch) {
    const [x, top, bottom] = await bodySpan(page);
    const vh = await page.evaluate(() => innerHeight);
    const mid = (top + bottom) / 2;
    const y0 = down > 0 ? Math.min(bottom, mid + len / 2) : Math.max(top, mid - len / 2);
    const y1 = Math.max(2, Math.min(vh - 2, y0 - len * down));
    for (let i = 0; i < times; i++) await touchSwipe(page, x, y0, y1, 2000, true);
  } else {
    const [x, y] = await page.evaluate(() => { const r = document.getElementById('dbody').getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)]; });
    await page.mouse.move(x, y);
    for (let i = 0; i < times; i++) { await page.mouse.wheel({ deltaY: 300 * down }); await new Promise(r => setTimeout(r, 30)); }
  }
  await new Promise(r => setTimeout(r, 400));
}
// Scroll with the device until the end is reached (at most `max` rounds).
async function devScrollToEnd(page, v, max = 60) {
  for (let i = 0; i < max; i++) {
    const s = await state(page);
    if (s.top + s.ch >= s.sh - 1) return i;
    await devScroll(page, v, 4);
  }
  return max;
}
// Where a row of the panel is: -1 above the visible part, 1 below it (or under the shown hint,
// which takes the bottom 56 px), 0 fully visible. 0 at the panel's end, which cannot scroll on.
function rowPlace(r) {
  const x = r.getBoundingClientRect(), body = document.getElementById('dbody'), b = body.getBoundingClientRect();
  const hint = !document.getElementById('more').hidden ? 56 : 0;
  if (x.top < b.top) return -1;
  if (x.bottom > b.bottom - hint && body.scrollTop + body.clientHeight < body.scrollHeight - 1) return 1;
  return 0;
}
// Bounding boxes in viewport coordinates.
const boxes = (page, sels) => page.evaluate(sels => Object.fromEntries(sels.map(s => {
  const e = document.querySelector(s);
  if (!e || e.hidden || getComputedStyle(e).display === 'none') return [s, null];
  const r = e.getBoundingClientRect();
  return [s, r.width && r.height ? { l: r.left, t: r.top, r: r.right, b: r.bottom } : null];
})), sels);
const inside = (b, W, H) => b.l >= -0.5 && b.t >= -0.5 && b.r <= W + 0.5 && b.b <= H + 0.5;
const meets = (a, b) => a.l < b.r - 0.5 && b.l < a.r - 0.5 && a.t < b.b - 0.5 && b.t < a.b - 0.5;
const within = (a, b) => a.l >= b.l - 0.5 && a.r <= b.r + 0.5 && a.t >= b.t - 0.5 && a.b <= b.b + 0.5;

// The page parts that must not overlap (header texts, search box, zoom buttons and legend).
const CHROME = ['#title', '#meta', '#notshown', '#find', '.zoom'];

// The bar's measured bottom and the area an open panel leaves uncovered (contract, deviation 19).
async function uncovered(page) {
  const g = await page.evaluate(() => ({ bar: document.querySelector('.bar').getBoundingClientRect().bottom, meta: document.getElementById('meta').getBoundingClientRect().bottom, W: innerWidth, H: innerHeight }));
  const u = g.W > 640 ? { x0: 0, x1: g.W - Math.min(480, g.W), y0: g.bar, y1: g.H } : { x0: 0, x1: g.W, y0: g.bar, y1: g.H - 0.62 * g.H };
  return { ...u, meta: g.meta };
}
async function circle(page, i) {
  return page.evaluate(i => { const h = __plumbView, g = h.groups()[i], [x, y] = h.toScreen(g.x, g.y); return { x, y, r: g.r * h.zoom(), k: h.zoom(), fit: h.fitZoom(), level: h.level() }; }, i);
}
const groupIndex = (page, name) => page.evaluate(name => __plumbView.groups().findIndex(g => g.name === name), name);
const largestGroup = page => page.evaluate(() => { const g = __plumbView.groups(); let b = 0; g.forEach((q, i) => { if (q.members > g[b].members) b = i; }); return b; });

async function openPage(ctx, v, corpus) {
  const file = ctx.view(corpus);
  const page = await ctx.newPage(v);
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(400);
  return { page, errors };
}

// The panel checks of one opened folder or document (fits, page still, scrollbar, hint).
function checkFits(ctx, tag, s, v) {
  const W = s.vw, H = s.vh;
  ctx.check(`${tag}: the panel lies inside the viewport`, s.drawer.l >= -0.5 && s.drawer.t >= -0.5 && s.drawer.r <= W + 0.5 && s.drawer.b <= H + 0.5, s.drawer);
  // `width: min(480px, 100vw)` plus its 1 px left border (as the prototype).
  if (W > 640) ctx.check(`${tag}: side panel on the right, min(480px, 100vw) wide (+ 1 px border), full height`, near(s.drawer.w, Math.min(480, W) + 1) && near(s.drawer.r, W) && near(s.drawer.t, 0) && near(s.drawer.b, H), s.drawer);
  else ctx.check(`${tag}: bottom sheet from 38 % of the height to the bottom, full width`, s.drawer.t >= 0.38 * H - 1 && near(s.drawer.b, H) && near(s.drawer.l, 0) && near(s.drawer.r, W), s.drawer);
  ctx.check(`${tag}: the page does not scroll in either direction`, s.pageX <= 0 && s.pageY <= 0 && s.winScroll[0] === 0 && s.winScroll[1] === 0, { pageX: s.pageX, pageY: s.pageY, win: s.winScroll });
  void v;
}

async function longFolder(ctx, v, corpus, groupName, docName, otherName) {
  const { page, errors } = await openPage(ctx, v, corpus);
  const tag = `ui ${corpus} ${v.name}`;
  const gi = groupName ? await groupIndex(page, groupName) : await largestGroup(page);
  const members = (await page.evaluate(i => __plumbView.groups()[i].members, gi));
  const c0 = await circle(page, gi);
  await press(page, v, c0.x, c0.y);
  await settle();
  let s = await state(page);
  ctx.check(`${tag}: the largest folder (${members} documents) opens`, s.open && s.selected?.kind === 'group' && s.selected.index === gi, s.selected);
  checkFits(ctx, tag + ' folder', s, v);
  ctx.check(`${tag}: the list is taller than the panel and the hint says so`, s.sh > s.ch && s.more && s.moreText === HINT && s.moreIn, { sh: s.sh, ch: s.ch, more: s.more, text: s.moreText, moreIn: s.moreIn });
  ctx.check(`${tag}: the panel's scrollbar takes room (always visible, ≥ 8 px)`, s.bar >= 8, s.bar);
  ctx.check(`${tag}: the folder opens at the top`, s.top === 0, s.top);
  await ctx.shot(page, `ui-${corpus}-folder-${v.name}`);

  // Scroll the panel with the device: its content moves, the graph and the page do not.
  const before = s;
  await devScroll(page, v, v.touch ? 3 : 10);
  s = await state(page);
  ctx.check(`${tag}: ${v.touch ? 'swiping' : 'the wheel'} over the panel scrolls it (scrollTop > 300)`, s.top > 300, s.top);
  ctx.check(`${tag}: panel scrolling leaves zoom() and translate() unchanged`, s.k === before.k && s.t[0] === before.t[0] && s.t[1] === before.t[1], { k: [before.k, s.k], t: [before.t, s.t] });
  ctx.check(`${tag}: the page still does not scroll`, s.pageX <= 0 && s.pageY <= 0 && s.winScroll[0] === 0 && s.winScroll[1] === 0, s.winScroll);
  if (s.top + s.ch < s.sh - 8) ctx.check(`${tag}: the hint still shows in the middle of the list`, s.more, s.more);
  await ctx.shot(page, `ui-${corpus}-folder-scrolled-${v.name}`);

  // The list's end: the last row fully visible, the hint gone.
  await devScrollToEnd(page, v);
  s = await state(page);
  const lastRow = await page.evaluate(() => { const b = document.getElementById('dbody').getBoundingClientRect(), rows = document.querySelectorAll('#dbody .row'), r = rows[rows.length - 1].getBoundingClientRect(); return { bottom: r.bottom, top: r.top, body: b.bottom, vh: innerHeight }; });
  ctx.check(`${tag}: at the list's end the last row is fully visible`, lastRow.bottom <= lastRow.body + 0.5 && lastRow.bottom <= lastRow.vh && lastRow.top >= 0, lastRow);
  ctx.check(`${tag}: at the list's end the hint is hidden`, !s.more, s);
  ctx.check(`${tag}: still no zoom or pan after scrolling to the end`, s.k === before.k && s.t[0] === before.t[0] && s.t[1] === before.t[1]);
  // Scrolling on past the end (overscroll) moves nothing either.
  await devScroll(page, v, v.touch ? 2 : 6);
  s = await state(page);
  ctx.check(`${tag}: scrolling past the end moves neither the graph nor the page`, s.k === before.k && s.t[0] === before.t[0] && s.t[1] === before.t[1] && s.pageX <= 0 && s.pageY <= 0 && s.winScroll[0] === 0 && s.winScroll[1] === 0, { k: s.k, t: s.t, win: s.winScroll });
  await ctx.shot(page, `ui-${corpus}-folder-end-${v.name}`);

  // Open a document from the (scrolled) list: its view starts at the top.
  await devScroll(page, v, 1, -1);
  let target = await page.evaluateHandle(name => {
    const rows = [...document.querySelectorAll('#dbody .row')];
    const b = document.getElementById('dbody').getBoundingClientRect();
    const visible = rows.filter(r => { const x = r.getBoundingClientRect(); return x.top >= b.top && x.bottom <= b.bottom - 56; });
    return (name && rows.find(r => r.querySelector('.t div').textContent === name)) || visible[Math.floor(visible.length / 2)];
  }, docName);
  // A named row is brought into the panel's view with the device first (on the phone with a
  // swipe as long as the way the row still has into the panel's view, plus 20 px; 60 to 500 px).
  for (let i = 0; i < 40; i++) {
    const pos = await target.evaluate(rowPlace);
    if (pos === 0) break;
    const way = await target.evaluate(r => { const x = r.getBoundingClientRect(), b = document.getElementById('dbody').getBoundingClientRect(); return x.top < b.top ? b.top - x.top + 20 : x.bottom - (b.bottom - (document.getElementById('more').hidden ? 0 : 56)) + 20; });
    await devScroll(page, v, 1, pos, Math.min(500, Math.max(60, Math.round(way))));
  }
  const scrolledBefore = (await state(page)).top;
  await pressVisible(page, v, target);
  await settle();
  s = await state(page);
  ctx.check(`${tag}: a document opens from the scrolled list (scrollTop was ${Math.round(scrolledBefore)})`, s.selected?.kind === 'doc' && (!docName || s.name === docName) && scrolledBefore > 0, { selected: s.selected, name: s.name, was: scrolledBefore });
  ctx.check(`${tag}: the document view starts at scrollTop = 0`, s.top === 0, s.top);
  checkFits(ctx, tag + ' document', s, v);
  await ctx.shot(page, `ui-${corpus}-doc-${v.name}`);

  if (s.sh > s.ch) {
    ctx.check(`${tag}: the long document shows the hint`, s.more, s.more);
    const k1 = s.k, t1 = s.t;
    await devScroll(page, v, v.touch ? 3 : 10);
    s = await state(page);
    ctx.check(`${tag}: scrolling the document moves its text, not the graph`, s.top > 300 && s.k === k1 && s.t[0] === t1[0] && s.t[1] === t1[1], { top: s.top, k: [k1, s.k], t: [t1, s.t] });
    await ctx.shot(page, `ui-${corpus}-doc-scrolled-${v.name}`);
    await devScrollToEnd(page, v);
    s = await state(page);
    const last = await page.evaluate(() => { const b = document.getElementById('dbody'), r = b.getBoundingClientRect(), l = b.lastElementChild.getBoundingClientRect(); return { last: l.bottom, body: r.bottom, vh: innerHeight }; });
    ctx.check(`${tag}: at the document's end the last element is fully visible`, last.last <= last.body + 0.5 && last.last <= last.vh, last);
    ctx.check(`${tag}: at the document's end the hint is hidden`, !s.more, s.more);
    ctx.check(`${tag}: reading to the end left the graph alone`, s.k === k1 && s.t[0] === t1[0] && s.t[1] === t1[1]);
    await ctx.shot(page, `ui-${corpus}-doc-end-${v.name}`);
  }

  // Open another document while scrolled (a link row at the end): it starts at the top.
  const scrolled = (await state(page)).top;
  const link = await page.evaluateHandle(name => {
    const rows = [...document.querySelectorAll('#dbody .rel .row')];
    return (name && rows.find(r => r.querySelector('.t div').textContent === name)) || rows[rows.length - 1] || null;
  }, otherName);
  if (await link.evaluate(r => r !== null)) {
    for (let i = 0; i < 40; i++) {
      const pos = await link.evaluate(rowPlace);
      if (pos === 0) break;
      await devScroll(page, v, 1, pos);
    }
    const was = (await state(page)).top;
    const name = await link.evaluate(r => r.querySelector('.t div').textContent);
    await pressVisible(page, v, link);
    await settle();
    s = await state(page);
    ctx.check(`${tag}: another document opened while scrolled (scrollTop was ${Math.round(was)}) starts at the top`, s.name === name && s.top === 0 && (scrolled > 0 || was > 0), { name: s.name, want: name, top: s.top, was });
  }

  // The breadcrumb's folder, opened while the document is scrolled: the folder view at the top.
  const crumb = await page.$('#crumbs button');
  if (crumb) {
    if (s.sh > s.ch) await devScroll(page, v, 2);
    const was = (await state(page)).top;
    await pressVisible(page, v, crumb);
    await settle();
    s = await state(page);
    ctx.check(`${tag}: a folder opened from the breadcrumb (scrollTop was ${Math.round(was)}) starts at the top`, s.selected?.kind === 'group' && s.top === 0, { selected: s.selected, top: s.top, was });
  }

  // Close.
  await pressSel(page, v, '#close');
  await ctx.sleep(400);
  const closed = await page.evaluate(() => { const d = document.getElementById('drawer'), r = d.getBoundingClientRect(); return { open: d.classList.contains('open'), off: r.left >= innerWidth - 1 || r.top >= innerHeight - 1, vis: getComputedStyle(d).visibility }; });
  ctx.check(`${tag}: the close button hides the panel`, !closed.open && closed.off && closed.vis === 'hidden', closed);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Rotating the phone (390×844 → 844×390): the open folder still fits, the page still does not
// scroll, the panel still scrolls by touch without moving the graph.
async function rotate(ctx, v, corpus) {
  if (!v.touch) return;
  const { page, errors } = await openPage(ctx, v, corpus);
  const tag = `ui ${corpus} phone rotated`;
  const gi = await largestGroup(page);
  const c0 = await circle(page, gi);
  await press(page, v, c0.x, c0.y);
  await settle();
  await page.setViewport({ ...v.vp, width: v.vp.height, height: v.vp.width });
  await settle();
  let s = await state(page);
  ctx.check(`${tag}: the viewport is 844×390`, s.vw === v.vp.height && s.vh === v.vp.width, [s.vw, s.vh]);
  checkFits(ctx, tag, s, v);
  ctx.check(`${tag}: the list is still taller than the panel, with the hint and the scrollbar`, s.sh > s.ch && s.more && s.bar >= 8, { sh: s.sh, ch: s.ch, more: s.more, bar: s.bar });
  const before = s;
  await devScroll(page, v, 3);
  s = await state(page);
  ctx.check(`${tag}: swiping the panel scrolls it and leaves the graph and the page alone`, s.top > 300 && s.k === before.k && s.t[0] === before.t[0] && s.t[1] === before.t[1] && s.pageX <= 0 && s.pageY <= 0, { top: s.top, k: s.k, t: s.t });
  const bar = await page.evaluate(() => document.querySelector('.bar').getBoundingClientRect().height);
  const u = await uncovered(page);
  ctx.check(`${tag}: the uncovered area is reckoned from the bar measured after the rotation`, near(u.y0, bar), { y0: u.y0, bar });
  await ctx.shot(page, `ui-${corpus}-rotated`);
  // and back
  await page.setViewport(v.vp);
  await settle();
  s = await state(page);
  checkFits(ctx, `${tag} back`, s, v);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Invoicing: short folders. No page scroll, top on open, the controls inside the viewport and
// apart, the sheet on the phone.
async function controls(ctx, v) {
  const { page, errors } = await openPage(ctx, v, 'invoicing');
  const tag = `ui invoicing ${v.name}`;
  const W = v.vp.width, H = v.vp.height;
  let s = await state(page);
  ctx.check(`${tag}: at load the page does not scroll`, s.pageX <= 0 && s.pageY <= 0, s);
  let b = await boxes(page, CHROME);
  const shown = Object.entries(b).filter(([, x]) => x);
  ctx.check(`${tag}: header, search box (when present), zoom buttons and legend lie inside the viewport`, shown.every(([, x]) => inside(x, W, H)), b);
  const pairs = [];
  for (let i = 0; i < shown.length; i++) for (let j = i + 1; j < shown.length; j++) if (meets(shown[i][1], shown[j][1])) pairs.push([shown[i][0], shown[j][0]]);
  ctx.check(`${tag}: header, search box, zoom buttons and legend do not overlap`, pairs.length === 0, pairs);

  for (const name of ['procedures', 'rules']) {
    const gi = await groupIndex(page, name);
    const c = await circle(page, gi);
    await press(page, v, c.x, c.y);
    await settle();
    s = await state(page);
    ctx.check(`${tag}: folder ${name} opens at the top`, s.selected?.kind === 'group' && s.selected.index === gi && s.top === 0, s);
    checkFits(ctx, `${tag} ${name}`, s, v);
    ctx.check(`${tag}: ${name}: hint exactly when more than 8 px remain below`, s.more === (s.sh - s.ch - s.top >= 8), { more: s.more, rest: s.sh - s.ch - s.top });
    b = await boxes(page, [...CHROME, '#drawer', '.bar .level']);
    const dr = b['#drawer'];
    // The header texts and the search box stay clear of the open panel; the zoom buttons and
    // the legend are clear of it (laptop) or entirely under the sheet (phone, as the
    // prototype); the level text is clear of it or entirely under it.
    const clear = ['#title', '#meta', '#notshown', '#find'].filter(k => b[k] && meets(b[k], dr));
    ctx.check(`${tag}: ${name}: the header and search box are clear of the open panel`, clear.length === 0, { clear, b });
    const z = b['.zoom'];
    ctx.check(`${tag}: ${name}: the zoom buttons are clear of the panel or entirely under the sheet`, v.touch ? within(z, dr) || !meets(z, dr) : !meets(z, dr), { z, dr });
    const lv = b['.bar .level'];
    // (Hidden on phones, and on laptops while the panel is open since the search box, US6.)
    ctx.check(`${tag}: ${name}: the level text is hidden, or clear of the panel, or entirely under it`, lv === null || !meets(lv, dr) || within(lv, dr), { lv, dr });
    ctx.check(`${tag}: ${name}: the close button lies inside the viewport`, inside((await boxes(page, ['#close']))['#close'], W, H));
    await ctx.shot(page, `ui-invoicing-${name}-${v.name}`);
    // Open its first document: top, the page still.
    const row = await page.$('#dbody .row');
    await pressVisible(page, v, row);
    await settle();
    s = await state(page);
    ctx.check(`${tag}: ${name}: its first document opens at the top`, s.selected?.kind === 'doc' && s.top === 0, s);
    checkFits(ctx, `${tag} ${name} document`, s, v);
    await pressSel(page, v, '#close');
    await ctx.sleep(400);
    await pressSel(page, v, '#zfit');
    await settle();
  }
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Deviation 17 with deviation 19: zoomed in once (group level, × 1.5) and moved so that the
// group's centre lies where the panel will be, a circle too big for the uncovered area is opened
// at a visible point: the view zooms out just enough (diameter = 0.84 × the smaller side of the
// area) and centres it there, below the measured bar, so it never reaches under the meta text.
async function revealTooBig(ctx, v, corpus, groupName) {
  const { page, errors } = await openPage(ctx, v, corpus);
  const tag = `ui ${corpus} ${v.name} reveal`;
  const W = v.vp.width, H = v.vp.height;
  const gi = await groupIndex(page, groupName);
  const bar = await page.evaluate(() => document.querySelector('.bar').getBoundingClientRect().bottom);
  // At load every circle lies below the bar (the fit uses the measured height).
  const below = await page.evaluate(bar => __plumbView.groups().every(g => { const h = __plumbView, [, y] = h.toScreen(g.x, g.y); return y - g.r * h.zoom() >= bar - 0.5; }), bar);
  ctx.check(`${tag}: at load every circle lies below the bar (${Math.round(bar)} px)`, below);
  await pressSel(page, v, '#zin');
  let c = await circle(page, gi);
  ctx.check(`${tag}: zoomed in once, still at the group level`, near(c.k / c.fit, 1.5, 1e-9) && c.level < 0.5, c);
  // The centre where the panel will be: right of the free area (laptop) or just below the
  // sheet's top edge (phone); then a point of the circle inside the free area.
  const want = W > 640 ? [W - 480 + 60, H / 2] : [W / 2, 0.38 * H + 12];
  await dragBy(page, v, W > 640 ? 200 : 40, W > 640 ? H - 90 : 0.38 * H - 40, want[0] - c.x, want[1] - c.y);
  c = await circle(page, gi);
  const at = W > 640 ? [Math.max(c.x - c.r + 30, 20), c.y] : [c.x, Math.max(c.y - c.r + 20, bar + 10)];
  const u0 = { x1: W > 640 ? W - 480 : W, y1: W > 640 ? H : 0.38 * H };
  ctx.check(`${tag}: the circle is too big for the area an open panel leaves`, 2 * c.r > 0.84 * Math.min(u0.x1, u0.y1 - bar), { d: 2 * c.r, area: [u0.x1, u0.y1 - bar] });
  await press(page, v, at[0], at[1]);
  await settle();
  const sel = await page.evaluate(() => __plumbView.selected());
  ctx.check(`${tag}: the group opens at a visible point of its circle`, sel?.kind === 'group' && sel.index === gi, sel);
  const u = await uncovered(page);
  const aw = u.x1 - u.x0, ah = u.y1 - u.y0;
  const c2 = await circle(page, gi);
  ctx.check(`${tag}: the view zoomed out just enough: diameter = 0.84 × the area's smaller side`, near(2 * c2.r, 0.84 * Math.min(aw, ah), 0.5) && c2.k < c.k, { d: 2 * c2.r, want: 0.84 * Math.min(aw, ah), k: [c.k, c2.k] });
  ctx.check(`${tag}: and centred the circle in the uncovered area`, near(c2.x, u.x0 + aw / 2, 0.5) && near(c2.y, u.y0 + ah / 2, 0.5), { at: [c2.x, c2.y], want: [u.x0 + aw / 2, u.y0 + ah / 2] });
  ctx.check(`${tag}: the whole circle is inside the uncovered area`, c2.x - c2.r >= u.x0 - 0.5 && c2.x + c2.r <= u.x1 + 0.5 && c2.y - c2.r >= u.y0 - 0.5 && c2.y + c2.r <= u.y1 + 0.5, { c2, u });
  ctx.check(`${tag}: the circle does not reach under the meta text`, c2.y - c2.r >= u.meta, { top: c2.y - c2.r, meta: u.meta });
  await ctx.shot(page, `ui-${corpus}-reveal-${v.name}`);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Deviation 19 with the search row (US6): a document chosen with the search box is centred in
// the area below the bar's measured bottom (taken with the panel open; on laptops the bar wraps
// beside the open panel) and above the sheet; its dot and its label lie below the bar.
async function searchFly(ctx, v, corpus, query, id) {
  const { page, errors } = await openPage(ctx, v, corpus);
  const W = v.vp.width, H = v.vp.height;
  const tag = `ui ${corpus} ${v.name} ${W}x${H} search fly`;
  const box = await page.$('#find');
  if (!box) { console.log(`NOTE ${tag}: no search box; skipped`); await page.close(); return; }
  if (v.touch) { const b = await box.boundingBox(); await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); } else await box.click();
  await page.keyboard.type(query);
  await ctx.sleep(80);
  await page.keyboard.press('Enter');
  await settle();
  const r = await page.evaluate(id => {
    const h = __plumbView, i = h.documents().findIndex(d => d.id === id), d = h.documents()[i], [x, y] = h.toScreen(d.x, d.y);
    const lab = h.labels().find(l => l.text === document.querySelector('#dbody h2').textContent);
    return { sel: h.selected(), i, x, y, label: lab ? lab.y : null, bar: document.querySelector('.bar').getBoundingClientRect().bottom, find: document.getElementById('find').getBoundingClientRect().bottom, open: document.getElementById('drawer').classList.contains('open') };
  }, id);
  const x1 = W > 640 ? W - 480 : W, y1 = W > 640 ? H : 0.38 * H;
  ctx.check(`${tag}: the chosen document is open`, r.open && r.sel?.kind === 'doc' && r.sel.index === r.i, r);
  ctx.check(`${tag}: its dot is centred below the measured bar (${Math.round(r.bar)} px) and ${W > 640 ? 'left of the panel' : 'above the sheet'}`, near(r.x, x1 / 2, 1) && near(r.y, (r.bar + y1) / 2, 1), { at: [r.x, r.y], want: [x1 / 2, (r.bar + y1) / 2] });
  // The label is drawn 15 px high, centred 13 px above the dot's edge: its top is below the bar.
  ctx.check(`${tag}: its label lies below the bar and the search box`, r.label !== null && r.label - 7.5 >= r.bar && r.label - 7.5 >= r.find, { label: r.label, bar: r.bar, find: r.find });
  await ctx.shot(page, `ui-${corpus}-search-fly-${v.name}-${W}x${H}`);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Review r1 (B1, N1): scrolling still under way when new content opens never carries into it.
// Laptop: wheel ticks over the panel, then at once (0 or 100 ms) a click on the row under the
// pointer. Phone: a fast swipe (its fling still running), then at once a tap on a row. The new
// folder or document stays at scrollTop 0 for the next 900 ms, sampled every 60 ms.
async function scrollThenOpen(ctx, v, corpus, groupName) {
  const { page, errors } = await openPage(ctx, v, corpus);
  const tag = `ui ${corpus} ${v.name} scroll then open`;
  const gi = groupName ? await groupIndex(page, groupName) : await largestGroup(page);
  const cases = v.touch ? [[1500, 0], [3000, 0], [800, 50]] : [[60, 0], [60, 100], [300, 0], [300, 100]];
  for (const [amount, delay] of cases) {
    await page.keyboard.press('Escape');
    await ctx.sleep(350);
    await pressSel(page, v, '#zfit');
    await settle();
    const c = await circle(page, gi);
    await press(page, v, c.x, c.y);
    await settle();
    // a row in the middle of the panel's visible part
    const at = await page.evaluate(() => {
      const body = document.getElementById('dbody'), b = body.getBoundingClientRect();
      const rows = [...body.querySelectorAll('.row')].filter(r => { const x = r.getBoundingClientRect(); return x.top > b.top + 60 && x.bottom < b.bottom - 120; });
      const r = rows[Math.floor(rows.length / 2)]?.getBoundingClientRect();
      return r ? [Math.round(r.left + 40), Math.round(r.top + r.height / 2)] : null;
    });
    if (!at) { ctx.check(`${tag}: a row to open`, false); continue; }
    const before = await page.evaluate(() => __plumbView.selected());
    const scrollable = await page.evaluate(() => { const b = document.getElementById('dbody'); return b.scrollHeight > b.clientHeight; });
    if (v.touch) {
      // flicks up over the panel at 6000 px/s, `amount` px in all, the finger lifted while
      // moving: the last fling is still running at the tap
      const [x, top, bottom] = await bodySpan(page);
      for (let left = amount; left > 0; left -= bottom - top) await touchSwipe(page, x, top + Math.min(left, bottom - top), top, 6000, false);
    } else {
      await page.mouse.move(at[0], at[1]);
      for (let i = 0; i < 4; i++) await page.mouse.wheel({ deltaY: amount });
    }
    if (delay) await ctx.sleep(delay);
    // a list that can scroll really scrolled (on the phone its fling is still under way)
    const swiped = await page.evaluate(() => document.getElementById('dbody').scrollTop);
    // the row now under the pointer or finger (the list may have moved)
    await press(page, v, at[0], at[1]);
    let max = 0;
    for (let i = 0; i < 15; i++) { await ctx.sleep(60); max = Math.max(max, await page.evaluate(() => document.getElementById('dbody').scrollTop)); }
    const after = await page.evaluate(() => __plumbView.selected());
    const opened = JSON.stringify(after) !== JSON.stringify(before) && after !== null;
    ctx.check(`${tag}: ${v.touch ? `swipe ${amount} px` : `4 wheel ticks of ${amount}`}, ${delay} ms, then open: new content opened and held at the top`, (swiped > 0 || !scrollable) && opened && max === 0, { scrollable, swiped, opened, before, after, max });
  }
  await ctx.shot(page, `ui-${corpus}-scroll-then-open-${v.name}`);
  ctx.check(`${tag}: no script error`, errors.length === 0, errors);
  await page.close();
}

// Extra sizes for the bar geometry (lead review of US6): a narrower laptop, on which the bar
// wraps further while the panel is open, and a small phone.
const extraViewports = [
  { name: 'laptop', touch: false, vp: { width: 900, height: 600, deviceScaleFactor: 1 } },
  { name: 'phone', touch: true, vp: { width: 360, height: 560, deviceScaleFactor: 2, isMobile: true, hasTouch: true } },
];

export default async function ui(ctx) {
  for (const v of ctx.viewports) {
    await longFolder(ctx, v, 'view-edge', 'long', 'Handbook', null);
    if (ctx.large) await longFolder(ctx, v, 'gen-2000', null, null, null);
    await controls(ctx, v);
    await rotate(ctx, v, 'view-edge');
    await revealTooBig(ctx, v, 'view-edge', 'long');
    await revealTooBig(ctx, v, 'view-nist', 'QX');
    await searchFly(ctx, v, 'view-nist', 'enh-qx-17-1', 'enh-qx-17-1');
    if (ctx.large) await scrollThenOpen(ctx, v, 'gen-2000', null);
    await scrollThenOpen(ctx, v, 'view-edge', 'long');
    await scrollThenOpen(ctx, v, 'invoicing', 'rules');
  }
  for (const v of extraViewports) {
    await revealTooBig(ctx, v, 'view-nist', 'QX');
    await searchFly(ctx, v, 'view-nist', 'enh-qx-17-1', 'enh-qx-17-1');
  }
}
