//! Skinning otomatis: jarak-ke-segmen + gating anatomi + smoothing graf mesh.
use crate::analysis::Landmarks;
use crate::math::*;
use crate::mesh::Mesh;
use crate::skeleton::{Bone, Class};
use std::collections::HashMap;

pub type VW = [(u16, f32); 4];

pub struct SkinParams { pub sharpness: f32, pub smooth_iters: usize, pub smooth_alpha: f32 }
impl Default for SkinParams { fn default() -> Self { SkinParams { sharpness: 3.0, smooth_iters: 8, smooth_alpha: 0.5 } } }

pub fn compute(mesh: &Mesh, bones: &[Bone], lm: &Landmarks, prm: &SkinParams) -> Vec<VW> {
    let h = lm.height;
    let nb = bones.len();
    // Weld posisi identik (seam UV) agar bobot kontinu
    let q = (h * 1e-5).max(1e-9);
    let mut wmap: HashMap<[i64; 3], u32> = HashMap::new();
    let mut weld: Vec<u32> = Vec::with_capacity(mesh.positions.len());
    let mut upos: Vec<V3> = Vec::new();
    for p in &mesh.positions {
        let k = [(p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64];
        let id = *wmap.entry(k).or_insert_with(|| { upos.push(*p); (upos.len() - 1) as u32 });
        weld.push(id);
    }
    let nu = upos.len();
    let hip_y = bones[0].head[1];
    let sh_half = bones.iter().find(|b| b.class == Class::Arm).map(|b| (b.head[0] - lm.cx).abs()).unwrap_or(0.1 * h);

    let allowed = |b: &Bone, p: V3| -> bool {
        let dx = (p[0] - lm.cx) * b.xsign as f32;
        match b.class {
            Class::Arm | Class::Hand | Class::Finger => dx > 0.7 * sh_half,
            Class::Leg | Class::Foot => dx > -0.02 * h && p[1] < hip_y + 0.08 * h,
            Class::Clavicle => dx > -0.02 * h,
            _ => true,
        }
    };

    let eps = 0.004 * h;
    let mut w: Vec<Vec<(u16, f32)>> = Vec::with_capacity(nu);
    for p in &upos {
        let mut ds: Vec<(u16, f32)> = Vec::new();
        for (i, b) in bones.iter().enumerate() {
            if allowed(b, *p) { ds.push((i as u16, seg_dist(*p, b.head, b.tail))); }
        }
        if ds.is_empty() { for (i, b) in bones.iter().enumerate() { ds.push((i as u16, seg_dist(*p, b.head, b.tail))); } }
        let dmin = ds.iter().map(|x| x.1).fold(f32::MAX, f32::min);
        let mut v: Vec<(u16, f32)> = ds.into_iter()
            .filter(|x| x.1 < dmin * 3.0 + eps)
            .map(|(i, d)| (i, ((dmin + eps) / (d + eps)).powf(prm.sharpness))).collect();
        let s: f32 = v.iter().map(|x| x.1).sum();
        for x in &mut v { x.1 /= s; }
        w.push(v);
    }

    // Adjacency antar posisi unik
    let mut edges: Vec<(u32, u32)> = Vec::new();
    for t in mesh.indices.chunks_exact(3) {
        for e in 0..3 {
            let (a, b) = (weld[t[e] as usize], weld[t[(e + 1) % 3] as usize]);
            if a != b { edges.push((a.min(b), a.max(b))); }
        }
    }
    edges.sort_unstable(); edges.dedup();
    let mut deg = vec![0u32; nu + 1];
    for &(a, b) in &edges { deg[a as usize] += 1; deg[b as usize] += 1; }
    let mut start = vec![0usize; nu + 1];
    for i in 0..nu { start[i + 1] = start[i] + deg[i] as usize; }
    let mut fill = start.clone();
    let mut nbr = vec![0u32; start[nu]];
    for &(a, b) in &edges {
        nbr[fill[a as usize]] = b; fill[a as usize] += 1;
        nbr[fill[b as usize]] = a; fill[b as usize] += 1;
    }

    let mut acc = vec![0.0f32; nb];
    for _ in 0..prm.smooth_iters {
        let mut next: Vec<Vec<(u16, f32)>> = Vec::with_capacity(nu);
        for v in 0..nu {
            let ns = &nbr[start[v]..start[v + 1]];
            if ns.is_empty() { next.push(w[v].clone()); continue; }
            let mut touched: Vec<u16> = Vec::new();
            let a = prm.smooth_alpha;
            for &(i, x) in &w[v] { if acc[i as usize] == 0.0 { touched.push(i); } acc[i as usize] += (1.0 - a) * x; }
            let k = a / ns.len() as f32;
            for &n in ns { for &(i, x) in &w[n as usize] { if acc[i as usize] == 0.0 { touched.push(i); } acc[i as usize] += k * x; } }
            let mut out: Vec<(u16, f32)> = touched.iter().map(|&i| (i, acc[i as usize])).collect();
            for &i in &touched { acc[i as usize] = 0.0; }
            out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            out.truncate(8);
            next.push(out);
        }
        w = next;
    }

    // Top-4 ternormalisasi per vertex asli
    let fin: Vec<VW> = w.iter().map(|v| {
        let mut s = v.clone();
        s.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let mut o = [(0u16, 0.0f32); 4];
        let mut tot = 0.0;
        for (k, x) in s.iter().take(4).enumerate() { o[k] = *x; tot += x.1; }
        if tot <= 0.0 { o[0] = (0, 1.0); tot = 1.0; }
        for x in &mut o { x.1 /= tot; }
        o
    }).collect();
    weld.iter().map(|&u| fin[u as usize]).collect()
}
