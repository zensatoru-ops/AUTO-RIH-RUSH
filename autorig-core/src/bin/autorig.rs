use autorig_core::*;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("pakai: autorig <input.obj|fbx> <output.glb> [--no-fingers] [--spine N] [--up y|z] [--facing +z|-z] [--iters N]");
        std::process::exit(2);
    }
    let mut o = Options::default();
    let mut i = 3;
    while i < a.len() {
        match a[i].as_str() {
            "--no-fingers" => o.fingers = false,
            "--spine" => { i += 1; o.spine_count = a[i].parse().unwrap_or(3); }
            "--iters" => { i += 1; o.smooth_iters = a[i].parse().unwrap_or(8); }
            "--up" => { i += 1; o.up = if a[i] == "z" { UpAxis::Z } else { UpAxis::Y }; }
            "--facing" => { i += 1; o.facing = Some(if a[i].starts_with('-') { -1.0 } else { 1.0 }); }
            x => eprintln!("opsi diabaikan: {x}"),
        }
        i += 1;
    }
    let mut mesh = match load_model(&PathBuf::from(&a[1])) { Ok(m) => m, Err(e) => { eprintln!("Gagal memuat: {e}"); std::process::exit(1) } };
    let rig = match rig(&mut mesh, &o) { Ok(r) => r, Err(e) => { eprintln!("Gagal rig: {e}"); std::process::exit(1) } };
    let lm = &rig.landmarks;
    println!("verts={} tris={} bones={} tinggi={:.3} facing={:+} crotch={:.3}{} neck={:.3}",
        mesh.positions.len(), mesh.indices.len() / 3, rig.bones.len(), lm.height, lm.facing, lm.crotch_y,
        if lm.crotch_found { "" } else { " (fallback)" }, lm.neck_y);
    std::fs::write(&a[2], export_glb(&mesh, &rig)).expect("tulis gagal");
    println!("ditulis {}", a[2]);
}
