// 004 US6 (T059): the "find a document" box (contracts/html.md "Search", "Test obligations"
// row 7; spec US6, FR-030). Both viewports: the keyboard on the laptop, taps (and the on-screen
// keyboard's keys) on the phone.
//
// Every expectation below is written by hand from the fixture files, never from the page:
// - invoicing (tests/fixtures/invoicing; IDs carry the type prefixes def-, proc-, reg-, rule-).
//   Query `payment`: no ID equals it; "Payment reminder" (def-reminder) is the only label or ID
//   starting with it; it is contained in the ID, label or path of reg-late-payment-act, and in
//   the labels "Charge interest on late payments" (rule-late-interest), "Apply our standard
//   payment terms" (rule-payment-terms) and "Send payment reminders" (rule-reminders); these four
//   by path in byte order. No other label, ID or path contains `payment`.
// - `oc-dunn` is in the ID proc-dunning only (not in its path procedures/dunning.md or label);
//   `procedures/dun` in its path only; `unpaid` in its label "Chase unpaid invoices" only.
// - `-` is in every ID (20 documents): the first 8 by path, then "12 more — keep typing".
// - `+-` is in no label, ID or path: "No document matches".
// - invoicing-search (run.mjs: invoicing plus rules/payment.md `rule-payment` "Pay within the
//   term", definitions/zz-exception.md `def-exception` "Rule-payment exceptions" and
//   procedures/apply-rule.md `proc-apply-rule` "Apply the rule-payment check"). Query
//   `rule-payment` (and `RULE-Payment`): ID equal: rules/payment.md; ID or label prefix, by path:
//   definitions/zz-exception.md (label, other case), rules/payment-terms.md (ID); other matches:
//   procedures/apply-rule.md (label). Path order alone would put procedures/ and definitions/
//   first, so the classes decide.
// - view-nist (tests/fixtures/view-nist/README.md "Hand derivation"): the withdrawn documents
//   ctl-qx-21 (controls/qx/qx-21.md), enh-qx-21-1, enh-qx-19-2, enh-wk-40-9 and enh-wk-70-1 are
//   excluded. `qx-21` and "Remote Session Logging" find nothing; `qx-19` finds enh-qx-19-1 and
//   ctl-qx-19 (not enh-qx-19-2); `wk-40` finds enh-wk-40-2, enh-wk-40-8, ctl-wk-40 (not
//   enh-wk-40-9), paths in byte order (`-` before `.`).

const payment = [
  ['Payment reminder', 'definitions/reminder.md'],
  ['Late Payment in Commercial Transactions Act', 'regulations/late-payment-act.md'],
  ['Charge interest on late payments', 'rules/late-interest.md'],
  ['Apply our standard payment terms', 'rules/payment-terms.md'],
  ['Send payment reminders', 'rules/reminders.md'],
];
const dunning = [['Chase unpaid invoices', 'procedures/dunning.md']];
const dash8 = [
  ['Credit note', 'definitions/credit-note.md'],
  ['Due date', 'definitions/due-date.md'],
  ['Grace period', 'definitions/grace-period.md'],
  ['Invoice', 'definitions/invoice.md'],
  ['Payment reminder', 'definitions/reminder.md'],
  ['Archive invoice records', 'procedures/archiving.md'],
  ['Issue a credit note', 'procedures/credit-note.md'],
  ['Onboard a new business customer', 'procedures/customer-onboarding.md'],
];
const ruleOrder = [
  ['Pay within the term', 'rules/payment.md'],
  ['Rule-payment exceptions', 'definitions/zz-exception.md'],
  ['Apply our standard payment terms', 'rules/payment-terms.md'],
  ['Apply the rule-payment check', 'procedures/apply-rule.md'],
];
const qx19 = [
  ['User-initiated Logouts', 'controls/qx/qx-19-1.md'],
  ['Session Termination', 'controls/qx/qx-19.md'],
];
const wk40 = [
  ['Central Review', 'controls/wk/wk-40-2.md'],
  ['Event Correlation', 'controls/wk/wk-40-8.md'],
  ['Event Logging', 'controls/wk/wk-40.md'],
];
const NONE = 'No document matches';

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const settle = () => new Promise(r => setTimeout(r, 650));

// The results list as the reader sees it.
function results(page) {
  return page.evaluate(() => {
    const l = document.getElementById('found'), q = document.getElementById('find');
    const rows = [...l.querySelectorAll('.res')];
    return {
      shown: !l.hidden && l.getBoundingClientRect().height > 0,
      rows: rows.map(r => [r.querySelector('.l').textContent, r.querySelector('small').textContent]),
      hi: rows.findIndex(r => r.classList.contains('on')),
      note: [...l.querySelectorAll('.note')].map(n => n.textContent),
      expanded: q.getAttribute('aria-expanded'),
      focused: document.activeElement === q,
    };
  });
}
const state = page => page.evaluate(() => ({ k: __plumbView.zoom(), fit: __plumbView.fitZoom(), t: __plumbView.translate(), level: __plumbView.level(), selected: __plumbView.selected() }));
const panel = page => page.evaluate(() => {
  const b = document.getElementById('dbody');
  return { open: document.getElementById('drawer').classList.contains('open'), name: b.querySelector('h2')?.textContent ?? null, id: b.querySelector('.docid')?.textContent ?? null, scrollTop: b.scrollTop };
});
const docIndex = (page, id) => page.evaluate(id => __plumbView.documents().findIndex(d => d.id === id), id);

async function tap(page, v, x, y) {
  if (v.touch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await new Promise(r => setTimeout(r, 120));
}
async function tapSel(page, v, sel) {
  const b = await (await page.$(sel)).boundingBox();
  await tap(page, v, b.x + b.width / 2, b.y + b.height / 2);
}
// Put the focus in the box the way the reader does: `/` on the laptop, a tap on the phone.
async function focusBox(page, v) {
  if (v.touch) await tapSel(page, v, '#find');
  else {
    /* focus on nothing in particular first (a click on the graph would close the panel) */
    await page.evaluate(() => document.activeElement && document.activeElement.blur());
    await page.keyboard.press('/');
  }
  await new Promise(r => setTimeout(r, 60));
}
// Replace the query: select all and type (real key events).
async function query(page, v, text) {
  const focused = await page.evaluate(() => document.activeElement === document.getElementById('find'));
  if (!focused) await focusBox(page, v);
  await page.evaluate(() => document.getElementById('find').select());
  await page.keyboard.press('Backspace');
  if (text) await page.keyboard.type(text, { delay: 10 });
  await new Promise(r => setTimeout(r, 80));
  return results(page);
}
// Where the list is: inside the window, not under the bottom sheet, below the box, drawn on top.
function geometry(page) {
  return page.evaluate(() => {
    const l = document.getElementById('found'), r = l.getBoundingClientRect(), q = document.getElementById('find').getBoundingClientRect();
    const d = document.getElementById('drawer'), open = d.classList.contains('open');
    const sheetTop = open && innerWidth <= 640 ? d.offsetTop : Infinity;
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + Math.min(20, r.height / 2));
    const box = document.elementFromPoint(q.left + q.width / 2, q.top + q.height / 2);
    const se = document.scrollingElement;
    return {
      rect: [r.left, r.top, r.right, r.bottom], box: [q.left, q.top, q.right, q.bottom], sheetTop,
      inWindow: r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight,
      belowBox: r.top >= q.bottom,
      aboveSheet: r.bottom <= sheetTop,
      onTop: !!top && l.contains(top),
      boxFree: box === document.getElementById('find'),
      overflows: l.scrollHeight > l.clientHeight,
      scrollbar: l.offsetWidth - l.clientWidth - (parseFloat(getComputedStyle(l).borderLeftWidth) + parseFloat(getComputedStyle(l).borderRightWidth)),
      pageScroll: [se.scrollHeight - innerHeight, se.scrollWidth - innerWidth],
    };
  });
}
function checkGeometry(ctx, tag, g) {
  ctx.check(`${tag}: the list lies inside the window, below the box`, g.inWindow && g.belowBox, g);
  ctx.check(`${tag}: the list is drawn on top (nothing covers it) and the box is not covered`, g.onTop && g.boxFree, g);
  ctx.check(`${tag}: the list is never under the bottom sheet`, g.aboveSheet, g);
  ctx.check(`${tag}: the page itself does not scroll`, g.pageScroll[0] <= 0 && g.pageScroll[1] <= 0, g.pageScroll);
  if (g.overflows) ctx.check(`${tag}: a list longer than its room scrolls with a visible scrollbar`, g.scrollbar >= 8, g);
}
async function swipe(page, v, x, y, dy) {
  if (v.touch) {
    const cdp = await page.createCDPSession();
    const n = 10, at = i => [{ x, y: y + (dy * i) / n, id: 1 }];
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) });
    for (let i = 1; i <= n; i++) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(i) });
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await cdp.detach();
  } else {
    await page.mouse.move(x, y);
    await page.mouse.wheel({ deltaY: -dy });
  }
  await new Promise(r => setTimeout(r, 200));
}

async function open(ctx, v, corpus) {
  const file = ctx.view(corpus);
  const page = await ctx.newPage(v);
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(file.url, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await ctx.sleep(300);
  return { page, errors };
}

export default async function search(ctx) {
  for (const v of ctx.viewports) {
    const tag = `search ${v.name}`;
    const { page, errors } = await open(ctx, v, 'invoicing');

    // The box: labelled, type=search, 16 px text, in the bar.
    const box = await page.evaluate(() => {
      const q = document.getElementById('find');
      if (!q) return null;
      const c = getComputedStyle(q);
      return { type: q.type, label: q.getAttribute('aria-label'), placeholder: q.placeholder, size: c.fontSize, inBar: q.closest('.bar') !== null, list: document.getElementById('found').hidden };
    });
    ctx.check(`${tag}: a "Find a document" search box in the bar, 16 px text, no list`, !!box && box.type === 'search' && box.label === 'Find a document' && box.placeholder === 'Find a document' && box.size === '16px' && box.inBar && box.list, box);
    if (!box) { await page.close(); continue; }

    // `/` focuses the box when focus is not in a text field (keyboard, both viewports).
    await page.mouse.click(2, v.vp.height - 60);
    await page.keyboard.press('/');
    let r = await results(page);
    ctx.check(`${tag}: / focuses the box (and is not typed into it)`, r.focused && (await page.$eval('#find', q => q.value)) === '', r);
    await page.keyboard.press('Escape');
    await page.evaluate(() => document.getElementById('find').blur());

    // Title, ID and path fragments.
    const s0 = await state(page);
    await focusBox(page, v);
    r = await query(page, v, 'payment');
    ctx.check(`${tag}: "payment" → prefix first, then the others by path, with title and path`, r.shown && same(r.rows, payment) && r.note.length === 0 && r.expanded === 'true', r);
    ctx.check(`${tag}: the first result is highlighted`, r.hi === 0, r.hi);
    await ctx.shot(page, `search-results-${v.name}`);
    checkGeometry(ctx, `${tag} results`, await geometry(page));
    r = await query(page, v, 'oc-dunn');
    ctx.check(`${tag}: an ID fragment finds its document`, same(r.rows, dunning), r);
    r = await query(page, v, 'procedures/dun');
    ctx.check(`${tag}: a path fragment finds its document`, same(r.rows, dunning), r);
    r = await query(page, v, 'unpaid');
    ctx.check(`${tag}: a title fragment finds its document`, same(r.rows, dunning), r);
    r = await query(page, v, 'PAYMENT');
    ctx.check(`${tag}: matching ignores case`, same(r.rows, payment), r);
    r = await query(page, v, '  payment ');
    ctx.check(`${tag}: the query is trimmed`, same(r.rows, payment), r);

    // More than 8 matches.
    r = await query(page, v, '-');
    ctx.check(`${tag}: "-" → 8 rows by path, then "12 more — keep typing"`, same(r.rows, dash8) && same(r.note, ['12 more — keep typing']), r);
    checkGeometry(ctx, `${tag} 8 results`, await geometry(page));

    // No match; keys typed in the box never pan or zoom the graph.
    r = await query(page, v, '+-');
    ctx.check(`${tag}: no match → "No document matches"`, r.shown && r.rows.length === 0 && same(r.note, [NONE]), r);
    for (const key of ['+', '-', '=', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'PageDown', 'Home', ' ']) await page.keyboard.press(key);
    await ctx.sleep(100);
    let s1 = await state(page);
    ctx.check(`${tag}: typing + - and arrow keys in the box leaves zoom() and translate() unchanged`, s1.k === s0.k && same(s1.t, s0.t) && s1.selected === null, { s0, s1 });

    // ↓/↑ wrap.
    r = await query(page, v, 'payment');
    const his = [];
    for (const key of ['ArrowDown', 'ArrowDown', 'ArrowUp', 'ArrowUp', 'ArrowUp', 'ArrowDown']) { await page.keyboard.press(key); his.push((await results(page)).hi); }
    ctx.check(`${tag}: ↓/↑ move the highlight and wrap`, same(his, [1, 2, 1, 0, 4, 0]), his);
    s1 = await state(page);
    ctx.check(`${tag}: ↓/↑ in the box leave zoom() and translate() unchanged`, s1.k === s0.k && same(s1.t, s0.t), { s0, s1 });

    // Choose: Enter on the laptop, a tap on the phone → flies to the document at the document
    // level and opens it at the top. First another document's panel is opened and scrolled down,
    // so "at the top" is a real check.
    const dTerms = await docIndex(page, 'rule-payment-terms');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    if (v.touch) await page.keyboard.press('ArrowDown');
    r = await results(page);
    ctx.check(`${tag}: highlight on "${payment[v.touch ? 3 : 2][0]}"`, r.hi === (v.touch ? 3 : 2), r.hi);
    const dLate = await docIndex(page, 'rule-late-interest');
    if (v.touch) {
      const rows = await page.$$('#found .res');
      const b = await rows[3].boundingBox();
      await tap(page, v, b.x + b.width / 2, b.y + b.height / 2);
    } else await page.keyboard.press('Enter');
    await settle();
    let s2 = await state(page), p = await panel(page);
    const want = v.touch ? { i: dTerms, name: 'Apply our standard payment terms', id: 'rule-payment-terms' } : { i: dLate, name: 'Charge interest on late payments', id: 'rule-late-interest' };
    r = await results(page);
    ctx.check(`${tag}: choosing selects the document and opens its view`, same(s2.selected, { kind: 'doc', index: want.i }) && p.open && p.name === want.name && p.id === want.id, { s2, p });
    ctx.check(`${tag}: … at the document level (zoom ≥ 3.5 × fit)`, s2.level >= 0.5 && s2.k / s2.fit >= 3.5 - 1e-9, s2);
    ctx.check(`${tag}: … the list is closed`, !r.shown && r.expanded === 'false', r);
    const [dx, dy] = await page.evaluate(i => { const d = __plumbView.documents()[i]; return __plumbView.toScreen(d.x, d.y); }, want.i);
    const ux1 = v.vp.width > 640 ? v.vp.width - 480 : v.vp.width, uy1 = v.vp.width > 640 ? v.vp.height : v.vp.height * 0.38;
    ctx.check(`${tag}: … and its dot is beside the panel`, dx > 0 && dx < ux1 && dy > 56 && dy < uy1, { dx, dy });
    await ctx.shot(page, `search-chosen-${v.name}`);

    // The panel is scrolled down; choosing again opens the new document at the top.
    await page.evaluate(() => { const b = document.getElementById('dbody'); b.scrollTop = b.scrollHeight; });
    const scrolled = (await panel(page)).scrollTop;
    await focusBox(page, v);
    r = await query(page, v, 'procedures/dun');
    if (v.touch) {
      // with the sheet open the list stays above it
      checkGeometry(ctx, `${tag} results over the open sheet`, await geometry(page));
      r = await query(page, v, '-');
      const g = await geometry(page);
      checkGeometry(ctx, `${tag} 8 results over the open sheet`, g);
      ctx.check(`${tag}: 8 results over the open sheet do not fit: the list scrolls itself`, g.overflows, g);
      await ctx.shot(page, `search-over-sheet-${v.name}`);
      // a swipe over the list scrolls the list, never the graph
      const before = await state(page);
      const lt = await page.$eval('#found', l => l.scrollTop);
      await swipe(page, v, g.rect[0] + 60, g.rect[3] - 20, -(g.rect[3] - g.rect[1] - 40));
      const after = await state(page);
      const lt2 = await page.$eval('#found', l => l.scrollTop);
      ctx.check(`${tag}: a swipe over the list scrolls it and leaves zoom() and translate() unchanged`, lt2 > lt && after.k === before.k && same(after.t, before.t), { lt, lt2, before, after });
      await ctx.shot(page, `search-over-sheet-scrolled-${v.name}`);
      r = await query(page, v, 'procedures/dun');
      const rows = await page.$$('#found .res');
      const b = await rows[0].boundingBox();
      await tap(page, v, b.x + b.width / 2, b.y + b.height / 2);
    } else {
      // a wheel over the list never zooms the graph
      const g = await geometry(page);
      const before = await state(page);
      await swipe(page, v, g.rect[0] + 60, g.rect[1] + 20, -200);
      const after = await state(page);
      ctx.check(`${tag}: the wheel over the list leaves zoom() and translate() unchanged`, after.k === before.k && same(after.t, before.t), { before, after });
      // a mouse click chooses too
      const rows = await page.$$('#found .res');
      const b = await rows[0].boundingBox();
      await tap(page, v, b.x + b.width / 2, b.y + b.height / 2);
    }
    await settle();
    s2 = await state(page); p = await panel(page);
    const dDun = await docIndex(page, 'proc-dunning');
    ctx.check(`${tag}: ${v.touch ? 'a tap' : 'a click'} on a result opens it at the top`, scrolled > 0 && same(s2.selected, { kind: 'doc', index: dDun }) && p.name === 'Chase unpaid invoices' && p.scrollTop === 0 && s2.level >= 0.5, { scrolled, s2, p });

    // Esc closes the list; a second Esc closes the panel.
    await focusBox(page, v);
    r = await query(page, v, 'payment');
    await page.keyboard.press('Escape');
    r = await results(page); p = await panel(page);
    ctx.check(`${tag}: Esc closes the list, the panel stays open`, !r.shown && r.expanded === 'false' && p.open, { r, p });
    await page.keyboard.press('Escape');
    await ctx.sleep(350);
    p = await panel(page);
    ctx.check(`${tag}: a second Esc closes the panel`, !p.open && (await state(page)).selected === null, p);

    // A click or tap on the graph closes the list.
    r = await query(page, v, 'payment');
    await tap(page, v, 4, v.vp.height - 90);
    r = await results(page);
    ctx.check(`${tag}: a ${v.touch ? 'tap' : 'click'} elsewhere closes the list`, !r.shown, r);

    ctx.check(`${tag}: no script error`, errors.length === 0, errors);
    await page.close();

    // The match classes decide the order before the path.
    {
      const { page, errors } = await open(ctx, v, 'invoicing-search');
      await focusBox(page, v);
      let r = await query(page, v, 'rule-payment');
      ctx.check(`${tag} order: ID equal, then ID or label prefix, then other matches, each by path`, same(r.rows, ruleOrder), r);
      r = await query(page, v, 'RULE-Payment');
      ctx.check(`${tag} order: the same in other case`, same(r.rows, ruleOrder), r);
      ctx.check(`${tag} order: no script error`, errors.length === 0, errors);
      await page.close();
    }

    // view-nist: excluded (withdrawn) documents are never results.
    {
      const { page, errors } = await open(ctx, v, 'view-nist');
      await focusBox(page, v);
      let r = await query(page, v, 'qx-21');
      ctx.check(`${tag} nist: the withdrawn ctl-qx-21 (and qx-21-1) by path or ID → no match`, r.rows.length === 0 && same(r.note, [NONE]), r);
      r = await query(page, v, 'Remote Session Logging');
      ctx.check(`${tag} nist: … nor by its title`, r.rows.length === 0 && same(r.note, [NONE]), r);
      r = await query(page, v, 'qx-19');
      ctx.check(`${tag} nist: qx-19 finds the shown documents only`, same(r.rows, qx19), r);
      r = await query(page, v, 'wk-40');
      ctx.check(`${tag} nist: wk-40 finds the shown documents only`, same(r.rows, wk40), r);
      await ctx.shot(page, `search-nist-${v.name}`);
      checkGeometry(ctx, `${tag} nist`, await geometry(page));
      // with a document open (laptop: side panel; phone: sheet) the box is still free
      if (v.touch) {
        const rows = await page.$$('#found .res');
        const b = await rows[2].boundingBox();
        await tap(page, v, b.x + b.width / 2, b.y + b.height / 2);
      } else await page.keyboard.press('Enter');
      await settle();
      const p = await panel(page);
      ctx.check(`${tag} nist: chosen → its document view`, p.open && p.id === (v.touch ? 'ctl-wk-40' : 'enh-wk-40-2'), p);
      await focusBox(page, v);
      r = await query(page, v, 'qx');
      checkGeometry(ctx, `${tag} nist with the panel open`, await geometry(page));
      await ctx.shot(page, `search-nist-panel-${v.name}`);
      ctx.check(`${tag} nist: no script error`, errors.length === 0, errors);
      await page.close();
    }
  }
}
