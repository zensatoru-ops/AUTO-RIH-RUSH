//! Pembaca FBX biner (v7.x): geometri + transform Model + satuan/sumbu atas.
use crate::inflate::zlib_decompress;
use crate::math::M4;
use crate::mesh::Mesh;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Prop {
    Bool(bool), I16(i16), I32(i32), I64(i64), F32(f32), F64(f64),
    Str(String), Raw(Vec<u8>),
    ArrI32(Vec<i32>), ArrI64(Vec<i64>), ArrF32(Vec<f32>), ArrF64(Vec<f64>), ArrBool(Vec<u8>),
}

impl Prop {
    pub fn as_f64(&self) -> Option<f64> {
        match self { Prop::F64(v) => Some(*v), Prop::F32(v) => Some(*v as f64), Prop::I32(v) => Some(*v as f64),
            Prop::I64(v) => Some(*v as f64), Prop::I16(v) => Some(*v as f64), _ => None }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self { Prop::I64(v) => Some(*v), Prop::I32(v) => Some(*v as i64), Prop::I16(v) => Some(*v as i64), _ => None }
    }
    pub fn as_str(&self) -> Option<&str> { if let Prop::Str(s) = self { Some(s) } else { None } }
    pub fn f64_vec(&self) -> Option<Vec<f64>> {
        match self { Prop::ArrF64(v) => Some(v.clone()), Prop::ArrF32(v) => Some(v.iter().map(|x| *x as f64).collect()), _ => None }
    }
    pub fn i32_vec(&self) -> Option<Vec<i32>> {
        match self { Prop::ArrI32(v) => Some(v.clone()), Prop::ArrI64(v) => Some(v.iter().map(|x| *x as i32).collect()), _ => None }
    }
}

#[derive(Debug, Clone)]
pub struct Node { pub name: String, pub props: Vec<Prop>, pub children: Vec<Node> }

impl Node {
    pub fn child(&self, n: &str) -> Option<&Node> { self.children.iter().find(|c| c.name == n) }
}

struct R<'a> { d: &'a [u8], p: usize }

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.p + n > self.d.len() { return Err("FBX: data terpotong".into()); }
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> { Ok(self.take(1)?[0]) }
    fn u32(&mut self) -> Result<u32, String> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    fn u64(&mut self) -> Result<u64, String> { Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap())) }
}

fn read_array(r: &mut R, ty: u8) -> Result<Prop, String> {
    let n = r.u32()? as usize;
    let enc = r.u32()?;
    let clen = r.u32()? as usize;
    let esz = match ty { b'd' | b'l' => 8, b'f' | b'i' => 4, _ => 1 };
    let raw: Vec<u8> = if enc == 1 { zlib_decompress(r.take(clen)?)? } else { r.take(n * esz)?.to_vec() };
    if raw.len() < n * esz { return Err("FBX: array pendek".into()); }
    Ok(match ty {
        b'd' => Prop::ArrF64(raw.chunks_exact(8).take(n).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect()),
        b'f' => Prop::ArrF32(raw.chunks_exact(4).take(n).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()),
        b'l' => Prop::ArrI64(raw.chunks_exact(8).take(n).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()),
        b'i' => Prop::ArrI32(raw.chunks_exact(4).take(n).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()),
        _ => Prop::ArrBool(raw[..n].to_vec()),
    })
}

fn read_prop(r: &mut R) -> Result<Prop, String> {
    let t = r.u8()?;
    Ok(match t {
        b'C' => Prop::Bool(r.u8()? != 0),
        b'Y' => Prop::I16(i16::from_le_bytes(r.take(2)?.try_into().unwrap())),
        b'I' => Prop::I32(r.u32()? as i32),
        b'L' => Prop::I64(r.u64()? as i64),
        b'F' => Prop::F32(f32::from_le_bytes(r.take(4)?.try_into().unwrap())),
        b'D' => Prop::F64(f64::from_le_bytes(r.take(8)?.try_into().unwrap())),
        b'S' => { let n = r.u32()? as usize; Prop::Str(String::from_utf8_lossy(r.take(n)?).replace('\0', "|")) }
        b'R' => { let n = r.u32()? as usize; Prop::Raw(r.take(n)?.to_vec()) }
        b'f' | b'd' | b'l' | b'i' | b'b' => read_array(r, t)?,
        _ => return Err(format!("FBX: tipe properti tidak dikenal '{}'", t as char)),
    })
}

fn read_node(r: &mut R, ver: u32) -> Result<Option<Node>, String> {
    let (end, nprops, plen) = if ver >= 7500 {
        (r.u64()? as usize, r.u64()? as usize, r.u64()? as usize)
    } else {
        (r.u32()? as usize, r.u32()? as usize, r.u32()? as usize)
    };
    let nlen = r.u8()? as usize;
    if end == 0 { return Ok(None); }
    let name = String::from_utf8_lossy(r.take(nlen)?).to_string();
    let pstart = r.p;
    let mut props = Vec::with_capacity(nprops);
    for _ in 0..nprops { props.push(read_prop(r)?); }
    r.p = pstart + plen;
    let mut children = Vec::new();
    while r.p < end {
        match read_node(r, ver)? { Some(c) => children.push(c), None => break }
    }
    if end > r.d.len() { return Err("FBX: offset node di luar file".into()); }
    r.p = end;
    Ok(Some(Node { name, props, children }))
}

pub fn parse_nodes(data: &[u8]) -> Result<(u32, Vec<Node>), String> {
    if data.starts_with(b"; FBX") { return Err("FBX ASCII belum didukung — ekspor ulang sebagai FBX Binary".into()); }
    if data.len() < 27 || &data[..20] != b"Kaydara FBX Binary  " { return Err("Bukan file FBX biner".into()); }
    let ver = u32::from_le_bytes(data[23..27].try_into().unwrap());
    let mut r = R { d: data, p: 27 };
    let mut nodes = Vec::new();
    while r.p + 13 < data.len() {
        match read_node(&mut r, ver)? { Some(n) => nodes.push(n), None => break }
    }
    Ok((ver, nodes))
}

fn prop70(n: &Node, name: &str) -> Option<Vec<f64>> {
    let p70 = n.child("Properties70")?;
    for p in &p70.children {
        if p.name == "P" && p.props.first().and_then(|x| x.as_str()) == Some(name) {
            return Some(p.props.iter().skip(4).filter_map(|x| x.as_f64()).collect());
        }
    }
    None
}

fn v3(v: Option<Vec<f64>>, def: [f64; 3]) -> [f64; 3] {
    match v { Some(v) if v.len() >= 3 => [v[0], v[1], v[2]], _ => def }
}

fn parse_geometry(g: &Node) -> Option<Mesh> {
    let verts = g.child("Vertices")?.props.first()?.f64_vec()?;
    let idx = g.child("PolygonVertexIndex")?.props.first()?.i32_vec()?;
    let mut uv_data: Vec<f64> = vec![];
    let mut uv_idx: Option<Vec<i32>> = None;
    let mut uv_map = String::new();
    if let Some(l) = g.child("LayerElementUV") {
        uv_data = l.child("UV").and_then(|n| n.props.first()).and_then(|p| p.f64_vec()).unwrap_or_default();
        uv_idx = l.child("UVIndex").and_then(|n| n.props.first()).and_then(|p| p.i32_vec());
        uv_map = l.child("MappingInformationType").and_then(|n| n.props.first()).and_then(|p| p.as_str().map(|s| s.to_string())).unwrap_or_default();
    }
    let nv = verts.len() / 3;
    let mut m = Mesh::default();
    let mut map: HashMap<(usize, i64), u32> = HashMap::new();
    let mut poly: Vec<u32> = Vec::new();
    for (k, &raw) in idx.iter().enumerate() {
        let end = raw < 0;
        let v = (if end { !raw } else { raw }) as usize;
        if v >= nv { return None; }
        let slot: i64 = if uv_data.is_empty() { -1 } else {
            let s = match uv_map.as_str() {
                "ByPolygonVertex" => k,
                "ByVertice" | "ByVertex" => v,
                "AllSame" => 0,
                _ => usize::MAX,
            };
            if s == usize::MAX { -1 } else if let Some(ui) = &uv_idx { ui.get(s).map(|x| *x as i64).unwrap_or(-1) } else { s as i64 }
        };
        let slot = if slot >= 0 && (slot as usize) * 2 + 1 < uv_data.len() { slot } else { -1 };
        let oi = *map.entry((v, slot)).or_insert_with(|| {
            m.positions.push([verts[v * 3] as f32, verts[v * 3 + 1] as f32, verts[v * 3 + 2] as f32]);
            if slot >= 0 { let s = slot as usize; m.has_uv = true; m.uvs.push([uv_data[s * 2] as f32, uv_data[s * 2 + 1] as f32]); }
            else { m.uvs.push([0.0, 0.0]); }
            (m.positions.len() - 1) as u32
        });
        poly.push(oi);
        if end {
            for i in 1..poly.len().saturating_sub(1) { m.indices.extend_from_slice(&[poly[0], poly[i], poly[i + 1]]); }
            poly.clear();
        }
    }
    if m.indices.is_empty() { None } else { Some(m) }
}

/// Muat FBX biner -> mesh (meter, Y-up).
pub fn load_fbx(data: &[u8]) -> Result<Mesh, String> {
    let (_ver, nodes) = parse_nodes(data)?;
    let find = |n: &str| nodes.iter().find(|x| x.name == n);

    let (mut up, mut up_sign, mut unit) = (1i64, 1i64, 1.0f64);
    if let Some(gs) = find("GlobalSettings") {
        up = prop70(gs, "UpAxis").and_then(|v| v.first().copied()).map(|v| v as i64).unwrap_or(1);
        up_sign = prop70(gs, "UpAxisSign").and_then(|v| v.first().copied()).map(|v| v as i64).unwrap_or(1);
        unit = prop70(gs, "UnitScaleFactor").and_then(|v| v.first().copied()).unwrap_or(1.0);
    }

    let objects = find("Objects").ok_or("FBX: tidak ada node Objects")?;
    struct Model { local: M4, parent: Option<i64> }
    let mut models: HashMap<i64, Model> = HashMap::new();
    let mut geoms: Vec<(i64, Mesh)> = Vec::new();
    for o in &objects.children {
        let id = o.props.first().and_then(|p| p.as_i64()).unwrap_or(0);
        match o.name.as_str() {
            "Model" => {
                let t = v3(prop70(o, "Lcl Translation"), [0.0; 3]);
                let r = v3(prop70(o, "Lcl Rotation"), [0.0; 3]);
                let s = v3(prop70(o, "Lcl Scaling"), [1.0; 3]);
                let pre = v3(prop70(o, "PreRotation"), [0.0; 3]);
                let local = M4::translate(t).mul(&M4::rot_xyz_deg(pre)).mul(&M4::rot_xyz_deg(r)).mul(&M4::scale(s));
                models.insert(id, Model { local, parent: None });
            }
            "Geometry" => {
                if o.props.get(2).and_then(|p| p.as_str()) == Some("Mesh") {
                    if let Some(m) = parse_geometry(o) { geoms.push((id, m)); }
                }
            }
            _ => {}
        }
    }
    let mut geom_model: HashMap<i64, i64> = HashMap::new();
    if let Some(c) = find("Connections") {
        for e in &c.children {
            if e.name != "C" || e.props.first().and_then(|p| p.as_str()) != Some("OO") { continue; }
            let (Some(a), Some(b)) = (e.props.get(1).and_then(|p| p.as_i64()), e.props.get(2).and_then(|p| p.as_i64())) else { continue };
            if models.contains_key(&a) && models.contains_key(&b) { models.get_mut(&a).unwrap().parent = Some(b); }
            else if models.contains_key(&b) { geom_model.insert(a, b); }
        }
    }
    if geoms.is_empty() { return Err("FBX: tidak ada geometri mesh".into()); }

    let world = |mut id: i64| -> M4 {
        let mut m = M4::identity();
        for _ in 0..64 {
            let Some(md) = models.get(&id) else { break };
            m = md.local.mul(&m);
            match md.parent { Some(p) => id = p, None => break }
        }
        m
    };
    let s = (unit / 100.0) as f64;
    let mut out = Mesh::default();
    for (gid, mut g) in geoms {
        let w = geom_model.get(&gid).map(|&m| world(m)).unwrap_or(M4::identity());
        for p in &mut g.positions {
            let q = w.point([p[0] as f64, p[1] as f64, p[2] as f64]);
            let q = [q[0] * s, q[1] * s, q[2] * s];
            // Konversi ke Y-up
            let q = match (up, up_sign >= 0) {
                (2, true) => [q[0], q[2], -q[1]],
                (2, false) => [q[0], -q[2], q[1]],
                (0, true) => [-q[1], q[0], q[2]],
                (0, false) => [q[1], -q[0], q[2]],
                (_, true) => q,
                (_, false) => [-q[0], -q[1], q[2]],
            };
            *p = [q[0] as f32, q[1] as f32, q[2] as f32];
        }
        out.append(&g);
    }
    Ok(out)
}
