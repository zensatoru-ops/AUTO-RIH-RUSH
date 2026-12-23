//! Skeleton dari marker (pose bebas). Koordinat kanonis: X = kiri karakter, Y = atas, Z = depan.
use crate::graph::{limb_mid, Graph};
use crate::markers::{Kind, Resolved};
use crate::math::*;
use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class { Spine, Head, Clavicle, Arm, Hand, Finger, Leg, Foot, Face, Ik }

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub head: V3,
    pub tail: V3,
    /// +1 kiri, -1 kanan, 0 tengah
    pub xsign: i8,
    pub class: Class,
    /// Bone deform (kena skin weight). False = bone bantu IK.
    pub deform: bool,
}

#[derive(Clone, Debug)]
pub struct SkelParams { pub spine_count: usize, pub fingers: bool, pub ik_bones: bool }

fn push(b: &mut Vec<Bone>, name: impl Into<String>, parent: Option<usize>, head: V3, tail: V3, xs: i8, class: Class) -> usize {
    let deform = class != Class::Ik;
    b.push(Bone { name: name.into(), parent, head, tail, xsign: xs, class, deform });
    b.len() - 1
}

fn side_name(s: i8) -> &'static str { if s > 0 { "Left" } else { "Right" } }

/// Rata-rata z di sekitar titik (penampang badan), untuk melengkungkan tulang belakang.
fn torso_recenter(mesh: &Mesh, q: V3, h: f32) -> V3 {
    let (mut s, mut n) = (0.0f32, 0.0f32);
    for p in &mesh.positions {
        if (p[1] - q[1]).abs() < 0.02 * h && p[0].abs() < 0.13 * h && (p[2] - q[2]).abs() < 0.2 * h { s += p[2]; n += 1.0; }
    }
    if n < 3.0 { return q; }
    let z = (s / n).clamp(q[2] - 0.06 * h, q[2] + 0.06 * h);
    [q[0], q[1], z]
}

/// z permukaan depan wajah pada (x,y) — untuk menempelkan bone wajah.
fn front_z(mesh: &Mesh, x: f32, y: f32, rad: f32, fallback: f32) -> f32 {
    let mut best = f32::MIN;
    for p in &mesh.positions {
        let (dx, dy) = (p[0] - x, p[1] - y);
        if dx * dx + dy * dy < rad * rad && p[2] > best { best = p[2]; }
    }
    if best == f32::MIN { fallback } else { best }
}

struct HandGeo { tip: V3, u: V3, spread: V3, w: V3, wc: f32, smin: f32, smax: f32, thumb_pos: bool }

fn hand_geo(mesh_g: &Graph, wrist: V3, elbow: V3, h: f32) -> Option<HandGeo> {
    let dir = norm(sub(wrist, elbow));
    let v0 = mesh_g.nearest(wrist);
    let ball = mesh_g.ball(v0, 0.16 * h);
    let pts: Vec<V3> = ball.iter().map(|&i| mesh_g.upos[i as usize]).filter(|p| dot(sub(*p, wrist), dir) > -0.01 * h).collect();
    if pts.len() < 8 { return None; }
    let tip = *pts.iter().max_by(|a, b| dist(**a, wrist).partial_cmp(&dist(**b, wrist)).unwrap())?;
    let lh = dist(tip, wrist);
    if lh < 0.02 * h { return None; }
    let u = norm(sub(tip, wrist));
    let ref_ax = if u[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let e1 = norm(cross(u, ref_ax));
    let e2 = cross(u, e1);
    // PCA 2D pada bidang tegak lurus u
    let n = pts.len() as f32;
    let (mut ma, mut mb) = (0.0, 0.0);
    for p in &pts { let r = sub(*p, wrist); ma += dot(r, e1); mb += dot(r, e2); }
    ma /= n; mb /= n;
    let (mut caa, mut cbb, mut cab) = (0.0, 0.0, 0.0);
    for p in &pts { let r = sub(*p, wrist); let (a, b) = (dot(r, e1) - ma, dot(r, e2) - mb); caa += a * a; cbb += b * b; cab += a * b; }
    let th = 0.5 * (2.0 * cab).atan2(caa - cbb);
    let spread = add(mul(e1, th.cos()), mul(e2, th.sin()));
    let w = cross(u, spread);
    let (mut smin, mut smax, mut wsum, mut wn) = (f32::MAX, f32::MIN, 0.0, 0.0);
    for p in &pts {
        let r = sub(*p, wrist);
        let t = dot(r, u);
        if t < 0.3 * lh || t > 1.05 * lh { continue; }
        let s = dot(r, spread);
        smin = smin.min(s); smax = smax.max(s); wsum += dot(r, w); wn += 1.0;
    }
    if wn < 4.0 { return None; }
    // Ibu jari: sisi yang menonjol lebih jauh di dekat pangkal telapak
    let (mut pmax, mut pmin, mut cs, mut cn) = (f32::MIN, f32::MAX, 0.0, 0.0);
    for p in &pts {
        let r = sub(*p, wrist);
        let t = dot(r, u);
        let s = dot(r, spread);
        if t > 0.1 * lh && t < 0.45 * lh { pmax = pmax.max(s); pmin = pmin.min(s); }
        if t > 0.6 * lh && t < 0.9 * lh { cs += s; cn += 1.0; }
    }
    let cen = if cn > 0.0 { cs / cn } else { 0.0 };
    let thumb_pos = (pmax - cen) >= (cen - pmin);
    Some(HandGeo { tip, u, spread, w, wc: wsum / wn, smin, smax, thumb_pos })
}

fn make_fingers(b: &mut Vec<Bone>, side: &str, xs: i8, hand: usize, wrist: V3, hg: &HandGeo) {
    let lh = dist(hg.tip, wrist);
    let thumb_edge = if hg.thumb_pos { hg.smax } else { hg.smin };
    let other_edge = if hg.thumb_pos { hg.smin } else { hg.smax };
    let at = |frac: f32| thumb_edge + frac * (other_edge - thumb_edge);
    let defs = [("Thumb", 0.06f32, 0.12f32, 0.62f32), ("Index", 0.27, 0.48, 1.0), ("Middle", 0.47, 0.48, 1.0),
                ("Ring", 0.67, 0.48, 0.97), ("Little", 0.86, 0.46, 0.85)];
    for (nm, frac, t0, t1) in defs {
        let s = at(frac);
        let pt = |t: f32| -> V3 { add(add(wrist, mul(hg.u, t * lh)), add(mul(hg.spread, s), mul(hg.w, hg.wc))) };
        let mut parent = hand;
        for k in 0..3 {
            let ta = t0 + (t1 - t0) * k as f32 / 3.0;
            let tb = t0 + (t1 - t0) * (k + 1) as f32 / 3.0;
            parent = push(b, format!("{side}{nm}{}", k + 1), Some(parent), pt(ta), pt(tb), xs, Class::Finger);
        }
    }
}

pub fn build(mesh: &Mesh, g: &Graph, mk: &Resolved, p: &SkelParams) -> Result<Vec<Bone>, String> {
    let (mn, mx) = mesh.bounds();
    let h = mx[1] - mn[1];
    let root = mk.mid(Kind::Root).ok_or("Marker Root belum ada")?;
    let neck = mk.mid(Kind::Neck).ok_or("Marker Neck belum ada")?;
    let chin = mk.mid(Kind::Chin).ok_or("Marker Chin belum ada")?;
    let mut b: Vec<Bone> = Vec::new();

    // Tulang belakang
    let ns = p.spine_count.max(1);
    let total = ns + 1;
    let mut c: Vec<V3> = Vec::new();
    for i in 0..=total {
        let q = lerp(root, neck, i as f32 / total as f32);
        c.push(if i == 0 || i == total { q } else { torso_recenter(mesh, q, h) });
    }
    let hips = push(&mut b, "Hips", None, c[0], c[1], 0, Class::Spine);
    let mut prev = hips;
    let names = ["Spine", "Chest", "UpperChest"];
    for i in 1..=ns {
        let nm = if i <= 3 { names[i - 1].to_string() } else { format!("Spine{i}") };
        prev = push(&mut b, nm, Some(prev), c[i], c[i + 1], 0, Class::Spine);
    }
    let top = prev;

    // Leher, kepala, rahang
    let chin_back = [0.0, chin[1], chin[2] * 0.3];
    let head_base = lerp(neck, chin_back, 0.6);
    let neck_b = push(&mut b, "Neck", Some(top), neck, head_base, 0, Class::Head);
    let (mut hty, mut hz, mut hn) = (head_base[1], 0.0f32, 0.0f32);
    for q in &mesh.positions {
        if q[1] > chin[1] && q[0].abs() < 0.12 * h && (q[2] - chin[2] * 0.3).abs() < 0.2 * h { hty = hty.max(q[1]); hz += q[2]; hn += 1.0; }
    }
    let hz = if hn > 0.0 { hz / hn } else { head_base[2] };
    let head_b = push(&mut b, "Head", Some(neck_b), head_base, [0.0, hty, hz], 0, Class::Head);
    let jaw_h = [0.0, chin[1] + 0.035 * h, chin[2] * 0.25];
    let jaw = push(&mut b, "Jaw", Some(head_b), jaw_h, chin, 0, Class::Face);

    // Lengan
    let mut hand_idx = [0usize; 2];
    let mut hand_pos = [[0.0f32; 3]; 2];
    for (si, s) in [1i8, -1].iter().copied().enumerate() {
        let sh = mk.side(Kind::Shoulder, s).ok_or("Marker Shoulder belum ada")?;
        let wr = mk.side(Kind::Hand, s).ok_or("Marker Hand belum ada")?;
        let el = mk.side(Kind::Elbow, s).unwrap_or_else(|| limb_mid(g, sh, wr, 0.56, 0.08 * h));
        let sn = side_name(s);
        let clav = push(&mut b, format!("{sn}Shoulder"), Some(top), neck, sh, s, Class::Clavicle);
        let ua = push(&mut b, format!("{sn}UpperArm"), Some(clav), sh, el, s, Class::Arm);
        let la = push(&mut b, format!("{sn}LowerArm"), Some(ua), el, wr, s, Class::Arm);
        let hg = if p.fingers { hand_geo(g, wr, el, h) } else { None };
        let tip = hg.as_ref().map(|x| x.tip).unwrap_or_else(|| add(wr, mul(norm(sub(wr, el)), 0.09 * h)));
        let hand = push(&mut b, format!("{sn}Hand"), Some(la), wr, tip, s, Class::Hand);
        if let Some(hg) = &hg { make_fingers(&mut b, sn, s, hand, wr, hg); }
        hand_idx[si] = hand;
        hand_pos[si] = wr;
    }

    // Kaki
    let mut foot_pos = [[0.0f32; 3]; 2];
    for (si, s) in [1i8, -1].iter().copied().enumerate() {
        let ank = mk.side(Kind::Foot, s).ok_or("Marker Foot belum ada")?;
        let lat = (0.8 * ank[0].abs()).clamp(0.04 * h, 0.09 * h);
        let hip = [s as f32 * lat, root[1], root[2]];
        let kn = mk.side(Kind::Knee, s).unwrap_or_else(|| limb_mid(g, hip, ank, 0.5, 0.13 * h));
        // Ujung kaki: titik terdepan dekat pergelangan
        let mut toe_z = ank[2];
        let mut gy = ank[1];
        for q in &mesh.positions {
            if (q[0] - ank[0]).abs() < 0.08 * h && dist(*q, ank) < 0.2 * h && q[1] < ank[1] + 0.06 * h {
                if q[2] > toe_z { toe_z = q[2]; }
                gy = gy.min(q[1]);
            }
        }
        let ball = [ank[0], gy + 0.015 * h, ank[2] + 0.7 * (toe_z - ank[2])];
        let toe = [ank[0], gy + 0.012 * h, toe_z];
        let sn = side_name(s);
        let ul = push(&mut b, format!("{sn}UpperLeg"), Some(hips), hip, kn, s, Class::Leg);
        let ll = push(&mut b, format!("{sn}LowerLeg"), Some(ul), kn, ank, s, Class::Leg);
        let ft = push(&mut b, format!("{sn}Foot"), Some(ll), ank, ball, s, Class::Foot);
        push(&mut b, format!("{sn}Toes"), Some(ft), ball, toe, s, Class::Foot);
        foot_pos[si] = [ank[0], gy, ank[2]];
    }

    // Wajah (bila ada marker wajah)
    if mk.has_face() {
        let r = 0.012 * h;
        let fz = |x: f32, y: f32, hint: f32| front_z(mesh, x, y, 0.012 * h, hint);
        for s in [1i8, -1] {
            let sn = side_name(s);
            let sf = s as f32;
            if let Some(e) = mk.side(Kind::Eye, s) {
                push(&mut b, format!("{sn}Eye"), Some(head_b), e, add(e, [0.0, 0.0, 0.02 * h]), s, Class::Face);
                push(&mut b, format!("{sn}EyelidUpper"), Some(head_b), e, add(e, [0.0, 0.012 * h, 0.014 * h]), s, Class::Face);
                push(&mut b, format!("{sn}EyelidLower"), Some(head_b), e, add(e, [0.0, -0.012 * h, 0.014 * h]), s, Class::Face);
            }
            if let Some(br) = mk.side(Kind::Brow, s) {
                for (nm, fx, dy) in [("BrowInner", 0.55f32, 0.0f32), ("BrowMid", 1.0, 0.004), ("BrowOuter", 1.45, -0.004)] {
                    let x = br[0] * fx;
                    let y = br[1] + dy * h;
                    let z = fz(x, y, br[2]) - 0.004 * h;
                    push(&mut b, format!("{sn}{nm}"), Some(head_b), [x, y, z - 0.01 * h], [x, y, z], s, Class::Face);
                }
            }
            if let Some(m) = mk.side(Kind::Mouth, s) {
                push(&mut b, format!("{sn}MouthCorner"), Some(jaw), m, add(m, [sf * 0.004 * h, 0.0, 0.004 * h]), s, Class::Face);
                if let (Some(ut), Some(lt)) = (mk.mid(Kind::LipTop), mk.mid(Kind::LipBottom)) {
                    let u = lerp(ut, m, 0.5);
                    let l = lerp(lt, m, 0.5);
                    push(&mut b, format!("{sn}LipUpper"), Some(head_b), add(u, [0.0, 0.0, -r * 0.5]), u, s, Class::Face);
                    push(&mut b, format!("{sn}LipLower"), Some(jaw), add(l, [0.0, 0.0, -r * 0.5]), l, s, Class::Face);
                }
                if let Some(e) = mk.side(Kind::Eye, s) {
                    let cx = (e[0] + m[0]) * 0.5 + sf * 0.01 * h;
                    let cy = (e[1] + m[1]) * 0.5;
                    let z = fz(cx, cy, e[2]);
                    push(&mut b, format!("{sn}Cheek"), Some(head_b), [cx, cy, z - 0.012 * h], [cx, cy, z], s, Class::Face);
                }
            }
            if let Some(ea) = mk.side(Kind::Ear, s) {
                let e1 = push(&mut b, format!("{sn}Ear1"), Some(head_b), ea, add(ea, [sf * 0.008 * h, 0.012 * h, 0.0]), s, Class::Face);
                push(&mut b, format!("{sn}Ear2"), Some(e1), add(ea, [sf * 0.008 * h, 0.012 * h, 0.0]), add(ea, [sf * 0.012 * h, 0.03 * h, 0.0]), s, Class::Face);
            }
        }
        if let Some(n) = mk.mid(Kind::Nose) {
            push(&mut b, "Nose", Some(head_b), add(n, [0.0, 0.006 * h, -0.025 * h]), n, 0, Class::Face);
        }
        if let (Some(ut), Some(lt)) = (mk.mid(Kind::LipTop), mk.mid(Kind::LipBottom)) {
            push(&mut b, "LipUpperMid", Some(head_b), add(ut, [0.0, 0.0, -r * 0.5]), ut, 0, Class::Face);
            push(&mut b, "LipLowerMid", Some(jaw), add(lt, [0.0, 0.0, -r * 0.5]), lt, 0, Class::Face);
        }
    }

    // Bone bantu IK (gaya Unreal: ik_foot_root, ik_foot_l/r, ik_hand_root, ik_hand_gun, ik_hand_l/r)
    if p.ik_bones {
        let up = |v: V3| [v[0], v[1] + 0.02 * h, v[2]];
        let o = [0.0, 0.0, 0.0];
        let fr = push(&mut b, "ik_foot_root", None, o, up(o), 0, Class::Ik);
        push(&mut b, "ik_foot_l", Some(fr), foot_pos[0], up(foot_pos[0]), 1, Class::Ik);
        push(&mut b, "ik_foot_r", Some(fr), foot_pos[1], up(foot_pos[1]), -1, Class::Ik);
        let hr = push(&mut b, "ik_hand_root", None, o, up(o), 0, Class::Ik);
        let gun = push(&mut b, "ik_hand_gun", Some(hr), hand_pos[1], up(hand_pos[1]), 0, Class::Ik);
        push(&mut b, "ik_hand_l", Some(gun), hand_pos[0], up(hand_pos[0]), 1, Class::Ik);
        push(&mut b, "ik_hand_r", Some(gun), hand_pos[1], up(hand_pos[1]), -1, Class::Ik);
        let _ = (hand_idx, mn);
    }
    Ok(b)
}
