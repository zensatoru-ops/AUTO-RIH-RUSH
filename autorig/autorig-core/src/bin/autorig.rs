use autorig_core::markers::{auto_markers, MarkerSet};
use autorig_core::*;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("pakai: autorig <input.obj|fbx> <output.glb> [--markers f.markers] [--save-markers f.markers]\n       [--no-fingers] [--no-ik] [--spine N] [--iters N] [--up y|z]\nTanpa --markers: marker tubuh ditebak otomatis (butuh T/A-pose).");
        std::process::exit(2);
    }
    let mut o = Options::default();
    let (mut mfile, mut msave): (Option<String>, Option<String>) = (None, None);
    let mut i = 3;
    while i < a.len() {
        match a[i].as_str() {
            "--no-fingers" => o.fingers = false,
            "--no-ik" => o.ik_bones = false,
            "--spine" => { i += 1; o.spine_count = a[i].parse().unwrap_or(3); }
            "--iters" => { i += 1; o.smooth_iters = a[i].parse().unwrap_or(6); }
            "--up" => { i += 1; o.up = if a[i] == "z" { UpAxis::Z } else { UpAxis::Y }; }
            "--markers" => { i += 1; mfile = Some(a[i].clone()); }
            "--save-markers" => { i += 1; msave = Some(a[i].clone()); }
            x => eprintln!("opsi diabaikan: {x}"),
        }
        i += 1;
    }
    let die = |e: String| -> ! { eprintln!("Gagal: {e}"); std::process::exit(1) };
    let mut mesh = load_model(&PathBuf::from(&a[1])).unwrap_or_else(|e| die(e));
    let mk: MarkerSet = match &mfile {
        Some(f) => MarkerSet::from_text(&std::fs::read_to_string(f).unwrap_or_else(|e| die(e.to_string()))).unwrap_or_else(|e| die(e)),
        None => { orient(&mut mesh, o.up); auto_markers(&mesh).unwrap_or_else(|e| die(e)) }
    };
    if let Some(f) = &msave { std::fs::write(f, mk.to_text()).unwrap(); }
    let t = std::time::Instant::now();
    let rig = rig_with_markers(&mut mesh, &mk, &o).unwrap_or_else(|e| die(e));
    println!("verts={} tris={} bones={} (deform={}) waktu={:.2}s", mesh.positions.len(), mesh.indices.len() / 3,
        rig.bones.len(), rig.bones.iter().filter(|b| b.deform).count(), t.elapsed().as_secs_f32());
    std::fs::write(&a[2], export_glb(&mesh, &rig)).expect("tulis gagal");
    println!("ditulis {}", a[2]);
}
