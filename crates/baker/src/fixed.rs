// Sweep UV bounds and test triangle interiors in double precision.
// Shared edges and corners are legal, even inside a single texel. Corners placed on another
// triangle's edge are rounded to single precision, so contact up to ROUNDING is not an overlap.
use crate::{scene::Triangle, Result};
use glam::DVec2;

type Face = [DVec2; 3];
/// In atlas widths: several f32 steps at 1.0, a thousandth of a texel at 1024.
const ROUNDING: f64 = 1e-6;

fn separated(a: Face, b: Face) -> bool {
    (0..3).any(|i| {
        let edge = a[(i + 1) % 3] - a[i];
        let side = |p| edge.perp_dot(p - a[i]);
        let sign = side(a[(i + 2) % 3]).signum();
        let limit = ROUNDING * edge.length();
        b.iter().all(|&p| side(p) * sign <= limit)
    })
}

pub fn validate(faces: &[Triangle], owners: &[(usize, usize)]) -> Result<()> {
    let label = |i: usize| {
        let (node, prim) = owners[i];
        format!("node {node} primitive {prim}")
    };
    let mut entries = Vec::new();
    for (i, t) in faces.iter().enumerate() {
        let uv = t.uv.map(|v| v.as_dvec2());
        let [a, b, c] = uv;
        if uv
            .iter()
            .any(|p| !p.is_finite() || p.min_element() < 0. || p.max_element() > 1.)
        {
            return Err(format!("Invalid TEXCOORD_1 bounds at {}", label(i)).into());
        }
        if (b - a).perp_dot(c - a) == 0. {
            continue;
        }
        entries.push((a.min(b).min(c), a.max(b).max(c), i, uv));
    }
    entries.sort_unstable_by(|a, b| a.0.x.total_cmp(&b.0.x));
    for (k, &(lo, hi, i, a)) in entries.iter().enumerate() {
        for &(min, max, j, b) in &entries[k + 1..] {
            if min.x >= hi.x {
                break;
            }
            if min.y < hi.y && max.y > lo.y && !separated(a, b) && !separated(b, a) {
                return Err(
                    format!("Overlapping TEXCOORD_1 at {} and {}", label(i), label(j)).into(),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(shift: f64) -> bool {
        let a = [DVec2::ZERO, DVec2::new(0.5, 0.), DVec2::new(0., 0.5)];
        let b = [
            DVec2::new(shift, 0.),
            DVec2::new(-0.5, 0.),
            DVec2::new(shift, 0.5),
        ];
        separated(a, b) || separated(b, a)
    }

    #[test]
    fn single_precision_contact_is_not_an_overlap() {
        assert!(apart(0.));
        assert!(apart(6e-8));
        assert!(!apart(1e-5));
    }
}
