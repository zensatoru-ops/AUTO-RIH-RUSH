//! autorig-core: auto-rig mesh humanoid (OBJ/FBX) -> GLB ber-skin. Tanpa dependensi.
pub mod analysis;
pub mod fbx;
pub mod gltf;
pub mod inflate;
pub mod math;
pub mod mesh;
pub mod obj;
pub mod skeleton;
pub mod skin;

use analysis::{Landmarks, Slices};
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
    pub smooth_iters: usize,
    pub sharpness: f32,
    /// None = deteksi otomatis; Some(1.0) menghadap +Z, Some(-1.0) menghadap -Z
    pub facing: Option<f32>,
}

impl Default for Options {
    fn default() -> Self {
        Options { up: UpAxis::Auto, spine_count: 3, fingers: true, smooth_iters: 8, sharpness: 3.0, facing: None }
    }
}

pub struct Rig {
    pub bones: Vec<Bone>,
    pub weights: Vec<VW>,
    pub landmarks: Landmarks,
}

pub fn load_model(path: &Path) -> Result<Mesh, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "obj" => obj::parse_obj(&String::from_utf8_lossy(&std::fs::read(path).map_err(|e| e.to_string())?)),
        "fbx" => fbx::load_fbx(&std::fs::read(path).map_err(|e| e.to_string())?),
        _ => Err(format!("Format .{ext} tidak didukung (pakai .obj atau .fbx)")),
    }
}

/// Putar mesh agar Y-up dan lengan (T-pose) sepanjang X.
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

/// Orientasi mesh (in-place) lalu hasilkan rig.
pub fn rig(mesh: &mut Mesh, o: &Options) -> Result<Rig, String> {
    orient(mesh, o.up);
    let sl = Slices::build(mesh, 200);
    let lm = analysis::detect(mesh, &sl, o.facing)?;
    let bones = skeleton::build(mesh, &sl, &lm, &SkelParams { spine_count: o.spine_count, fingers: o.fingers });
    let weights = skin::compute(mesh, &bones, &lm, &SkinParams { sharpness: o.sharpness, smooth_iters: o.smooth_iters, smooth_alpha: 0.5 });
    Ok(Rig { bones, weights, landmarks: lm })
}

pub fn export_glb(mesh: &Mesh, rig: &Rig) -> Vec<u8> { gltf::export_glb(mesh, &rig.bones, &rig.weights) }
