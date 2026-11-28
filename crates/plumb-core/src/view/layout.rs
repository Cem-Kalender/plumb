//! The deterministic layout of the view (004 research R2–R4, FR-015–FR-017).
//!
//! A port of the prototype's d3-force simulation (`reference/plumb-view.mjs`): groups first,
//! then documents around their group, then whole groups moved apart, then a uniform scale-out
//! that guarantees non-overlapping group circles. Every step is a fixed number of ticks over
//! nodes in index order; the only arithmetic is IEEE `+ − × ÷` and `sqrt` on `f64` (correctly
//! rounded on every platform), plus `round`/`ceil` for the output and comparisons. Nothing is
//! left to chance: d3's "jiggle" for coincident points is a fixed tiny offset, and the
//! sunflower start positions rotate a unit vector by the literal cosine and sine of the
//! spiral's angle step (R3).
//!
//! The tick follows d3-force exactly: `alpha` decays first; each force adds to the velocities
//! (many-body and centring read the positions of the tick's start, which change only at the end
//! of the tick; the link and collision forces read position plus current velocity and update
//! velocities in place in fixed order, as d3 does); then velocities decay by 0.6 and positions
//! move by them.

/// One document of the layout input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutDoc {
    /// Index of the document's group.
    pub group: u32,
    /// Distinct other documents linking to it (FR-008); sets the dot radius.
    pub incoming: u32,
}

/// One link between two different documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutLink {
    pub s: u32,
    pub t: u32,
    pub hard: bool,
}

/// The input of [`layout`]: groups `0..groups`, documents with their group, links and the
/// group link weights (`[a, b, weight]`, see [`super::group_links`]). Every group has at least
/// one member.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutInput {
    pub groups: usize,
    pub docs: Vec<LayoutDoc>,
    pub links: Vec<LayoutLink>,
    pub group_links: Vec<[u32; 3]>,
}

/// A rounded circle of the output: `x`, `y` and (documents) `r` to 0.1; group radii get 0.5 of
/// slack and are rounded up to 0.1 (R4), so containment holds for the rounded values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// The layout: one circle per group and per document, in input order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub groups: Vec<Circle>,
    pub docs: Vec<Circle>,
}

/// `1 − alphaDecay` of d3 (`alphaDecay = 1 − 0.001^(1/300)`), as a literal.
const ALPHA_KEEP: f64 = 0.977_237_220_955_810_7;
/// d3's default `velocityDecay` 0.4: velocities are multiplied by 0.6 each tick.
const VELOCITY_KEEP: f64 = 0.6;
/// The cosine and sine of 2.399963 (the sunflower spiral's angle step, R3), as the shortest
/// literals that round-trip to the correctly rounded `f64` values.
const ROT_C: f64 = -0.737_368_722_898_824_8;
const ROT_S: f64 = 0.675_490_463_656_265_1;
/// d3-force's many-body `theta` 0.9, squared.
const THETA2: f64 = 0.81;
/// The fixed stand-in for d3's jiggle of coincident points.
const JIGGLE: f64 = 1e-6;
/// The gap kept between group circles by the guarantee (R2 step 4).
const GROUP_GAP: f64 = 14.0;
/// Deepest quadtree level; deeper points share a leaf.
const MAX_DEPTH: u32 = 48;

/// The dot radius of a document with `incoming` links to it (prototype `drad`).
pub fn doc_radius(incoming: u32) -> f64 {
    2.0 + (incoming as f64).sqrt() * 1.4
}

/// Lay out `input` (FR-015–FR-017).
pub fn layout(input: &LayoutInput) -> Layout {
    let n_groups = input.groups;
    if n_groups == 0 || input.docs.is_empty() {
        return Layout::default();
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); n_groups];
    for (i, d) in input.docs.iter().enumerate() {
        members[d.group as usize].push(i);
    }
    let drad: Vec<f64> = input.docs.iter().map(|d| doc_radius(d.incoming)).collect();
    let max_w = input
        .group_links
        .iter()
        .map(|l| l[2])
        .max()
        .unwrap_or(0)
        .max(1) as f64;

    // Phase 1: groups on a sunflower spiral, estimated radius 14 + 9·sqrt(size).
    let spiral = Spiral::new(n_groups.max(input.docs.len()));
    let grad: Vec<f64> = members
        .iter()
        .map(|m| 14.0 + (m.len() as f64).sqrt() * 9.0)
        .collect();
    let mut gs = Sim::new(n_groups);
    for i in 0..n_groups {
        let r = 60.0 * ((i + 1) as f64).sqrt();
        gs.x[i] = r * spiral.ux[i];
        gs.y[i] = r * spiral.uy[i];
    }
    {
        let links = Links::new(
            n_groups,
            input.group_links.iter().map(|&[a, b, w]| {
                let (a, b) = (a as usize, b as usize);
                (
                    a,
                    b,
                    grad[a] + grad[b] + 30.0,
                    0.05 + 0.4 * w as f64 / max_w,
                )
            }),
        );
        let collide: Vec<f64> = grad.iter().map(|g| g + 18.0).collect();
        let zero = vec![0.0; n_groups];
        let mut tree = Quadtree::default();
        gs.run(400, |s, alpha| {
            links.apply(s, alpha);
            tree.many_body(s, -300.0, f64::INFINITY, alpha);
            center(s, &zero, &zero, 0.06, alpha);
            collide_grid(s, &collide, 1);
        });
    }

    // Phase 2: documents on a sunflower spiral around their group's centre.
    let n = input.docs.len();
    let mut ds = Sim::new(n);
    let mut gx = vec![0.0; n];
    let mut gy = vec![0.0; n];
    for (j, d) in input.docs.iter().enumerate() {
        let g = d.group as usize;
        let r = 4.0 * ((j % 200 + 1) as f64).sqrt();
        gx[j] = gs.x[g];
        gy[j] = gs.y[g];
        ds.x[j] = gs.x[g] + r * spiral.ux[j];
        ds.y[j] = gs.y[g] + r * spiral.uy[j];
    }
    {
        let links = Links::new(
            n,
            input.links.iter().map(|l| {
                let (s, t) = (l.s as usize, l.t as usize);
                let same = input.docs[s].group == input.docs[t].group;
                let (dist, strength) = match (same, l.hard) {
                    (true, true) => (14.0, 0.6),
                    (true, false) => (14.0, 0.15),
                    (false, _) => (120.0, 0.004),
                };
                (s, t, dist, strength)
            }),
        );
        let collide: Vec<f64> = drad.iter().map(|r| r + 1.2).collect();
        let mut tree = Quadtree::default();
        ds.run(400, |s, alpha| {
            links.apply(s, alpha);
            tree.many_body(s, -14.0, 160.0 * 160.0, alpha);
            center(s, &gx, &gy, 0.12, alpha);
            collide_grid(s, &collide, 1);
        });
    }

    // Phase 3: whole groups as discs of their real extent, moved apart; members follow rigidly.
    let discs: Vec<(f64, f64, f64)> = members
        .iter()
        .map(|m| disc(m, &ds.x, &ds.y, &drad))
        .collect();
    let mut rs = Sim::new(n_groups);
    for (i, &(x, y, _)) in discs.iter().enumerate() {
        rs.x[i] = x;
        rs.y[i] = y;
    }
    {
        let links = Links::new(
            n_groups,
            input.group_links.iter().map(|&[a, b, w]| {
                let (a, b) = (a as usize, b as usize);
                (
                    a,
                    b,
                    discs[a].2 + discs[b].2 + 20.0,
                    0.02 + 0.2 * w as f64 / max_w,
                )
            }),
        );
        let collide: Vec<f64> = discs.iter().map(|d| d.2 + 14.0).collect();
        let zero = vec![0.0; n_groups];
        rs.run(500, |s, alpha| {
            links.apply(s, alpha);
            center(s, &zero, &zero, 0.04, alpha);
            collide_grid(s, &collide, 4);
        });
    }
    for (g, m) in members.iter().enumerate() {
        let (dx, dy) = (rs.x[g] - discs[g].0, rs.y[g] - discs[g].1);
        for &i in m {
            ds.x[i] += dx;
            ds.y[i] += dy;
        }
    }

    // Phase 4: the guarantee (FR-017) on the circles drawn: centre = members' centroid, radius
    // covering them.
    let mut circles: Vec<(f64, f64, f64)> = members
        .iter()
        .map(|m| disc(m, &ds.x, &ds.y, &drad))
        .collect();
    let mut centres: Vec<(f64, f64)> = circles.iter().map(|c| (c.0, c.1)).collect();
    let radii: Vec<f64> = circles.iter().map(|c| c.2).collect();
    separate(&mut centres, &radii);
    for (g, m) in members.iter().enumerate() {
        let (dx, dy) = (centres[g].0 - circles[g].0, centres[g].1 - circles[g].1);
        for &i in m {
            ds.x[i] += dx;
            ds.y[i] += dy;
        }
        // The radius again around the final centre, so containment holds exactly.
        let (cx, cy) = centres[g];
        let r = m
            .iter()
            .map(|&i| dist(ds.x[i] - cx, ds.y[i] - cy) + drad[i])
            .fold(10.0, f64::max)
            + 6.0;
        circles[g] = (cx, cy, r);
    }

    Layout {
        groups: circles
            .iter()
            .map(|&(x, y, r)| Circle {
                x: round1(x),
                y: round1(y),
                r: ceil1(r + 0.5),
            })
            .collect(),
        docs: (0..n)
            .map(|i| Circle {
                x: round1(ds.x[i]),
                y: round1(ds.y[i]),
                r: round1(drad[i]),
            })
            .collect(),
    }
}

/// Scale all group centres away from their common centroid by the smallest factor that keeps
/// every pair at least `r_i + r_j + 14` apart (R2 step 4). Scaling multiplies every pairwise
/// distance by the same factor, so one step separates all pairs; coincident centres are first
/// moved apart by an index-based literal offset. Pairs already apart are not moved closer.
pub fn separate(centres: &mut [(f64, f64)], radii: &[f64]) {
    let n = centres.len();
    // Coincident centres have no direction to scale along: offset the later one of each such
    // pair, repeating until none is left (each pass moves at least one centre).
    for _ in 0..n {
        let mut moved = false;
        for i in 0..n {
            for j in i + 1..n {
                if centres[i] == centres[j] {
                    let k = (j + 1) as f64;
                    centres[j].0 += 0.5 * k;
                    centres[j].1 += 0.25 * k;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    let mut factor: f64 = 1.0;
    for i in 0..n {
        for j in i + 1..n {
            let need = radii[i] + radii[j] + GROUP_GAP;
            let d = dist(centres[i].0 - centres[j].0, centres[i].1 - centres[j].1);
            if d < need {
                factor = factor.max(need / d);
            }
        }
    }
    if factor > 1.0 {
        let (mut sx, mut sy) = (0.0, 0.0);
        for c in centres.iter() {
            sx += c.0;
            sy += c.1;
        }
        let (mx, my) = (sx / n as f64, sy / n as f64);
        for c in centres.iter_mut() {
            c.0 = mx + (c.0 - mx) * factor;
            c.1 = my + (c.1 - my) * factor;
        }
    }
}

/// Euclidean length with one `sqrt` (not the library's length function, whose accuracy is
/// platform-defined; R4).
fn dist(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

/// The disc of a group: centroid of its members and a radius covering their dots, at least
/// 10, plus 6 (prototype).
fn disc(members: &[usize], x: &[f64], y: &[f64], drad: &[f64]) -> (f64, f64, f64) {
    let (mut sx, mut sy) = (0.0, 0.0);
    for &i in members {
        sx += x[i];
        sy += y[i];
    }
    let n = members.len() as f64;
    let (cx, cy) = (sx / n, sy / n);
    let r = members
        .iter()
        .map(|&i| dist(x[i] - cx, y[i] - cy) + drad[i])
        .fold(10.0, f64::max)
        + 6.0;
    (cx, cy, r)
}

/// Round to 0.1, half away from zero; never `-0.0`.
fn round1(v: f64) -> f64 {
    let r = (v * 10.0).round() / 10.0;
    if r == 0.0 { 0.0 } else { r }
}

/// Round up to 0.1; never `-0.0`.
fn ceil1(v: f64) -> f64 {
    let r = (v * 10.0).ceil() / 10.0;
    if r == 0.0 { 0.0 } else { r }
}

/// The unit vectors of the sunflower spiral, `angle = i · 2.399963`, by repeated rotation.
struct Spiral {
    ux: Vec<f64>,
    uy: Vec<f64>,
}

impl Spiral {
    fn new(n: usize) -> Spiral {
        let (mut ux, mut uy) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let (mut c, mut s) = (1.0, 0.0);
        for _ in 0..n {
            ux.push(c);
            uy.push(s);
            (c, s) = (c * ROT_C - s * ROT_S, c * ROT_S + s * ROT_C);
        }
        Spiral { ux, uy }
    }
}

/// Positions and velocities of one simulation.
struct Sim {
    x: Vec<f64>,
    y: Vec<f64>,
    vx: Vec<f64>,
    vy: Vec<f64>,
}

impl Sim {
    fn new(n: usize) -> Sim {
        Sim {
            x: vec![0.0; n],
            y: vec![0.0; n],
            vx: vec![0.0; n],
            vy: vec![0.0; n],
        }
    }

    fn len(&self) -> usize {
        self.x.len()
    }

    /// `ticks` ticks of d3's `simulation.tick()`, alpha starting at 1.
    fn run(&mut self, ticks: u32, mut forces: impl FnMut(&mut Sim, f64)) {
        let mut alpha = 1.0;
        for _ in 0..ticks {
            alpha *= ALPHA_KEEP;
            forces(self, alpha);
            for i in 0..self.len() {
                self.vx[i] *= VELOCITY_KEEP;
                self.x[i] += self.vx[i];
                self.vy[i] *= VELOCITY_KEEP;
                self.y[i] += self.vy[i];
            }
            crate::work::step(self.len());
        }
    }
}

/// d3's `forceLink` with per-link distance and strength, one iteration.
struct Links {
    /// (source, target, distance, strength, bias).
    links: Vec<(usize, usize, f64, f64, f64)>,
}

impl Links {
    fn new(n: usize, links: impl Iterator<Item = (usize, usize, f64, f64)>) -> Links {
        let links: Vec<(usize, usize, f64, f64)> = links.collect();
        let mut count = vec![0u32; n];
        for &(s, t, _, _) in &links {
            count[s] += 1;
            count[t] += 1;
        }
        Links {
            links: links
                .into_iter()
                .map(|(s, t, d, k)| {
                    let bias = count[s] as f64 / (count[s] + count[t]) as f64;
                    (s, t, d, k, bias)
                })
                .collect(),
        }
    }

    fn apply(&self, sim: &mut Sim, alpha: f64) {
        for &(s, t, distance, strength, bias) in &self.links {
            let mut x = sim.x[t] + sim.vx[t] - sim.x[s] - sim.vx[s];
            if x == 0.0 {
                x = JIGGLE;
            }
            let mut y = sim.y[t] + sim.vy[t] - sim.y[s] - sim.vy[s];
            if y == 0.0 {
                y = JIGGLE;
            }
            let l = dist(x, y);
            let l = (l - distance) / l * alpha * strength;
            let (x, y) = (x * l, y * l);
            sim.vx[t] -= x * bias;
            sim.vy[t] -= y * bias;
            sim.vx[s] += x * (1.0 - bias);
            sim.vy[s] += y * (1.0 - bias);
        }
        crate::work::step(self.links.len());
    }
}

/// d3's `forceX`/`forceY` towards per-node targets.
fn center(sim: &mut Sim, tx: &[f64], ty: &[f64], strength: f64, alpha: f64) {
    for i in 0..sim.len() {
        sim.vx[i] += (tx[i] - sim.x[i]) * strength * alpha;
        sim.vy[i] += (ty[i] - sim.y[i]) * strength * alpha;
    }
}

/// d3's `forceCollide` with a uniform grid instead of the quadtree: each node `i` meets every
/// node `j > i` in its own and the 8 neighbouring cells, in fixed order. Cells are at least
/// twice the largest radius, so every overlapping pair (by the positions the grid was built
/// from) shares or neighbours a cell.
fn collide_grid(sim: &mut Sim, radii: &[f64], iterations: u32) {
    let n = sim.len();
    if n < 2 {
        return;
    }
    let r_max = radii.iter().copied().fold(0.0, f64::max);
    let mut px = vec![0.0; n];
    let mut py = vec![0.0; n];
    let mut cell_of = vec![0usize; n];
    let mut start: Vec<usize> = Vec::new();
    let mut entries = vec![0usize; n];
    for _ in 0..iterations {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for i in 0..n {
            px[i] = sim.x[i] + sim.vx[i];
            py[i] = sim.y[i] + sim.vy[i];
            x0 = x0.min(px[i]);
            y0 = y0.min(py[i]);
            x1 = x1.max(px[i]);
            y1 = y1.max(py[i]);
        }
        // At least 2·r_max; larger when the points are spread thinly, so the grid has about n
        // cells at most.
        let side = ((n as f64).sqrt()).ceil();
        let cell = (2.0 * r_max).max((x1 - x0).max(y1 - y0) / side).max(1.0);
        let cols = ((x1 - x0) / cell) as usize + 1;
        let rows = ((y1 - y0) / cell) as usize + 1;
        // Counting sort of the nodes into cells (CSR), index order inside a cell.
        start.clear();
        start.resize(cols * rows + 1, 0);
        for i in 0..n {
            let c = ((py[i] - y0) / cell) as usize * cols + ((px[i] - x0) / cell) as usize;
            cell_of[i] = c;
            start[c + 1] += 1;
        }
        for c in 0..cols * rows {
            start[c + 1] += start[c];
        }
        let mut fill = start.clone();
        for i in 0..n {
            entries[fill[cell_of[i]]] = i;
            fill[cell_of[i]] += 1;
        }
        for i in 0..n {
            let ri = radii[i];
            let ri2 = ri * ri;
            let xi = sim.x[i] + sim.vx[i];
            let yi = sim.y[i] + sim.vy[i];
            let (ci, cj) = (cell_of[i] / cols, cell_of[i] % cols);
            for row in ci.saturating_sub(1)..=(ci + 1).min(rows - 1) {
                for col in cj.saturating_sub(1)..=(cj + 1).min(cols - 1) {
                    let c = row * cols + col;
                    for &j in &entries[start[c]..start[c + 1]] {
                        crate::work::step(1);
                        if j <= i {
                            continue;
                        }
                        let rj = radii[j];
                        let r = ri + rj;
                        let mut x = xi - sim.x[j] - sim.vx[j];
                        let mut y = yi - sim.y[j] - sim.vy[j];
                        let mut l = x * x + y * y;
                        if l < r * r {
                            if x == 0.0 {
                                x = JIGGLE;
                                l += x * x;
                            }
                            if y == 0.0 {
                                y = JIGGLE;
                                l += y * y;
                            }
                            let d = l.sqrt();
                            let k = (r - d) / d;
                            x *= k;
                            y *= k;
                            let rj2 = rj * rj;
                            let share = rj2 / (ri2 + rj2);
                            sim.vx[i] += x * share;
                            sim.vy[i] += y * share;
                            sim.vx[j] -= x * (1.0 - share);
                            sim.vy[j] -= y * (1.0 - share);
                        }
                    }
                }
            }
        }
    }
}

/// A Barnes–Hut quadtree over the positions of one tick (d3's `forceManyBody`), rebuilt every
/// tick into reused buffers.
#[derive(Default)]
struct Quadtree {
    nodes: Vec<QNode>,
    /// Point indices; a leaf owns `points[start..end]`.
    points: Vec<usize>,
    scratch: Vec<usize>,
}

#[derive(Clone, Copy)]
struct QNode {
    /// Side length of the node's square.
    w: f64,
    /// Strength-weighted centre and total strength.
    cx: f64,
    cy: f64,
    value: f64,
    /// Children (`usize::MAX` = none); all none for a leaf.
    children: [usize; 4],
    leaf: bool,
    start: usize,
    end: usize,
}

const NONE: usize = usize::MAX;

impl Quadtree {
    /// Add d3's many-body force with uniform `strength` (negative: repulsion) and a squared
    /// distance cut-off to every node's velocity.
    fn many_body(&mut self, sim: &mut Sim, strength: f64, dist_max2: f64, alpha: f64) {
        let n = sim.len();
        if n < 2 {
            return;
        }
        self.build(&sim.x, &sim.y, strength);
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..n {
            let (xi, yi) = (sim.x[i], sim.y[i]);
            let (mut fx, mut fy) = (0.0, 0.0);
            stack.clear();
            stack.push(0);
            while let Some(q) = stack.pop() {
                crate::work::step(1);
                let node = &self.nodes[q];
                if node.value == 0.0 {
                    continue;
                }
                let mut x = node.cx - xi;
                let mut y = node.cy - yi;
                let mut l = x * x + y * y;
                if node.w * node.w < THETA2 * l {
                    // Far enough: the node acts as one body.
                    if l < dist_max2 {
                        if x == 0.0 {
                            x = JIGGLE;
                            l += x * x;
                        }
                        if y == 0.0 {
                            y = JIGGLE;
                            l += y * y;
                        }
                        if l < 1.0 {
                            l = l.sqrt();
                        }
                        fx += x * node.value * alpha / l;
                        fy += y * node.value * alpha / l;
                    }
                    continue;
                }
                if !node.leaf {
                    // Visit children 0, 1, 2, 3 in that order.
                    for &c in node.children.iter().rev() {
                        if c != NONE {
                            stack.push(c);
                        }
                    }
                    continue;
                }
                for &j in &self.points[node.start..node.end] {
                    if j == i {
                        continue;
                    }
                    let mut x = sim.x[j] - xi;
                    let mut y = sim.y[j] - yi;
                    let mut l = x * x + y * y;
                    if l >= dist_max2 {
                        continue;
                    }
                    // Coincident points push each other apart in opposite directions.
                    let sign = if i < j { 1.0 } else { -1.0 };
                    if x == 0.0 {
                        x = sign * JIGGLE;
                        l += x * x;
                    }
                    if y == 0.0 {
                        y = sign * JIGGLE;
                        l += y * y;
                    }
                    if l < 1.0 {
                        l = l.sqrt();
                    }
                    let w = strength * alpha / l;
                    fx += x * w;
                    fy += y * w;
                }
            }
            sim.vx[i] += fx;
            sim.vy[i] += fy;
        }
    }

    fn build(&mut self, x: &[f64], y: &[f64], strength: f64) {
        let n = x.len();
        self.nodes.clear();
        self.points.clear();
        self.points.extend(0..n);
        self.scratch.resize(n, 0);
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for i in 0..n {
            x0 = x0.min(x[i]);
            y0 = y0.min(y[i]);
            x1 = x1.max(x[i]);
            y1 = y1.max(y[i]);
        }
        let w = (x1 - x0).max(y1 - y0);
        let w = if w > 0.0 { w } else { 1.0 };
        self.node(x, y, strength, 0, n, x0, y0, w, 0);
    }

    /// Build the node for `points[start..end]` in the square at (`x0`, `y0`) of side `w`;
    /// returns its index. Points are partitioned stably into quadrants
    /// `(y ≥ ym) · 2 + (x ≥ xm)` as d3.
    #[allow(clippy::too_many_arguments)]
    fn node(
        &mut self,
        x: &[f64],
        y: &[f64],
        strength: f64,
        start: usize,
        end: usize,
        x0: f64,
        y0: f64,
        w: f64,
        depth: u32,
    ) -> usize {
        let id = self.nodes.len();
        self.nodes.push(QNode {
            w,
            cx: 0.0,
            cy: 0.0,
            value: 0.0,
            children: [NONE; 4],
            leaf: true,
            start,
            end,
        });
        let first = self.points[start];
        let coincident = self.points[start..end]
            .iter()
            .all(|&p| x[p] == x[first] && y[p] == y[first]);
        if end - start == 1 || coincident || depth >= MAX_DEPTH {
            let (mut sx, mut sy) = (0.0, 0.0);
            for &p in &self.points[start..end] {
                sx += x[p];
                sy += y[p];
            }
            let k = (end - start) as f64;
            let node = &mut self.nodes[id];
            node.cx = sx / k;
            node.cy = sy / k;
            node.value = strength * k;
            return id;
        }
        self.nodes[id].leaf = false;
        let h = w / 2.0;
        let (xm, ym) = (x0 + h, y0 + h);
        let quadrant = |p: usize| (usize::from(y[p] >= ym) << 1) | usize::from(x[p] >= xm);
        let mut bounds = [start; 5];
        for &p in &self.points[start..end] {
            bounds[quadrant(p) + 1] += 1;
        }
        for q in 0..4 {
            bounds[q + 1] += bounds[q] - start;
        }
        let mut fill = [bounds[0], bounds[1], bounds[2], bounds[3]];
        for k in start..end {
            let p = self.points[k];
            let q = quadrant(p);
            self.scratch[fill[q]] = p;
            fill[q] += 1;
        }
        self.points[start..end].copy_from_slice(&self.scratch[start..end]);
        let (mut value, mut weight, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
        for q in 0..4 {
            if bounds[q] == bounds[q + 1] {
                continue;
            }
            let (qx, qy) = (
                if q & 1 == 1 { xm } else { x0 },
                if q & 2 == 2 { ym } else { y0 },
            );
            let c = self.node(
                x,
                y,
                strength,
                bounds[q],
                bounds[q + 1],
                qx,
                qy,
                h,
                depth + 1,
            );
            self.nodes[id].children[q] = c;
            let child = self.nodes[c];
            let a = child.value.abs();
            value += child.value;
            weight += a;
            sx += a * child.cx;
            sy += a * child.cy;
        }
        let node = &mut self.nodes[id];
        node.value = value;
        if weight > 0.0 {
            node.cx = sx / weight;
            node.cy = sy / weight;
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_constants_are_one_spiral_step() {
        // A unit vector to the last bits, and the 2nd vector is the rotation itself.
        assert!((ROT_C * ROT_C + ROT_S * ROT_S - 1.0).abs() < 1e-15);
        let s = Spiral::new(3);
        assert_eq!((s.ux[0], s.uy[0]), (1.0, 0.0));
        assert_eq!((s.ux[1], s.uy[1]), (ROT_C, ROT_S));
    }

    #[test]
    fn rounding_never_writes_negative_zero() {
        assert_eq!(round1(-0.04).to_bits(), 0.0f64.to_bits());
        assert_eq!(round1(0.05), 0.1);
        assert_eq!(round1(-0.05), -0.1);
        assert_eq!(ceil1(10.01), 10.1);
    }

    #[test]
    fn separate_scales_out_and_splits_coincident_centres() {
        let mut c = vec![(0.0, 0.0), (0.0, 0.0), (5.0, 0.0)];
        let r = [10.0, 10.0, 10.0];
        separate(&mut c, &r);
        for i in 0..3 {
            for j in i + 1..3 {
                let d = dist(c[i].0 - c[j].0, c[i].1 - c[j].1);
                assert!(d >= r[i] + r[j] + GROUP_GAP - 1e-9, "{i} {j} {d}");
            }
        }
        // Already apart: untouched.
        let mut c = vec![(0.0, 0.0), (100.0, 0.0)];
        separate(&mut c, &[10.0, 10.0]);
        assert_eq!(c, vec![(0.0, 0.0), (100.0, 0.0)]);
    }

    #[test]
    fn empty_and_single_inputs() {
        assert_eq!(layout(&LayoutInput::default()), Layout::default());
        let one = LayoutInput {
            groups: 1,
            docs: vec![LayoutDoc {
                group: 0,
                incoming: 0,
            }],
            links: vec![],
            group_links: vec![],
        };
        let l = layout(&one);
        assert_eq!(l.groups.len(), 1);
        // Radius max(10, 0 + 2) + 6 = 16, plus 0.5 of slack; the dot at the centre.
        assert_eq!(l.docs[0].r, 2.0);
        assert_eq!(l.groups[0].r, 16.5);
        assert_eq!((l.docs[0].x, l.docs[0].y), (l.groups[0].x, l.groups[0].y));
    }

    /// Many coincident documents (a group with more than 200 members repeats spiral offsets)
    /// end up apart and inside their circle.
    #[test]
    fn large_group_is_finite_and_contained() {
        let docs: Vec<LayoutDoc> = (0..450)
            .map(|i| LayoutDoc {
                group: (i % 2) as u32,
                incoming: (i % 7) as u32,
            })
            .collect();
        let links: Vec<LayoutLink> = (0..449)
            .map(|i| LayoutLink {
                s: i,
                t: i + 1,
                hard: i % 3 == 0,
            })
            .collect();
        let gl = super::super::group_links(&docs, &links);
        let l = layout(&LayoutInput {
            groups: 2,
            docs: docs.clone(),
            links,
            group_links: gl,
        });
        let (a, b) = (l.groups[0], l.groups[1]);
        assert!(dist(a.x - b.x, a.y - b.y) >= a.r + b.r);
        for (i, d) in l.docs.iter().enumerate() {
            assert!(d.x.is_finite() && d.y.is_finite());
            let g = l.groups[docs[i].group as usize];
            assert!(dist(d.x - g.x, d.y - g.y) + d.r <= g.r, "{i}");
        }
    }
}
