/* The renderer of the page `plumb view` writes: a port of the approved prototype
   (specs/004-knowledge-graph-view/reference/knowledge-graph.html; contracts/html.md). Plain
   ECMAScript, no library. It reads the embedded data block (deviation 1), draws the knowledge
   graph on a canvas and exposes the read-only test hook `window.__plumbView` (research R12).
   Every string from the data is inserted as text (`textContent`) or drawn with `fillText`
   (contracts/html.md "Safety").

   Structure (as the prototype): state; data loading (`setup`); geometry (`resize`, `fitTo`,
   `fit`, `flyTo`); drawing (`draw` with `label`); picking and the tooltip (`pick`, `tipFor`);
   the panel (`openGroup`, `openDoc`, `crumbsFor`, `row`, `relRow`, the body from the block
   tree); navigation (pointer, wheel, pinch, buttons, Esc); the test hook. */
(() => {
'use strict';
const $ = s => document.querySelector(s);
const cv = $('#c'), ctx = cv.getContext('2d');

/* ---- state ---- */
let V = null;                 /* the view data (ViewData) */
let D = [], Lk = [], GR = [], GL = [], out = [], inn = [], color = [];
let W = 0, H = 0, dpr = 1, k = 1, tx = 0, ty = 0, kFit = 1, bounds = null;
/* Deviation 19: the bar's measured height (the prototype assumed 56 px; on phones the meta line
   and the notices wrap, so the bar grows); re-measured on resize, when the panel opens or
   closes and when the fonts load. */
let barH = 56, fitted = null;
let hover = null, selDoc = -1, selGroup = -1, anim = null;
let drawn = [], drawnLines = [];  /* labels and group lines of the last frame, for the test hook */
const frameTimes = [];        /* redraw durations in ms, the last 512 (research R10, R12) */

/* level of detail: 0 = groups, 1 = documents; crossfade between 1.5 and 2.3 times the fit */
const T0 = 1.5, T1 = 2.3;
const docAlpha = () => Math.max(0, Math.min(1, (k / kFit - T0) / (T1 - T0)));

/* Group colour from the group index only (contracts/html.md "Look"). */
const hue = i => (i * 137.508 + 205) % 360;
const groupColor = (i, alpha) => alpha === undefined ? `hsl(${hue(i)} 60% 64%)` : `hsl(${hue(i)} 60% 64% / ${alpha})`;

const plural = (n, one, many) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;
const byFolder = () => V.grouping.length === 1 && V.grouping[0] === 'dir';
/* Element helpers: every string from the data goes in as text (contracts/html.md "Safety"). */
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};
const clear = node => { while (node.firstChild) node.removeChild(node.firstChild); };
/* The folder of a path (as research R7): everything before the last `/`, or '' at the root. */
const dirOf = p => { const i = p.lastIndexOf('/'); return i < 0 ? '' : p.slice(0, i); };
/* Folder groups by identity (key `dir`, value = the members' folder), never by display name:
   the root folder's group is named "(top level)", and so can be a real folder (research R7). */
let dirGroup = new Map();

/* ---- data (deviation 1: embedded instead of fetched) ---- */
function load() {
  V = JSON.parse($('#plumb-view-data').textContent);
  $('#title').textContent = V.title;
  setup();
}

function setup() {
  D = V.docs;
  Lk = V.links;
  GR = V.groups;
  GL = V.group_links;
  out = D.map(() => []); inn = D.map(() => []);
  for (const l of Lk) { out[l.s].push([l.t, l.type, l.hard]); inn[l.t].push([l.s, l.type, l.hard]); }
  color = GR.map((_, i) => groupColor(i));
  dirGroup = new Map();
  GR.forEach((g, i) => { if (g.key === 'dir' && !g.explicit && g.members.length) dirGroup.set(dirOf(D[g.members[0]].path), i); });
  if (GR.length) {
    const xs = GR.flatMap(g => [g.x - g.r, g.x + g.r]), ys = GR.flatMap(g => [g.y - g.r, g.y + g.r]);
    bounds = { x0: Math.min(...xs), x1: Math.max(...xs), y0: Math.min(...ys), y1: Math.max(...ys) };
  } else {
    bounds = { x0: -1, x1: 1, y0: -1, y1: 1 };
  }
  $('#meta').textContent = meta();
  notShown();
  empty();
  resize(); fit(); draw();
}

/* The header's meta line (contracts/html.md "Header", deviations 5 and 6): the groups are
   "folders" when every group is a folder, "<key> values" when every group is a value of one
   key (no "(no …)" group among them), else "groups"; then what is hidden and the "(no …)"
   groups, each only when it applies. */
function meta() {
  const keys = new Set(GR.length ? GR.map(g => g.key) : V.grouping);
  const one = keys.size === 1 && !GR.some(g => g.explicit) ? [...keys][0] : null;
  const groups = one === 'dir' ? plural(GR.length, 'folder', 'folders')
    : one !== null ? plural(GR.length, `${one} value`, `${one} values`)
    : plural(GR.length, 'group', 'groups');
  let m = `${plural(D.length, 'document', 'documents')} in ${groups} · ${plural(Lk.length, 'link', 'links')}`;
  const h = V.hidden;
  if (h.documents > 0) m += ` · hiding ${plural(h.documents, 'document', 'documents')}: ${h.by.filter(b => b.documents > 0).map(b => `${b.field} ${b.op} ${b.value}`).join(', ')}`;
  if (h.ref_types.length) m += ` · hiding reference types: ${h.ref_types.join(', ')}`;
  for (const g of GR) if (g.explicit) m += ` · ${g.name}: ${plural(g.members.length, 'document', 'documents')}`;
  return m;
}

/* FR-031: one neutral line when findings or unreadable files kept items out of the view. */
function notShown() {
  const n = V.not_shown, missing = n.documents + n.references > 0;
  const el = $('#notshown');
  if (!missing && !V.unread) { el.hidden = true; return; }
  const parts = [];
  if (missing) parts.push(`${plural(n.documents, 'document', 'documents')} and ${plural(n.references, 'reference', 'references')} with validation findings`);
  if (V.unread) parts.push('some files could not be read');
  el.textContent = `Not shown: ${parts.join(', and ')} (run plumb validate)`;
  el.hidden = false;
}

/* The empty view: nothing to draw. */
function empty() {
  const el = $('#empty');
  if (D.length) { el.hidden = true; return; }
  $('#empty-what').textContent = 'This knowledge base has no documents to show.';
  const why = $('#empty-why');
  if (V.hidden.documents > 0) { why.textContent = 'All documents are hidden by [view] exclude.'; why.hidden = false; }
  el.hidden = false;
}

/* ---- geometry ---- */
function resize() { dpr = devicePixelRatio || 1; W = innerWidth; H = innerHeight; cv.width = W * dpr; cv.height = H * dpr; measureBar(); }
/* The bar's bottom edge (it can wrap differently while the panel is open). */
function measureBar() { barH = $('.bar').getBoundingClientRect().bottom; }
if (window.ResizeObserver) new ResizeObserver(() => refit()).observe($('.bar'));
/* Deviation 17: the graph area the open panel leaves uncovered (below the bar; left of the side
   panel, or above the bottom sheet), as `fitTo` reckons it. */
function uncovered() {
  const right = W > 640 ? Math.min(480, W) : 0, bottom = W <= 640 ? H * 0.62 : 0;
  return { x0: 0, x1: W - right, y0: barH, y1: H - bottom };
}
/* Opening a group keeps it in sight: when its centre is outside the uncovered area, or closer
   to its edge than half the circle's radius, the view flies (450 ms) so that the circle is
   centred there, at the same zoom unless the circle is larger than the area. */
function revealGroup(i) {
  const g = GR[i], u = uncovered(), aw = u.x1 - u.x0, ah = u.y1 - u.y0;
  const cx = sx(g.x), cy = sy(g.y), rr = g.r * k, m = Math.min(rr / 2, aw / 4, ah / 4);
  if (cx >= u.x0 + m && cx <= u.x1 - m && cy >= u.y0 + m && cy <= u.y1 - m) return;
  const nk = Math.min(k, fitTo(g.x - g.r, g.x + g.r, g.y - g.r, g.y + g.r, 0.08).k);
  flyTo({ k: nk, tx: u.x0 + aw / 2 - nk * g.x, ty: u.y0 + ah / 2 - nk * g.y });
}
/* Opening a document by its dot keeps the dot in sight: when it would be covered, the view
   flies at the same zoom so that the dot is centred in the uncovered area. */
function revealDoc(i) {
  const n = D[i], u = uncovered(), x = sx(n.x), y = sy(n.y), m = 12;
  if (x >= u.x0 + m && x <= u.x1 - m && y >= u.y0 + m && y <= u.y1 - m) return;
  flyTo({ k, tx: (u.x0 + u.x1) / 2 - k * n.x, ty: (u.y0 + u.y1) / 2 - k * n.y });
}
function fitTo(x0, x1, y0, y1, padFrac = 0.1) {
  const top = barH, right = $('#drawer').classList.contains('open') && W > 640 ? Math.min(480, W) : 0;
  const bottom = $('#drawer').classList.contains('open') && W <= 640 ? H * 0.62 : 0;
  const aw = W - right, ah = H - top - bottom;
  const s = Math.min(aw * (1 - 2 * padFrac) / Math.max(1, x1 - x0), ah * (1 - 2 * padFrac) / Math.max(1, y1 - y0));
  return { k: s, tx: aw / 2 - s * (x0 + x1) / 2, ty: top + ah / 2 - s * (y0 + y1) / 2 };
}
function fit() { const f = fitTo(bounds.x0, bounds.x1, bounds.y0, bounds.y1, 0.06); k = f.k; tx = f.tx; ty = f.ty; kFit = k; fitted = { ...f, bar: barH }; }
/* Fly-to: 450 ms ease-in-out, none with reduced motion. */
function flyTo(f) {
  const s = { k, tx, ty }, t0 = performance.now(), dur = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 450;
  cancelAnimationFrame(anim);
  const step = now => {
    const p = dur ? Math.min(1, (now - t0) / dur) : 1, e = p < .5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2;
    k = s.k + (f.k - s.k) * e; tx = s.tx + (f.tx - s.tx) * e; ty = s.ty + (f.ty - s.ty) * e; draw();
    if (p < 1) anim = requestAnimationFrame(step);
  };
  anim = requestAnimationFrame(step);
}
const sx = x => x * k + tx, sy = y => y * k + ty;

/* ---- drawing ---- */
const trim = (s, n) => s.length > n ? s.slice(0, n - 1).replace(/\s+\S*$/, '') + '…' : s;

function draw() {
  if (!V) return;
  const t0 = performance.now();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.fillStyle = '#0d1017'; ctx.fillRect(0, 0, W, H);
  const a = docAlpha(), ga = 1 - a;
  const word = byFolder() ? 'folders' : 'groups', one = byFolder() ? 'folder' : 'group';
  $('#level').textContent = a < 0.5 ? `Showing ${word} · zoom in for documents` : `Showing documents · zoom out for ${word}`;
  $('#legend').textContent = a < 0.5 ? `Circle: a ${one}, sized by its documents · line: links between ${word}` : 'Dot: a document, sized by how many link to it';
  const focus = selDoc >= 0 ? selDoc : (hover && hover.kind === 'doc' ? hover.i : -1);
  const near = focus >= 0 ? new Set([focus, ...out[focus].map(x => x[0]), ...inn[focus].map(x => x[0])]) : null;
  const gfocus = selGroup >= 0 ? selGroup : (hover && hover.kind === 'group' ? hover.i : -1);

  /* group level: links between groups */
  drawnLines = [];
  if (ga > 0.01) {
    const maxW = Math.max(1, ...GL.map(l => l[2]));
    for (const [p, q, w] of GL) {
      const A = GR[p], B = GR[q]; const on = gfocus === p || gfocus === q;
      ctx.strokeStyle = on ? `rgba(220,228,255,${0.6 * ga})` : `rgba(150,165,195,${(0.08 + 0.25 * w / maxW) * ga * (gfocus >= 0 ? 0.4 : 1)})`;
      ctx.lineWidth = 0.6 + 7 * Math.sqrt(w / maxW);
      drawnLines.push([p, q, ctx.lineWidth]);
      ctx.beginPath(); ctx.moveTo(sx(A.x), sy(A.y)); ctx.lineTo(sx(B.x), sy(B.y)); ctx.stroke();
    }
  }
  /* document links: hard ones in the source group's colour, soft ones grey */
  if (a > 0.01) {
    for (const l of Lk) {
      const A = D[l.s], B = D[l.t], ax = sx(A.x), ay = sy(A.y), bx = sx(B.x), by = sy(B.y);
      /* culling (research R10): a line whose bounding box (with its width) lies wholly outside
         the canvas draws nothing */
      if ((ax < -2 && bx < -2) || (ax > W + 2 && bx > W + 2) || (ay < -2 && by < -2) || (ay > H + 2 && by > H + 2)) continue;
      const on = near && (l.s === focus || l.t === focus);
      let al = l.hard ? 0.3 : 0.08; if (near) al = on ? 0.85 : 0.025;
      ctx.strokeStyle = on ? `rgba(235,240,255,${al * a})` : (l.hard && !near ? groupColor(A.group, al * a) : `rgba(150,165,195,${al * a})`);
      ctx.lineWidth = on ? 1.3 : l.hard ? 0.9 : 0.6;
      ctx.beginPath(); ctx.moveTo(ax, ay); ctx.lineTo(bx, by); ctx.stroke();
    }
  }
  /* group circles */
  for (let i = 0; i < GR.length; i++) {
    const g = GR[i]; const on = i === gfocus;
    ctx.beginPath(); ctx.arc(sx(g.x), sy(g.y), g.r * k, 0, Math.PI * 2);
    ctx.fillStyle = groupColor(i, (on ? 0.24 : 0.13) * ga + 0.025 * a); ctx.fill();
    ctx.strokeStyle = groupColor(i, (on ? 0.95 : 0.55) * ga + 0.18 * a); ctx.lineWidth = on ? 2 : 1.2; ctx.stroke();
  }
  /* documents (a faint texture at the group level) */
  const rs = Math.max(0.7, Math.min(2.4, Math.sqrt(k / kFit) * 0.9));
  for (let i = 0; i < D.length; i++) {
    const n = D[i], x = sx(n.x), y = sy(n.y), m = n.r * rs + 2;
    /* culling (research R10): a dot (with its 2 px focus ring) wholly outside the canvas draws nothing */
    if (x < -m || x > W + m || y < -m || y > H + m) continue;
    let al = 0.28 * ga + a; if (near && !near.has(i)) al = 0.12;
    ctx.globalAlpha = Math.min(1, al); ctx.fillStyle = color[n.group];
    ctx.beginPath(); ctx.arc(x, y, n.r * rs, 0, Math.PI * 2); ctx.fill();
    if (i === focus) { ctx.globalAlpha = 1; ctx.strokeStyle = '#fff'; ctx.lineWidth = 2; ctx.stroke(); }
  }
  ctx.globalAlpha = 1;
  /* labels, placed without overlap */
  const placed = [];
  drawn = [];
  const label = (text, x, y, size, weight, col, force, sub) => {
    ctx.font = `${weight} ${size}px Inter, system-ui, sans-serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    const w = ctx.measureText(text).width, h = size + (sub ? 16 : 0);
    const box = [x - w / 2 - 3, y - size / 2 - 2, x + w / 2 + 3, y + h - size / 2 + 2];
    /* never under the header bar (its measured bottom edge), not even the focused label */
    if (box[1] < barH) return;
    if (!force && placed.some(b => box[0] < b[2] && box[2] > b[0] && box[1] < b[3] && box[3] > b[1])) return;
    placed.push(box);
    drawn.push({ text, sub: sub || '', x, y });
    ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(13,16,23,0.9)'; ctx.strokeText(text, x, y); ctx.fillStyle = col; ctx.fillText(text, x, y);
    if (sub) { ctx.font = '400 11.5px Inter, system-ui, sans-serif'; ctx.strokeText(sub, x, y + 15); ctx.fillStyle = 'rgba(200,206,220,.75)'; ctx.fillText(sub, x, y + 15); }
  };
  if (near) {
    /* the focused document and its neighbourhood */
    const n = D[focus]; label(n.label, sx(n.x), sy(n.y) - n.r * rs - 13, 15, 600, '#fff', true);
    [...near].filter(i => i !== focus).sort((p, q) => D[q].incoming - D[p].incoming).forEach(i => { const m = D[i]; label(m.label, sx(m.x), sy(m.y) - m.r * rs - 10, 11.5, 500, '#dfe3ec'); });
  }
  if (ga > 0.5) {
    /* group names with the top document as subtitle when the circle is wide enough (FR-019;
       deviation 10: no subtitle when no member has incoming links) */
    GR.map((g, i) => i).sort((p, q) => GR[q].members.length - GR[p].members.length).forEach(i => {
      const g = GR[i]; const sub = g.r * k > 50 && g.top !== null ? trim(D[g.top].label, 34) : '';
      label(g.name, sx(g.x), sy(g.y) - (sub ? 8 : 0), 13.5, 600, color[i], false, sub);
    });
  }
  else if (!near) {
    /* document level: up to 200 labels (incoming count at least 3, or all past 4 times the
       fit), group names above their circles */
    D.map((n, i) => i).sort((p, q) => D[q].incoming - D[p].incoming).slice(0, 200).forEach(i => {
      const n = D[i]; const x = sx(n.x), y = sy(n.y); if (x < -50 || x > W + 50 || y < -20 || y > H + 20) return;
      if (n.incoming >= 3 || k / kFit > 4) label(n.label, x, y - n.r * rs - 10, 11.5, 500, '#cfd5e2');
    });
    GR.forEach((g, i) => { const y = sy(g.y - g.r) - 10; label(g.name, sx(g.x), y, 12.5, 600, color[i]); });
  }
  frameTimes.push(performance.now() - t0);
  if (frameTimes.length > 512) frameTimes.shift();
}

/* ---- picking: only the dominant level (contracts/html.md "Levels of detail and picking") ---- */
/* The picking grid (research R10): the screen positions of the documents in square cells as
   wide as the largest pick radius, rebuilt on the first pick after the zoom, the pan or the
   window changed. A pick looks at the 3 × 3 cells around the pointer, so it finds every dot a
   scan of all documents would; nearest wins, the lower index on a tie (as that scan). Dots up
   to one cell plus 3 px outside the canvas are kept: a captured pointer (a press that moves at
   most 3 px, then a release) can be up to 3 px outside it. */
let grid = null;
function pickGrid(rs) {
  if (grid && grid.k === k && grid.tx === tx && grid.ty === ty && grid.W === W && grid.H === H) return grid;
  let c = 8;
  for (const n of D) c = Math.max(c, n.r * rs + 3);
  const cells = new Map();
  for (let i = 0; i < D.length; i++) {
    const n = D[i], x = sx(n.x), y = sy(n.y);
    if (x < -c - 3 || x > W + c + 3 || y < -c - 3 || y > H + c + 3) continue;
    const key = Math.floor(x / c) + ',' + Math.floor(y / c);
    let cell = cells.get(key); if (!cell) { cell = []; cells.set(key, cell); }
    cell.push(i);
  }
  grid = { k, tx, ty, W, H, c, cells };
  return grid;
}
function pick(mx, my) {
  if (docAlpha() >= 0.5) {
    const rs = Math.max(0.7, Math.min(2.4, Math.sqrt(k / kFit) * 0.9)), g = pickGrid(rs);
    const cx = Math.floor(mx / g.c), cy = Math.floor(my / g.c);
    let best = -1, bd = Infinity;
    for (let gx = cx - 1; gx <= cx + 1; gx++) for (let gy = cy - 1; gy <= cy + 1; gy++) {
      const cell = g.cells.get(gx + ',' + gy); if (!cell) continue;
      for (const i of cell) { const n = D[i]; const d = Math.hypot(sx(n.x) - mx, sy(n.y) - my); if (d < Math.max(8, n.r * rs + 3) && (d < bd || (d === bd && i < best))) { bd = d; best = i; } }
    }
    return best >= 0 ? { kind: 'doc', i: best } : null;
  }
  let best = -1, bd = Infinity;
  for (let i = 0; i < GR.length; i++) { const g = GR[i]; const d = Math.hypot(sx(g.x) - mx, sy(g.y) - my); if (d <= g.r * k && d / (g.r * k) < bd) { bd = d / (g.r * k); best = i; } }
  return best >= 0 ? { kind: 'group', i: best } : null;
}
function tipFor(h, mx, my) {
  const tip = $('#tip'); if (!h) { tip.hidden = true; return; }
  clear(tip);
  if (h.kind === 'doc') { const n = D[h.i]; const sp = el('span'); sp.append(el('span', 'iso', n.path), ` · ${plural(n.incoming, 'link', 'links')} to it`); tip.append(el('b', null, n.label), sp); }
  else { const g = GR[h.i]; tip.append(el('b', null, g.name), el('span', null, `${plural(g.members.length, 'document', 'documents')} · click to open the ${byFolder() ? 'folder' : 'group'}`)); }
  tip.hidden = false;
  tip.style.left = Math.min(W - tip.offsetWidth - 12, mx + 14) + 'px'; tip.style.top = Math.min(H - tip.offsetHeight - 12, my + 14) + 'px';
}

/* ---- the panel: folder view and document view ---- */
/* Every newly opened folder or document starts at the top (FR-028). Scrolling still under way
   in the panel when it opens (a touch fling, or the smooth scroll of wheel ticks just before a
   click) would carry on into the new content: it is stopped (a scroll box that briefly cannot
   scroll drops its momentum), and the panel is held at the top until that scrolling has died
   down (no scroll for 300 ms, at most 2 s) or the reader starts to scroll or press keys. */
let pin = null;
function toTop(body) {
  body.style.overflowY = 'hidden'; body.scrollTop = 0; void body.offsetHeight; body.style.overflowY = '';
  const now = performance.now();
  pin = { start: now, quiet: now };
  const hold = () => {
    if (!pin) return;
    const t = performance.now();
    if (body.scrollTop !== 0) { body.scrollTop = 0; pin.quiet = t; }
    if (t - pin.quiet > 300 || t - pin.start > 2000) { pin = null; moreHint(); return; }
    requestAnimationFrame(hold);
  };
  requestAnimationFrame(hold);
}
const unpin = () => { pin = null; };
function openDrawer() { $('#drawer').classList.add('open'); measureBar(); requestAnimationFrame(moreHint); }
function moreHint() { const b = $('#dbody'); $('#more').hidden = b.scrollHeight - b.clientHeight - b.scrollTop < 8; }
function closeDrawer(silent) { $('#drawer').classList.remove('open'); measureBar(); selDoc = -1; selGroup = -1; if (!silent) draw(); }
/* Breadcrumb of a folder (`dir` group) or a document path: every segment whose folder is a
   group opens it, except the folder itself in its own folder view. */
function crumbsFor(path, isFile) {
  const crumbs = $('#crumbs'); clear(crumbs);
  const parts = path.split('/');
  parts.forEach((p, i) => {
    const sofar = parts.slice(0, i + 1).join('/');
    const last = i === parts.length - 1;
    const gIdx = last && isFile ? undefined : dirGroup.get(sofar);
    if (i) crumbs.append(el('span', null, '/'));
    if (gIdx !== undefined && !(last && !isFile)) {
      const b = el('button', null, p);
      b.addEventListener('click', () => openGroup(gIdx));
      crumbs.append(b);
    } else crumbs.append(el('span', null, p));
  });
}
/* Breadcrumb `<key> / <group name>` for groups of keys other than `dir` and `(no …)` groups. */
function crumbsKey(i, link) {
  const g = GR[i], crumbs = $('#crumbs'); clear(crumbs);
  crumbs.append(el('span', null, g.key), el('span', null, '/'));
  if (link) { const b = el('button', null, g.name); b.addEventListener('click', () => openGroup(i)); crumbs.append(b); }
  else crumbs.append(el('span', null, g.name));
}
const groupValueIsRoot = i => GR[i].key === 'dir' && !GR[i].explicit && dirGroup.get('') === i;
function openGroup(i) {
  selGroup = i; selDoc = -1; const g = GR[i];
  if (g.key === 'dir' && !g.explicit && !groupValueIsRoot(i)) crumbsFor(dirOf(D[g.members[0]].path), false);
  else if (groupValueIsRoot(i)) { const c = $('#crumbs'); clear(c); c.append(el('span', null, g.name)); }
  else crumbsKey(i, false);
  const word = byFolder() ? 'folder' : 'group';
  const ms = g.members.slice();   /* already in path order */
  const types = new Map(); ms.forEach(m => { const t = D[m].type ?? 'document'; types.set(t, (types.get(t) || 0) + 1); });
  const outside = new Set(); ms.forEach(m => { for (const [t] of out[m]) if (D[t].group !== i) outside.add(D[t].group); for (const [s] of inn[m]) if (D[s].group !== i) outside.add(D[s].group); });
  const body = $('#dbody'); clear(body);
  body.append(el('div', 'kind', g.key === 'dir' && !g.explicit ? 'Folder' : g.explicit ? 'Group' : g.key));
  body.append(el('h2', null, g.name));
  body.append(el('p', 'folderstats', `${plural(ms.length, 'document', 'documents')} (${[...types].map(([t, c]) => `${c} ${t}`).join(', ')}) · linked with ${plural(outside.size, 'other ' + word, 'other ' + word + 's')}`));
  const zb = el('button', 'btn', `Zoom in on this ${word}`); zb.id = 'zoomg';
  zb.addEventListener('click', () => zoomGroup(i));
  body.append(zb);
  const rel = el('div', 'rel'); rel.append(el('h3', null, 'Documents'));
  const list = el('div', 'list');
  ms.forEach(m => list.append(row(m, g.key === 'dir' ? D[m].path.split('/').pop() : D[m].path)));
  rel.append(list); body.append(rel);
  toTop(body); openDrawer();
  draw();
  revealGroup(i);
}
function zoomGroup(i) {
  const g = GR[i]; let f = fitTo(g.x - g.r, g.x + g.r, g.y - g.r, g.y + g.r, 0.08);
  if (f.k / kFit < T1 + 0.3) { const s = (T1 + 0.3) * kFit / f.k; f = fitTo(g.x - g.r / s, g.x + g.r / s, g.y - g.r / s, g.y + g.r / s, 0.08); }
  flyTo(f);
}
function rowBase(i) {
  const n = D[i];
  const b = el('button', 'row'); b.dataset.doc = String(i);
  const sw = el('span', 'sw'); sw.style.background = color[n.group];
  const t = el('span', 't'); t.append(el('div', null, n.label));
  b.append(sw, t);
  b.addEventListener('click', () => openDoc(i));
  return [b, t];
}
function row(i, sub) {
  const n = D[i]; const [b, t] = rowBase(i);
  t.append(el('small', null, sub ?? n.path));
  b.append(el('span', 'n', n.incoming ? n.incoming + ' ←' : ''));
  return b;
}
function relRow(i, type) {
  const n = D[i]; const [b, t] = rowBase(i);
  t.append(el('small', null, n.path));
  b.append(el('span', 'n', type));
  return b;
}
/* The body from the block tree (data-model.md `Block`, `Inline`), fixed tag set only. */
function inlines(parent, list) {
  for (const x of list) {
    switch (x[0]) {
      case 't': parent.append(document.createTextNode(x[1])); break;
      case 'br': parent.append(document.createTextNode('\n')); break;
      case 'code': parent.append(el('code', null, x[1])); break;
      case 'em': case 'strong': { const e = el(x[0]); inlines(e, x[1]); parent.append(e); break; }
    }
  }
}
function blocks(parent, list) {
  for (const b of list) {
    switch (b[0]) {
      case 'h': { const e = el('h' + Math.max(2, Math.min(4, b[1]))); inlines(e, b[2]); parent.append(e); break; }
      case 'p': { const e = el('p'); inlines(e, b[1]); parent.append(e); break; }
      case 'pre': parent.append(el('pre', null, b[1])); break;
      case 'ul': case 'ol': {
        const e = el(b[0]);
        /* an ordered list keeps its start number (a number from the block tree, as a property) */
        if (b[0] === 'ol' && typeof b[2] === 'number') e.start = b[2];
        for (const item of b[1]) {
          /* an item's first paragraph is the item's own text, as the prototype's list items */
          const li = el('li'); let rest = item;
          if (item.length && item[0][0] === 'p') { inlines(li, item[0][1]); rest = item.slice(1); }
          blocks(li, rest); e.append(li);
        }
        parent.append(e); break;
      }
    }
  }
}
const byLink = (p, q) => q[2] - p[2] || D[p[0]].label.localeCompare(D[q[0]].label);
function relList(body, title, items) {
  if (!items.length) return;
  const rel = el('div', 'rel'); rel.append(el('h3', null, `${title} (${items.length})`));
  const list = el('div', 'list'); items.forEach(([j, type]) => list.append(relRow(j, type)));
  rel.append(list); body.append(rel);
}
function openDoc(i, fly = true) {
  selDoc = i; selGroup = -1; const n = D[i], g = GR[n.group];
  if (groupValueIsRoot(n.group)) {
    /* a file at the corpus root: its group first, so the breadcrumb leads back to it (FR-025) */
    const c = $('#crumbs'); clear(c); const b = el('button', null, g.name);
    b.addEventListener('click', () => openGroup(n.group)); c.append(b, el('span', null, '/'), el('span', null, n.path));
  } else if (g.key === 'dir' && !g.explicit) crumbsFor(n.path, true); else crumbsKey(n.group, true);
  const body = $('#dbody'); clear(body);
  body.append(el('div', 'kind', n.type ?? 'document'), el('h2', null, n.label), el('div', 'docid', n.id));
  const f = n.fields.filter(([key]) => key !== 'title');
  if (f.length) {
    const dl = el('dl', 'fields');
    for (const [key, v] of f) {
      /* list items each isolated, so a direction override in one cannot reorder the others */
      const dd = el('dd');
      if (!Array.isArray(v)) dd.textContent = v;
      else if (!v.length) dd.textContent = '—';
      else v.forEach((x, j) => { if (j) dd.append(', '); dd.append(el('span', 'iso', x)); });
      dl.append(el('dt', null, key), dd);
    }
    body.append(dl);
  }
  const doc = el('div', 'doc');
  if (n.body) blocks(doc, n.body); else doc.append(el('p', 'folderstats', 'The text was left out of this view.'));
  body.append(doc);
  relList(body, 'Links to', out[i].slice().sort(byLink));
  relList(body, 'Linked from', inn[i].slice().sort(byLink));
  toTop(body); openDrawer(); draw();
  if (fly) {
    const want = Math.max(k, (T1 + 1.2) * kFit);
    const right = W > 640 ? Math.min(480, W) : 0, bottom = W <= 640 ? H * 0.62 : 0;
    flyTo({ k: want, tx: (W - right) / 2 - want * n.x, ty: (barH + (H - bottom)) / 2 - want * n.y });
  } else revealDoc(i);
}

/* ---- navigation: pointer, wheel, pinch, buttons, keys ---- */
let drag = null, moved = false;
cv.addEventListener('pointerdown', e => { drag = { x: e.clientX, y: e.clientY, tx, ty }; moved = false; cv.setPointerCapture(e.pointerId); cancelAnimationFrame(anim); });
cv.addEventListener('pointermove', e => {
  if (!V) return;
  /* a press followed by more than 3 px of movement pans and never opens anything */
  if (drag) { const dx = e.clientX - drag.x, dy = e.clientY - drag.y; if (Math.abs(dx) + Math.abs(dy) > 3) { moved = true; cv.classList.add('dragging'); } if (moved) { tx = drag.tx + dx; ty = drag.ty + dy; $('#tip').hidden = true; draw(); return; } }
  const h = pick(e.clientX, e.clientY);
  const same = (h && hover && h.kind === hover.kind && h.i === hover.i) || (!h && !hover);
  hover = h; cv.classList.toggle('pointing', !!h); if (!same) draw(); tipFor(h, e.clientX, e.clientY);
});
cv.addEventListener('pointerup', e => {
  cv.classList.remove('dragging');
  if (drag && !moved && V) { const h = pick(e.clientX, e.clientY); if (!h) closeDrawer(); else if (h.kind === 'doc') openDoc(h.i, false); else openGroup(h.i); }
  drag = null;
});
cv.addEventListener('pointerleave', () => { hover = null; $('#tip').hidden = true; draw(); });
function zoomAt(f, mx, my) { cancelAnimationFrame(anim); const nk = Math.max(kFit * 0.4, Math.min(kFit * 40, k * f)); tx = mx - (mx - tx) * nk / k; ty = my - (my - ty) * nk / k; k = nk; draw(); }
cv.addEventListener('wheel', e => { e.preventDefault(); zoomAt(Math.exp(-e.deltaY * 0.0015), e.clientX, e.clientY); }, { passive: false });
/* two-finger pinch: the distance ratio around the midpoint; a second finger ends the drag */
const pts = new Map(); let pinch = null;
cv.addEventListener('pointerdown', e => { pts.set(e.pointerId, [e.clientX, e.clientY]); if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = Math.hypot(a[0] - b[0], a[1] - b[1]); drag = null; } });
cv.addEventListener('pointermove', e => { if (!pts.has(e.pointerId)) return; pts.set(e.pointerId, [e.clientX, e.clientY]); if (pts.size === 2 && pinch) { const [a, b] = [...pts.values()]; const d = Math.hypot(a[0] - b[0], a[1] - b[1]); zoomAt(d / pinch, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2); pinch = d; } });
const endPt = e => { pts.delete(e.pointerId); if (pts.size < 2) pinch = null; };
cv.addEventListener('pointerup', endPt); cv.addEventListener('pointercancel', endPt);

$('#zin').addEventListener('click', () => zoomAt(1.5, W / 2, H / 2));
$('#zout').addEventListener('click', () => zoomAt(1 / 1.5, W / 2, H / 2));
$('#zfit').addEventListener('click', () => { const f = fitTo(bounds.x0, bounds.x1, bounds.y0, bounds.y1, 0.06); flyTo(f); });
$('#close').addEventListener('click', () => closeDrawer());
$('#dbody').addEventListener('scroll', () => { const b = $('#dbody'); if (pin && b.scrollTop !== 0) { b.scrollTop = 0; pin.quiet = performance.now(); } moreHint(); }, { passive: true });
/* A new interaction with the panel ends the hold at the top (the reader scrolls on purpose). */
for (const type of ['touchstart', 'wheel', 'keydown', 'pointerdown']) $('#drawer').addEventListener(type, unpin, { passive: true, capture: true });
/* Wheel and touch events over the panel stop at the panel: they scroll it and never reach the
   graph (FR-028). */
for (const type of ['wheel', 'touchstart', 'touchmove']) $('#drawer').addEventListener(type, e => e.stopPropagation(), { passive: true });
new MutationObserver(() => { moreHint(); requestAnimationFrame(moreHint); }).observe($('#dbody'), { childList: true, subtree: true });
if (window.ResizeObserver) new ResizeObserver(moreHint).observe($('#dbody'));
$('#drawer').addEventListener('transitionend', moreHint);
addEventListener('resize', () => requestAnimationFrame(moreHint));
addEventListener('keydown', e => { if (e.key === 'Escape') closeDrawer(); });

/* ---- search (deviation 8; contracts/html.md "Search", FR-030) ----
   Matching on every input: the trimmed, lowercased query as a substring of the lowercased
   label, ID and path. Classes: ID equal to the query; ID or label starting with it; other
   matches; within a class the data order, which is the path order (data-model.md `docs`). At
   most 8 rows, then "n more — keep typing". The list lives outside the bar so that it lies above
   the panel and the bottom sheet; `placeFound` keeps it under the box, inside the window and
   above the sheet. Keys typed in the box stay in the box (they never reach the graph). */
const find = $('#find'), found = $('#found'), FOUND_MAX = 8;
let hits = [], hit = -1, lowered = null;
function matches(text) {
  const t = text.trim().toLowerCase();
  if (!t) return null;
  if (!lowered) lowered = D.map(n => [n.label.toLowerCase(), n.id.toLowerCase(), n.path.toLowerCase()]);
  const equal = [], prefix = [], other = [];
  for (let i = 0; i < D.length; i++) {
    const [l, id, p] = lowered[i];
    if (id === t) equal.push(i);
    else if (id.startsWith(t) || l.startsWith(t)) prefix.push(i);
    else if (l.includes(t) || id.includes(t) || p.includes(t)) other.push(i);
  }
  return equal.concat(prefix, other);
}
function showFound() {
  const all = matches(find.value);
  if (all === null) { closeFound(); return; }
  clear(found);
  hits = all.slice(0, FOUND_MAX); hit = hits.length ? 0 : -1;
  if (!hits.length) found.append(el('div', 'note', 'No document matches'));
  hits.forEach((i, j) => {
    const n = D[i], b = el('button', 'res');
    b.type = 'button'; b.tabIndex = -1; b.id = 'found-' + j; b.setAttribute('role', 'option');
    const sw = el('span', 'sw'); sw.style.background = color[n.group];
    const t = el('span', 't'); t.append(el('span', 'l', n.label), el('small', null, n.path));
    b.append(sw, t);
    b.addEventListener('click', () => chooseFound(j));
    b.addEventListener('pointermove', () => { if (hit !== j) highlightFound(j, false); });
    found.append(b);
  });
  if (all.length > FOUND_MAX) found.append(el('div', 'note', `${(all.length - FOUND_MAX).toLocaleString('en-US')} more — keep typing`));
  found.hidden = false; find.setAttribute('aria-expanded', 'true');
  found.scrollTop = 0;
  placeFound();
  highlightFound(hit, false);
}
function closeFound() {
  found.hidden = true; hits = []; hit = -1;
  find.setAttribute('aria-expanded', 'false'); find.removeAttribute('aria-activedescendant');
}
/* Under the box, inside the visible window, above the bottom sheet when it is open; at least
   as wide as the box (360 px on wide windows), never past the window's edge. */
function placeFound() {
  if (found.hidden) return;
  const r = find.getBoundingClientRect(), vv = window.visualViewport;
  const winH = vv ? vv.offsetTop + vv.height : innerHeight, winW = innerWidth;
  const d = $('#drawer'), sheet = d.classList.contains('open') && winW <= 640 ? d.offsetTop : winH;
  const w = Math.min(Math.max(r.width, winW > 640 ? 360 : 0), winW - 16);
  const left = Math.max(8, Math.min(r.left, winW - 8 - w)), top = r.bottom + 4;
  found.style.left = left + 'px'; found.style.top = top + 'px'; found.style.width = w + 'px';
  found.style.maxHeight = Math.max(0, Math.min(winH, sheet) - 8 - top) + 'px';
}
function highlightFound(j, scroll) {
  [...found.querySelectorAll('.res')].forEach((b, x) => { b.classList.toggle('on', x === j); b.setAttribute('aria-selected', String(x === j)); });
  hit = j;
  if (j < 0) { find.removeAttribute('aria-activedescendant'); return; }
  find.setAttribute('aria-activedescendant', 'found-' + j);
  if (scroll) {
    /* the list scrolls itself (never the page) to show the highlighted row */
    const b = $('#found-' + j);
    if (b.offsetTop < found.scrollTop) found.scrollTop = b.offsetTop;
    else if (b.offsetTop + b.offsetHeight > found.scrollTop + found.clientHeight) found.scrollTop = b.offsetTop + b.offsetHeight - found.clientHeight;
  }
}
/* Choosing flies to the document at the document level and opens its view at the top. */
function chooseFound(j) {
  const i = hits[j];
  if (i === undefined) return;
  closeFound(); find.blur();
  openDoc(i);
}
find.addEventListener('input', showFound);
find.addEventListener('focus', () => { if (find.value.trim()) showFound(); });
find.addEventListener('keydown', e => {
  e.stopPropagation();
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    if (found.hidden) { showFound(); return; }
    if (hits.length) highlightFound((hit + (e.key === 'ArrowDown' ? 1 : hits.length - 1)) % hits.length, true);
  } else if (e.key === 'Enter') {
    e.preventDefault();
    if (!found.hidden && hit >= 0) chooseFound(hit);
  } else if (e.key === 'Escape') {
    /* the first Esc closes the list, the next one the panel (the text stays) */
    e.preventDefault();
    if (!found.hidden) closeFound(); else closeDrawer();
  }
});
/* A press in the list keeps the focus in the box (so a click or tap reaches the row); leaving
   the box closes the list. */
found.addEventListener('mousedown', e => e.preventDefault());
find.addEventListener('blur', e => { if (!found.contains(e.relatedTarget)) closeFound(); });
/* `/` focuses the box when the focus is not in a text field. */
addEventListener('keydown', e => {
  if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey) return;
  const a = document.activeElement;
  if (a && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.tagName === 'SELECT' || a.isContentEditable)) return;
  e.preventDefault(); find.focus(); find.select();
});
addEventListener('resize', placeFound);
if (window.visualViewport) visualViewport.addEventListener('resize', placeFound);

/* ---- window ---- */
addEventListener('resize', () => { if (!V) return; resize(); draw(); });

/* ---- test hook (research R12): read-only, frozen; it cannot change the view ---- */
Object.defineProperty(window, '__plumbView', {
  value: Object.freeze({
    zoom: () => k,
    fitZoom: () => kFit,
    translate: () => [tx, ty],
    level: () => docAlpha(),
    groups: () => GR.map(g => ({ name: g.name, x: g.x, y: g.y, r: g.r, members: g.members.length })),
    documents: () => D.map(d => ({ id: d.id, x: d.x, y: d.y, r: d.r, group: d.group })),
    toScreen: (x, y) => [sx(x), sy(y)],
    selected: () => selDoc >= 0 ? { kind: 'doc', index: selDoc } : selGroup >= 0 ? { kind: 'group', index: selGroup } : null,
    frames: () => frameTimes.slice(),
    labels: () => drawn.map(l => ({ text: l.text, sub: l.sub, x: l.x, y: l.y })),
    groupLines: () => drawnLines.map(([p, q, w]) => ({ a: p, b: q, width: w })),
  }),
  writable: false,
  configurable: false,
});

load();
/* When the bar's height changes (the fonts load, a resize) before anyone moved the view, the
   starting fit is made again with the measured height. */
function refit() {
  if (!V) return;
  measureBar();
  if (fitted && fitted.bar !== barH && k === fitted.k && tx === fitted.tx && ty === fitted.ty && selDoc < 0 && selGroup < 0) { fit(); draw(); }
}
/* The canvas draws with the embedded faces: redraw once they are loaded. Source Serif 4 (the
   document text) is loaded now too, so the panel never reflows when it opens. */
if (document.fonts) {
  Promise.all([
    document.fonts.load('600 13.5px Inter'),
    document.fonts.load('400 11.5px Inter'),
    document.fonts.load('16px "Source Serif 4"'),
    document.fonts.load('600 16px "Source Serif 4"'),
  ]).then(() => { refit(); draw(); }, () => { refit(); draw(); });
}
})();
