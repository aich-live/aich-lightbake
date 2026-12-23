// Intersect the owning UV triangle with the unit texel in pixel space.
// An affine chart has constant area scale, so UV area weights also work in world space.
use super::{Point, Triangle};
use glam::{DVec2, Vec3};

fn clip(poly: &[DVec2], axis: usize, bound: f64) -> Vec<DVec2> {
    let mut result = Vec::with_capacity(poly.len() + 1);
    let Some(mut a) = poly.last().copied() else {
        return result;
    };
    let inside = |p: DVec2| {
        if bound == 0. {
            p[axis] >= 0.
        } else {
            p[axis] <= 1.
        }
    };
    for &b in poly {
        if inside(a) != inside(b) {
            result.push(a + (b - a) * ((bound - a[axis]) / (b[axis] - a[axis])));
        }
        if inside(b) {
            result.push(b);
        }
        a = b;
    }
    result
}

pub struct Footprint {
    origin: Vec3,
    fan: Vec<(f32, Vec3, Vec3)>,
}

impl Footprint {
    pub fn new(point: Point, faces: &[Triangle]) -> Self {
        let fallback = Self {
            origin: point.p,
            fan: Vec::new(),
        };
        let Some((id, size)) = point.owner else {
            return fallback;
        };
        let corner = DVec2::new((point.index % size) as f64, (point.index / size) as f64);
        let face = &faces[id];
        let uv = face.uv.map(|v| v.as_dvec2() * size as f64 - corner);
        let mut poly = uv.to_vec();
        for axis in 0..2 {
            for bound in [0., 1.] {
                poly = clip(&poly, axis, bound);
            }
        }
        let Some(&base) = poly.first() else {
            return fallback;
        };
        Self::triangulate(face, uv, &poly, base).unwrap_or(fallback)
    }

    fn triangulate(face: &Triangle, uv: [DVec2; 3], poly: &[DVec2], base: DVec2) -> Option<Self> {
        let [a, b, c] = uv;
        let [x, y, z] = face.p;
        let det = (b - a).perp_dot(c - a);
        let world = |v: DVec2| {
            x + (y - x) * ((v - a).perp_dot(c - a) / det) as f32
                + (z - x) * ((b - a).perp_dot(v - a) / det) as f32
        };
        let origin = world(base);
        let mut fan = Vec::new();
        let mut total = 0.;
        for pair in poly[1..].windows(2) {
            let area = (pair[0] - base).perp_dot(pair[1] - base).abs();
            if area > 0. {
                total += area;
                fan.push((
                    total as f32,
                    world(pair[0]) - origin,
                    world(pair[1]) - origin,
                ));
            }
        }
        (!fan.is_empty()).then_some(Self { origin, fan })
    }

    // Reuse the residual area coordinate within the chosen triangle.
    pub fn sample(&self, u: f32, v: f32) -> Vec3 {
        let Some(&(total, _, _)) = self.fan.last() else {
            return self.origin;
        };
        let target = u * total;
        let mut start = 0.;
        for &(end, a, b) in &self.fan {
            if target < end {
                let s = (target - start) / (end - start);
                let (s, t) = if s + v > 1. { (1. - s, 1. - v) } else { (s, v) };
                return self.origin + a * s + b * t;
            }
            start = end;
        }
        self.origin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    #[test]
    fn diagonal_cut_preserves_triangle_centroid() {
        let face = Triangle {
            p: [Vec3::ZERO, Vec3::X, Vec3::Y],
            n: Vec3::Z,
            uv: [Vec2::ZERO, Vec2::X, Vec2::Y],
            color: Vec3::ONE,
            tex: [Vec2::ZERO; 3],
            probe: None,
            image: None,
        };
        let faces = [face];
        let points = crate::atlas::raster(&faces, 4).unwrap();
        let footprint = Footprint::new(points[3], &faces);
        let mut sum = Vec3::ZERO;
        for i in 0..64 {
            for j in 0..64 {
                let p = footprint.sample((i as f32 + 0.5) / 64., (j as f32 + 0.5) / 64.);
                assert!(p.x >= 0.75 && p.y >= 0. && p.x + p.y <= 1.);
                sum += p;
            }
        }
        let centroid = Vec3::new(10., 1., 0.) / 12.;
        assert!((sum / 4096. - centroid).length() < 0.0001);
    }
}
