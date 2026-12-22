// A balanced spatial index joins samples across atlas charts.
// Candidate order and ties depend only on positions and texel indices.
use crate::{atlas::Point, trace::World};
use glam::Vec3;
use rayon::prelude::*;

fn build(ids: &mut [usize], p: &[Point], axis: usize) {
    if ids.len() < 2 {
        return;
    }
    let mid = ids.len() / 2;
    ids.select_nth_unstable_by(mid, |&a, &b| {
        p[a].p[axis].total_cmp(&p[b].p[axis]).then(a.cmp(&b))
    });
    let (l, r) = ids.split_at_mut(mid);
    build(l, p, (axis + 1) % 3);
    build(&mut r[1..], p, (axis + 1) % 3);
}

fn query(ids: &[usize], p: &[Point], axis: usize, q: Vec3, best: &mut [(f32, usize)]) {
    if ids.is_empty() {
        return;
    }
    let (l, r) = ids.split_at(ids.len() / 2);
    let i = r[0];
    let delta = q - p[i].p;
    let last = best.len() - 1;
    let item = (delta.length_squared(), i);
    if item < best[last] {
        let pos = best.partition_point(|x| *x < item);
        best.copy_within(pos..last, pos + 1);
        best[pos] = item;
    }
    let (near, far) = if delta[axis] < 0. {
        (l, &r[1..])
    } else {
        (&r[1..], l)
    };
    query(near, p, (axis + 1) % 3, q, best);
    if delta[axis] * delta[axis] <= best[last].0 {
        query(far, p, (axis + 1) % 3, q, best);
    }
}

// Only extend through the back of a single boundary. Two intersections
// indicate a wall separating independently illuminated surfaces.
fn boundary(world: &World, q: &Point, delta: Vec3) -> Option<bool> {
    if delta.length_squared() < 1e-12 {
        return None;
    }
    let start = q.p + q.n * 0.005;
    let f = &world.scene.faces;
    let hit = world.tree.hit(f, start, delta, 1., false)?;
    if f[hit.id].n.dot(delta) <= 0. {
        return Some(false);
    }
    let reverse = world.tree.hit(f, start + delta, -delta, 1., false);
    Some(reverse.is_some_and(|r| (r.d + hit.d - 1.).abs() * delta.length() < 1e-5))
}

fn donor(world: &World, q: &Point, p: &[Point], ids: &[usize]) -> Option<usize> {
    let mut more = [(0.24 * 0.24, usize::MAX); 64];
    query(ids, p, 0, q.p, &mut more);
    for &(_, j) in &more[16..] {
        if j == usize::MAX {
            break;
        }
        let delta = p[j].p - q.p;
        if q.n.dot(p[j].n) >= 0.999
            && delta.dot(q.n).abs() <= 0.001
            && boundary(world, q, delta) == Some(true)
        {
            return Some(j);
        }
    }
    None
}

// Two standard errors of the difference set the bilateral range bandwidth.
fn contrast(delta: f32, variance: f32) -> f32 {
    if delta == 0. || variance.is_infinite() {
        return 1.;
    }
    if variance == 0. {
        return 0.;
    }
    libm::expf(-delta * delta / (8. * variance))
}

pub fn smooth(
    world: &World,
    p: &[Point],
    raw: &[Vec3],
    variance: &[f32],
    zero_buried: bool,
) -> Vec<Vec3> {
    let mut ids: Vec<_> = (0..p.len()).collect();
    build(&mut ids, p, 0);
    let count = world.groups.len();
    let mut result = vec![Vec3::ZERO; raw.len()];
    let mut donors = vec![None; p.len()];
    result
        .par_chunks_mut(count)
        .zip(p)
        .zip(&mut donors)
        .enumerate()
        .for_each(|(i, ((dst, q), source))| {
            let mut taps = 0;
            let mut best = [(0.24 * 0.24, usize::MAX); 16];
            query(&ids, p, 0, q.p, &mut best);
            let mut total = vec![0.; count];
            for (d, j) in best.into_iter().take_while(|&(_, j)| j != usize::MAX) {
                let delta = p[j].p - q.p;
                if q.n.dot(p[j].n) < 0.999 || delta.dot(q.n).abs() > 0.001 {
                    continue;
                }
                if let Some(buried) = boundary(world, q, delta) {
                    if buried && source.is_none() {
                        *source = Some(j);
                    }
                    continue;
                }
                taps += 1;
                let weight = libm::expf(-d / 0.02);
                for k in 0..count {
                    let a = i * count + k;
                    let b = j * count + k;
                    let w = weight * contrast(raw[a].x - raw[b].x, variance[a] + variance[b]);
                    total[k] += w;
                    dst[k] += raw[b] * w;
                }
            }
            if taps < 5 && source.is_none() {
                *source = donor(world, q, p, &ids);
            }
            normalize(dst, total, &raw[i * count..]);
        });
    finish(result, donors, count, zero_buried)
}

fn normalize(dst: &mut [Vec3], total: Vec<f32>, raw: &[Vec3]) {
    for (k, sum) in total.into_iter().enumerate() {
        dst[k] = if sum > 0. { dst[k] / sum } else { raw[k] };
    }
}

fn finish(
    mut result: Vec<Vec3>,
    donors: Vec<Option<usize>>,
    count: usize,
    zero_buried: bool,
) -> Vec<Vec3> {
    if zero_buried {
        for (dst, src) in result.chunks_mut(count).zip(donors) {
            if src.is_some() {
                dst.fill(Vec3::ZERO);
            }
        }
        return result;
    }
    let mut extended = result.clone();
    for (dst, src) in extended.chunks_mut(count).zip(donors) {
        if let Some(i) = src {
            dst.copy_from_slice(&result[i * count..(i + 1) * count]);
        }
    }
    extended
}

pub fn dilate(size: usize, p: &[Point]) -> Vec<usize> {
    let mut grid = vec![usize::MAX; size * size];
    for (i, q) in p.iter().enumerate() {
        grid[q.index] = i;
    }
    for _ in 0..4 {
        let old = grid.clone();
        for (i, x) in grid.iter_mut().enumerate() {
            if *x != usize::MAX {
                continue;
            }
            for j in [i + size, i.wrapping_sub(size), i + 1, i.wrapping_sub(1)] {
                if j < old.len()
                    && (i / size == j / size || i % size == j % size)
                    && old[j] != usize::MAX
                {
                    *x = old[j];
                    break;
                }
            }
        }
    }
    grid
}
