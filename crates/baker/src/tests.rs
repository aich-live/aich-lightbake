// Isolated transport and edge cases use exact geometry.
// Reference values are in linear radiance per unit receiver color.
use super::*;
use atlas::Point;
use glam::Vec2;
use scene::{Scene, Triangle};
use std::f32::consts::PI;

pub(crate) fn wall(x: f32) -> Triangle {
    Triangle {
        p: [
            Vec3::new(x, -1., -1.),
            Vec3::new(x, 1., -1.),
            Vec3::new(x, 0., 1.),
        ],
        n: Vec3::X,
        color: Vec3::ZERO,
        image: None,
        tex: [Vec2::ZERO; 3],
        uv: [Vec2::ZERO, Vec2::X, Vec2::Y],
    }
}

fn point(x: f32, index: usize) -> Point {
    Point {
        p: Vec3::X * x,
        n: Vec3::Z,
        step: 0.01,
        index,
        owner: None,
    }
}

#[test]
fn white_receiver_units() {
    let scene = Scene {
        faces: vec![wall(-2.)],
        images: vec![],
        pack: false,
    };
    let groups = [
        Group::Lamp {
            power: 24.,
            points: vec![Vec3::Z],
            color: None,
        },
        serde_json::from_str(r#"{"kind":"sun","direction":[0,0,1]}"#).unwrap(),
    ];
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &groups,
    };
    let mut values = [Vec3::ZERO; 2];
    world.trace_depth(point(0., 0), 16, &mut values, &mut [0.; 2], 4);
    assert!((values[0].x - 24. / (4. * PI * PI)).abs() < 0.0001);
    assert!((values[1].x - 1. / PI).abs() < 1e-6);
}

#[test]
fn extend_buried_side_only() {
    let scene = Scene {
        faces: vec![wall(0.)],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &[Group::Sky {
            profile: Default::default(),
        }],
    };
    let points = [point(-0.02, 0), point(0.02, 1)];
    let raw = [Vec3::ZERO, Vec3::ONE];
    let result = filter::smooth(&world, &points, &raw, &[f32::INFINITY; 2], false);
    assert_eq!(result, [Vec3::ONE; 2]);
}

#[test]
fn no_transfer_across_two_sides() {
    let scene = Scene {
        faces: vec![wall(-0.01), wall(0.01)],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &[Group::Sky {
            profile: Default::default(),
        }],
    };
    let points = [point(-0.02, 0), point(0.02, 1)];
    let raw = [Vec3::ZERO, Vec3::ONE];
    assert_eq!(
        filter::smooth(&world, &points, &raw, &[f32::INFINITY; 2], false),
        raw
    );
}

#[test]
fn subpixel_coverage() {
    let mut t = wall(0.);
    t.uv = t.uv.map(|v| v * 0.001);
    let samples = atlas::raster(&[t], 16).unwrap();
    assert_eq!(samples.len(), 1);
    assert!(samples[0].p.is_finite());
}

#[test]
fn dilation_stops_at_four_without_wrapping() {
    let grid = filter::dilate(16, &[point(0., 15)]);
    assert_eq!(grid[11], 0);
    assert_eq!(grid[10], usize::MAX);
    assert_eq!(grid[16], usize::MAX);
}

#[test]
fn half_rounds_before_exponent() {
    assert_eq!(rgbe(Vec3::new(0.99999, 0.5, 0.)), [128, 64, 0, 129]);
}

#[test]
fn albedo_converts_texels_before_scaling() {
    let mut face = wall(0.);
    face.color = Vec3::splat(0.5);
    face.image = Some(0);
    face.tex = [Vec2::ZERO, Vec2::X, Vec2::Y];
    let image = image::RgbImage::from_raw(2, 1, vec![0, 0, 0, 128, 255, 0]).unwrap();
    let scene = Scene {
        faces: vec![face],
        images: vec![image],
        pack: false,
    };
    let value = scene.albedo(0, 0.75, 0.1);
    assert!((value.x - 0.10793).abs() < 0.00001);
    assert_eq!(value.y, 0.5);
    assert_eq!(value.z, 0.);
}

#[test]
fn generated_charts_reserve_blocks() {
    let mut faces = [wall(0.), wall(1.)];
    atlas::pack(&mut faces, 64).unwrap();
    let bounds = faces.map(|t| {
        let [a, b, c] = t.uv.map(|uv| uv * 64.);
        (a.min(b).min(c), a.max(b).max(c))
    });
    for (lo, hi) in bounds {
        assert!(lo.min_element() >= 4.);
        assert!(hi.max_element() <= 60.);
    }
    let gap = (bounds[0].0 - bounds[1].1).max(bounds[1].0 - bounds[0].1);
    assert!(gap.max_element() >= 8.);
}

#[test]
fn normalized_second_channel_survives_mirrored_hierarchy() {
    let json = serde_json::json!({
    "asset":{"version":"2.0"},
    "buffers":[{"byteLength":48}],
    "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":12}],
    "accessors":[
    {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
    {"bufferView":1,"componentType":5123,"count":3,"type":"VEC2","normalized":true}],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_1":1}}]}],
    "nodes":[{"children":[1],"translation":[2,0,0]},{"mesh":0,"scale":[-1,1,1]}],
    "scenes":[{"nodes":[0]}]
    });
    let mut bin: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    bin.extend(
        [0u16, 0, 65535, 0, 0, 65535]
            .into_iter()
            .flat_map(u16::to_le_bytes),
    );
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: 0,
        },
        json: serde_json::to_vec(&json).unwrap().into(),
        bin: Some(bin.into()),
    };
    let (scene, _) = scene::load(&glb.to_vec().unwrap(), false).unwrap();
    assert!(!scene.pack);
    let face = &scene.faces[0];
    assert_eq!(face.n, Vec3::Z);
    assert_eq!(face.p[1], Vec3::X);
    assert_eq!(face.uv, [Vec2::ZERO, Vec2::X, Vec2::Y]);
}

// The horizontal chart continues half a texel behind the vertical one.
// Bilinear reads at the joint should see the lit floor on both sides.
#[test]
fn corner_preserves_perpendicular_transport() {
    let scene = Scene {
        faces: vec![wall(0.)],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &[Group::Sky {
            profile: Default::default(),
        }],
    };
    let mut points = vec![];
    let mut raw = vec![];
    for row in 0..8 {
        for col in 0..8 {
            let x = (col as f32 - 0.5) * 0.1;
            let y = (row as f32 + 0.5) * 0.1;
            let base = (row + 2) * 24 + col + 2;
            points.push(Point {
                p: Vec3::new(x, y, 0.),
                n: Vec3::Z,
                step: 0.1,
                owner: None,
                index: base,
            });
            raw.push(if col == 0 { Vec3::ZERO } else { Vec3::ONE });
            points.push(Point {
                p: Vec3::new(0., y, x + 0.1),
                n: Vec3::X,
                step: 0.1,
                owner: None,
                index: base + 12,
            });
            raw.push(Vec3::splat(0.2));
        }
    }
    let variance = vec![f32::INFINITY; raw.len()];
    let result = filter::smooth(&world, &points, &raw, &variance, false);
    let grid = filter::dilate(24, &points);
    let pixel = |x: usize| result[grid[5 * 24 + x]].x;
    assert!(((pixel(2) + pixel(3)) * 0.5 - 1.).abs() < 1e-5);
    assert!((pixel(14) - 0.2).abs() < 1e-5);
}

#[test]
fn half_screen_integrates_receiver_area() {
    // The first texel spans [0,1]². A close screen covers x <= 0.5.
    let mut floor = wall(0.);
    floor.p = [Vec3::ZERO, Vec3::X * 4., Vec3::Y * 4.];
    floor.n = Vec3::Z;
    let mut screen = wall(0.);
    screen.p = [
        Vec3::new(0.5, -10., 0.003),
        Vec3::new(0.5, 10., 0.003),
        Vec3::new(-10., 0., 0.003),
    ];
    screen.n = Vec3::Z;
    let scene = Scene {
        faces: vec![floor, screen],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &[Group::Sky {
            profile: Default::default(),
        }],
    };
    let points = atlas::raster(&scene.faces[..1], 4).unwrap();
    let irradiance = |i: usize| {
        let mut value = [Vec3::ZERO];
        world.trace_depth(points[i], 4096, &mut value, &mut [0.], 0);
        value[0].x
    };
    let open = irradiance(1);
    assert!(open > 0.99);
    let ratio = irradiance(0) / open;
    assert!((ratio - 0.5).abs() < 0.035, "{ratio}");
}

#[test]
fn resolved_sky_step_survives_smoothing() {
    let scene = Scene {
        faces: vec![wall(-2.)],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &[Group::Sky {
            profile: Default::default(),
        }],
    };
    let points = [point(0., 0), point(0.01, 1)];
    let raw = [Vec3::ZERO, Vec3::ONE];
    assert_eq!(filter::smooth(&world, &points, &raw, &[0.; 2], false), raw);
}
