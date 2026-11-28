/* The renderer of the page `plumb view` writes: a port of the approved prototype
   (specs/004-knowledge-graph-view/reference/knowledge-graph.html; contracts/html.md). Plain
   ECMAScript, no library. It reads the embedded data block (deviation 1), draws the knowledge
   graph on a canvas and exposes the read-only test hook `window.__plumbView` (research R12).
   Every string from the data is inserted as text (`textContent`) or drawn with `fillText`
   (contracts/html.md "Safety").

   Structure (as the prototype): state; data loading (`setup`); geometry (`resize`, `fitTo`,
   `fit`); drawing (`draw` with `label`); then the interaction parts. US1 ports the group level;
   the document level, picking, the panel views, navigation and search follow (US2, US3, US6). */
(() => {
'use strict';
const $ = s => document.querySelector(s);
const cv = $('#c'), ctx = cv.getContext('2d');

/* ---- state ---- */
let V = null;                 /* the view data (ViewData) */
let D = [], Lk = [], GR = [], GL = [], out = [], inn = [], color = [];
let W = 0, H = 0, dpr = 1, k = 1, tx = 0, ty = 0, kFit = 1, bounds = null;
let hover = null, selDoc = -1, selGroup = -1;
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
function resize() { dpr = devicePixelRatio || 1; W = innerWidth; H = innerHeight; cv.width = W * dpr; cv.height = H * dpr; }
function fitTo(x0, x1, y0, y1, padFrac = 0.1) {
  const top = 56, right = $('#drawer').classList.contains('open') && W > 640 ? Math.min(480, W) : 0;
  const bottom = $('#drawer').classList.contains('open') && W <= 640 ? H * 0.62 : 0;
  const aw = W - right, ah = H - top - bottom;
  const s = Math.min(aw * (1 - 2 * padFrac) / Math.max(1, x1 - x0), ah * (1 - 2 * padFrac) / Math.max(1, y1 - y0));
  return { k: s, tx: aw / 2 - s * (x0 + x1) / 2, ty: top + ah / 2 - s * (y0 + y1) / 2 };
}
function fit() { const f = fitTo(bounds.x0, bounds.x1, bounds.y0, bounds.y1, 0.06); k = f.k; tx = f.tx; ty = f.ty; kFit = k; }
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
  /* document links: the document level (US2) */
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
    const n = D[i]; let al = 0.28 * ga + a; if (near && !near.has(i)) al = 0.12;
    ctx.globalAlpha = Math.min(1, al); ctx.fillStyle = color[n.group];
    ctx.beginPath(); ctx.arc(sx(n.x), sy(n.y), n.r * rs, 0, Math.PI * 2); ctx.fill();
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
    if (!force && placed.some(b => box[0] < b[2] && box[2] > b[0] && box[1] < b[3] && box[3] > b[1])) return;
    placed.push(box);
    drawn.push({ text, sub: sub || '', x, y });
    ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(13,16,23,0.9)'; ctx.strokeText(text, x, y); ctx.fillStyle = col; ctx.fillText(text, x, y);
    if (sub) { ctx.font = '400 11.5px Inter, system-ui, sans-serif'; ctx.strokeText(sub, x, y + 15); ctx.fillStyle = 'rgba(200,206,220,.75)'; ctx.fillText(sub, x, y + 15); }
  };
  if (ga > 0.5) {
    /* group names with the top document as subtitle when the circle is wide enough (FR-019;
       deviation 10: no subtitle when no member has incoming links) */
    GR.map((g, i) => i).sort((p, q) => GR[q].members.length - GR[p].members.length).forEach(i => {
      const g = GR[i]; const sub = g.r * k > 50 && g.top !== null ? trim(D[g.top].label, 34) : '';
      label(g.name, sx(g.x), sy(g.y) - (sub ? 8 : 0), 13.5, 600, color[i], false, sub);
    });
  }
  /* document labels: the document level (US2) */
  frameTimes.push(performance.now() - t0);
  if (frameTimes.length > 512) frameTimes.shift();
}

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
/* The canvas draws with the embedded faces: redraw once they are loaded. Source Serif 4 (the
   document text) is loaded now too, so the panel never reflows when it opens. */
if (document.fonts) {
  Promise.all([
    document.fonts.load('600 13.5px Inter'),
    document.fonts.load('400 11.5px Inter'),
    document.fonts.load('16px "Source Serif 4"'),
    document.fonts.load('600 16px "Source Serif 4"'),
  ]).then(() => draw(), () => draw());
}
})();
