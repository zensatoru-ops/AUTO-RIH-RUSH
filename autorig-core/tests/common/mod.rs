use autorig_core::mesh::Mesh;

/// Box bersubdivisi (supaya ada banyak vertex/tepi untuk slicing).
pub fn boxm(m: &mut Mesh, c: [f32; 3], s: [f32; 3], n: usize) {
    let mut face = |axis: usize, sign: f32| {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let base = m.positions.len() as u32;
        for i in 0..=n { for j in 0..=n {
            let mut p = [0.0f32; 3];
            p[axis] = c[axis] + sign * s[axis] / 2.0;
            p[u] = c[u] - s[u] / 2.0 + s[u] * i as f32 / n as f32;
            p[v] = c[v] - s[v] / 2.0 + s[v] * j as f32 / n as f32;
            m.positions.push(p); m.uvs.push([0.0, 0.0]);
        } }
        for i in 0..n { for j in 0..n {
            let a = base + (i * (n + 1) + j) as u32; let b = a + 1; let c2 = a + (n + 1) as u32; let d = c2 + 1;
            m.indices.extend_from_slice(&[a, b, d, a, d, c2]);
        } }
    };
    for a in 0..3 { face(a, 1.0); face(a, -1.0); }
}

/// Humanoid T-pose tinggi 1.8, menghadap +Z, Y-up.
pub fn humanoid() -> Mesh {
    let mut m = Mesh::default();
    boxm(&mut m, [0.0, 1.20, 0.0], [0.36, 0.55, 0.20], 6); // torso 0.925..1.475
    boxm(&mut m, [0.0, 1.00, 0.0], [0.34, 0.25, 0.20], 4); // pelvis 0.875..1.125
    boxm(&mut m, [0.0, 1.52, 0.0], [0.08, 0.12, 0.08], 3); // leher
    boxm(&mut m, [0.0, 1.68, 0.0], [0.18, 0.24, 0.20], 5); // kepala top 1.80
    for sx in [1.0f32, -1.0] {
        boxm(&mut m, [sx * 0.09, 0.45, 0.0], [0.12, 0.90, 0.12], 6); // kaki 0..0.9
        boxm(&mut m, [sx * 0.09, 0.04, 0.07], [0.12, 0.08, 0.30], 4); // telapak ke depan
        boxm(&mut m, [sx * 0.60, 1.42, 0.0], [0.84, 0.10, 0.10], 8); // lengan 0.18..1.02
        boxm(&mut m, [sx * 1.10, 1.42, 0.0], [0.16, 0.03, 0.12], 3); // tangan
    }
    m.has_uv = false;
    m
}
