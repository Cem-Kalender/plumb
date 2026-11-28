import puppeteer from 'puppeteer-core';
const b = await puppeteer.launch({ executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
const p = await b.newPage(); await p.setViewport({ width: 1280, height: 700 });
await p.goto(process.argv[2], { waitUntil: 'networkidle0' }); await new Promise(r => setTimeout(r, 800));
const t0 = await p.evaluate(() => __kg.t());
// drag starting on empty space, then starting on top of a folder circle
for (const [label, sx, sy] of [['empty space', 150, 400], ['on a folder circle', ...(await p.evaluate(() => { const g = __kg.GR()[0]; return __kg.scr(g.x, g.y); }))]]) {
  const a = await p.evaluate(() => __kg.t());
  await p.mouse.move(sx, sy); await p.mouse.down();
  for (let i = 1; i <= 10; i++) await p.mouse.move(sx + 20 * i, sy + 8 * i);
  await p.mouse.up(); await new Promise(r => setTimeout(r, 200));
  const z = await p.evaluate(() => [__kg.t(), !document.getElementById('drawer').classList.contains('open')]);
  console.log(label, 'moved by', Math.round(z[0][0] - a[0]), Math.round(z[0][1] - a[1]), '(expected 200, 80)', z[1] ? 'no panel opened' : 'PANEL OPENED');
}
await b.close();
