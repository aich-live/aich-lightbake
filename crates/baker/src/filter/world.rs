// Search centre samples in the existing spatial tree. Generate pairs in
// parallel and fold each batch in index order to keep rounding reproducible.
use crate::{
    atlas::Point,
    trace::{Group, World},
};
use glam::{DVec3, Vec3};
use rayon::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub radius: f64,
}

fn lighting(groups: &[Group], raw: &[Vec3]) -> Vec<bool> {
    let sky = |g: &Group| matches!(g, Group::Sky { .. });
    let all = !groups.iter().any(sky);
    raw.chunks_exact(groups.len())
        .map(|row| {
            groups
                .iter()
                .zip(row)
                .filter(|(g, _)| all || sky(g))
                .map(|(_, v)| v.element_sum())
                .sum::<f32>()
                > 0.
        })
        .collect()
}

struct Search<'a> {
    world: &'a World<'a>,
    points: &'a [Point],
    lit: Vec<bool>,
    radius: f64,
}

impl Search<'_> {
    fn weight(&self, i: usize, j: usize) -> Option<f64> {
        if j <= i || !(self.lit[i] || self.lit[j]) {
            return None;
        }
        let a = &self.points[i];
        let b = &self.points[j];
        let delta = b.p.as_dvec3() - a.p.as_dvec3();
        let d2 = delta.length_squared();
        let n = a.n.as_dvec3();
        if d2 >= self.radius * self.radius
            || n.dot(b.n.as_dvec3()) <= 0.9
            || n.dot(delta).abs() >= 0.02
        {
            return None;
        }
        if self.lit[i] && self.lit[j] && !self.world.clear(a.p + a.n * 0.02, delta.as_vec3(), 1.) {
            return None;
        }
        Some(libm::exp(-2. * d2 / (self.radius * self.radius)))
    }

    fn visit(&self, ids: &[usize], axis: usize, i: usize, out: &mut Vec<(usize, f64)>) {
        if ids.is_empty() {
            return;
        }
        let (left, right) = ids.split_at(ids.len() / 2);
        let j = right[0];
        if let Some(w) = self.weight(i, j) {
            out.push((j, w));
        }
        let delta = self.points[i].p[axis] as f64 - self.points[j].p[axis] as f64;
        let next = (axis + 1) % 3;
        if delta < self.radius {
            self.visit(left, next, i, out);
        }
        if delta > -self.radius {
            self.visit(&right[1..], next, i, out);
        }
    }

    fn accumulate(&self, ids: &[usize], values: &[Vec3], sums: &mut [DVec3], norm: &mut [f64]) {
        let count = self.world.groups.len();
        let mut add = |i: usize, j: usize, w: f64| {
            if self.lit[j] {
                norm[i] += w;
                for k in 0..count {
                    sums[i * count + k] += values[j * count + k].as_dvec3() * w;
                }
            }
        };
        let mut rows = Vec::new();
        for start in (0..self.points.len()).step_by(512) {
            let end = (start + 512).min(self.points.len());
            (start..end)
                .into_par_iter()
                .map(|i| {
                    let mut row = Vec::new();
                    if self.points[i].n != Vec3::ZERO {
                        self.visit(ids, 0, i, &mut row);
                    }
                    row
                })
                .collect_into_vec(&mut rows);
            for (i, row) in (start..end).zip(&rows) {
                add(i, i, 1.);
                for &(j, w) in row {
                    add(i, j, w);
                    add(j, i, w);
                }
            }
        }
    }
}

pub fn apply(world: &World, points: &[Point], raw: &[Vec3], values: &mut [Vec3], radius: f64) {
    let search = Search {
        world,
        points,
        lit: lighting(world.groups, raw),
        radius,
    };
    let mut ids: Vec<_> = (0..points.len())
        .filter(|&i| points[i].n != Vec3::ZERO)
        .collect();
    super::build(&mut ids, points, 0);
    let mut sums = vec![DVec3::ZERO; values.len()];
    let mut norm = vec![0.; points.len()];
    search.accumulate(&ids, values, &mut sums, &mut norm);
    values.par_iter_mut().enumerate().for_each(|(i, value)| {
        let w = norm[i / world.groups.len()];
        if w > 0. {
            *value = (sums[i] / w).as_vec3();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bvh::Tree, scene::Scene, tests::wall};

    fn pair() -> [Point; 2] {
        [0, 1].map(|index| Point {
            p: Vec3::X * (index as f32 * 0.125),
            n: Vec3::Z,
            step: 0.01,
            index,
            owner: None,
        })
    }

    fn scene(blocked: bool) -> Scene {
        Scene {
            faces: if blocked { vec![wall(0.0625)] } else { vec![] },
            images: vec![],
            pack: false,
        }
    }

    #[test]
    fn gaussian_uses_the_lower_index_plane_and_strict_radius() {
        let scene = scene(false);
        let world = World {
            tree: Tree::new(&scene.faces),
            scene: &scene,
            groups: &[serde_json::from_str(r#"{"kind":"sun","direction":[0,0,1]}"#).unwrap()],
        };
        let mut p = pair();
        p[1].n = Vec3::new(0.3, 0., 0.9539392);
        let raw = [Vec3::ONE, Vec3::splat(3.)];
        let mut values = raw;
        apply(&world, &p, &raw, &mut values, 0.125);
        assert_eq!(values, raw);
        apply(&world, &p, &raw, &mut values, 0.25);
        let weight = (-0.5f32).exp();
        let mean = (1. + 3. * weight) / (1. + weight);
        assert!((values[0].x - mean).abs() < 1e-6);
        assert!((values[1].x - (4. - mean)).abs() < 1e-6);
        for (n, z) in [(Vec3::X, 0.), (Vec3::Z, 0.021)] {
            p[1].n = n;
            p[1].p.z = z;
            let mut unchanged = raw;
            apply(&world, &p, &raw, &mut unchanged, 0.25);
            assert_eq!(unchanged, raw);
        }
        let mut fill = raw;
        apply(&world, &pair(), &[Vec3::ZERO, Vec3::ONE], &mut fill, 0.25);
        assert_eq!(fill, [raw[1]; 2]);
    }

    #[test]
    fn raw_sky_controls_visibility_and_donors_for_every_group() {
        let scene = scene(true);
        let groups: Vec<Group> = serde_json::from_str(
            r#"[{"kind":"sky"},{"kind":"sky"},{"kind":"sun","direction":[0,0,1]}]"#,
        )
        .unwrap();
        let world = World {
            tree: Tree::new(&scene.faces),
            scene: &scene,
            groups: &groups,
        };
        let smoothed = [1., 2., 3., 4., 5., 6.].map(Vec3::splat);
        let mut values = smoothed;
        let mut raw = [
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X,
            Vec3::ONE,
            Vec3::ZERO,
            Vec3::ZERO,
        ];
        apply(&world, &pair(), &raw, &mut values, 0.3);
        assert_eq!(values, smoothed);
        raw[3] = Vec3::ZERO;
        apply(&world, &pair(), &raw, &mut values, 0.3);
        assert_eq!(
            values,
            [smoothed[0], smoothed[1], smoothed[2]].repeat(2).as_slice()
        );
        raw[1] = Vec3::ZERO;
        values = smoothed;
        apply(&world, &pair(), &raw, &mut values, 0.3);
        assert_eq!(values, smoothed);
    }
}
