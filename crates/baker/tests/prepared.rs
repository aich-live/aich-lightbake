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
    input_with_extra(doc, &[])
}

fn input_with_extra(doc: &Value, extra: &[f32]) -> Vec<u8> {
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
    bin.extend(extra.iter().copied().flat_map(f32::to_le_bytes));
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
    render(&input(doc), threads, depth, None)
}

fn render(glb: &[u8], threads: usize, depth: u8, fill: Option<bool>) -> Result<Vec<Vec<u8>>> {
    configured(glb, threads, depth, fill, |_| {})
}

fn configured(
    glb: &[u8],
    threads: usize,
    depth: u8,
    fill: Option<bool>,
    configure: impl FnOnce(&mut Value),
) -> Result<Vec<Vec<u8>>> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lightbake-{}-{id}", std::process::id()));
    fs::create_dir(&dir)?;
    let mut job = json!({"size":32,"samples":1024,"threads":threads,"fixedAtlas":true,"maxBounces":depth,
        "groups":[{"kind":"sky","profile":[[-1,0],[0,0],[1,1]]},
                  {"kind":"sky","profile":[[0,1],[1,0]]},
                  {"kind":"sun","direction":[0,1,0]},
                  {"kind":"sun","direction":[-1,1,0],"indirectOnly":true}]});
    if let Some(value) = fill {
        job["fillBuried"] = json!(value);
    }
    configure(&mut job);
    fs::write(dir.join("job.json"), job.to_string())?;
    fs::write(dir.join("input.glb"), glb)?;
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

// A closed box cuts column 19, whose centre is at x ~= 0.4375.
// The next column is outside the box and within donor range.
fn buried_patch(edge: f32) -> Vec<u8> {
    let mut doc = model("blocker");
    doc["nodes"][1]["translation"] = json!([0, 0, 0]);
    doc["meshes"][1]["primitives"][0]["attributes"]["POSITION"] = json!(3);
    let mut vertices = Vec::new();
    for [a, b, c, d] in [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ] {
        for i in [a, b, c, a, c, d] {
            vertices.extend([
                if i & 1 == 0 { -1. } else { edge },
                if i & 2 == 0 { -0.1 } else { 0.1 },
                if i & 4 == 0 { -1. } else { 2. },
            ]);
        }
    }
    doc["buffers"][0]["byteLength"] = json!(72 + 432);
    let view = json!({"buffer":0,"byteOffset":72,"byteLength":432});
    let positions = json!({"bufferView":3,"componentType":5126,"count":36,
        "type":"VEC3","min":[-1,-0.1,-1],"max":[edge,0.1,2]});
    doc["bufferViews"].as_array_mut().unwrap().push(view);
    doc["accessors"].as_array_mut().unwrap().push(positions);
    input_with_extra(&doc, &vertices)
}

#[test]
fn buried_centres_keep_their_own_light_on_request() {
    let glb = buried_patch(0.46);
    let filled = render(&glb, 1, 0, None).unwrap();
    let own = render(&glb, 1, 0, Some(false)).unwrap();
    for threads in [1, 2, 8] {
        assert_eq!(filled, render(&glb, threads, 0, Some(true)).unwrap());
        assert_eq!(own, render(&glb, threads, 0, Some(false)).unwrap());
    }
    // The sun is sampled from the buried centre, the sky from the exposed part of the texel.
    assert!((pixel(&filled[2], 19, 1) - 1. / std::f32::consts::PI).abs() < 0.002);
    assert_eq!(pixel(&own[2], 19, 1), 0.);
    let sky = |maps: &[Vec<u8>]| pixel(&maps[0], 19, 1) + pixel(&maps[1], 19, 1);
    assert!(
        sky(&own) > 0.05 && sky(&own) < 0.6 * sky(&filled),
        "{} {}",
        sky(&own),
        sky(&filled)
    );
    for (old, new) in filled.iter().zip(&own) {
        let i = 4 * (32 + 19);
        assert_eq!(&old[i + 4..i + 12], &new[i + 4..i + 12]);
    }
}

#[test]
fn fully_buried_texels_stay_black_without_fill() {
    // The box edge at x = 0.51 covers column 19 completely.
    let own = render(&buried_patch(0.51), 1, 4, Some(false)).unwrap();
    for map in &own {
        assert_eq!(pixel(map, 19, 1), 0.);
    }
}

#[test]
fn exposed_centre_keeps_partial_sky_and_direct_sun() {
    // The box covers about 40% of [0.375, 0.5]. Its side also occludes some sky.
    let glb = buried_patch(0.425);
    let maps = render(&glb, 1, 0, Some(false)).unwrap();
    let sky = pixel(&maps[0], 19, 1) + pixel(&maps[1], 19, 1);
    assert!((0.25..0.65).contains(&sky), "{sky}");
    assert!((pixel(&maps[2], 19, 1) - 1. / std::f32::consts::PI).abs() < 0.002);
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

#[test]
fn unknown_fields_name_the_offending_key() {
    let glb = input(&model("pass-through"));
    for key in ["fixedAtla", "indirectOnl"] {
        let err = configured(&glb, 1, 0, None, |job| {
            if key == "fixedAtla" {
                job[key] = json!(true);
            } else {
                job["groups"][2][key] = json!(true);
            }
        })
        .unwrap_err();
        assert!(err.to_string().contains(&format!("`{key}`")));
    }
}

#[path = "prepared/probes.rs"]
mod probes;

#[path = "prepared/world.rs"]
mod world;
