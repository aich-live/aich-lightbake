// Put a probe directly over the receiver, with a separate UV square.
// Its shadow and reflected light would both change the lower patch.
use super::*;

fn overhead() -> Vec<u8> {
    let mut doc = model("probe");
    doc["buffers"][0]["byteLength"] = json!(192);
    doc["meshes"][1]["primitives"][0]["attributes"] = json!({"POSITION":3,"TEXCOORD_1":4});
    for (offset, length, kind) in [(72, 72, "VEC3"), (144, 48, "VEC2")] {
        let views = doc["bufferViews"].as_array_mut().unwrap();
        let index = views.len();
        views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":length}));
        let mut attr = json!({"bufferView":index,"componentType":5126,"count":6,"type":kind});
        if kind == "VEC3" {
            attr["min"] = json!([0, 0, 0]);
            attr["max"] = json!([1, 0, 1]);
        }
        doc["accessors"].as_array_mut().unwrap().push(attr);
    }
    let corners = [[0., 0.], [0., 1.], [1., 0.], [1., 0.], [0., 1.], [1., 1.]];
    let mut data = Vec::new();
    for [x, z] in corners {
        data.extend([x, 0., z]);
    }
    for [x, z] in corners {
        data.extend([x * 0.25, 0.5 + z * 0.25]);
    }
    input_with_extra(&doc, &data)
}

#[test]
fn invisible_quad_has_one_estimate_per_group() {
    let glb = overhead();
    let clear = run_bounces(&model("pass-through"), 1, 4).unwrap();
    let maps = render(&glb, 2, 4, None).unwrap();
    assert_eq!(maps, render(&glb, 1, 4, None).unwrap());
    for (map, reference) in maps.iter().zip(clear) {
        assert_eq!(pixel(map, 18, 2), pixel(&reference, 18, 2));
        for y in 16..24 {
            for x in 0..8 {
                assert_eq!(pixel(map, x, y), pixel(map, 0, 16));
            }
        }
    }
    assert!(pixel(&maps[0], 0, 16) > 0.6);
    assert!(pixel(&maps[2], 7, 23) > 0.3);
}

#[test]
fn probe_estimates_survive_world_filtering() {
    let glb = overhead();
    let maps = render(&glb, 1, 0, None).unwrap();
    let filtered = configured(&glb, 3, 0, None, |job| {
        job["worldFilter"] = json!({"radius":1.0});
    })
    .unwrap();
    for (map, other) in maps.iter().zip(filtered) {
        for y in 16..24 {
            for x in 0..8 {
                assert_eq!(pixel(map, x, y), pixel(&other, x, y));
            }
        }
    }
}
