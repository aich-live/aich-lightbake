// Exercise the public directory handoff with a normalized UV patch.
// The overhead triangle can be explicit, instanced, or transparent.
use gltf::binary::{Glb, Header};
use lightbake_native::{bake, Result};
use serde_json::{json, Value};
use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

fn model(role: &str) -> Value {
    json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":72}],
        "bufferViews":[{"buffer":0,"byteLength":36},
            {"buffer":0,"byteOffset":36,"byteLength":12},
            {"buffer":0,"byteOffset":48,"byteLength":24}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,0,1]},
            {"bufferView":1,"componentType":5123,"count":3,"type":"VEC2","normalized":true},
            {"bufferView":2,"componentType":5126,"count":2,"type":"VEC3"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_1":1}}]},
                  {"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0},{"mesh":1,"translation":[0,0.1,0],"extras":{"lightbakeRole":role}}],
        "scenes":[{"nodes":[0,1]}]
    })
}

fn input(doc: &Value) -> Vec<u8> {
    let mut bin: Vec<_> = [0f32, 0., 0., 0., 0., 1., 1., 0., 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    bin.extend(
        [32768u16, 0, 32768, 16384, 49152, 0]
            .into_iter()
            .flat_map(u16::to_le_bytes),
    );
    bin.extend(
        [0f32, 0., 0., -1., 0., 0.]
            .into_iter()
            .flat_map(f32::to_le_bytes),
    );
    Glb {
        header: Header {
            magic: *b"glTF",
            version: 2,
            length: 0,
        },
        json: serde_json::to_vec(doc).unwrap().into(),
        bin: Some(bin.into()),
    }
    .to_vec()
    .unwrap()
}

fn run(doc: &Value, threads: usize) -> Result<Vec<Vec<u8>>> {
    run_bounces(doc, threads, 0)
}

fn run_bounces(doc: &Value, threads: usize, depth: u8) -> Result<Vec<Vec<u8>>> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lightbake-{}-{id}", std::process::id()));
    fs::create_dir(&dir)?;
    let job = json!({"size":32,"samples":1024,"threads":threads,"fixedAtlas":true,"maxBounces":depth,
        "groups":[{"kind":"sky","profile":[[-1,0],[0,0],[1,1]]},
                  {"kind":"sky","profile":[[0,1],[1,0]]},
                  {"kind":"sun","direction":[0,1,0]},
                  {"kind":"sun","direction":[-1,1,0],"indirectOnly":true}]});
    fs::write(dir.join("job.json"), job.to_string())?;
    fs::write(dir.join("input.glb"), input(doc))?;
    let result = bake(&dir).and_then(|_| {
        assert!(!dir.join("uv.bin").exists());
        (0..4)
            .map(|i| {
                let hdr = fs::read(dir.join(format!("{i}.hdr")))?;
                Ok(hdr[hdr.len() - 4096..].to_vec())
            })
            .collect()
    });
    fs::remove_dir_all(dir)?;
    result
}

fn pixel(bytes: &[u8], x: usize, y: usize) -> f32 {
    let i = 4 * (y * 32 + x);
    bytes[i] as f32 * 2f32.powi(bytes[i + 3] as i32 - 136)
}

#[test]
fn fixed_patch_integrates_both_profiles_through_glass() {
    let glass = model("pass-through");
    let maps = run(&glass, 1).unwrap();
    let mut clear = glass.clone();
    clear["scenes"][0]["nodes"] = json!([0]);
    assert_eq!(maps, run(&clear, 2).unwrap());
    assert_eq!(maps, run(&glass, 8).unwrap());
    // Integral of 2 y L(y) on [0,1] for L=y and L=1-y.
    for (map, expected) in maps
        .iter()
        .zip([2. / 3., 1. / 3., 1. / std::f32::consts::PI])
    {
        assert!((pixel(map, 18, 2) - expected).abs() < 0.007);
        assert_eq!(pixel(map, 2, 18), 0.);
    }
}

fn instanced(role: &str) -> Value {
    let mut doc = model(role);
    let ext = "EXT_mesh_gpu_instancing";
    doc["extensionsRequired"] = json!([ext]);
    doc["extensionsUsed"] = json!([ext]);
    doc["nodes"][1]["extensions"][ext] = json!({"attributes":{"TRANSLATION":2}});
    doc
}

#[test]
fn instanced_blockers_match_explicit_shadows_without_uvs() {
    let mut explicit = model("blocker");
    let mut copy = explicit["nodes"][1].clone();
    copy["translation"][0] = json!(-1);
    explicit["nodes"].as_array_mut().unwrap().push(copy);
    explicit["scenes"][0]["nodes"] = json!([0, 1, 2]);
    let maps = run(&explicit, 1).unwrap();
    assert_eq!(pixel(&maps[2], 18, 2), 0.);
    assert!(pixel(&maps[0], 18, 2) < 0.2);
    for workers in [1, 2, 8] {
        assert_eq!(maps, run(&instanced("blocker"), workers).unwrap());
    }
}

#[test]
fn invalid_layouts_identify_the_receiver() {
    let mut overlap = model("receiver");
    overlap["meshes"][1] = overlap["meshes"][0].clone();
    for (doc, reason) in [
        (overlap, "Overlapping"),
        (model("receiver"), "Missing"),
        (instanced("receiver"), "unique"),
    ] {
        let error = run(&doc, 1).unwrap_err().to_string();
        assert!(
            error.contains("node 1 primitive 0") && error.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn daylight_keeps_sky_and_excludes_primary_sun() {
    let mut doc = model("blocker");
    // Rotate the overhead patch into a vertical reflector facing the receiver.
    doc["nodes"][1]["translation"] = json!([0.5, 0, 0]);
    let half = std::f64::consts::FRAC_1_SQRT_2;
    doc["nodes"][1]["rotation"] = json!([0, 0, half, half]);
    let direct = run(&doc, 1).unwrap();
    assert_eq!(pixel(&direct[3], 18, 2), 0.);
    let bounced = run_bounces(&doc, 1, 4).unwrap();
    assert_eq!(bounced, run_bounces(&doc, 2, 4).unwrap());
    assert!(pixel(&bounced[3], 18, 2) > 0.005);
    assert!(pixel(&bounced[1], 18, 2) > pixel(&direct[1], 18, 2));
    assert!(pixel(&bounced[0], 18, 2) > 0.3);
    let clear = run_bounces(&model("pass-through"), 2, 4).unwrap();
    assert_eq!(pixel(&clear[3], 18, 2), 0.);
}
