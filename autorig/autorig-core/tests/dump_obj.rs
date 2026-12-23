mod common;
#[test] #[ignore]
fn dump() {
    let m = common::humanoid();
    let mut s = String::new();
    for p in &m.positions { s += &format!("v {} {} {}\n", p[0], p[1], p[2]); }
    for t in m.indices.chunks(3) { s += &format!("f {} {} {}\n", t[0]+1, t[1]+1, t[2]+1); }
    std::fs::write("/tmp/humanoid.obj", s).unwrap();
}
