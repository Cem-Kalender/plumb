// TEMPORARY diagnostic: how do synthesized touch scrolls behave in this Chrome?
import puppeteer from 'puppeteer-core';
const browser = await puppeteer.launch({ executablePath: process.env.PLUMB_CHROME, headless: true, ignoreDefaultArgs: ['--hide-scrollbars'], args: (process.env.DIAG_ARGS || '').split(' ').filter(Boolean) });
console.log('version', await browser.version(), 'args', process.env.DIAG_ARGS || '');
const html = `<style>body{margin:0}#s{position:fixed;left:0;top:300px;width:390px;height:400px;overflow-y:auto;overscroll-behavior:contain}#s::-webkit-scrollbar{width:12px}#s::-webkit-scrollbar-thumb{background:#888}</style>
<div id="s"><div style="height:5000px;background:linear-gradient(red,blue)"></div></div>
<script>window.ev=[];for(const t of ['touchstart','touchmove','touchend','pointerdown','pointermove','pointerup','pointercancel','scroll','gesturescrollstart'])document.getElementById('s').addEventListener(t,e=>{const l=ev[ev.length-1];if(l&&l[0]===t)l[1]++;else ev.push([t,1]);},{passive:true,capture:true});</script>`;
const vp = { width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true };
const res = async (page) => page.evaluate(() => { const r = { top: document.getElementById('s').scrollTop, ev: JSON.stringify(window.ev), touch: 'ontouchstart' in window, mtp: navigator.maxTouchPoints, coarse: matchMedia('(pointer: coarse)').matches }; window.ev = []; document.getElementById('s').scrollTop = 0; return r; });
for (const mode of ['synth-touch', 'synth-default', 'synth-mouse', 'dispatch-touch', 'dispatch-touch-slow']) {
  const page = await browser.newPage();
  await page.setViewport(vp);
  await page.setContent(html);
  await new Promise(r => setTimeout(r, 300));
  const cdp = await page.createCDPSession();
  try {
    if (mode.startsWith('synth')) {
      await cdp.send('Input.synthesizeScrollGesture', { x: 195, y: 500, yDistance: -500, gestureSourceType: mode.slice(6), speed: 2000 });
    } else {
      const n = 10, pause = mode.endsWith('slow') ? 16 : 0;
      const at = i => [{ x: 195, y: 650 - (300 * i) / n, id: 1 }];
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) });
      for (let i = 1; i <= n; i++) { await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(i) }); if (pause) await new Promise(r => setTimeout(r, pause)); }
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    }
  } catch (e) { console.log(mode, 'error', String(e)); }
  await new Promise(r => setTimeout(r, 500));
  console.log(mode, JSON.stringify(await res(page)));
  await page.close();
}
await browser.close();
