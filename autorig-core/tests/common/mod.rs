#![allow(dead_code)]
use autorig_core::mesh::Mesh;
use std::collections::HashMap;

type B = ([f32; 3], [f32; 3]); // min, max

fn inb(p: [f32; 3], b: &B) -> bool { (0..3).all(|i| p[i] >= b.0[i] && p[i] <= b.1[i]) }

/// Humanoid voxel, lengan menggantung (celah 0.04 dari badan), siku ditekuk 90° ke depan.
/// Satu permukaan tersambung (lengan menempel di bahu). Menghadap +Z, Y-up, tinggi 1.8.
pub fn voxel_humanoid() -> Mesh { voxel_humanoid_pose(false) }

/// tpose=true: lengan lurus ke samping (untuk uji marker otomatis).
pub fn voxel_humanoid_pose(tpose: bool) -> Mesh {
    let mut boxes: Vec<B> = vec![
        ([-0.18, 0.925, -0.10], [0.18, 1.475, 0.10]),   // torso
        ([-0.17, 0.875, -0.09], [0.17, 1.125, 0.09]),   // pelvis
        ([-0.04, 1.46, -0.04], [0.04, 1.58, 0.04]),     // leher
        ([-0.09, 1.56, -0.10], [0.09, 1.80, 0.10]),     // kepala
        ([-0.015, 1.64, 0.10], [0.015, 1.68, 0.13]),    // hidung
    ];
    for s in [1.0f32, -1.0] {
        let x = |a: f32, b: f32| -> (f32, f32) { let (p, q) = (s * a, s * b); (p.min(q), p.max(q)) };
        let mk = |xr: (f32, f32), y: (f32, f32), z: (f32, f32)| -> B { ([xr.0, y.0, z.0], [xr.1, y.1, z.1]) };
        boxes.push(mk(x(0.03, 0.15), (0.0, 0.9), (-0.06, 0.06)));       // kaki
        boxes.push(mk(x(0.03, 0.15), (0.0, 0.08), (-0.08, 0.22)));      // telapak
        if tpose {
            boxes.push(mk(x(0.17, 0.80), (1.38, 1.46), (-0.05, 0.05)));
            boxes.push(mk(x(0.80, 0.95), (1.37, 1.47), (-0.06, 0.06)));
        } else {
        boxes.push(mk(x(0.17, 0.30), (1.40, 1.47), (-0.05, 0.05)));     // bahu
        boxes.push(mk(x(0.22, 0.30), (1.14, 1.47), (-0.05, 0.05)));     // lengan atas
        boxes.push(mk(x(0.22, 0.30), (1.10, 1.18), (-0.05, 0.30)));     // lengan bawah
        boxes.push(mk(x(0.215, 0.305), (1.09, 1.19), (0.30, 0.42)));    // tangan
        }
    }
    let v = 0.015f32;
    let (ox, oy, oz) = (-1.02f32, 0.0f32, -0.14f32);
    let (nx, ny, nz) = (137usize, 122usize, 40usize);
    let solid = |i: usize, j: usize, k: usize| -> bool {
        let c = [ox + (i as f32 + 0.5) * v, oy + (j as f32 + 0.5) * v, oz + (k as f32 + 0.5) * v];
        boxes.iter().any(|b| inb(c, b))
    };
    let mut occ = vec![false; nx * ny * nz];
    for i in 0..nx { for j in 0..ny { for k in 0..nz { occ[(i * ny + j) * nz + k] = solid(i, j, k); } } }
    let at = |i: i64, j: i64, k: i64| -> bool {
        if i < 0 || j < 0 || k < 0 || i >= nx as i64 || j >= ny as i64 || k >= nz as i64 { false } else { occ[((i as usize) * ny + j as usize) * nz + k as usize] }
    };
    let mut m = Mesh::default();
    let mut vid: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut corner = |m: &mut Mesh, i: i64, j: i64, k: i64| -> u32 {
        *vid.entry((i, j, k)).or_insert_with(|| {
            m.positions.push([ox + i as f32 * v, oy + j as f32 * v, oz + k as f32 * v]);
            m.uvs.push([0.0, 0.0]);
            (m.positions.len() - 1) as u32
        })
    };
    for i in 0..nx as i64 { for j in 0..ny as i64 { for k in 0..nz as i64 {
        if !at(i, j, k) { continue; }
        for (d, (di, dj, dk)) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)].iter().enumerate() {
            if at(i + di, j + dj, k + dk) { continue; }
            // 4 sudut muka
            let (a, b, c, e) = match d {
                0 => ((i + 1, j, k), (i + 1, j + 1, k), (i + 1, j + 1, k + 1), (i + 1, j, k + 1)),
                1 => ((i, j, k), (i, j, k + 1), (i, j + 1, k + 1), (i, j + 1, k)),
                2 => ((i, j + 1, k), (i, j + 1, k + 1), (i + 1, j + 1, k + 1), (i + 1, j + 1, k)),
                3 => ((i, j, k), (i + 1, j, k), (i + 1, j, k + 1), (i, j, k + 1)),
                4 => ((i, j, k + 1), (i + 1, j, k + 1), (i + 1, j + 1, k + 1), (i, j + 1, k + 1)),
                _ => ((i, j, k), (i, j + 1, k), (i + 1, j + 1, k), (i + 1, j, k)),
            };
            let (a, b, c, e) = (corner(&mut m, a.0, a.1, a.2), corner(&mut m, b.0, b.1, b.2), corner(&mut m, c.0, c.1, c.2), corner(&mut m, e.0, e.1, e.2));
            m.indices.extend_from_slice(&[a, b, c, a, c, e]);
        }
    } } }
    m
}

pub type V3 = [f32; 3];

/// Rotasi sembarang untuk menguji kemandirian orientasi.
pub fn rot(p: V3) -> V3 {
    // Rx(-90) lalu Ry(40°)
    let q = [p[0], p[2], -p[1]];
    let (s, c) = 40f32.to_radians().sin_cos();
    [c * q[0] + s * q[2] + 3.0, q[1] - 0.5, -s * q[0] + c * q[2] - 2.0]
}

pub fn body_markers() -> Vec<(autorig_core::markers::Kind, V3)> {
    use autorig_core::markers::Kind::*;
    vec![
        (Root, [0.0, 1.0, 0.0]), (Neck, [0.0, 1.475, 0.0]), (Chin, [0.0, 1.57, 0.09]),
        (Shoulder, [0.26, 1.43, 0.0]), (Hand, [0.26, 1.14, 0.30]), (Foot, [0.09, 0.08, 0.0]),
    ]
}

pub fn face_markers() -> Vec<(autorig_core::markers::Kind, V3)> {
    use autorig_core::markers::Kind::*;
    vec![
        (Eye, [0.045, 1.70, 0.09]), (Brow, [0.045, 1.73, 0.095]), (Nose, [0.0, 1.66, 0.125]),
        (Mouth, [0.03, 1.60, 0.095]), (LipTop, [0.0, 1.61, 0.095]), (LipBottom, [0.0, 1.59, 0.095]), (Ear, [0.09, 1.68, 0.0]),
    ]
}
