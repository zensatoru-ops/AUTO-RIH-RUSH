//! Membangun skeleton humanoid (penamaan kompatibel Unity Humanoid) dari landmark.
use crate::analysis::{Landmarks, Slices};
use crate::math::*;
use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class { Spine, Head, Clavicle, Arm, Hand, Finger, Leg, Foot }

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub head: V3,
    pub tail: V3,
    /// Tanda sumbu X sisi bone (0 = tengah)
    pub xsign: i8,
    pub class: Class,
}

pub struct SkelParams { pub spine_count: usize, pub fingers: bool }

/// Geser titik p ke pusat penampang mesh yang tegak lurus `dir` (di sekitar p).
fn recenter(mesh: &Mesh, p: V3, dir: V3, radius: f32, slab: f32, max_shift: f32) -> V3 {
    let d = norm(dir);
    let (mut s, mut n) = ([0.0f32; 3], 0.0f32);
    for v in &mesh.positions {
        let r = sub(*v, p);
        if dot(r, d).abs() < slab && len(r) < radius {
            let perp = sub(r, mul(d, dot(r, d)));
            s = add(s, perp); n += 1.0;
        }
    }
    if n < 3.0 { return p; }
    let mut shift = mul(s, 1.0 / n);
    let l = len(shift);
    if l > max_shift { shift = mul(shift, max_shift / l); }
    add(p, shift)
}

fn torso_z(sl: &Slices, y: f32, cx: f32, hw: f32, fallback: f32) -> f32 {
    let z: Vec<f32> = sl.at(y).iter().filter(|p| (p[0] - cx).abs() < hw).map(|p| p[2]).collect();
    if z.is_empty() { fallback } else { z.iter().sum::<f32>() / z.len() as f32 }
}

fn add_b(bones: &mut Vec<Bone>, name: String, parent: Option<usize>, head: V3, tail: V3, xs: i8, class: Class) -> usize {
    bones.push(Bone { name, parent, head, tail, xsign: xs, class });
    bones.len() - 1
}

pub fn build(mesh: &Mesh, sl: &Slices, lm: &Landmarks, prm: &SkelParams) -> Vec<Bone> {
    let h = lm.height;
    let cx = lm.cx;
    let mut bones: Vec<Bone> = Vec::new();

    let hip_y = lm.crotch_y + 0.05 * h;
    let neck_base_y = lm.neck_y - 0.03 * h;
    let head_base_y = lm.neck_y + 0.025 * h;
    let z_mid = torso_z(sl, hip_y, cx, 0.12 * h, 0.0);

    // Tulang belakang
    let ns = prm.spine_count.max(1);
    let total = ns + 1;
    let mut c: Vec<V3> = Vec::new();
    for i in 0..=total {
        let y = hip_y + (neck_base_y - hip_y) * i as f32 / total as f32;
        c.push([cx, y, torso_z(sl, y, cx, 0.10 * h, z_mid)]);
    }
    let hips = add_b(&mut bones, "Hips".into(), None, c[0], c[1], 0, Class::Spine);
    let mut prev = hips;
    let names = ["Spine", "Chest", "UpperChest"];
    for i in 1..=ns {
        let nm = if i <= 3 { names[i - 1].to_string() } else { format!("Spine{}", i) };
        prev = add_b(&mut bones, nm, Some(prev), c[i], c[i + 1], 0, Class::Spine);
    }
    let top = prev;
    let neck_head = c[total];
    let head_pt = [cx, head_base_y, torso_z(sl, head_base_y, cx, 0.08 * h, neck_head[2])];
    let neck = add_b(&mut bones, "Neck".into(), Some(top), neck_head, head_pt, 0, Class::Head);
    let hz = {
        let z: Vec<f32> = mesh.positions.iter().filter(|p| p[1] > head_base_y).map(|p| p[2]).collect();
        if z.is_empty() { head_pt[2] } else { z.iter().sum::<f32>() / z.len() as f32 }
    };
    let head_top = [cx, lm.ymax, hz];
    let _head = add_b(&mut bones, "Head".into(), Some(neck), head_pt, head_top, 0, Class::Head);

    // Lengan
    let facing = if lm.facing >= 0.0 { 1.0f32 } else { -1.0 };
    for (side_name, xs) in [("Left", facing), ("Right", -facing)] {
        let ti = if xs > 0.0 { 0 } else { 1 };
        let xsi = xs as i8;
        let tip = lm.tip[ti];
        let reach = (tip[0] - cx).abs();
        let sh_half = (0.105 * h).min(0.3 * reach);
        let sh_y = neck_base_y - 0.015 * h;
        let sh = [cx + xs * sh_half, sh_y, torso_z(sl, sh_y, cx, 0.12 * h, z_mid)];
        let cl_head = [cx, neck_base_y - 0.01 * h, c[total][2]];
        let clav = add_b(&mut bones, format!("{side_name}Shoulder"), Some(top), cl_head, sh, xsi, Class::Clavicle);
        let d = sub(tip, sh);
        let rad = 0.06 * h;
        let elbow = recenter(mesh, add(sh, mul(d, 0.42)), d, rad, 0.02 * h, 0.04 * h);
        let wrist = recenter(mesh, add(sh, mul(d, 0.76)), d, rad, 0.015 * h, 0.03 * h);
        let ua = add_b(&mut bones, format!("{side_name}UpperArm"), Some(clav), sh, elbow, xsi, Class::Arm);
        let la = add_b(&mut bones, format!("{side_name}LowerArm"), Some(ua), elbow, wrist, xsi, Class::Arm);
        let hand = add_b(&mut bones, format!("{side_name}Hand"), Some(la), wrist, tip, xsi, Class::Hand);
        if prm.fingers { fingers(&mut bones, mesh, side_name, xsi, hand, wrist, tip, facing); }
    }

    // Kaki
    for (side_name, xs) in [("Left", facing), ("Right", -facing)] {
        let i = if xs > 0.0 { 0 } else { 1 };
        let xsi = xs as i8;
        let hip = [cx + 0.8 * (lm.leg_x[i] - cx), hip_y, lm.ankle_z[i]];
        let ankle_y = lm.ymin + 0.05 * h;
        let ankle = [lm.leg_x[i], ankle_y, lm.ankle_z[i]];
        let dir = sub(ankle, hip);
        let knee = recenter(mesh, lerp(hip, ankle, 0.5), dir, 0.10 * h, 0.02 * h, 0.05 * h);
        let ball = [lm.leg_x[i], lm.ymin + 0.015 * h, lm.ankle_z[i] + 0.7 * (lm.toe_z[i] - lm.ankle_z[i])];
        let toe = [lm.leg_x[i], lm.ymin + 0.012 * h, lm.toe_z[i]];
        let ul = add_b(&mut bones, format!("{side_name}UpperLeg"), Some(hips), hip, knee, xsi, Class::Leg);
        let ll = add_b(&mut bones, format!("{side_name}LowerLeg"), Some(ul), knee, ankle, xsi, Class::Leg);
        let ft = add_b(&mut bones, format!("{side_name}Foot"), Some(ll), ankle, ball, xsi, Class::Foot);
        add_b(&mut bones, format!("{side_name}Toes"), Some(ft), ball, toe, xsi, Class::Foot);
    }
    bones
}


#[allow(clippy::too_many_arguments)]
fn fingers(b: &mut Vec<Bone>, mesh: &Mesh, side: &str, xs: i8, hand: usize, wrist: V3, tip: V3, facing: f32) {
    let u = sub(tip, wrist);
    let lh = len(u);
    if lh < 1e-6 { return; }
    let un = mul(u, 1.0 / lh);
    let mut spread = norm(cross([0.0, 1.0, 0.0], un));
    if len(spread) < 0.3 { spread = norm(cross([0.0, 0.0, 1.0], un)); }
    let w = norm(cross(un, spread));
    // Rentang lebar tangan
    let (mut smin, mut smax, mut wsum, mut n) = (f32::MAX, f32::MIN, 0.0f32, 0.0f32);
    for v in &mesh.positions {
        let r = sub(*v, wrist);
        let t = dot(r, un);
        if t < 0.3 * lh || t > 1.05 * lh { continue; }
        let s = dot(r, spread);
        let ww = dot(r, w);
        if s.abs() > 0.8 * lh || ww.abs() > 0.5 * lh { continue; }
        smin = smin.min(s); smax = smax.max(s); wsum += ww; n += 1.0;
    }
    if n < 4.0 { return; }
    let wc = wsum / n;
    // Ibu jari di sisi yang menghadap depan (T-pose telapak ke bawah)
    let thumb_hi = spread[2] * facing >= 0.0;
    let at = |frac: f32| -> f32 { if thumb_hi { smax - frac * (smax - smin) } else { smin + frac * (smax - smin) } };
    // (nama, posisi dari tepi ibu jari, t awal, t akhir)
    let defs = [("Thumb", 0.06f32, 0.12f32, 0.62f32), ("Index", 0.27, 0.48, 1.0), ("Middle", 0.47, 0.48, 1.0),
                ("Ring", 0.67, 0.48, 0.97), ("Little", 0.86, 0.46, 0.85)];
    for (nm, frac, t0, t1) in defs {
        let s = at(frac);
        let pt = |t: f32| -> V3 { add(add(wrist, mul(un, t * lh)), add(mul(spread, s), mul(w, wc))) };
        let mut parent = hand;
        for k in 0..3 {
            let ta = t0 + (t1 - t0) * k as f32 / 3.0;
            let tb = t0 + (t1 - t0) * (k + 1) as f32 / 3.0;
            b.push(Bone { name: format!("{side}{nm}{}", k + 1), parent: Some(parent), head: pt(ta), tail: pt(tb), xsign: xs, class: Class::Finger });
            parent = b.len() - 1;
        }
    }
}
