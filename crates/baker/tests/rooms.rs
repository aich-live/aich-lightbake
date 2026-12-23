// A room with a window shares its floor with a sealed room and a terrace.
// Light must reach the first room and the terrace, and never the sealed one.
use gltf::binary::{Glb, Header};
use lightbake_native::bake;
use serde_json::json;
use std::fs;

const SIZE: usize = 256;

// Floor (first), ceiling, walls around an opening to the west, partition and east walls.
const SOLIDS: [[[f32; 3]; 2]; 10] = [
    [[-0.2, -0.1, -0.2], [5.5, 0., 2.2]],
    [[-0.2, 2., -0.2], [4.32, 2.1, 2.2]],
    [[-0.2, 0., -0.2], [0., 0.8, 2.2]],
    [[-0.2, 1.8, -0.2], [0., 2., 2.2]],
    [[-0.2, 0.8, -0.2], [0., 1.8, 0.4]],
    [[-0.2, 0.8, 1.6], [0., 1.8, 2.2]],
    [[0., 0., -0.2], [4.32, 2., 0.]],
    [[0., 0., 2.], [4.32, 2., 2.2]],
    [[2., 0., 0.], [2.12, 2., 2.]],
    [[4.12, 0., 0.], [4.32, 2., 2.]],
];

fn vertices() -> Vec<[f32; 3]> {
    let faces = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let mut out = vec![];
    for solid in SOLIDS {
        for [a, b, c, d] in faces {
            for i in [a, b, c, a, c, d] {
                out.push([0, 1, 2].map(|axis| solid[i >> axis & 1][axis]));
            }
        }
    }
    out
}

fn glb(points: &[[f32; 3]]) -> Vec<u8> {
    let bin: Vec<u8> = points
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let doc = json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":bin.len()}],
        "bufferViews":[{"buffer":0,"byteLength":bin.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":points.len(),"type":"VEC3",
            "min":[-0.2,-0.1,-0.2],"max":[5.5,2.1,2.2]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}],
        "scenes":[{"nodes":[0]}]
    });
    Glb {
        header: Header {
            magic: *b"glTF",
            version: 2,
            length: 0,
        },
        json: serde_json::to_vec(&doc).unwrap().into(),
        bin: Some(bin.into()),
    }
    .to_vec()
    .unwrap()
}

struct Floor {
    points: Vec<[f32; 3]>,
    uv: Vec<f32>,
    map: Vec<u8>,
}

impl Floor {
    fn bake() -> Self {
        let points = vertices();
        let dir = std::env::temp_dir().join(format!("lightbake-rooms-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("input.glb"), glb(&points)).unwrap();
        let job = json!({"size":SIZE,"samples":16,"threads":2,"fillBuried":false,
            "worldFilter":{"radius":0.3},"groups":[{"kind":"sky"}]});
        fs::write(dir.join("job.json"), job.to_string()).unwrap();
        bake(&dir).unwrap();
        let uv = fs::read(dir.join("uv.bin")).unwrap();
        let map = fs::read(dir.join("0.hdr")).unwrap();
        fs::remove_dir_all(dir).unwrap();
        Self {
            points,
            uv: uv
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect(),
            map: map[map.len() - 4 * SIZE * SIZE..].to_vec(),
        }
    }

    fn texel(&self, x: usize, y: usize) -> f32 {
        let i = 4 * (y * SIZE + x);
        self.map[i] as f32 * 2f32.powi(self.map[i + 3] as i32 - 136)
    }

    // The bilinear value a renderer shows on the top face of the floor.
    fn at(&self, x: f32, z: f32) -> f32 {
        // The top face is the fourth of the first solid: corners (0,0), (0,1) and (1,1).
        let [a, b, c] =
            [18, 19, 20].map(|i| (self.points[i], [self.uv[2 * i], self.uv[2 * i + 1]]));
        let s = (x - a.0[0]) / (c.0[0] - a.0[0]);
        let t = (z - a.0[2]) / (c.0[2] - a.0[2]);
        let [u, v] = [0, 1].map(|k| {
            let uv = a.1[k] + t * (b.1[k] - a.1[k]) + s * (c.1[k] - b.1[k]);
            uv * SIZE as f32 - 0.5
        });
        let (fu, fv) = (u.fract(), v.fract());
        let (i, j) = (u as usize, v as usize);
        (1. - fv) * ((1. - fu) * self.texel(i, j) + fu * self.texel(i + 1, j))
            + fv * ((1. - fu) * self.texel(i, j + 1) + fu * self.texel(i + 1, j + 1))
    }
}

#[test]
fn a_sealed_room_stays_dark_beside_lit_ones() {
    let floor = Floor::bake();
    for x in [2.125, 2.15, 2.3, 3., 3.9, 4.08, 4.115] {
        for z in [0.005, 0.05, 1., 1.95, 1.995] {
            assert_eq!(floor.at(x, z), 0., "sealed room at {x}, {z}");
        }
    }
    for z in [0.05, 1., 1.95] {
        for x in [0.3, 1., 1.95, 1.995, 4.325, 4.5, 5.] {
            assert!(floor.at(x, z) > 0.001, "dark at {x}, {z}");
        }
    }
}
