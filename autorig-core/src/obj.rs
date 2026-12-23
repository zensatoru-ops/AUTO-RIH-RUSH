use crate::mesh::Mesh;
use std::collections::HashMap;

pub fn parse_obj(text: &str) -> Result<Mesh, String> {
    let mut vs: Vec<[f32; 3]> = Vec::new();
    let mut vts: Vec<[f32; 2]> = Vec::new();
    let mut mesh = Mesh::default();
    let mut map: HashMap<(usize, usize), u32> = HashMap::new();
    let f32p = |s: Option<&str>| -> Result<f32, String> {
        s.ok_or("OBJ: angka kurang")?.parse::<f32>().map_err(|e| format!("OBJ: {e}"))
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(r) = line.strip_prefix("v ") {
            let mut it = r.split_whitespace();
            vs.push([f32p(it.next())?, f32p(it.next())?, f32p(it.next())?]);
        } else if let Some(r) = line.strip_prefix("vt ") {
            let mut it = r.split_whitespace();
            vts.push([f32p(it.next())?, f32p(it.next()).unwrap_or(0.0)]);
        } else if let Some(r) = line.strip_prefix("f ") {
            let mut face: Vec<u32> = Vec::new();
            for tok in r.split_whitespace() {
                let mut it = tok.split('/');
                let vi: i64 = it.next().and_then(|s| s.parse().ok()).ok_or("OBJ: indeks face rusak")?;
                let ti: Option<i64> = it.next().and_then(|s| s.parse().ok());
                let vi = if vi < 0 { vs.len() as i64 + vi } else { vi - 1 };
                if vi < 0 || vi as usize >= vs.len() { return Err("OBJ: indeks vertex di luar jangkauan".into()); }
                let ti = ti.map(|t| if t < 0 { vts.len() as i64 + t } else { t - 1 })
                    .filter(|&t| t >= 0 && (t as usize) < vts.len()).map(|t| t as usize).unwrap_or(usize::MAX);
                let key = (vi as usize, ti);
                let idx = *map.entry(key).or_insert_with(|| {
                    mesh.positions.push(vs[key.0]);
                    if ti != usize::MAX { mesh.has_uv = true; mesh.uvs.push(vts[ti]); } else { mesh.uvs.push([0.0, 0.0]); }
                    (mesh.positions.len() - 1) as u32
                });
                face.push(idx);
            }
            for k in 1..face.len().saturating_sub(1) {
                mesh.indices.extend_from_slice(&[face[0], face[k], face[k + 1]]);
            }
        }
    }
    if mesh.indices.is_empty() { return Err("OBJ: tidak ada face".into()); }
    Ok(mesh)
}
