// Project adjacent triangle pairs and place charts on a block skyline.
// Rasterize all touched cells, favoring the nearest chart interior.
mod footprint;
use crate::{scene::Triangle, Result};
pub use footprint::Footprint;
use glam::{Vec2, Vec3};
use std::ops::Range;

struct Chart {
    range: Range<usize>,
    span: Vec2,
    origin: Vec2,
}

fn charts(f: &mut [Triangle]) -> Vec<Chart> {
    let mut list = vec![];
    let mut i = 0;
    while i < f.len() {
        let [a, b, c] = f[i].p;
        let n = f[i].n;
        let pair = f.get(i + 1).is_some_and(|t| {
            t.probe == f[i].probe
                && t.n.dot(n) > 0.999999
                && t.p.iter().filter(|p| f[i].p.contains(p)).count() == 2
        });
        let range = i..i + 1 + usize::from(pair);
        let edges = [b - a, c - b, a - c];
        let x = edges
            .into_iter()
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap()
            .normalize_or_zero();
        let y = n.cross(x);
        let mut lo = Vec2::ZERO;
        let mut hi = lo;
        for t in &mut f[range.clone()] {
            t.uv = t.p.map(|p| Vec2::new((p - a).dot(x), (p - a).dot(y)));
            for v in t.uv {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        let span = hi - lo;
        for t in &mut f[range.clone()] {
            for v in &mut t.uv {
                *v -= lo;
                if span.x > span.y {
                    *v = Vec2::new(v.y, v.x);
                }
            }
        }
        i = range.end;
        list.push(Chart {
            range,
            span: Vec2::new(span.min_element(), span.max_element()),
            origin: lo,
        });
    }
    list.sort_by(|a, b| b.span.y.total_cmp(&a.span.y));
    list
}

fn place(list: &mut [Chart], blocks: usize, scale: f32) -> bool {
    let mut skyline = vec![0; blocks];
    for chart in list {
        let dims = (chart.span * scale / 4.).ceil().max(Vec2::ONE).as_uvec2();
        let w = dims.x as usize + 2;
        let h = dims.y as usize + 2;
        if w > blocks {
            return false;
        }
        let (y, x) = skyline
            .windows(w)
            .enumerate()
            .map(|(x, row)| (*row.iter().max().unwrap(), x))
            .min()
            .unwrap();
        if y + h > blocks {
            return false;
        }
        skyline[x..x + w].fill(y + h);
        chart.origin = Vec2::new(x as f32, y as f32) * 4. + Vec2::splat(4.);
    }
    true
}

pub fn pack(f: &mut [Triangle], size: usize) -> Result<()> {
    let mut list = charts(f);
    let mut low = 0.;
    let mut high = size as f32 / list[0].span.y;
    for _ in 0..22 {
        let mid = (low + high) * 0.5;
        if place(&mut list, size / 4, mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    if low == 0. || !place(&mut list, size / 4, low) {
        return Err("Increase atlas size for chart padding".into());
    }
    for chart in list {
        for t in &mut f[chart.range] {
            for uv in &mut t.uv {
                *uv = (chart.origin + *uv * low) / size as f32;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct Point {
    pub p: Vec3,
    pub n: Vec3,
    pub step: f32,
    pub index: usize,
    pub owner: Option<(usize, usize)>,
}

fn closest(p: Vec2, v: [Vec2; 3], det: f32) -> Option<(Vec3, f32)> {
    let mut best = f32::INFINITY;
    let mut weights = Vec3::ZERO;
    let mut inside = true;
    let mut bary = Vec3::ZERO;
    for i in 0..3 {
        let j = (i + 1) % 3;
        let e = v[j] - v[i];
        let side = e.perp_dot(p - v[i]);
        if side * det.signum() < -0.5 * (e.x.abs() + e.y.abs()) {
            return None;
        }
        bary[(i + 2) % 3] = side / det;
        inside &= side * det >= 0.;
        let s = ((p - v[i]).dot(e) / e.length_squared()).clamp(0., 1.);
        let d = (v[i] + s * e - p).length_squared();
        if d < best {
            best = d;
            weights = Vec3::ZERO;
            weights[i] = 1. - s;
            weights[j] = s;
        }
    }
    Some(if inside { (bary, 0.) } else { (weights, best) })
}

pub fn raster(f: &[Triangle], size: usize) -> Result<Vec<Point>> {
    let mut grid = vec![None; size * size];
    let mut dist = vec![f32::INFINITY; grid.len()];
    for (id, t) in f.iter().enumerate() {
        let v = t.uv.map(|u| u * size as f32);
        let [a, b, c] = v;
        let det = (b - a).perp_dot(c - a);
        if det.abs() < 1e-9 || t.n == Vec3::ZERO {
            continue;
        }
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        if lo.min_element() < 0. || hi.max_element() > size as f32 {
            return Err("Invalid UV bounds".into());
        }
        let [x, y, z] = t.p;
        let step = libm::sqrtf((y - x).cross(z - x).length() / det.abs());
        for row in lo.y as usize..hi.y.ceil() as usize {
            for col in lo.x as usize..hi.x.ceil() as usize {
                let index = row * size + col;
                let center = Vec2::new(col as f32 + 0.5, row as f32 + 0.5);
                if let Some((w, d)) = closest(center, v, det) {
                    if d >= dist[index] {
                        continue;
                    }
                    dist[index] = d;
                    let p = x + (y - x) * w.y + (z - x) * w.z;
                    let inward = (x + y + z) / 3. - p;
                    let p = p + inward.clamp_length_max(step * 0.002);
                    grid[index] = Some(Point {
                        p,
                        n: t.n,
                        step,
                        index,
                        owner: Some((id, size)),
                    });
                }
            }
        }
    }
    let points: Vec<_> = grid.into_iter().flatten().collect();
    if points.is_empty() {
        return Err("Empty atlas".into());
    }
    Ok(points)
}

// Transport also samples clipped edge cells and nudges points off boundaries.
// Reconstruct the centre coverage separately, with the last face winning ties.
pub fn centers(points: &mut [Point], faces: &[Triangle], size: usize) {
    let mut lookup = vec![usize::MAX; size * size];
    for (i, point) in points.iter_mut().enumerate() {
        lookup[point.index] = i;
        point.n = Vec3::ZERO;
    }
    for face in faces.iter().filter(|f| f.probe.is_none()) {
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
                }
            }
        }
    }
}
