// Boxes and probe quads written as a prepared GLB.
use gltf::binary::{Glb, Header};
use serde_json::{json, Value};

pub type Point = [f32; 3];
pub type Quad = [Point; 4];

#[derive(Clone, Copy)]
pub struct Solid {
    pub lo: Point,
    pub hi: Point,
    pub color: f32,
}

impl Solid {
    /// The six faces, wound so that their normals point outwards.
    pub fn quads(&self) -> [Quad; 6] {
        [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ]
        .map(|face| {
            face.map(|i| {
                [0, 1, 2].map(|k| {
                    if i >> k & 1 == 1 {
                        self.hi[k]
                    } else {
                        self.lo[k]
                    }
                })
            })
        })
    }
}

pub struct Mesh {
    pub quads: Vec<Quad>,
    pub color: f32,
    pub role: &'static str,
    /// Two coordinates for each of the six vertices of a quad.
    pub uv: Option<Vec<f32>>,
}

#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffer {
    fn push(&mut self, values: &[f32], width: usize) -> usize {
        let offset = self.bytes.len();
        self.bytes
            .extend(values.iter().flat_map(|v| v.to_le_bytes()));
        self.views.push(
            json!({"buffer": 0, "byteOffset": offset, "byteLength": self.bytes.len() - offset}),
        );
        let limit = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
            (0..width)
                .map(|k| {
                    let column = values.iter().skip(k).step_by(width).copied();
                    column.reduce(pick).unwrap()
                })
                .collect()
        };
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": 5126, "count": values.len() / width,
            "type": format!("VEC{width}"), "min": limit(f32::min), "max": limit(f32::max)
        }));
        self.accessors.len() - 1
    }
}

pub fn glb(meshes: &[Mesh]) -> Vec<u8> {
    let mut buffer = Buffer::default();
    let mut list = vec![];
    let mut materials = vec![];
    for mesh in meshes {
        let corners = mesh
            .quads
            .iter()
            .flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q[i]));
        let xyz: Vec<f32> = corners.flatten().collect();
        let mut attributes = json!({"POSITION": buffer.push(&xyz, 3)});
        if let Some(uv) = &mesh.uv {
            attributes["TEXCOORD_1"] = buffer.push(uv, 2).into();
        }
        let c = mesh.color;
        materials.push(json!({"pbrMetallicRoughness": {"baseColorFactor": [c, c, c, 1]}}));
        list.push(
            json!({"primitives": [{"attributes": attributes, "material": list.len(),
            "extras": {"lightbakeRole": mesh.role}}]}),
        );
    }
    let nodes: Vec<_> = (0..list.len()).map(|i| json!({"mesh": i})).collect();
    let doc = json!({
        "asset": {"version": "2.0"}, "buffers": [{"byteLength": buffer.bytes.len()}],
        "bufferViews": buffer.views, "accessors": buffer.accessors,
        "materials": materials, "meshes": list, "nodes": nodes,
        "scenes": [{"nodes": (0..nodes.len()).collect::<Vec<_>>()}]
    });
    Glb {
        header: Header {
            magic: *b"glTF",
            version: 2,
            length: 0,
        },
        json: serde_json::to_vec(&doc).unwrap().into(),
        bin: Some(buffer.bytes.into()),
    }
    .to_vec()
    .unwrap()
}
