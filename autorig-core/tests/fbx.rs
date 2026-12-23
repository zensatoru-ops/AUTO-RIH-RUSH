mod common;
use autorig_core::*;

#[test]
fn inflate_fixtures() {
    let d = |n: &str| std::fs::read(format!("tests/data/{n}")).unwrap();
    assert_eq!(inflate::zlib_decompress(&d("short.z")).unwrap(), b"hello hello hello FBX");
    assert_eq!(inflate::zlib_decompress(&d("big.z")).unwrap(), d("big.raw"));
    assert_eq!(inflate::zlib_decompress(&d("stored.z")).unwrap(), (0..=255u8).collect::<Vec<_>>());
}

// ---- penulis FBX biner minimal untuk tes ----
enum P { I64(i64), S(&'static str), F64(f64), AF64(Vec<f64>), AI32(Vec<i32>) }
struct N { name: &'static str, props: Vec<P>, kids: Vec<N> }
fn n(name: &'static str, props: Vec<P>, kids: Vec<N>) -> N { N { name, props, kids } }

fn w(out: &mut Vec<u8>, nd: &N) {
    let start = out.len();
    out.extend_from_slice(&[0u8; 12]);
    out.push(nd.name.len() as u8);
    out.extend_from_slice(nd.name.as_bytes());
    let ps = out.len();
    for p in &nd.props {
        match p {
            P::I64(v) => { out.push(b'L'); out.extend_from_slice(&v.to_le_bytes()); }
            P::F64(v) => { out.push(b'D'); out.extend_from_slice(&v.to_le_bytes()); }
            P::S(s) => { out.push(b'S'); out.extend_from_slice(&(s.len() as u32).to_le_bytes()); out.extend_from_slice(s.as_bytes()); }
            P::AF64(v) => { out.push(b'd'); out.extend_from_slice(&(v.len() as u32).to_le_bytes()); out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 8) as u32).to_le_bytes()); for x in v { out.extend_from_slice(&x.to_le_bytes()); } }
            P::AI32(v) => { out.push(b'i'); out.extend_from_slice(&(v.len() as u32).to_le_bytes()); out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 4) as u32).to_le_bytes()); for x in v { out.extend_from_slice(&x.to_le_bytes()); } }
        }
    }
    let plen = out.len() - ps;
    for k in &nd.kids { w(out, k); }
    if !nd.kids.is_empty() { out.extend_from_slice(&[0u8; 13]); }
    let end = out.len() as u32;
    out[start..start + 4].copy_from_slice(&end.to_le_bytes());
    out[start + 4..start + 8].copy_from_slice(&(nd.props.len() as u32).to_le_bytes());
    out[start + 8..start + 12].copy_from_slice(&(plen as u32).to_le_bytes());
}

fn p70(name: &'static str, v: [f64; 3]) -> N {
    n("P", vec![P::S(name), P::S("Vector3D"), P::S("Vector"), P::S("A"), P::F64(v[0]), P::F64(v[1]), P::F64(v[2])], vec![])
}

/// FBX dengan 1 segitiga, Z-up, cm, mesh di-scale 100x lewat Model, parent Model dengan translasi.
fn make_fbx() -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(b"Kaydara FBX Binary  \0\x1a\0");
    o.extend_from_slice(&7400u32.to_le_bytes());
    let gs = n("GlobalSettings", vec![], vec![n("Properties70", vec![], vec![
        n("P", vec![P::S("UpAxis"), P::S("int"), P::S("Integer"), P::S(""), P::F64(2.0)], vec![]),
        n("P", vec![P::S("UnitScaleFactor"), P::S("double"), P::S("Number"), P::S(""), P::F64(1.0)], vec![]),
    ])]);
    let geo = n("Geometry", vec![P::I64(10), P::S("G\0\x01Geometry"), P::S("Mesh")], vec![
        n("Vertices", vec![P::AF64(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])], vec![]),
        n("PolygonVertexIndex", vec![P::AI32(vec![0, 1, -3])], vec![]),
    ]);
    let model = n("Model", vec![P::I64(20), P::S("M"), P::S("Mesh")], vec![n("Properties70", vec![], vec![p70("Lcl Scaling", [100.0, 100.0, 100.0])])]);
    let parent = n("Model", vec![P::I64(30), P::S("P"), P::S("Null")], vec![n("Properties70", vec![], vec![p70("Lcl Translation", [0.0, 0.0, 100.0])])]);
    let objects = n("Objects", vec![], vec![geo, model, parent]);
    let con = n("Connections", vec![], vec![
        n("C", vec![P::S("OO"), P::I64(10), P::I64(20)], vec![]),
        n("C", vec![P::S("OO"), P::I64(20), P::I64(30)], vec![]),
        n("C", vec![P::S("OO"), P::I64(30), P::I64(0)], vec![]),
    ]);
    for x in [&gs, &objects, &con] { w(&mut o, x); }
    o.extend_from_slice(&[0u8; 13]);
    o
}

#[test]
fn fbx_roundtrip_transform_and_axes() {
    let m = fbx::load_fbx(&make_fbx()).unwrap();
    assert_eq!(m.positions.len(), 3);
    // v(1,0,0): scale100 -> (100,0,0); +T(0,0,100) -> (100,0,100); cm->m (x0.01) -> (1,0,1); Z-up->Y-up (x,z,-y) -> (1,1,0)
    let p = m.positions[1];
    assert!((p[0] - 1.0).abs() < 1e-4 && (p[1] - 1.0).abs() < 1e-4 && p[2].abs() < 1e-4, "{:?}", p);
    // v(0,0,1): (0,0,100)+(0,0,100)=(0,0,200)->(0,0,2)->(0,2,0)
    let q = m.positions[2];
    assert!((q[1] - 2.0).abs() < 1e-4, "{:?}", q);
}

#[test]
fn fbx_ascii_rejected() {
    assert!(fbx::load_fbx(b"; FBX 7.4.0 project file\n").unwrap_err().contains("ASCII"));
}
