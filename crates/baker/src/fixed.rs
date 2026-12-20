// Sweep UV bounds and test triangle interiors in double precision.
// Shared edges and corners are legal, even inside a single texel.
use crate::{scene::Triangle, Result};
use glam::DVec2;

type Face = [DVec2; 3];

fn separated(a: Face, b: Face) -> bool {
    (0..3).any(|i| {
        let edge = a[(i + 1) % 3] - a[i];
        let side = |p| edge.perp_dot(p - a[i]);
        let sign = side(a[(i + 2) % 3]).signum();
        b.iter().all(|&p| side(p) * sign <= 0.)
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
