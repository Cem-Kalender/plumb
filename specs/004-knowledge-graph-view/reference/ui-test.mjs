import puppeteer from 'puppeteer-core';
const [url, outDir] = process.argv.slice(2);
const browser = await puppeteer.launch({ executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true, ignoreDefaultArgs: ['--hide-scrollbars'] });
const cases = [
  { name: 'laptop', vp: { width: 1280, height: 700, deviceScaleFactor: 1 } },
  { name: 'phone', vp: { width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true } },
];
const sleep = ms => new Promise(r => setTimeout(r, ms));
let fail = 0;
const check = (c, label, ok, info) => { console.log(`${ok ? 'PASS' : 'FAIL'} ${c.name}: ${label}${info ? ' ' + JSON.stringify(info) : ''}`); if (!ok) fail++; };
for (const c of cases) {
  const page = await browser.newPage(); await page.setViewport(c.vp);
  await page.goto(url, { waitUntil: 'networkidle0' }); await sleep(800);
  const st = () => page.evaluate(() => { const b = document.getElementById('dbody'), d = document.getElementById('drawer').getBoundingClientRect();
    return { top: b.scrollTop, sh: b.scrollHeight, ch: b.clientHeight, drawerL: Math.round(d.left), drawerR: Math.round(d.right), drawerB: Math.round(d.bottom), vw: innerWidth, vh: innerHeight,
      pageScroll: document.documentElement.scrollHeight - innerHeight, pageScrollX: document.documentElement.scrollWidth - innerWidth, more: !document.getElementById('more').hidden, k: __kg.k(),
      title: document.querySelector('#dbody h2')?.textContent }; });
  // 1. tap/click the biggest folder circle
  const [x, y] = await page.evaluate(() => { const g = __kg.GR(); let b = 0; g.forEach((q, i) => { if (q.members.length > g[b].members.length) b = i; }); return __kg.scr(g[b].x, g[b].y); });
  if (c.vp.hasTouch) await page.touchscreen.tap(x, y); else await page.mouse.click(x, y);
  await sleep(600);
  let s = await st();
  check(c, 'folder opens in drawer', !!s.title, { title: s.title });
  check(c, 'drawer fits the screen', s.drawerL >= 0 && s.drawerR <= s.vw && s.drawerB <= s.vh, s);
  check(c, 'page itself never scrolls', s.pageScroll <= 0 && s.pageScrollX <= 0, s);
  check(c, 'long folder list is scrollable and says so', s.sh > s.ch && s.more, s);
  await page.screenshot({ path: `${outDir}/ui-${c.name}-folder.png` });
  // 2. scroll inside the drawer with the real input device
  const k0 = s.k;
  const box = await page.evaluate(() => { const r = document.getElementById('dbody').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; });
  if (c.vp.hasTouch) {
    const cdp = await page.createCDPSession();
    for (let i = 0; i < 3; i++) await cdp.send('Input.synthesizeScrollGesture', { x: Math.round(box[0]), y: Math.round(box[1]), yDistance: -500, gestureSourceType: 'touch', speed: 2000 });
  } else { await page.mouse.move(box[0], box[1]); for (let i = 0; i < 10; i++) { await page.mouse.wheel({ deltaY: 300 }); await sleep(30); } }
  await sleep(500);
  s = await st();
  check(c, 'scrolling inside the drawer moves its content', s.top > 300, { top: s.top });
  check(c, 'scrolling the drawer does not zoom the graph', Math.abs(s.k - k0) < 1e-9);
  check(c, 'page still does not scroll', s.pageScroll <= 0);
  // 3. open a document from the list, scroll to the end, last item visible
  const rowPos = await page.evaluate(() => { const r = document.querySelector('#dbody .row'); r.scrollIntoView({ block: 'center' }); const b = r.getBoundingClientRect(); return [b.left + 40, b.top + b.height / 2]; });
  if (c.vp.hasTouch) await page.touchscreen.tap(rowPos[0], rowPos[1]); else await page.mouse.click(rowPos[0], rowPos[1]);
  await sleep(1500);
  s = await st();
  check(c, 'document opens from the folder list, at the top', !!s.title && s.top === 0, { title: s.title, top: s.top });
  await page.screenshot({ path: `${outDir}/ui-${c.name}-doc.png` });
  const end = await page.evaluate(() => { const b = document.getElementById('dbody'); b.scrollTop = 1e7; const r = b.getBoundingClientRect(), last = b.lastElementChild.getBoundingClientRect(); return { lastVisible: last.bottom <= r.bottom + 1 && last.bottom <= innerHeight, more: !document.getElementById('more').hidden }; });
  await sleep(200);
  const more2 = await page.evaluate(() => !document.getElementById('more').hidden);
  check(c, 'end of the document is reachable and visible', end.lastVisible, end);
  check(c, 'hint disappears at the end', !more2);
  await page.screenshot({ path: `${outDir}/ui-${c.name}-doc-end.png` });
  // 4. close
  await page.click('#close'); await sleep(400);
  const closed = await page.evaluate(() => { const d = document.getElementById('drawer').getBoundingClientRect(); return d.left >= innerWidth - 1 || d.top >= innerHeight - 1; });
  check(c, 'close button hides the drawer', closed);
  await page.close();
}
await browser.close();
console.log(fail ? `${fail} FAILED` : 'ALL PASS');
