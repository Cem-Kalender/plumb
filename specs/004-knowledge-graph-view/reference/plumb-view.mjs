// Prototype of a project-agnostic `plumb view`.
//   node plumb-view.mjs <corpus-root> <out-dir> [plumb-binary]
// Reads only what every plumb corpus has: `plumb graph --format json` and the files themselves.
// Optional sidecar <corpus-root>/plumb-view.toml (prototype stand-in for a [view] table in plumb.toml):
//   group_by = "dir" | "type" | "field:<name>"     (default "dir": the file's folder)
//   exclude  = "<field>=<value>"                   (optional, e.g. "status=withdrawn")
// Deterministic: fixed start positions, fixed iteration count, no randomness.
import { forceSimulation, forceLink, forceManyBody, forceX, forceY, forceCollide } from 'd3-force';
import { execFileSync } from 'child_process';
import fs from 'fs';
import path from 'path';

const [root, outDir, plumb = 'plumb'] = process.argv.slice(2);
const g = JSON.parse(execFileSync(plumb, ['graph', '--format', 'json', '--root', root], { maxBuffer: 1 << 28 })).result;

const cfg = { group_by: 'dir', exclude: null };
const cfgPath = path.join(root, 'plumb-view.toml');
if (fs.existsSync(cfgPath)) for (const line of fs.readFileSync(cfgPath, 'utf8').split('\n')) {
  const m = line.match(/^\s*(group_by|exclude)\s*=\s*"([^"]*)"/); if (m) cfg[m[1]] = m[2];
}
const [exF, exV] = cfg.exclude ? cfg.exclude.split('=') : [null, null];

// ---- documents ----
const firstHeading = body => (body.match(/^#\s+(.+)$/m) || [])[1];
const docs = [];
for (const n of g.nodes) {
  if (n.kind !== 'file') continue;
  const f = n.fields || {};
  if (exF && String(f[exF]) === exV) continue;
  const raw = fs.readFileSync(path.join(root, n.path), 'utf8');
  const body = raw.replace(/^---\n[\s\S]*?\n---\n/, '').replace(/^[ \t]*<!-- plumb:[^>]*-->[ \t]*\n/gm, '').replace(/<!-- plumb:[^>]*-->/g, '').replace(/\n{3,}/g, '\n\n').trim();
  let group;
  if (cfg.group_by === 'type') group = n.doc_type;
  else if (cfg.group_by.startsWith('field:')) group = String(f[cfg.group_by.slice(6)] ?? '(none)');
  else group = path.posix.dirname(n.path) === '.' ? '(top level)' : path.posix.dirname(n.path);
  docs.push({ id: n.address, path: n.path, type: n.doc_type, title: f.title || firstHeading(body) || n.address, group, fields: f, body });
}
docs.sort((a, b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0);
const idx = new Map(docs.map((d, i) => [d.id, i]));

// ---- links (file level, one per pair and type) ----
const seen = new Set(), links = [];
for (const e of g.edges) {
  const s = idx.get(e.from.split('#')[0]), t = idx.get(e.to.split('#')[0]);
  if (s === undefined || t === undefined || s === t) continue;
  const k = s + '>' + t + '>' + e.type; if (seen.has(k)) continue; seen.add(k);
  links.push({ s, t, type: e.type, hard: e.class === 'hard' });
}
links.sort((a, b) => a.s - b.s || a.t - b.t || (a.type < b.type ? -1 : 1));
const indeg = new Array(docs.length).fill(0); for (const l of links) indeg[l.t]++;

// ---- groups ----
const groupNames = [...new Set(docs.map(d => d.group))].sort();
const gi = new Map(groupNames.map((n, i) => [n, i]));
const groups = groupNames.map(name => ({ name, members: [] }));
docs.forEach((d, i) => groups[gi.get(d.group)].members.push(i));
const gl = new Map();
for (const l of links) {
  const a = gi.get(docs[l.s].group), b = gi.get(docs[l.t].group); if (a === b) continue;
  const k = a < b ? a + '|' + b : b + '|' + a; gl.set(k, (gl.get(k) || 0) + 1);
}
const groupLinks = [...gl.entries()].map(([k, w]) => { const [a, b] = k.split('|').map(Number); return { a, b, w }; }).sort((x, y) => x.a - y.a || x.b - y.b);

// ---- layout: groups first, then documents around their group ----
const spiral = (arr, step) => arr.forEach((n, i) => { const a = i * 2.399963, r = step * Math.sqrt(i + 1); n.x = r * Math.cos(a); n.y = r * Math.sin(a); });
const gn = groups.map((g, i) => ({ i, size: g.members.length }));
spiral(gn, 60);
const grad = n => 14 + Math.sqrt(n.size) * 9;
const maxW = Math.max(1, ...groupLinks.map(l => l.w));
forceSimulation(gn)
  .force('link', forceLink(groupLinks.map(l => ({ source: l.a, target: l.b, w: l.w }))).distance(l => grad(gn[l.source.index ?? l.source]) + grad(gn[l.target.index ?? l.target]) + 30).strength(l => 0.05 + 0.4 * l.w / maxW))
  .force('charge', forceManyBody().strength(-300))
  .force('x', forceX(0).strength(0.06)).force('y', forceY(0).strength(0.06))
  .force('collide', forceCollide(n => grad(n) + 18))
  .stop().tick(400);

const dn = docs.map((d, i) => ({ i, g: gi.get(d.group) }));
dn.forEach((n, j) => { const c = gn[n.g]; const a = j * 2.399963, r = 4 * Math.sqrt(j % 200 + 1); n.x = c.x + r * Math.cos(a); n.y = c.y + r * Math.sin(a); });
const drad = i => 2 + Math.sqrt(indeg[i]) * 1.4;
forceSimulation(dn)
  .force('link', forceLink(links.map(l => ({ source: l.s, target: l.t, same: dn[l.s].g === dn[l.t].g, hard: l.hard }))).distance(l => l.same ? 14 : 120).strength(l => l.same ? (l.hard ? 0.6 : 0.15) : 0.004))
  .force('charge', forceManyBody().strength(-14).distanceMax(160))
  .force('x', forceX(n => gn[n.g].x).strength(0.12)).force('y', forceY(n => gn[n.g].y).strength(0.12))
  .force('collide', forceCollide(n => drad(n.i) + 1.2))
  .stop().tick(400);

// second pass: move whole groups apart using their real extent, so circles do not overlap
{
  const real = groups.map((g, i) => { const ms = g.members; const cx = ms.reduce((s, m) => s + dn[m].x, 0) / ms.length, cy = ms.reduce((s, m) => s + dn[m].y, 0) / ms.length;
    return { i, x: cx, y: cy, x0: cx, y0: cy, r: Math.max(10, ...ms.map(m => Math.hypot(dn[m].x - cx, dn[m].y - cy) + drad(m))) + 6 }; });
  forceSimulation(real)
    .force('link', forceLink(groupLinks.map(l => ({ source: l.a, target: l.b, w: l.w }))).distance(l => real[l.source.index ?? l.source].r + real[l.target.index ?? l.target].r + 20).strength(l => 0.02 + 0.2 * l.w / maxW))
    .force('x', forceX(0).strength(0.04)).force('y', forceY(0).strength(0.04))
    .force('collide', forceCollide(n => n.r + 14).strength(1).iterations(4))
    .stop().tick(500);
  for (const n of real) for (const m of groups[n.i].members) { dn[m].x += n.x - n.x0; dn[m].y += n.y - n.y0; }
}
// group circle: centre of members, radius covering them
const gout = groups.map((g, i) => {
  const ms = g.members; const cx = ms.reduce((s, m) => s + dn[m].x, 0) / ms.length, cy = ms.reduce((s, m) => s + dn[m].y, 0) / ms.length;
  const r = Math.max(10, ...ms.map(m => Math.hypot(dn[m].x - cx, dn[m].y - cy) + drad(m))) + 6;
  const top = ms.slice().sort((a, b) => indeg[b] - indeg[a] || a - b).slice(0, 3).map(m => docs[m].title);
  return { name: g.name, x: +cx.toFixed(1), y: +cy.toFixed(1), r: +r.toFixed(1), members: ms, top };
});

fs.mkdirSync(outDir, { recursive: true });
fs.writeFileSync(path.join(outDir, 'graph.json'), JSON.stringify({
  grouping: cfg.group_by, excluded: cfg.exclude,
  docs: docs.map((d, i) => [d.id, d.title, d.type, d.path, i, +dn[i].x.toFixed(1), +dn[i].y.toFixed(1), indeg[i], gi.get(d.group)]),
  links: links.map(l => [l.s, l.t, l.type, l.hard ? 1 : 0]),
  groups: gout, groupLinks: groupLinks.map(l => [l.a, l.b, l.w])
}));
fs.writeFileSync(path.join(outDir, 'docs.json'), JSON.stringify(docs.map(d => [d.fields, d.body])));
console.log(`${docs.length} documents, ${links.length} links, ${groups.length} groups (${cfg.group_by})`);
