// Shared cosine paths estimate all diffuse passes in fixed sample order.
// Point flux becomes intensity over a sphere, then Lambertian radiance.
mod halton;

use crate::{
    atlas::{Footprint, Point},
    bvh::Tree,
    scene::Scene,
};
use glam::Vec3;
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "lowercase")]
pub enum Group {
    Sky {
        #[serde(rename = "id")]
        _id: Option<String>,
        #[serde(default)]
        profile: Profile,
    },
    Sun {
        #[serde(rename = "id")]
        _id: Option<String>,
        direction: Vec3,
        #[serde(default, rename = "indirectOnly")]
        indirect_only: bool,
    },
    Lamp {
        #[serde(rename = "id")]
        _id: Option<String>,
        points: Vec<Vec3>,
        power: f32,
        color: Option<Vec3>,
    },
}

#[derive(Default)]
pub struct Profile(Vec<[f32; 2]>);

impl<'de> Deserialize<'de> for Profile {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let rows = Vec::<[f32; 2]>::deserialize(d)?;
        if rows.is_empty()
            || rows
                .iter()
                .any(|&[y, l]| !(-1.0..=1.0).contains(&y) || !l.is_finite() || l < 0.)
            || rows.windows(2).any(|w| w[0][0] >= w[1][0])
        {
            return Err(serde::de::Error::custom(
                "Expected increasing [direction y, radiance] sky samples",
            ));
        }
        Ok(Self(rows))
    }
}

impl Profile {
    fn sample(&self, y: f32) -> f32 {
        let i = self.0.partition_point(|row| row[0] < y);
        if i == 0 {
            return self.0.first().map_or(1., |row| row[1]);
        }
        let [a, l] = self.0[i - 1];
        let Some(&[b, h]) = self.0.get(i) else {
            return l;
        };
        l + (h - l) * ((y - a) / (b - a))
    }
}

struct Stream(u64);
impl Stream {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) >> 40) as f32 / 16777216.
    }
    fn direction(
        &mut self,
        sequence: Option<&halton::Sequence>,
        n: Vec3,
        depth: u8,
        i: usize,
        width: usize,
    ) -> Vec3 {
        if let Some(seq) = sequence.filter(|_| depth <= 4) {
            return seq.direction(n, depth, i);
        }
        if depth == 0 && i < width * width {
            self.cosine(n, i, width)
        } else {
            self.cosine(n, 0, 1)
        }
    }
    fn survive(&mut self, w: &mut Vec3) -> bool {
        let probability = w.max_element().min(0.9);
        if self.next() >= probability {
            return false;
        }
        *w /= probability;
        true
    }
    fn cosine(&mut self, n: Vec3, cell: usize, width: usize) -> Vec3 {
        let u = (self.next() + (cell % width) as f32) / width as f32;
        let angle = (self.next() + (cell / width) as f32) / width as f32;
        Self::project(n, u, angle)
    }
    fn project(n: Vec3, u: f32, angle: f32) -> Vec3 {
        let (s, c) = libm::sincosf(TAU * angle);
        let axis = if n.x.abs() > 0.8 { Vec3::Y } else { Vec3::X };
        let x = n.cross(axis).normalize();
        n * libm::sqrtf(1. - u) + (x * c + n.cross(x) * s) * libm::sqrtf(u)
    }
}

pub struct World<'a> {
    pub tree: Tree,
    pub scene: &'a Scene,
    pub groups: &'a [Group],
}
impl World<'_> {
    pub fn clear(&self, o: Vec3, r: Vec3, d: f32) -> bool {
        self.tree.hit(&self.scene.faces, o, r, d, true).is_none()
    }
    // Integrate receiver visibility over the projected emitter disk.
    // Retain point-source falloff and unit directional irradiance.
    fn visibility(&self, o: Vec3, r: Vec3, d: f32, radius: f32) -> f32 {
        if radius == 0. {
            return if self.clear(o, r, d) { 1. } else { 0. };
        }
        let axis = if r.x.abs() > 0.8 { Vec3::Y } else { Vec3::X };
        let x = r.cross(axis).normalize();
        let y = r.cross(x);
        let mut open = 0;
        for i in 0..16 {
            let (a, b) = libm::sincosf(i as f32 * 2.3999631);
            let offset = (a * x + b * y) * radius * libm::sqrtf((i as f32 + 0.5) / 16.);
            if self.clear(o, r + offset, d) {
                open += 1;
            }
        }
        open as f32 / 16.
    }

    fn direct(&self, o: Vec3, n: Vec3, w: Vec3, out: &mut [Vec3], primary: bool) {
        let visible = |r: Vec3, d: f32| {
            let cos = n.dot(r);
            if cos > 0. {
                let radius = if !primary {
                    0.
                } else if d.is_infinite() {
                    0.00459
                } else {
                    0.06 / d
                };
                cos * self.visibility(o, r, d, radius) / PI
            } else {
                0.
            }
        };
        for (g, value) in self.groups.iter().zip(out) {
            match g {
                Group::Sky { .. } => (),
                Group::Sun {
                    indirect_only: true,
                    ..
                } if primary => (),
                Group::Sun { direction, .. } => {
                    *value += w * visible(direction.normalize(), f32::INFINITY)
                }
                Group::Lamp {
                    points,
                    power,
                    color,
                    ..
                } => {
                    let mut sum = 0.;
                    for p in points {
                        let delta = *p - o;
                        let d = delta.length();
                        if d > 0. {
                            sum += visible(delta / d, d) / (4. * PI * d * d);
                        }
                    }
                    *value += w * color.unwrap_or(Vec3::ONE) * (*power * sum);
                }
            }
        }
    }
    fn profiled(&self) -> bool {
        self.groups
            .iter()
            .any(|g| matches!(g, Group::Sky { profile, .. } if !profile.0.is_empty()))
    }

    fn reflect(
        &self,
        origin: Vec3,
        ray: Vec3,
        hit: crate::bvh::Hit,
        eps: f32,
        w: Vec3,
    ) -> (Vec3, Vec3, Vec3) {
        let mut n = self.scene.faces[hit.id].n;
        if n.dot(ray) > 0. {
            n = -n;
        }
        let o = origin + ray * hit.d + n * eps;
        // F0 at index 1.5 leaves 0.96 for diffuse base color.
        let albedo = self.scene.albedo(hit.id, hit.u, hit.v) * 0.96 + Vec3::splat(0.04);
        (o, n, w * albedo)
    }

    pub fn trace_depth(
        &self,
        p: Point,
        samples: usize,
        out: &mut [Vec3],
        variance: &mut [f32],
        bounces: u8,
    ) {
        let mut rng = Stream(p.index as u64);
        let eps = (p.step * 0.001).clamp(1e-5, 0.001);
        let profiled = self.profiled();
        let footprint = (bounces == 0 || profiled).then(|| Footprint::new(p, &self.scene.faces));
        let sequence = (profiled && bounces > 0).then(|| halton::Sequence::new(p.index));
        let mut positions = Stream(!(p.index as u64));
        let start = p.p + p.n * eps;
        self.direct(start, p.n, Vec3::splat(samples as f32), out, true);
        let width = libm::sqrtf(samples as f32) as usize;
        for i in 0..samples {
            let mut o = footprint.as_ref().map_or(start, |area| {
                area.sample(positions.next(), positions.next()) + p.n * eps
            });
            let mut n = p.n;
            let mut w = Vec3::ONE;
            for depth in 0..=bounces {
                let r = rng.direction(sequence.as_ref(), n, depth, i, width);
                let any_hit = sequence.is_some() && depth == bounces;
                let hit = self
                    .tree
                    .hit(&self.scene.faces, o, r, f32::INFINITY, any_hit);
                let Some(hit) = hit else {
                    self.escape(r.y, w, out, variance);
                    break;
                };
                if depth == bounces {
                    break;
                }
                (o, n, w) = self.reflect(o, r, hit, eps, w);
                // Keep the last visibility ray at its actual throughput.
                if depth >= 3 && !(profiled && depth + 1 == bounces) && !rng.survive(&mut w) {
                    break;
                }
                self.direct(o, n, w, out, false);
            }
        }
        self.normalize(samples, bounces, out, variance);
    }

    fn escape(&self, y: f32, w: Vec3, out: &mut [Vec3], squares: &mut [f32]) {
        for ((g, v), square) in self.groups.iter().zip(out).zip(squares) {
            if let Group::Sky { profile, .. } = g {
                let light = profile.sample(y);
                *v += w * light;
                let red = w.x * light;
                *square += red * red;
            }
        }
    }

    fn normalize(&self, samples: usize, bounces: u8, out: &mut [Vec3], variance: &mut [f32]) {
        let n = samples as f32;
        for ((g, v), var) in self.groups.iter().zip(out).zip(variance) {
            *v /= n;
            // Match the filter's red-channel distance. A sky path contributes
            // at most once, including zero when it terminates before escape.
            let sky =
                matches!(g, Group::Sky { profile, .. } if bounces == 0 || !profile.0.is_empty());
            *var = if samples > 1 && sky {
                (*var / n - v.x * v.x).max(0.) / (n - 1.)
            } else {
                f32::INFINITY
            };
        }
    }
}
