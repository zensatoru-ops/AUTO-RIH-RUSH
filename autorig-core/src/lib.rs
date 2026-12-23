//! autorig-core: auto-rig mesh humanoid (OBJ/FBX) -> GLB ber-skin. Tanpa dependensi.
pub mod analysis;
pub mod fbx;
pub mod gltf;
pub mod graph;
pub mod markers;
pub mod pick;
pub mod inflate;
pub mod math;
pub mod mesh;
pub mod obj;
pub mod skeleton;
pub mod skin;

use graph::Graph;
use markers::{Frame, MarkerSet, Resolved};
use mesh::Mesh;
use skeleton::{Bone, SkelParams};
use skin::{SkinParams, VW};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpAxis { Auto, Y, Z }

#[derive(Clone, Debug)]
pub struct Options {
    pub up: UpAxis,
    pub spine_count: usize,
    pub fingers: bool,
    pub ik_bones: bool,
    pub smooth_iters: usize,
    pub sharpness: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options { up: UpAxis::Auto, spine_count: 3, fingers: true, ik_bones: true, smooth_iters: 6, sharpness: 3.0 }
    }
}

#[derive(Debug)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub weights: Vec<VW>,
    pub frame: Frame,
}

pub fn load_model(path: &Path) -> Result<Mesh, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "obj" => obj::parse_obj(&String::from_utf8_lossy(&std::fs::read(path).map_err(|e| e.to_string())?)),
        "fbx" => fbx::load_fbx(&std::fs::read(path).map_err(|e| e.to_string())?),
        _ => Err(format!("Format .{ext} tidak didukung (pakai .obj atau .fbx)")),
    }
}

/// Putar mesh agar Y-up (dan lengan di sepanjang X bila T/A-pose). Hanya untuk marker otomatis / tampilan awal.
pub fn orient(mesh: &mut Mesh, up: UpAxis) {
    let (mn, mx) = mesh.bounds();
    let ext = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
    let z_up = match up { UpAxis::Z => true, UpAxis::Y => false, UpAxis::Auto => ext[2] > ext[1] };
    if z_up { mesh.map_positions(|p| [p[0], p[2], -p[1]]); }
    let (mn, mx) = mesh.bounds();
    if (mx[2] - mn[2]) > (mx[0] - mn[0]) * 1.05 {
        mesh.map_positions(|p| [p[2], p[1], -p[0]]);
    }
}

/// Hanya pastikan Y-up (untuk tampilan). Pose bebas, tidak diputar lagi.
pub fn fix_up(mesh: &mut Mesh) {
    let (mn, mx) = mesh.bounds();
    if mx[2] - mn[2] > mx[1] - mn[1] { mesh.map_positions(|p| [p[0], p[2], -p[1]]); }
}

/// Rig dari marker. Mesh diubah (in-place) ke koordinat kanonis: X = kiri karakter, Y = atas, Z = depan, kaki di y=0.
pub fn rig_with_markers(mesh: &mut Mesh, mk: &MarkerSet, o: &Options) -> Result<Rig, String> {
    let miss = mk.missing_required();
    if !miss.is_empty() {
        return Err(format!("Marker belum lengkap: {}", miss.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")));
    }
    let fr = mk.frame()?;
    mesh.map_positions(|p| fr.to_local(p));
    let (mn, _) = mesh.bounds();
    let ground = mn[1];
    mesh.map_positions(|p| [p[0], p[1] - ground, p[2]]);
    let res = Resolved::build(mk, &fr, ground);
    let g = Graph::build(mesh);
    let bones = skeleton::build(mesh, &g, &res, &SkelParams { spine_count: o.spine_count, fingers: o.fingers, ik_bones: o.ik_bones })?;
    let weights = skin::compute(mesh, &g, &bones, &SkinParams { sharpness: o.sharpness, smooth_iters: o.smooth_iters, smooth_alpha: 0.5 });
    Ok(Rig { bones, weights, frame: fr })
}

pub fn export_glb(mesh: &Mesh, rig: &Rig) -> Vec<u8> { gltf::export_glb(mesh, &rig.bones, &rig.weights) }
