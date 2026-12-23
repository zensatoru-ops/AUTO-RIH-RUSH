mod common;
use autorig_core::*;

#[test]
fn rig_humanoid() {
    let mut m = common::humanoid();
    let r = rig(&mut m, &Options::default()).unwrap();
    let lm = &r.landmarks;
    assert_eq!(lm.facing, 1.0, "harus mendeteksi menghadap +Z");
    assert!(lm.crotch_found);
    assert!((lm.crotch_y - 0.88).abs() < 0.05, "crotch {}", lm.crotch_y);
    assert!((lm.neck_y - 1.52).abs() < 0.08, "neck {}", lm.neck_y);
    assert!(lm.tip[0][0] > 1.1 && lm.tip[1][0] < -1.1);
    let names: Vec<&str> = r.bones.iter().map(|b| b.name.as_str()).collect();
    for n in ["Hips", "Spine", "Chest", "UpperChest", "Neck", "Head", "LeftUpperArm", "RightHand", "LeftUpperLeg", "RightToes", "LeftIndex3", "RightThumb1"] {
        assert!(names.contains(&n), "bone {n} hilang");
    }
    // Left = +X karena menghadap +Z
    let lua = r.bones.iter().find(|b| b.name == "LeftUpperArm").unwrap();
    assert!(lua.head[0] > 0.0 && lua.tail[0] > lua.head[0]);
    // Semua bobot valid
    for w in &r.weights {
        let s: f32 = w.iter().map(|x| x.1).sum();
        assert!((s - 1.0).abs() < 1e-3);
    }
    // Ujung tangan kiri dipengaruhi tangan/jari kiri; kaki kanan oleh bone kanan
    let dom = |v: usize| r.bones[r.weights[v].iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).unwrap().0 as usize].name.clone();
    let far_l = (0..m.positions.len()).max_by(|&a, &b| m.positions[a][0].partial_cmp(&m.positions[b][0]).unwrap()).unwrap();
    assert!(dom(far_l).starts_with("Left"), "ujung kiri -> {}", dom(far_l));
    let foot_r = (0..m.positions.len()).filter(|&i| m.positions[i][0] < -0.05 && m.positions[i][1] < 0.3)
        .min_by(|&a, &b| m.positions[a][1].partial_cmp(&m.positions[b][1]).unwrap()).unwrap();
    assert!(dom(foot_r).starts_with("Right"), "kaki kanan -> {}", dom(foot_r));
    let head_v = (0..m.positions.len()).max_by(|&a, &b| m.positions[a][1].partial_cmp(&m.positions[b][1]).unwrap()).unwrap();
    assert_eq!(dom(head_v), "Head");
}

#[test]
fn z_up_and_facing_minus_z() {
    let mut m = common::humanoid();
    // Z-up, menghadap -Y  (Blender-ish): (x,y,z)->(x,-z,y) lalu balik arah hadap
    m.map_positions(|p| [p[0], -p[2], p[1]]);
    let r = rig(&mut m, &Options::default()).unwrap();
    assert!((r.landmarks.height - 1.8).abs() < 0.01);
    let lua = r.bones.iter().find(|b| b.name == "LeftUpperArm").unwrap();
    // setelah orient karakter masih menghadap +Z => left di +X
    assert!(lua.head[0] > 0.0);
}

#[test]
fn arms_along_z_is_rotated() {
    let mut m = common::humanoid();
    m.map_positions(|p| [p[2], p[1], p[0]]);
    let r = rig(&mut m, &Options::default()).unwrap();
    let (mn, mx) = m.bounds();
    assert!(mx[0] - mn[0] > mx[2] - mn[2]);
    assert!(r.bones.len() > 20);
}

#[test]
fn glb_is_structurally_valid() {
    let mut m = common::humanoid();
    let r = rig(&mut m, &Options::default()).unwrap();
    let g = export_glb(&m, &r);
    assert_eq!(&g[..4], b"glTF");
    let total = u32::from_le_bytes(g[8..12].try_into().unwrap()) as usize;
    assert_eq!(total, g.len());
    let jl = u32::from_le_bytes(g[12..16].try_into().unwrap()) as usize;
    assert_eq!(&g[16..20], b"JSON");
    let json = std::str::from_utf8(&g[20..20 + jl]).unwrap();
    std::fs::write(std::env::temp_dir().join("autorig_test.glb"), &g).unwrap();
    std::fs::write(std::env::temp_dir().join("autorig_test.json"), json).unwrap();
    assert!(json.contains("\"JOINTS_0\"") && json.contains("\"inverseBindMatrices\""));
    assert_eq!(g.len() % 4, 0);
}

#[test]
fn obj_parse_quads_and_negative() {
    let t = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nf 1/1 2/1 3/1 4/1\nf -4 -3 -2\n";
    let m = obj::parse_obj(t).unwrap();
    assert_eq!(m.indices.len(), 9);
    assert!(m.has_uv);
}
