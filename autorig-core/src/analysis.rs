//! Deteksi landmark humanoid dari geometri (T-pose / A-pose, Y-up, lengan sepanjang X).
use crate::math::*;
use crate::mesh::Mesh;

pub struct Slices { pub y0: f32, pub dy: f32, pub pts: Vec<Vec<V3>> }

impl Slices {
    pub fn build(mesh: &Mesh, n: usize) -> Slices {
        let (mn, mx) = mesh.bounds();
        let dy = ((mx[1] - mn[1]) / n as f32).max(1e-9);
        let mut pts = vec![Vec::new(); n + 1];
        for t in mesh.indices.chunks_exact(3) {
            for e in 0..3 {
                let a = mesh.positions[t[e] as usize];
                let b = mesh.positions[t[(e + 1) % 3] as usize];
                if a[1] == b[1] { continue; }
                let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
                let k0 = (((lo - mn[1]) / dy).ceil() as i64).max(0);
                let k1 = (((hi - mn[1]) / dy).floor() as i64).min(n as i64);
                for k in k0..=k1 {
                    let y = mn[1] + k as f32 * dy;
                    let tt = (y - a[1]) / (b[1] - a[1]);
                    if (0.0..=1.0).contains(&tt) { pts[k as usize].push(lerp(a, b, tt)); }
                }
            }
        }
        Slices { y0: mn[1], dy, pts }
    }
    pub fn idx(&self, y: f32) -> usize { (((y - self.y0) / self.dy).round().max(0.0) as usize).min(self.pts.len() - 1) }
    pub fn at(&self, y: f32) -> &[V3] {
        let k = self.idx(y) as i64;
        for d in 0..4i64 {
            for s in [k - d, k + d] {
                if s >= 0 && (s as usize) < self.pts.len() && !self.pts[s as usize].is_empty() { return &self.pts[s as usize]; }
            }
        }
        &[]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Landmarks {
    pub ymin: f32, pub ymax: f32, pub height: f32,
    pub cx: f32,
    pub crotch_y: f32, pub crotch_found: bool,
    pub neck_y: f32,
    /// indeks 0 = sisi +X, 1 = sisi -X
    pub tip: [V3; 2],
    pub leg_x: [f32; 2], pub ankle_z: [f32; 2],
    pub heel_z: [f32; 2], pub toe_z: [f32; 2],
    /// +1 = karakter menghadap +Z
    pub facing: f32,
}

fn mean(v: &[f32]) -> Option<f32> { if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) } }

pub fn detect(mesh: &Mesh, sl: &Slices, facing_override: Option<f32>) -> Result<Landmarks, String> {
    if mesh.positions.is_empty() { return Err("Mesh kosong".into()); }
    let (mn, mx) = mesh.bounds();
    let h = mx[1] - mn[1];
    if h < 1e-6 { return Err("Tinggi mesh nol".into()); }
    let mut lm = Landmarks { ymin: mn[1], ymax: mx[1], height: h, ..Default::default() };

    // Pusat X dari area kaki
    let feet: Vec<f32> = mesh.positions.iter().filter(|p| p[1] < mn[1] + 0.1 * h).map(|p| p[0]).collect();
    lm.cx = if feet.is_empty() { (mn[0] + mx[0]) / 2.0 } else {
        (feet.iter().cloned().fold(f32::MAX, f32::min) + feet.iter().cloned().fold(f32::MIN, f32::max)) / 2.0 };
    let cx = lm.cx;

    // Leher: lebar minimum antara 0.80H..0.93H
    let k0 = sl.idx(mn[1] + 0.80 * h);
    let k1 = sl.idx(mn[1] + 0.93 * h);
    let width = |k: usize| -> Option<f32> {
        let p = &sl.pts[k];
        if p.len() < 3 { return None; }
        let (a, b) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        Some(b - a)
    };
    let best = (k0..=k1).filter_map(width).fold(f32::MAX, f32::min);
    // Tengah dataran minimum (leher berbentuk silinder punya banyak slice sama lebar)
    let ks: Vec<usize> = (k0..=k1).filter(|&k| width(k).map_or(false, |w| w <= best + 1e-4 * h)).collect();
    let best_y = if ks.is_empty() { mn[1] + 0.86 * h } else { sl.y0 + (ks[0] + ks[ks.len() - 1]) as f32 * 0.5 * sl.dy };
    lm.neck_y = best_y;

    // Selangkangan: celah di tengah dari 0.12H naik
    let gap = 0.012 * h;
    let split = |k: usize| -> bool {
        let p = &sl.pts[k];
        if p.is_empty() { return false; }
        let mut l = false; let mut r = false;
        for q in p {
            let d = q[0] - cx;
            if d.abs() < gap { return false; }
            if d > 0.0 { r = true } else { l = true }
        }
        l && r
    };
    let ks = sl.idx(mn[1] + 0.12 * h);
    let kmax = sl.idx(mn[1] + 0.65 * h);
    if split(ks) {
        let mut k = ks;
        while k + 1 <= kmax && split(k + 1) { k += 1; }
        lm.crotch_y = sl.y0 + k as f32 * sl.dy;
        lm.crotch_found = true;
    } else {
        lm.crotch_y = mn[1] + 0.47 * h;
    }

    // Ujung tangan
    for (i, sgn) in [1.0f32, -1.0].iter().enumerate() {
        let ext = mesh.positions.iter().filter(|p| p[1] > mn[1] + 0.3 * h).map(|p| p[0] * sgn).fold(f32::MIN, f32::max);
        let sel: Vec<&V3> = mesh.positions.iter().filter(|p| p[1] > mn[1] + 0.3 * h && p[0] * sgn > ext - 0.03 * h).collect();
        let n = sel.len().max(1) as f32;
        let s = sel.iter().fold([0.0f32; 3], |a, p| add(a, **p));
        lm.tip[i] = mul(s, 1.0 / n);
    }

    // Kaki
    let mut face_score = 0.0f32;
    for (i, sgn) in [1.0f32, -1.0].iter().enumerate() {
        let side = |p: &V3| (p[0] - cx) * sgn > 0.0;
        let thigh: Vec<&V3> = sl.pts.iter().enumerate()
            .filter(|(k, _)| { let y = sl.y0 + *k as f32 * sl.dy; y > mn[1] + 0.10 * h && y < mn[1] + 0.25 * h })
            .flat_map(|(_, v)| v.iter()).filter(|p| side(p)).collect();
        lm.leg_x[i] = mean(&thigh.iter().map(|p| p[0]).collect::<Vec<_>>()).unwrap_or(cx + sgn * 0.08 * h);
        let ank: Vec<f32> = sl.at(mn[1] + 0.12 * h).iter().filter(|p| side(p)).map(|p| p[2]).collect();
        let za = mean(&ank).unwrap_or(0.0);
        lm.ankle_z[i] = za;
        let foot: Vec<f32> = mesh.positions.iter().filter(|p| p[1] < mn[1] + 0.06 * h && side(p)).map(|p| p[2]).collect();
        let zmin = foot.iter().cloned().fold(f32::MAX, f32::min);
        let zmax = foot.iter().cloned().fold(f32::MIN, f32::max);
        if foot.is_empty() { lm.heel_z[i] = za; lm.toe_z[i] = za; continue; }
        face_score += (zmax - za) - (za - zmin);
        lm.heel_z[i] = zmin; lm.toe_z[i] = zmax; // sementara asumsi +Z
    }
    lm.facing = facing_override.unwrap_or(if face_score >= 0.0 { 1.0 } else { -1.0 });
    if lm.facing < 0.0 {
        for i in 0..2 { let (a, b) = (lm.heel_z[i], lm.toe_z[i]); lm.heel_z[i] = b; lm.toe_z[i] = a; }
    }
    Ok(lm)
}
