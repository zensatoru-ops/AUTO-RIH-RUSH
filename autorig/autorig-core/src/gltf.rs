//! Ekspor GLB 2.0 dengan skin (skeleton + bobot).
use crate::mesh::Mesh;
use crate::skeleton::Bone;
use crate::skin::VW;

fn pad4(v: &mut Vec<u8>, fill: u8) { while v.len() % 4 != 0 { v.push(fill); } }
fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

pub fn export_glb(mesh: &Mesh, bones: &[Bone], weights: &[VW]) -> Vec<u8> {
    let n = mesh.positions.len();
    let normals = mesh.normals();
    let (mn, mx) = mesh.bounds();
    let mut bin: Vec<u8> = Vec::new();
    // (offset, length, target)
    let mut views: Vec<(usize, usize, Option<u32>)> = Vec::new();
    let mut push_view = |bin: &mut Vec<u8>, data: &[u8], target: Option<u32>| -> usize {
        pad4(bin, 0);
        let off = bin.len();
        bin.extend_from_slice(data);
        views.push((off, data.len(), target));
        views.len() - 1
    };
    let f32b = |v: &[f32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };

    let pos: Vec<f32> = mesh.positions.iter().flat_map(|p| p.iter().cloned()).collect();
    let nor: Vec<f32> = normals.iter().flat_map(|p| p.iter().cloned()).collect();
    let uv: Vec<f32> = mesh.uvs.iter().flat_map(|p| p.iter().cloned()).collect();
    let jnt: Vec<u8> = weights.iter().flat_map(|w| w.iter().flat_map(|x| x.0.to_le_bytes())).collect();
    let wgt: Vec<f32> = weights.iter().flat_map(|w| w.iter().map(|x| x.1)).collect();
    let idx: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
    let ibm: Vec<f32> = bones.iter().flat_map(|b| {
        let h = b.head;
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -h[0], -h[1], -h[2], 1.0]
    }).collect();

    let v_pos = push_view(&mut bin, &f32b(&pos), Some(34962));
    let v_nor = push_view(&mut bin, &f32b(&nor), Some(34962));
    let v_uv = if mesh.has_uv { Some(push_view(&mut bin, &f32b(&uv), Some(34962))) } else { None };
    let v_jnt = push_view(&mut bin, &jnt, Some(34962));
    let v_wgt = push_view(&mut bin, &f32b(&wgt), Some(34962));
    let v_idx = push_view(&mut bin, &idx, Some(34963));
    let v_ibm = push_view(&mut bin, &f32b(&ibm), None);
    pad4(&mut bin, 0);

    // accessors
    let mut acc: Vec<String> = Vec::new();
    let mut a = |view: usize, ct: u32, count: usize, ty: &str, extra: &str| -> usize {
        acc.push(format!("{{\"bufferView\":{view},\"componentType\":{ct},\"count\":{count},\"type\":\"{ty}\"{extra}}}"));
        acc.len() - 1
    };
    let a_pos = a(v_pos, 5126, n, "VEC3", &format!(",\"min\":[{},{},{}],\"max\":[{},{},{}]", mn[0], mn[1], mn[2], mx[0], mx[1], mx[2]));
    let a_nor = a(v_nor, 5126, n, "VEC3", "");
    let a_uv = v_uv.map(|v| a(v, 5126, n, "VEC2", ""));
    let a_jnt = a(v_jnt, 5123, n, "VEC4", "");
    let a_wgt = a(v_wgt, 5126, n, "VEC4", "");
    let a_idx = a(v_idx, 5125, mesh.indices.len(), "SCALAR", "");
    let a_ibm = a(v_ibm, 5126, bones.len(), "MAT4", "");

    // nodes
    let nb = bones.len();
    let mut nodes: Vec<String> = Vec::new();
    for (i, b) in bones.iter().enumerate() {
        let ph = b.parent.map(|p| bones[p].head).unwrap_or([0.0; 3]);
        let t = [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]];
        let ch: Vec<String> = bones.iter().enumerate().filter(|(_, c)| c.parent == Some(i)).map(|(j, _)| j.to_string()).collect();
        let children = if ch.is_empty() { String::new() } else { format!(",\"children\":[{}]", ch.join(",")) };
        nodes.push(format!("{{\"name\":\"{}\",\"translation\":[{},{},{}]{}}}", esc(&b.name), t[0], t[1], t[2], children));
    }
    nodes.push(format!("{{\"name\":\"Mesh\",\"mesh\":0,\"skin\":0}}"));
    let roots: String = bones.iter().enumerate().filter(|(_, b)| b.parent.is_none()).map(|(i, _)| i.to_string()).chain(std::iter::once(nb.to_string())).collect::<Vec<_>>().join(",");
    let joints: Vec<String> = (0..nb).map(|i| i.to_string()).collect();

    let mut attrs = format!("\"POSITION\":{a_pos},\"NORMAL\":{a_nor}");
    if let Some(u) = a_uv { attrs += &format!(",\"TEXCOORD_0\":{u}"); }
    attrs += &format!(",\"JOINTS_0\":{a_jnt},\"WEIGHTS_0\":{a_wgt}");

    let views_json: Vec<String> = views.iter().map(|(o, l, t)| match t {
        Some(t) => format!("{{\"buffer\":0,\"byteOffset\":{o},\"byteLength\":{l},\"target\":{t}}}"),
        None => format!("{{\"buffer\":0,\"byteOffset\":{o},\"byteLength\":{l}}}"),
    }).collect();

    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"autorig-core\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{roots}]}}],\
\"nodes\":[{}],\"meshes\":[{{\"name\":\"Mesh\",\"primitives\":[{{\"attributes\":{{{attrs}}},\"indices\":{a_idx},\"material\":0}}]}}],\
\"materials\":[{{\"name\":\"Default\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[0.8,0.8,0.8,1],\"metallicFactor\":0}}}}],\
\"skins\":[{{\"name\":\"Armature\",\"inverseBindMatrices\":{a_ibm},\"skeleton\":0,\"joints\":[{}]}}],\
\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        nodes.join(","), joints.join(","), acc.join(","), views_json.join(","), bin.len());

    let mut jb = json.into_bytes();
    pad4(&mut jb, b' ');
    let total = 12 + 8 + jb.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(jb.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&jb);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}
