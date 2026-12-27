// Bake a scene with the filter, and its places alone without it.
use super::map::Map;
use super::model::{glb, Mesh, Solid};
use super::place::{Kind, Patch, Place};
use super::room::Scene;
use serde_json::{json, Value};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How finely an atlas is baked.
#[derive(Clone, Copy)]
struct Detail {
    size: usize,
    samples: usize,
}
const SAMPLES: usize = 256;
/// The places are small, so few texels of their own atlas are used and get more samples.
const PLACES: Detail = Detail {
    size: 256,
    samples: 1024,
};
/// Places are quads this far in front of their surface, in metres.
const LIFT: f32 = 0.0001;

/// A tile of an atlas three times as wide. The packed texels keep their areas there and get
/// other random numbers.
#[derive(Clone, Copy)]
pub struct Tile(pub usize);

impl Tile {
    const SIDE: usize = 3;
    pub const COUNT: usize = Self::SIDE * Self::SIDE;

    fn shift(self, uv: &mut [f32]) {
        let corner = [self.0 % Self::SIDE, self.0 / Self::SIDE];
        for (i, v) in uv.iter_mut().enumerate() {
            *v = (*v + corner[i % 2] as f32) / Self::SIDE as f32;
        }
    }
}

#[derive(Clone, Copy)]
pub struct Run {
    pub threads: usize,
    pub tile: Option<Tile>,
}

/// The light at the places of a scene without the filter: each group of the first place, then
/// each group of the next.
pub fn open(scene: &Scene, run: Run) -> Vec<f32> {
    let patches = scene.places.iter().flat_map(|place| place.patches());
    let mut meshes = solids(scene, "blocker");
    meshes.push(Mesh {
        quads: patches.map(|patch| patch.quad(LIFT)).collect(),
        color: 0.,
        role: "probe",
        uv: None,
    });
    let map = bake(scene, meshes, json!({}), PLACES, run);
    let mut quads = 0..;
    values(scene, |_| {
        let quad = quads.next().unwrap();
        let groups = 0..scene.groups.len();
        groups.map(|g| map.at(g, quad, [0.5; 2])).collect()
    })
}

/// The light at the same places in the filtered map.
pub fn filtered(scene: &Scene, size: usize, run: Run) -> Vec<f32> {
    let map = room(scene, size, run);
    values(scene, |patch| map.mean(patch))
}

/// Obtain the same packed coordinates as the filtered map without measuring its light.
pub fn layout(scene: &Scene, size: usize, run: Run) -> Map {
    let meshes = solids(scene, "receiver");
    let detail = Detail { size, samples: 1 };
    bake(scene, meshes, json!({"maxBounces": 0}), detail, run)
}

pub fn room(scene: &Scene, size: usize, run: Run) -> Map {
    room_at_radius(scene, size, run, 0.3)
}

pub fn room_at_radius(scene: &Scene, size: usize, run: Run, radius: f64) -> Map {
    let job = json!({"fillBuried": false, "worldFilter": {"radius": radius}});
    let samples = SAMPLES;
    let meshes = solids(scene, "receiver");
    bake(scene, meshes, job, Detail { size, samples }, run)
}

fn values(scene: &Scene, mut light: impl FnMut(&Patch) -> Vec<f32>) -> Vec<f32> {
    let value = |place: &Place| match &place.kind {
        Kind::Light(patch) => light(patch),
        Kind::Step(part, base) => {
            let part = light(part);
            part.iter().zip(light(base)).map(|(a, b)| a / b).collect()
        }
    };
    scene.places.iter().flat_map(value).collect()
}

fn solids(scene: &Scene, role: &'static str) -> Vec<Mesh> {
    let mesh = |solid: &Solid| Mesh {
        quads: solid.quads().into(),
        color: solid.color,
        role,
        uv: None,
    };
    scene.solids.iter().map(mesh).collect()
}

fn bake(scene: &Scene, mut meshes: Vec<Mesh>, mut job: Value, detail: Detail, run: Run) -> Map {
    let mut size = detail.size;
    job["threads"] = run.threads.into();
    job["groups"] = scene.groups.iter().map(|(_, g)| g.clone()).collect();
    let mut fixed = None;
    if let Some(tile) = run.tile {
        fixed = Some(retile(&mut meshes, &job, size, tile));
        job["fixedAtlas"] = true.into();
        size *= Tile::SIDE;
    }
    job["size"] = size.into();
    job["samples"] = detail.samples.into();
    let (uv, groups) = execute(&meshes, &job);
    let receivers = meshes.iter().filter(|m| m.role != "blocker");
    Map {
        size,
        quads: receivers.flat_map(|m| m.quads.clone()).collect(),
        uv: fixed.or(uv).unwrap(),
        groups,
    }
}

// Pack the atlas with the shortest bake and give the receivers their coordinates in a tile.
fn retile(meshes: &mut [Mesh], job: &Value, size: usize, tile: Tile) -> Vec<f32> {
    let mut pack = job.clone();
    pack["size"] = size.into();
    pack["samples"] = 1.into();
    pack["maxBounces"] = 0.into();
    let mut uv = execute(meshes, &pack).0.unwrap();
    tile.shift(&mut uv);
    let mut rest = &uv[..];
    for mesh in meshes.iter_mut().filter(|m| m.role != "blocker") {
        let (own, next) = rest.split_at(12 * mesh.quads.len());
        mesh.uv = Some(own.into());
        rest = next;
    }
    uv
}

// Run the baker in a fresh directory. It writes coordinates only for an atlas it packs.
fn execute(meshes: &[Mesh], job: &Value) -> (Option<Vec<f32>>, Vec<Vec<u8>>) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("lightbake-filter-{}-{id}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("input.glb"), glb(meshes)).unwrap();
    fs::write(dir.join("job.json"), job.to_string()).unwrap();
    lightbake_native::bake(&dir).unwrap();
    let floats = |bytes: Vec<u8>| {
        let words = bytes.as_chunks::<4>().0.iter();
        words.map(|b| f32::from_le_bytes(*b)).collect()
    };
    let uv = fs::read(dir.join("uv.bin")).ok().map(floats);
    let count = job["groups"].as_array().unwrap().len();
    let read = |i| fs::read(dir.join(format!("{i}.hdr"))).unwrap();
    let groups = (0..count).map(read).collect();
    fs::remove_dir_all(dir).unwrap();
    (uv, groups)
}

// A single surface facing away from a dark receiver can look like the inside of a solid.
// The only lit receiver is on the other side of the roof.
#[test]
fn sealed_sheet() {
    use super::place::{patch, X, Y};
    let scene = super::layers::sealed();
    let panel = |height| patch((Y, 1., height), (X, [1., 3.]), [0.5, 2.5]);
    let mut meshes = solids(&scene, "blocker");
    meshes.push(Mesh {
        quads: vec![panel(1.5).quad(0.)],
        color: 0.5,
        role: "blocker",
        uv: None,
    });
    meshes.push(Mesh {
        quads: vec![panel(1.).quad(0.), panel(2.8).quad(0.)],
        color: 0.5,
        role: "receiver",
        uv: None,
    });
    let job = json!({"worldFilter": {"radius": 0.3}, "maxBounces": 0});
    let detail = Detail {
        size: 128,
        samples: 16,
    };
    let map = bake(&scene, meshes, job, detail, super::run(None));
    let outside = map.mean(&panel(2.8));
    let inside = map.mean(&panel(1.));
    assert!(outside[0] > 0.1);
    assert_eq!(inside, vec![0.; scene.groups.len()]);
}
