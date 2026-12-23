//! Sistem marker (gaya "Smart" Auto-Rig Pro): pengguna menandai titik kunci, pose bebas.
use crate::math::*;
use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Root, Neck, Chin, Shoulder, Hand, Foot, Elbow, Knee,
    Eye, Brow, Nose, Mouth, LipTop, LipBottom, Ear,
}

impl Kind {
    pub const ALL: [Kind; 15] = [Kind::Root, Kind::Neck, Kind::Chin, Kind::Shoulder, Kind::Hand, Kind::Foot, Kind::Elbow, Kind::Knee,
        Kind::Eye, Kind::Brow, Kind::Nose, Kind::Mouth, Kind::LipTop, Kind::LipBottom, Kind::Ear];
    pub const REQUIRED: [Kind; 6] = [Kind::Root, Kind::Neck, Kind::Chin, Kind::Shoulder, Kind::Hand, Kind::Foot];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Root => "root", Kind::Neck => "neck", Kind::Chin => "chin", Kind::Shoulder => "shoulder", Kind::Hand => "hand",
            Kind::Foot => "foot", Kind::Elbow => "elbow", Kind::Knee => "knee", Kind::Eye => "eye", Kind::Brow => "brow",
            Kind::Nose => "nose", Kind::Mouth => "mouth", Kind::LipTop => "lip_top", Kind::LipBottom => "lip_bottom", Kind::Ear => "ear",
        }
    }
    pub fn from_name(s: &str) -> Option<Kind> { Kind::ALL.iter().copied().find(|k| k.name() == s) }
    /// Marker berpasangan kiri/kanan (otomatis simetris).
    pub fn sided(self) -> bool {
        !matches!(self, Kind::Root | Kind::Neck | Kind::Chin | Kind::Nose | Kind::LipTop | Kind::LipBottom)
    }
    /// Posisi sendi di dalam badan (ray -> titik tengah masuk/keluar). False = di permukaan.
    pub fn inside(self) -> bool {
        matches!(self, Kind::Root | Kind::Neck | Kind::Shoulder | Kind::Hand | Kind::Foot | Kind::Elbow | Kind::Knee)
    }
    pub fn face(self) -> bool {
        matches!(self, Kind::Eye | Kind::Brow | Kind::Nose | Kind::Mouth | Kind::LipTop | Kind::LipBottom | Kind::Ear)
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Root => "Root (pinggul)", Kind::Neck => "Neck (pangkal leher)", Kind::Chin => "Chin (dagu)", Kind::Shoulder => "Shoulder (bahu)",
            Kind::Hand => "Hand (pergelangan)", Kind::Foot => "Foot (pergelangan kaki)", Kind::Elbow => "Elbow (siku, opsional)",
            Kind::Knee => "Knee (lutut, opsional)", Kind::Eye => "Eye (mata)", Kind::Brow => "Brow (alis, tengah)", Kind::Nose => "Nose (ujung hidung)",
            Kind::Mouth => "Mouth (sudut bibir)", Kind::LipTop => "LipTop (bibir atas tengah)", Kind::LipBottom => "LipBottom (bibir bawah tengah)",
            Kind::Ear => "Ear (telinga)",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MarkerSet { pub raw: Vec<(Kind, V3)> }

#[derive(Clone, Copy, Debug)]
pub struct Frame { pub o: V3, pub x: V3, pub y: V3, pub z: V3 }

impl Frame {
    /// Dunia -> lokal (X = kiri karakter, Y = atas, Z = depan).
    pub fn to_local(&self, p: V3) -> V3 { let r = sub(p, self.o); [dot(r, self.x), dot(r, self.y), dot(r, self.z)] }
}

impl MarkerSet {
    fn mid(&self, k: Kind) -> Option<V3> { self.raw.iter().rev().find(|(kk, _)| *kk == k).map(|x| x.1) }

    pub fn frame(&self) -> Result<Frame, String> {
        let root = self.mid(Kind::Root).ok_or("Tempatkan marker Root, Neck, Chin dulu")?;
        let neck = self.mid(Kind::Neck).ok_or("Tempatkan marker Root, Neck, Chin dulu")?;
        let chin = self.mid(Kind::Chin).ok_or("Tempatkan marker Root, Neck, Chin dulu")?;
        let y = norm(sub(neck, root));
        if len(y) < 1e-9 { return Err("Root dan Neck berimpit".into()); }
        let c = sub(chin, neck);
        let f = sub(c, mul(y, dot(c, y)));
        if len(f) < 1e-6 * len(sub(neck, root)).max(1e-9) { return Err("Chin harus berada di depan leher (bukan tepat di atasnya)".into()); }
        let z = norm(f);
        let x = norm(cross(y, z)); // kiri karakter
        Ok(Frame { o: root, x, y, z })
    }

    pub fn is_placed(&self, k: Kind) -> bool { self.raw.iter().any(|(kk, _)| *kk == k) }
    pub fn missing_required(&self) -> Vec<Kind> { Kind::REQUIRED.iter().copied().filter(|k| !self.is_placed(*k)).collect() }

    /// Sisi (+1 kiri / -1 kanan) dari titik p menurut frame saat ini.
    pub fn side_of(&self, p: V3) -> Result<i8, String> {
        let fr = self.frame()?;
        Ok(if fr.to_local(p)[0] >= 0.0 { 1 } else { -1 })
    }

    /// Tempatkan marker; yang berpasangan menggantikan marker di sisi yang sama.
    pub fn place(&mut self, k: Kind, p: V3) -> Result<(), String> {
        if !k.sided() {
            self.raw.retain(|(kk, _)| *kk != k);
            self.raw.push((k, p));
            return Ok(());
        }
        let s = self.side_of(p)?;
        let fr = self.frame()?;
        self.raw.retain(|(kk, q)| !(*kk == k && (fr.to_local(*q)[0] >= 0.0) == (s > 0)));
        self.raw.push((k, p));
        Ok(())
    }

    pub fn remove(&mut self, k: Kind) { self.raw.retain(|(kk, _)| *kk != k); }
    pub fn clear(&mut self) { self.raw.clear(); }

    pub fn to_text(&self) -> String {
        self.raw.iter().map(|(k, p)| format!("{} {} {} {}\n", k.name(), p[0], p[1], p[2])).collect()
    }
    pub fn from_text(t: &str) -> Result<MarkerSet, String> {
        let mut m = MarkerSet::default();
        for l in t.lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() != 4 { continue; }
            let k = Kind::from_name(w[0]).ok_or_else(|| format!("marker tak dikenal: {}", w[0]))?;
            let f = |s: &str| s.parse::<f32>().map_err(|e| e.to_string());
            m.raw.push((k, [f(w[1])?, f(w[2])?, f(w[3])?]));
        }
        Ok(m)
    }
}

/// Marker dalam koordinat lokal-kanonis (X kiri, Y atas, Z depan, kaki di y=0), dengan cermin otomatis.
pub struct Resolved { items: Vec<(Kind, i8, V3)> }

impl Resolved {
    pub fn build(ms: &MarkerSet, fr: &Frame, ground: f32) -> Resolved {
        let mut items = Vec::new();
        for (k, p) in &ms.raw {
            let mut q = fr.to_local(*p);
            q[1] -= ground;
            if !k.sided() { q[0] = 0.0; items.push((*k, 0, q)); }
            else { items.push((*k, if q[0] >= 0.0 { 1 } else { -1 }, q)); }
        }
        Resolved { items }
    }
    pub fn mid(&self, k: Kind) -> Option<V3> { self.items.iter().rev().find(|(kk, s, _)| *kk == k && *s == 0).map(|x| x.2) }
    /// Marker di sisi s; jika hanya sisi lawan yang ada, dicerminkan.
    pub fn side(&self, k: Kind, s: i8) -> Option<V3> {
        if let Some(x) = self.items.iter().rev().find(|(kk, ss, _)| *kk == k && *ss == s) { return Some(x.2); }
        self.items.iter().rev().find(|(kk, ss, _)| *kk == k && *ss == -s).map(|x| [-x.2[0], x.2[1], x.2[2]])
    }
    pub fn has_face(&self) -> bool { self.items.iter().any(|(k, _, _)| k.face()) }
}

/// Tebak marker tubuh otomatis (mesh sudah Y-up, lengan di sepanjang X: T/A-pose). Pengguna bisa mengoreksi.
pub fn auto_markers(mesh: &Mesh) -> Result<MarkerSet, String> {
    use crate::analysis::{detect, Slices};
    let sl = Slices::build(mesh, 200);
    let lm = detect(mesh, &sl, None)?;
    let h = lm.height;
    let cx = lm.cx;
    let fz = lm.facing;
    let hip_y = lm.crotch_y + 0.05 * h;
    let neck_y = lm.neck_y - 0.03 * h;
    let zc = |y: f32| -> f32 {
        let z: Vec<f32> = sl.at(y).iter().filter(|p| (p[0] - cx).abs() < 0.12 * h).map(|p| p[2]).collect();
        if z.is_empty() { 0.0 } else { z.iter().sum::<f32>() / z.len() as f32 }
    };
    let mut m = MarkerSet::default();
    m.raw.push((Kind::Root, [cx, hip_y, zc(hip_y)]));
    m.raw.push((Kind::Neck, [cx, neck_y, zc(neck_y)]));
    // Dagu: titik terdepan kepala di sekitar y = neck + 0.05H
    let cy = lm.neck_y + 0.04 * h;
    let mut best = zc(cy);
    for p in &mesh.positions {
        if (p[1] - cy).abs() < 0.015 * h && (p[0] - cx).abs() < 0.06 * h && p[2] * fz > best * fz { best = p[2]; }
    }
    m.raw.push((Kind::Chin, [cx, cy, best]));
    let i = 0usize; // sisi +X
    let tip = lm.tip[i];
    let reach = (tip[0] - cx).abs();
    let sh_half = (0.105 * h).min(0.3 * reach);
    let sh = [cx + sh_half, neck_y - 0.015 * h, zc(neck_y)];
    let d = sub(tip, sh);
    let wrist = add(sh, mul(d, 0.76));
    m.raw.push((Kind::Shoulder, sh));
    m.raw.push((Kind::Hand, wrist));
    m.raw.push((Kind::Foot, [lm.leg_x[i], lm.ymin + 0.05 * h, lm.ankle_z[i]]));
    Ok(m)
}
