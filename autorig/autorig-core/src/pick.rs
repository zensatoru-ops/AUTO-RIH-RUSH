//! Ray-mesh picking untuk menempatkan marker.
use crate::math::*;
use crate::mesh::Mesh;

pub fn ray_tri(o: V3, d: V3, a: V3, b: V3, c: V3) -> Option<f32> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 { return None; }
    let inv = 1.0 / det;
    let t0 = sub(o, a);
    let u = dot(t0, p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = cross(t0, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 { return None; }
    let t = dot(e2, q) * inv;
    Some(t)
}

/// Semua jarak t perpotongan ray (terurut, duplikat di tepi digabung).
pub fn ray_hits(mesh: &Mesh, o: V3, d: V3) -> Vec<f32> {
    let mut ts: Vec<f32> = Vec::new();
    for t in mesh.indices.chunks_exact(3) {
        if let Some(x) = ray_tri(o, d, mesh.positions[t[0] as usize], mesh.positions[t[1] as usize], mesh.positions[t[2] as usize]) {
            if x > 0.0 { ts.push(x); }
        }
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (mn, mx) = mesh.bounds();
    let eps = len(sub(mx, mn)) * 1e-5;
    ts.dedup_by(|b, a| (*b - *a).abs() < eps);
    ts
}

/// Titik permukaan pertama yang terkena.
pub fn pick_surface(mesh: &Mesh, o: V3, d: V3) -> Option<V3> {
    ray_hits(mesh, o, d).first().map(|t| add(o, mul(d, *t)))
}

/// Titik di dalam badan: tengah antara permukaan masuk dan keluar.
pub fn pick_inside(mesh: &Mesh, o: V3, d: V3) -> Option<V3> {
    let h = ray_hits(mesh, o, d);
    match h.len() {
        0 => None,
        1 => Some(add(o, mul(d, h[0]))),
        _ => Some(add(o, mul(d, (h[0] + h[1]) * 0.5))),
    }
}

/// Grid seragam untuk uji "garis bebas hambatan" (visibility) dengan cepat.
pub struct Accel { mn: V3, cell: f32, dim: [usize; 3], cells: Vec<Vec<u32>> }

impl Accel {
    pub fn build(mesh: &Mesh) -> Accel {
        let (mn, mx) = mesh.bounds();
        let ext = sub(mx, mn);
        let cell = (ext[0].max(ext[1]).max(ext[2]) / 48.0).max(1e-6);
        let dim = [(ext[0] / cell) as usize + 1, (ext[1] / cell) as usize + 1, (ext[2] / cell) as usize + 1];
        let mut cells = vec![Vec::new(); dim[0] * dim[1] * dim[2]];
        for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
            let ps = [mesh.positions[t[0] as usize], mesh.positions[t[1] as usize], mesh.positions[t[2] as usize]];
            let mut lo = [usize::MAX; 3];
            let mut hi = [0usize; 3];
            let eps = cell * 1e-3; // segitiga tepat di batas sel harus masuk kedua sel
            for p in &ps { for k in 0..3 {
                let c0 = (((p[k] - eps - mn[k]) / cell).max(0.0) as usize).min(dim[k] - 1);
                let c1 = (((p[k] + eps - mn[k]) / cell).max(0.0) as usize).min(dim[k] - 1);
                lo[k] = lo[k].min(c0); hi[k] = hi[k].max(c1);
            } }
            for i in lo[0]..=hi[0] { for j in lo[1]..=hi[1] { for k in lo[2]..=hi[2] {
                cells[(i * dim[1] + j) * dim[2] + k].push(ti as u32);
            } } }
        }
        Accel { mn, cell, dim, cells }
    }

    /// True bila segmen a-b memotong permukaan (di luar `skip` dari kedua ujung).
    pub fn blocked(&self, mesh: &Mesh, a: V3, b: V3, skip: f32, seen: &mut Vec<u32>, stamp: u32) -> bool {
        if seen.len() < mesh.indices.len() / 3 { seen.resize(mesh.indices.len() / 3, 0); }
        let d = sub(b, a);
        let l = len(d);
        if l <= 2.0 * skip { return false; }
        let dir = mul(d, 1.0 / l);
        let step = self.cell * 0.5;
        let n = (l / step).ceil() as usize;
        let mut last = usize::MAX;
        for i in 0..=n {
            let p = add(a, mul(dir, (i as f32 * step).min(l)));
            let c = [0, 1, 2].map(|k| (((p[k] - self.mn[k]) / self.cell).max(0.0) as usize).min(self.dim[k] - 1));
            let idx = (c[0] * self.dim[1] + c[1]) * self.dim[2] + c[2];
            if idx == last { continue; }
            last = idx;
            for &ti in &self.cells[idx] {
                if seen[ti as usize] == stamp { continue; }
                seen[ti as usize] = stamp;
                let t = &mesh.indices[ti as usize * 3..ti as usize * 3 + 3];
                if let Some(x) = ray_tri(a, dir, mesh.positions[t[0] as usize], mesh.positions[t[1] as usize], mesh.positions[t[2] as usize]) {
                    if x > skip && x < l - skip { return true; }
                }
            }
        }
        false
    }
}
