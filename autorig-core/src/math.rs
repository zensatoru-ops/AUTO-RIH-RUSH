//! Matematika kecil tanpa dependensi.
pub type V3 = [f32; 3];

#[inline] pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
#[inline] pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
#[inline] pub fn mul(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
#[inline] pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline] pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline] pub fn len(a: V3) -> f32 { dot(a, a).sqrt() }
#[inline] pub fn norm(a: V3) -> V3 { let l = len(a); if l < 1e-12 { a } else { mul(a, 1.0 / l) } }
#[inline] pub fn lerp(a: V3, b: V3, t: f32) -> V3 { add(mul(a, 1.0 - t), mul(b, t)) }
#[inline] pub fn dist(a: V3, b: V3) -> f32 { len(sub(a, b)) }

/// Jarak titik p ke segmen a-b.
pub fn seg_dist(p: V3, a: V3, b: V3) -> f32 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 < 1e-12 { 0.0 } else { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) };
    dist(p, add(a, mul(ab, t)))
}

/// Matriks 4x4 row-major, titik sebagai vektor kolom (M * p).
#[derive(Clone, Copy, Debug)]
pub struct M4(pub [[f64; 4]; 4]);

impl M4 {
    pub fn identity() -> M4 {
        let mut m = [[0.0; 4]; 4];
        for i in 0..4 { m[i][i] = 1.0; }
        M4(m)
    }
    pub fn mul(&self, o: &M4) -> M4 {
        let mut r = [[0.0; 4]; 4];
        for i in 0..4 { for j in 0..4 { for k in 0..4 { r[i][j] += self.0[i][k] * o.0[k][j]; } } }
        M4(r)
    }
    pub fn translate(t: [f64; 3]) -> M4 {
        let mut m = M4::identity();
        for i in 0..3 { m.0[i][3] = t[i]; }
        m
    }
    pub fn scale(s: [f64; 3]) -> M4 {
        let mut m = M4::identity();
        for i in 0..3 { m.0[i][i] = s[i]; }
        m
    }
    /// Euler derajat, urutan FBX "XYZ": X diterapkan pertama => R = Rz*Ry*Rx.
    pub fn rot_xyz_deg(r: [f64; 3]) -> M4 {
        let (sx, cx) = r[0].to_radians().sin_cos();
        let (sy, cy) = r[1].to_radians().sin_cos();
        let (sz, cz) = r[2].to_radians().sin_cos();
        let rx = M4([[1.0, 0.0, 0.0, 0.0], [0.0, cx, -sx, 0.0], [0.0, sx, cx, 0.0], [0.0, 0.0, 0.0, 1.0]]);
        let ry = M4([[cy, 0.0, sy, 0.0], [0.0, 1.0, 0.0, 0.0], [-sy, 0.0, cy, 0.0], [0.0, 0.0, 0.0, 1.0]]);
        let rz = M4([[cz, -sz, 0.0, 0.0], [sz, cz, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
        rz.mul(&ry).mul(&rx)
    }
    pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }
}
