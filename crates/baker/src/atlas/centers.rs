// Reconstruct texel centres for filters that compare positions on a surface.
use super::Point;
use crate::scene::Triangle;
use glam::Vec3;

// Transport also samples clipped edge cells and nudges points off boundaries.
// Reconstruct the centre coverage separately, with the last face winning ties.
pub fn resolve(points: &mut [Point], faces: &[Triangle], size: usize) {
    let sampled = points.to_vec();
    let mut lookup = vec![usize::MAX; size * size];
    for (i, point) in points.iter_mut().enumerate() {
        lookup[point.index] = i;
        point.n = Vec3::ZERO;
    }
    let mut covered = vec![false; faces.len()];
    for (id, face) in faces.iter().enumerate().filter(|(_, f)| f.probe.is_none()) {
        let [a, b, c] = face.uv.map(|uv| uv.as_dvec2() * size as f64);
        let det = (b - a).perp_dot(c - a);
        if det.abs() < 1e-12 || face.n == Vec3::ZERO {
            continue;
        }
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        for y in lo.y as usize..(hi.y.ceil() as usize).min(size) {
            for x in lo.x as usize..(hi.x.ceil() as usize).min(size) {
                let Some(point) = points.get_mut(lookup[y * size + x]) else {
                    continue;
                };
                let delta = glam::DVec2::new(x as f64 + 0.5, y as f64 + 0.5) - a;
                let v = delta.perp_dot(c - a) / det;
                let w = (b - a).perp_dot(delta) / det;
                let u = 1. - v - w;
                if u.min(v).min(w) >= -1e-4 {
                    let [p, q, r] = face.p.map(|p| p.as_dvec3());
                    point.p = (p * u + q * v + r * w).as_vec3();
                    point.n = face.n;
                    covered[id] = true;
                }
            }
        }
    }
    // A face too small for any centre keeps its clipped cells instead of going black.
    for (point, sample) in points.iter_mut().zip(sampled) {
        if point.n == Vec3::ZERO && sample.owner.is_some_and(|(id, _)| !covered[id]) {
            *point = sample;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{atlas::raster, tests::wall};
    use glam::Vec2;

    #[test]
    fn a_face_without_a_centre_keeps_its_samples() {
        let mut face = wall(0.);
        face.uv = [Vec2::ZERO, Vec2::X, Vec2::Y].map(|v| (v * 0.4 + 0.1) / 8.);
        let faces = [face];
        let mut points = raster(&faces, 8).unwrap();
        let sampled = points[0].p;
        resolve(&mut points, &faces, 8);
        assert_eq!(points.len(), 1);
        assert_eq!((points[0].p, points[0].n), (sampled, Vec3::X));
    }
}
