//! Skinning otomatis pose-independen: jarak efektif = max(Euclid, 0.7 * geodesik permukaan).
//! Bagian tubuh yang bersentuhan tapi tidak tersambung (lengan menempel badan) tidak saling mempengaruhi.
use crate::graph::{Graph, INF};
use crate::math::*;
use crate::mesh::Mesh;
use crate::pick::Accel;
use crate::skeleton::Bone;

pub type VW = [(u16, f32); 4];

#[derive(Clone, Debug)]
pub struct SkinParams { pub sharpness: f32, pub smooth_iters: usize, pub smooth_alpha: f32 }
impl Default for SkinParams { fn default() -> Self { SkinParams { sharpness: 3.0, smooth_iters: 6, smooth_alpha: 0.5 } } }

pub fn compute(mesh: &Mesh, g: &Graph, bones: &[Bone], prm: &SkinParams) -> Vec<VW> {
    let (mn, mx) = mesh.bounds();
    let h = mx[1] - mn[1];
    let nu = g.n();
    let nb = bones.len();
    let cutoff = 0.45 * h;
    let scale = 20000.0 / h; // kuantisasi u16
    let deform: Vec<usize> = (0..nb).filter(|&i| bones[i].deform).collect();

    // Pass A: per bone -> jarak Euclid (e) dan jarak berbasis geodesik (dg), terkuantisasi u16
    let mut eq: Vec<Vec<u16>> = Vec::with_capacity(deform.len());
    let mut gq: Vec<Vec<u16>> = Vec::with_capacity(deform.len());
    for &bi in &deform {
        let bn = &bones[bi];
        let e: Vec<f32> = g.upos.iter().map(|p| seg_dist(*p, bn.head, bn.tail)).collect();
        let dmin = e.iter().cloned().fold(f32::MAX, f32::min);
        let rs = (0.02 * h).max(1.25 * dmin);
        let seeds: Vec<u32> = e.iter().enumerate().filter(|(_, d)| **d <= rs).map(|(i, _)| i as u32).collect();
        let geo = g.dijkstra(&seeds, cutoff, None);
        let mut qg = Vec::with_capacity(nu);
        let mut qe = Vec::with_capacity(nu);
        for v in 0..nu {
            let gv = if geo[v] == INF { cutoff + e[v] } else { geo[v] };
            qg.push((e[v].max(0.9 * gv) * 2.2 * scale).min(65535.0) as u16);
            qe.push((e[v] * scale).min(65535.0) as u16);
        }
        eq.push(qe);
        gq.push(qg);
    }

    // Pass B: bone yang "terlihat" dari vertex (garis tidak menembus permukaan lain) memakai jarak Euclid,
    // sisanya jarak geodesik (menolak lengan yang menempel badan, dsb.)
    let acc_grid = Accel::build(mesh);
    let mut seen: Vec<u32> = Vec::new();
    let mut stamp = 0u32;
    let skip = 0.006 * h;
    let mut dfin: Vec<Vec<f32>> = Vec::with_capacity(nu);
    let mut dmin_v = vec![f32::MAX; nu];
    for v in 0..nu {
        let mut order: Vec<usize> = (0..deform.len()).collect();
        order.sort_by_key(|&k| eq[k][v]);
        let mut row: Vec<f32> = (0..deform.len()).map(|k| gq[k][v] as f32 / scale).collect();
        let mut any_visible = false;
        for &k in order.iter().take(8) {
            let bn = &bones[deform[k]];
            let ab = sub(bn.tail, bn.head);
            let l2 = dot(ab, ab);
            let t = if l2 < 1e-12 { 0.0 } else { (dot(sub(g.upos[v], bn.head), ab) / l2).clamp(0.0, 1.0) };
            let cp = add(bn.head, mul(ab, t));
            stamp = stamp.wrapping_add(1);
            if !acc_grid.blocked(mesh, g.upos[v], cp, skip, &mut seen, stamp) {
                row[k] = eq[k][v] as f32 / scale;
                any_visible = true;
            }
        }
        if !any_visible { for &k in order.iter().take(8) { row[k] = eq[k][v] as f32 / scale; } }
        dmin_v[v] = row.iter().cloned().fold(f32::MAX, f32::min);
        dfin.push(row);
    }

    let eps = 0.004 * h;
    let mut w: Vec<Vec<(u16, f32)>> = Vec::with_capacity(nu);
    for v in 0..nu {
        let dm = dmin_v[v];
        let mut cand: Vec<(u16, f32)> = Vec::new();
        for (k, &bi) in deform.iter().enumerate() {
            let d = dfin[v][k];
            if d < dm * 3.0 + eps { cand.push((bi as u16, ((dm + eps) / (d + eps)).powf(prm.sharpness))); }
        }
        let s: f32 = cand.iter().map(|x| x.1).sum();
        for x in &mut cand { x.1 /= s; }
        w.push(cand);
    }

    // Smoothing graf
    let mut acc = vec![0.0f32; nb];
    for _ in 0..prm.smooth_iters {
        let mut next: Vec<Vec<(u16, f32)>> = Vec::with_capacity(nu);
        for v in 0..nu {
            let ns = g.neighbors(v);
            if ns.is_empty() { next.push(w[v].clone()); continue; }
            let a = prm.smooth_alpha;
            let mut touched: Vec<u16> = Vec::new();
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
    g.weld.iter().map(|&u| fin[u as usize]).collect()
}
