//! Graf mesh (posisi di-weld) + Dijkstra geodesik di permukaan.
use crate::math::*;
use crate::mesh::Mesh;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

pub struct Graph {
    pub weld: Vec<u32>,
    pub upos: Vec<V3>,
    start: Vec<usize>,
    nbr: Vec<u32>,
}

#[derive(PartialEq)]
struct St(f32, u32);
impl Eq for St {}
impl PartialOrd for St { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for St { fn cmp(&self, o: &Self) -> Ordering { o.0.partial_cmp(&self.0).unwrap_or(Ordering::Equal) } }

pub const INF: f32 = f32::INFINITY;

impl Graph {
    pub fn build(mesh: &Mesh) -> Graph {
        let (mn, mx) = mesh.bounds();
        let h = (mx[1] - mn[1]).max(1e-9);
        let q = (h * 1e-5).max(1e-9);
        let mut wmap: HashMap<[i64; 3], u32> = HashMap::new();
        let mut weld = Vec::with_capacity(mesh.positions.len());
        let mut upos: Vec<V3> = Vec::new();
        for p in &mesh.positions {
            let k = [(p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64];
            let id = *wmap.entry(k).or_insert_with(|| { upos.push(*p); (upos.len() - 1) as u32 });
            weld.push(id);
        }
        let nu = upos.len();
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for t in mesh.indices.chunks_exact(3) {
            for e in 0..3 {
                let (a, b) = (weld[t[e] as usize], weld[t[(e + 1) % 3] as usize]);
                if a != b { edges.push((a.min(b), a.max(b))); }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        let mut deg = vec![0usize; nu + 1];
        for &(a, b) in &edges { deg[a as usize] += 1; deg[b as usize] += 1; }
        let mut start = vec![0usize; nu + 1];
        for i in 0..nu { start[i + 1] = start[i] + deg[i]; }
        let mut fill = start.clone();
        let mut nbr = vec![0u32; start[nu]];
        for &(a, b) in &edges {
            nbr[fill[a as usize]] = b; fill[a as usize] += 1;
            nbr[fill[b as usize]] = a; fill[b as usize] += 1;
        }
        Graph { weld, upos, start, nbr }
    }

    pub fn n(&self) -> usize { self.upos.len() }
    pub fn neighbors(&self, v: usize) -> &[u32] { &self.nbr[self.start[v]..self.start[v + 1]] }

    pub fn nearest(&self, p: V3) -> u32 {
        let mut best = (f32::MAX, 0u32);
        for (i, q) in self.upos.iter().enumerate() {
            let d = sub(*q, p);
            let d2 = dot(d, d);
            if d2 < best.0 { best = (d2, i as u32); }
        }
        best.1
    }

    /// Jarak geodesik dari himpunan seed; INF bila tidak terjangkau / melewati cutoff.
    pub fn dijkstra(&self, seeds: &[u32], cutoff: f32, mut prev: Option<&mut Vec<u32>>) -> Vec<f32> {
        let mut dist = vec![INF; self.n()];
        if let Some(p) = prev.as_deref_mut() { p.clear(); p.resize(self.n(), u32::MAX); }
        let mut heap = BinaryHeap::new();
        for &s in seeds { dist[s as usize] = 0.0; heap.push(St(0.0, s)); }
        while let Some(St(d, u)) = heap.pop() {
            if d > dist[u as usize] { continue; }
            for &v in self.neighbors(u as usize) {
                let nd = d + dist3(self.upos[u as usize], self.upos[v as usize]);
                if nd < dist[v as usize] && nd <= cutoff {
                    dist[v as usize] = nd;
                    if let Some(p) = prev.as_deref_mut() { p[v as usize] = u; }
                    heap.push(St(nd, v));
                }
            }
        }
        dist
    }

    /// Jalur terpendek di permukaan a -> b (kosong bila beda komponen).
    pub fn path(&self, a: u32, b: u32) -> Vec<u32> {
        let mut prev = Vec::new();
        let d = self.dijkstra(&[a], INF, Some(&mut prev));
        if d[b as usize] == INF { return vec![]; }
        let mut out = vec![b];
        let mut c = b;
        while c != a { c = prev[c as usize]; out.push(c); }
        out.reverse();
        out
    }

    /// Vertex dalam radius geodesik r dari v.
    pub fn ball(&self, v: u32, r: f32) -> Vec<u32> {
        let d = self.dijkstra(&[v], r, None);
        d.iter().enumerate().filter(|(_, x)| **x <= r).map(|(i, _)| i as u32).collect()
    }
}

#[inline] fn dist3(a: V3, b: V3) -> f32 { dist(a, b) }

/// Titik di tengah anggota badan antara a dan b. Memakai "pita" permukaan di sekitar semua jalur
/// terpendek (stabil terhadap tie), lalu memusatkan titik di penampang anggota badan.
pub fn limb_mid(g: &Graph, a: V3, b: V3, frac: f32, ball_r: f32) -> V3 {
    let fallback = lerp(a, b, frac);
    let (va, vb) = (g.nearest(a), g.nearest(b));
    let ds = g.dijkstra(&[va], INF, None);
    let dtot = ds[vb as usize];
    if dtot == INF || dtot <= 0.0 { return fallback; }
    let dw = g.dijkstra(&[vb], INF, None);
    let ab = dist(a, b);
    // pita: titik yang hampir berada di jalur terpendek
    let abv = sub(b, a);
    let ab2 = dot(abv, abv).max(1e-12);
    let band: Vec<(usize, f32)> = (0..g.n())
        .filter(|&v| ds[v] + dw[v] <= dtot * 1.12 && ds[v] + dw[v] > 0.0)
        .map(|v| (v, dot(sub(g.upos[v], a), abv) / ab2)).collect();
    if band.is_empty() { return fallback; }
    let dev = |v: usize| seg_dist(g.upos[v], a, b);
    let dmax = band.iter().filter(|(_, f)| *f > 0.2 && *f < 0.85).map(|(v, _)| dev(*v)).fold(0.0f32, f32::max);
    let sel: Vec<usize> = if dmax > 0.15 * ab {
        band.iter().filter(|(v, f)| *f > 0.2 && *f < 0.85 && dev(*v) >= 0.9 * dmax).map(|(v, _)| *v).collect()
    } else {
        band.iter().filter(|(_, f)| (*f - frac).abs() < 0.03).map(|(v, _)| *v).collect()
    };
    if sel.is_empty() { return fallback; }
    let mut s = [0.0f32; 3];
    for &v in &sel { s = add(s, g.upos[v]); }
    let c0 = mul(s, 1.0 / sel.len() as f32);
    let ball = g.ball(g.nearest(c0), ball_r);
    if ball.is_empty() { return fallback; }
    let mut s2 = [0.0f32; 3];
    for &v in &ball { s2 = add(s2, g.upos[v as usize]); }
    let c = mul(s2, 1.0 / ball.len() as f32);
    if seg_dist(c, a, b) > 0.6 * ab { fallback } else { c }
}
