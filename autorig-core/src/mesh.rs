use crate::math::*;

/// Mesh segitiga tunggal. `uvs` selalu sepanjang `positions`.
#[derive(Default, Clone, Debug)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub has_uv: bool,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn bounds(&self) -> (V3, V3) {
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];
        for p in &self.positions {
            for i in 0..3 { mn[i] = mn[i].min(p[i]); mx[i] = mx[i].max(p[i]); }
        }
        (mn, mx)
    }

    pub fn append(&mut self, o: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&o.positions);
        self.uvs.extend_from_slice(&o.uvs);
        self.has_uv |= o.has_uv;
        self.indices.extend(o.indices.iter().map(|i| i + base));
    }

    pub fn map_positions(&mut self, f: impl Fn(V3) -> V3) {
        for p in &mut self.positions { *p = f(*p); }
    }

    /// Normal halus berbobot luas.
    pub fn normals(&self) -> Vec<V3> {
        let mut n = vec![[0.0f32; 3]; self.positions.len()];
        for t in self.indices.chunks_exact(3) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let fn_ = cross(sub(self.positions[b], self.positions[a]), sub(self.positions[c], self.positions[a]));
            for &i in &[a, b, c] { n[i] = add(n[i], fn_); }
        }
        for v in &mut n { *v = norm(*v); if len(*v) < 0.5 { *v = [0.0, 1.0, 0.0]; } }
        n
    }
}
