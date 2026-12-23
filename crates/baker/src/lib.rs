//! Native diffuse lightmap transport for prepared static scenes.
//! Each texel owns its stream and accumulation order.
#![forbid(unsafe_code)]
mod atlas;
mod bvh;
mod filter;
mod fixed;
mod instances;
mod scene;
mod trace;

use glam::Vec3;
use half::f16;
use rayon::prelude::*;
use serde::Deserialize;
use std::{fs, path::Path};
use trace::{Group, World};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    groups: Vec<Group>,
    size: usize,
    samples: usize,
    threads: usize,
    #[serde(default, rename = "fixedAtlas")]
    fixed: bool,
    #[serde(rename = "fillBuried")]
    fill_buried: Option<bool>,
    #[serde(rename = "maxBounces")]
    bounces: Option<u8>,
    #[serde(rename = "worldFilter")]
    world_filter: Option<filter::world::Settings>,
}

/// Read a prepared `input.glb` and `job.json` and write one HDR atlas per group.
/// Generated texture coordinates, when requested, are returned in `uv.bin`.
pub fn bake(dir: &Path) -> Result<()> {
    let job: Job = serde_json::from_slice(&fs::read(dir.join("job.json"))?)?;
    if let Some(settings) = &job.world_filter {
        if !settings.radius.is_finite() || settings.radius <= 0. {
            return Err("Expected a positive worldFilter radius".into());
        }
    }
    let (mut scene, receivers) = scene::load(&fs::read(dir.join("input.glb"))?, job.fixed)?;
    let bounces = job.bounces.unwrap_or(4);
    render(dir, &job, &mut scene, receivers, bounces)
}

fn render(
    dir: &Path,
    job: &Job,
    scene: &mut scene::Scene,
    receivers: usize,
    bounces: u8,
) -> Result<()> {
    let faces = &mut scene.faces[..receivers];
    let size = job.size;
    if faces.is_empty() || job.groups.is_empty() || job.samples == 0 || !(4..=16384).contains(&size)
    {
        return Err("Invalid job".into());
    }
    if scene.pack {
        atlas::pack(faces, size)?;
        let uv: Vec<_> = faces
            .iter()
            .flat_map(|t| t.uv)
            .flat_map(|p| p.to_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        fs::write(dir.join("uv.bin"), uv)?;
    }
    let mut points = atlas::raster(faces, size)?;
    if faces.iter().any(|t| t.probe.is_some()) {
        points.sort_by_key(|p| probe(p, faces));
    }
    let world = World {
        tree: bvh::Tree::new(&scene.faces),
        scene,
        groups: &job.groups,
    };
    let count = job.groups.len();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(job.threads)
        .build()?;
    let values = pool.install(|| estimate(job, &world, &mut points, receivers, bounces));
    output(
        dir,
        size,
        count,
        &points,
        &values,
        if job.world_filter.is_some() { 8 } else { 4 },
    )
}

fn probe(p: &atlas::Point, faces: &[scene::Triangle]) -> Option<usize> {
    p.owner.and_then(|(id, _)| faces[id].probe)
}

fn estimate(
    job: &Job,
    world: &World,
    points: &mut [atlas::Point],
    receivers: usize,
    bounces: u8,
) -> Vec<Vec3> {
    let count = job.groups.len();
    let mut raw = vec![Vec3::ZERO; points.len() * count];
    let mut variance = vec![0.; raw.len()];
    raw.par_chunks_mut(count)
        .zip(variance.par_chunks_mut(count))
        .zip(&*points)
        .for_each(|((out, var), p)| world.trace_depth(*p, job.samples, out, var, bounces));

    let key = |p: &atlas::Point| probe(p, &world.scene.faces);
    let split = points.partition_point(|p| key(p).is_none());
    let mut values = filter::smooth(
        world,
        &points[..split],
        &raw[..split * count],
        &variance[..split * count],
        job.fill_buried.unwrap_or(true),
    );
    drop(variance);
    if let Some(settings) = &job.world_filter {
        let surface = &mut points[..split];
        atlas::centers::resolve(surface, &world.scene.faces[..receivers], job.size);
        let lit: Vec<_> = raw[..split * count]
            .chunks_exact(count)
            .map(|row| row.iter().any(|v| *v != Vec3::ZERO))
            .collect();
        filter::world::apply(world, surface, &lit, &mut values, settings.radius);
        filter::buried::fill(world, surface, &lit, &mut values);
    }
    append_probes(&mut values, &raw, &points[split..], world);
    values
}

fn append_probes(values: &mut Vec<Vec3>, raw: &[Vec3], points: &[atlas::Point], world: &World) {
    let count = world.groups.len();
    let key = |p: &atlas::Point| probe(p, &world.scene.faces);
    for quad in points.chunk_by(|a, b| key(a) == key(b)) {
        let len = quad.len() * count;
        let samples = &raw[values.len()..values.len() + len];
        let mut mean = vec![Vec3::ZERO; count];
        for (i, v) in samples.iter().enumerate() {
            mean[i % count] += *v;
        }
        for v in &mut mean {
            *v /= quad.len() as f32;
        }
        values.extend(mean.iter().copied().cycle().take(len));
    }
}

fn output(
    dir: &Path,
    size: usize,
    count: usize,
    points: &[atlas::Point],
    values: &[Vec3],
    margin: usize,
) -> Result<()> {
    let grid = filter::dilate(size, points, margin);
    for i in 0..count {
        let mut hdr =
            format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {size} +X {size}\n").into_bytes();
        for &j in &grid {
            let rgb = if j == usize::MAX {
                Vec3::ZERO
            } else {
                values[j * count + i]
            };
            hdr.extend(rgbe(rgb));
        }
        fs::write(dir.join(format!("{i}.hdr")), hdr)?;
    }
    Ok(())
}

fn rgbe(rgb: Vec3) -> [u8; 4] {
    let half = rgb
        .to_array()
        .map(|v| f16::from_f32(v.clamp(0., 65504.)).to_f32());
    let peak = Vec3::from_array(half).max_element();
    if peak == 0. {
        return [0; 4];
    }
    let (_, e) = libm::frexpf(peak);
    let [r, g, b] = half.map(|v| libm::ldexpf(v, 8 - e) as u8);
    [r, g, b, (128 + e) as u8]
}

#[cfg(test)]
mod tests;

#[test]
fn reject_misspelled_fields() {
    let mut job = serde_json::json!({"size":4,"threads":1,"samples":1,"groups":[
        {"id":"day","kind":"sky"},{"id":"beam","kind":"sun","direction":[0,1,0]},
        {"id":"bulb","kind":"lamp","points":[[1,0,0]],"power":1}
    ]});
    serde_json::from_value::<Job>(job.clone()).unwrap();
    for group in job["groups"].as_array_mut().unwrap() {
        group["profil"] = true.into();
        let err = serde_json::from_value::<Group>(group.clone())
            .err()
            .unwrap();
        assert!(err.to_string().contains("profil`"));
        group.as_object_mut().unwrap().remove("profil");
    }
    job["sample"] = 1.into();
    let err = serde_json::from_value::<Job>(job).err().unwrap();
    assert!(err.to_string().contains("sample`"));
}
