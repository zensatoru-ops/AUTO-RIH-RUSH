mod common;
use autorig_core::markers::{Kind, MarkerSet};
use autorig_core::mesh::Mesh;
use autorig_core::*;
use common::*;

fn run(rotated: bool, face: bool) -> (Mesh, Rig) {
    let mut m = voxel_humanoid();
    let f = |p: V3| if rotated { rot(p) } else { p };
    m.map_positions(f);
    let mut mk = MarkerSet::default();
    let mut list = body_markers();
    if face { list.extend(face_markers()); }
    for (k, p) in list { mk.place(k, f(p)).unwrap(); }
    let rg = rig_with_markers(&mut m, &mk, &Options::default()).unwrap();
    (m, rg)
}

fn bone<'a>(r: &'a Rig, n: &str) -> &'a autorig_core::skeleton::Bone { r.bones.iter().find(|b| b.name == n).unwrap_or_else(|| panic!("bone {n} hilang")) }
fn near(a: V3, b: V3, tol: f32) -> bool { (0..3).all(|i| (a[i] - b[i]).abs() <= tol) }
fn dom(m: &Mesh, r: &Rig, p: V3) -> String {
    let v = (0..m.positions.len()).min_by(|&a, &b| {
        let d = |i: usize| (0..3).map(|k| (m.positions[i][k] - p[k]).powi(2)).sum::<f32>();
        d(a).partial_cmp(&d(b)).unwrap()
    }).unwrap();
    r.bones[r.weights[v].iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).unwrap().0 as usize].name.clone()
}

#[test]
fn pose_independent_limbs() {
    let (m, r) = run(false, false);
    // siku kiri (+X) ~ (0.26,1.14,0), siku ditekuk ke depan
    let e = bone(&r, "LeftLowerArm").head;
    assert!(near(e, [0.26, 1.14, 0.0], 0.08), "siku {:?}", e);
    let er = bone(&r, "RightLowerArm").head;
    assert!(er[0] < -0.19, "siku kanan {:?}", er);
    let k = bone(&r, "LeftLowerLeg").head;
    assert!(near(k, [0.09, 0.54, 0.0], 0.10), "lutut {:?}", k);
    // fingertip: tangan menunjuk ke depan (+Z)
    let hand = bone(&r, "LeftHand");
    assert!(hand.tail[2] > 0.38, "ujung tangan {:?}", hand.tail);
    assert!(r.bones.iter().any(|b| b.name == "LeftIndex3") && r.bones.iter().any(|b| b.name == "RightThumb1"));
    // kaki: ujung kaki di depan
    assert!(bone(&r, "LeftToes").tail[2] > 0.18);
    assert!(m.bounds().0[1].abs() < 1e-4);
}

#[test]
fn weights_arm_vs_torso() {
    let (m, r) = run(false, false);
    // lengan bawah dan lengan atas -> bone lengan
    assert_eq!(dom(&m, &r, [0.26, 1.14, 0.20]), "LeftLowerArm");
    assert_eq!(dom(&m, &r, [0.26, 1.30, 0.05]), "LeftUpperArm");
    // sisi badan yang dekat lengan (celah 0.04) harus tetap badan, bukan lengan
    let d = dom(&m, &r, [0.18, 1.25, 0.0]);
    assert!(["Spine", "Chest", "UpperChest", "Hips"].contains(&d.as_str()), "badan dekat lengan -> {d}");
    // kaki kanan
    assert!(dom(&m, &r, [-0.09, 0.3, 0.06]).starts_with("Right"), "kaki kanan");
    assert_eq!(dom(&m, &r, [0.0, 1.78, 0.0]), "Head");
    // semua bobot valid
    for w in &r.weights { assert!((w.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-3); }
}

#[test]
fn orientation_invariant() {
    let (_, a) = run(false, false);
    let (_, b) = run(true, false);
    assert_eq!(a.bones.len(), b.bones.len());
    for (x, y) in a.bones.iter().zip(b.bones.iter()) {
        assert_eq!(x.name, y.name);
        assert!(near(x.head, y.head, 0.08), "{} {:?} vs {:?}", x.name, x.head, y.head);
    }
}

#[test]
fn face_bones_and_mirror() {
    let (m, r) = run(true, true);
    for n in ["Jaw", "LeftEye", "RightEye", "LeftBrowMid", "Nose", "LeftMouthCorner", "RightMouthCorner", "LeftEar1", "LipUpperMid", "RightCheek"] {
        bone(&r, n);
    }
    // marker hanya di kiri -> kanan dicerminkan
    assert!(bone(&r, "RightEye").head[0] < 0.0 && (bone(&r, "RightEye").head[0] + bone(&r, "LeftEye").head[0]).abs() < 1e-4);
    assert_eq!(dom(&m, &r, [0.0, 1.66, 0.13]), "Nose");
    assert!(r.bones.iter().any(|b| b.name == "ik_hand_gun" && !b.deform));
    // bone IK tidak punya bobot
    let ik: Vec<u16> = r.bones.iter().enumerate().filter(|(_, b)| !b.deform).map(|(i, _)| i as u16).collect();
    assert!(r.weights.iter().all(|w| w.iter().all(|x| x.1 == 0.0 || !ik.contains(&x.0))));
}

#[test]
fn glb_valid_and_markers_text() {
    let (m, r) = run(false, true);
    let g = export_glb(&m, &r);
    assert_eq!(&g[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(g[8..12].try_into().unwrap()) as usize, g.len());
    std::fs::write("/tmp/pose.glb", &g).unwrap();
    let mut mk = MarkerSet::default();
    mk.place(Kind::Root, [0.0, 1.0, 0.0]).unwrap();
    let t = mk.to_text();
    assert_eq!(MarkerSet::from_text(&t).unwrap().raw.len(), 1);
}

#[test]
fn errors_are_clear() {
    let mut mk = MarkerSet::default();
    assert!(mk.place(Kind::Shoulder, [1.0, 0.0, 0.0]).is_err());
    let mut m = voxel_humanoid();
    assert!(rig_with_markers(&mut m, &mk, &Options::default()).unwrap_err().contains("belum lengkap"));
}

#[test]
fn picking_inside_midpoint() {
    let m = voxel_humanoid();
    // ray dari depan menembus torso (z -0.10..0.10) -> titik tengah z≈0
    let p = autorig_core::pick::pick_inside(&m, [0.0, 1.2, 2.0], [0.0, 0.0, -1.0]).unwrap();
    assert!(p[2].abs() < 0.03, "{:?}", p);
    let s = autorig_core::pick::pick_surface(&m, [0.0, 1.2, 2.0], [0.0, 0.0, -1.0]).unwrap();
    assert!((s[2] - 0.10).abs() < 0.02);
}

#[test]
fn obj_parse_quads_and_negative() {
    let t = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nf 1/1 2/1 3/1 4/1\nf -4 -3 -2\n";
    let m = obj::parse_obj(t).unwrap();
    assert_eq!(m.indices.len(), 9);
    assert!(m.has_uv);
}

#[test]
fn auto_markers_tpose() {
    let mut m = voxel_humanoid_pose(true);
    orient(&mut m, UpAxis::Auto);
    let mk = autorig_core::markers::auto_markers(&m).unwrap();
    assert!(mk.missing_required().is_empty());
    let r = rig_with_markers(&mut m, &mk, &Options::default()).unwrap();
    let sh = bone(&r, "LeftShoulder").tail;
    assert!(sh[0] > 0.08 && sh[0] < 0.30 && sh[1] > 1.3 && sh[1] < 1.5, "bahu {:?}", sh);
    let tip = bone(&r, "LeftHand").tail;
    assert!(tip[0] > 0.8, "ujung tangan {:?}", tip);
    assert_eq!(dom(&m, &r, [0.6, 1.42, 0.0]).starts_with("Left"), true);
    assert_eq!(dom(&m, &r, [-0.6, 1.42, 0.0]).starts_with("Right"), true);
    assert_eq!(dom(&m, &r, [0.0, 1.78, 0.0]), "Head");
}
