// Surface-area splits separate large enclosing surfaces from small objects.
// Flat preorder traversal skips entire subtrees on a slab miss.
use crate::scene::Triangle;
use glam::Vec3;

struct Node {
    lo: Vec3,
    hi: Vec3,
    end: usize,
    leaf: Option<usize>,
}
pub struct Tree(Vec<Node>);
pub struct Hit {
    pub id: usize,
    pub d: f32,
    pub u: f32,
    pub v: f32,
}

impl Tree {
    pub fn new(faces: &[Triangle]) -> Self {
        let mut tree = Self(vec![]);
        let mut ids: Vec<_> = (0..faces.len())
            .filter(|&i| faces[i].probe.is_none())
            .collect();
        if !ids.is_empty() {
            tree.build(faces, &mut ids);
        }
        tree
    }
    fn build(&mut self, f: &[Triangle], ids: &mut [usize]) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for &i in ids.iter() {
            for p in f[i].p {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        let idx = self.0.len();
        self.0.push(Node {
            lo,
            hi,
            end: 0,
            leaf: (ids.len() == 1).then_some(ids[0]),
        });
        if ids.len() > 1 {
            let mid = split(f, ids);
            let (left, right) = ids.split_at_mut(mid);
            self.build(f, left);
            self.build(f, right);
        }
        self.0[idx].end = self.0.len();
    }
    pub fn hit(
        &self,
        f: &[Triangle],
        o: Vec3,
        r: Vec3,
        mut limit: f32,
        shadow: bool,
    ) -> Option<Hit> {
        let mut result = None;
        self.walk(f, o, r, limit, |hit| {
            if hit.d > 1e-6 && hit.d < limit {
                limit = hit.d;
                result = Some(hit);
                if shadow {
                    return None;
                }
            }
            Some(limit)
        });
        result
    }

    // Solids that a ray leaves minus solids that it enters. For closed solids with
    // outward normals this is the number of solids around the origin.
    pub fn depth(&self, f: &[Triangle], o: Vec3, r: Vec3) -> i32 {
        let mut depth = 0;
        self.walk(f, o, r, f32::INFINITY, |hit| {
            if hit.d > 0. {
                depth += if f[hit.id].n.dot(r) > 0. { 1 } else { -1 };
            }
            Some(f32::INFINITY)
        });
        depth
    }

    // Visit every face the line crosses in boxes nearer than the limit. The visitor
    // returns the next limit, or None to stop.
    #[inline(always)]
    fn walk(
        &self,
        f: &[Triangle],
        o: Vec3,
        r: Vec3,
        mut limit: f32,
        mut visit: impl FnMut(Hit) -> Option<f32>,
    ) {
        let inv = r.recip().clamp(Vec3::splat(-1e30), Vec3::splat(1e30));
        let mut i = 0;
        while i < self.0.len() {
            let node = &self.0[i];
            let a = (node.lo - o) * inv;
            let b = (node.hi - o) * inv;
            if a.min(b).max_element().max(0.) > a.max(b).min_element().min(limit) {
                i = node.end;
                continue;
            }
            i += 1;
            let Some(id) = node.leaf else { continue };
            let [x, y, z] = f[id].p;
            let e = y - x;
            let h = r.cross(z - x);
            let det = e.dot(h);
            if det == 0. {
                continue;
            }
            let s = o - x;
            let u = s.dot(h) / det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(e);
            let v = r.dot(q) / det;
            if v >= 0. && u + v <= 1. {
                let d = (z - x).dot(q) / det;
                match visit(Hit { id, d, u, v }) {
                    Some(next) => limit = next,
                    None => return,
                }
            }
        }
    }
}

fn areas(f: &[Triangle], ids: impl Iterator<Item = usize>) -> Vec<f32> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    ids.enumerate()
        .map(|(i, id)| {
            for p in f[id].p {
                lo = lo.min(p);
                hi = hi.max(p);
            }
            let d = hi - lo;
            (d.x * d.y + d.y * d.z + d.z * d.x) * (i + 1) as f32
        })
        .collect()
}

fn split(f: &[Triangle], ids: &mut [usize]) -> usize {
    let n = ids.len();
    let mut cost = f32::INFINITY;
    let mut best = (0, n / 2);
    let sort = |ids: &mut [usize], axis: usize| {
        let key = |i: usize| f[i].p.iter().map(|p| p[axis]).sum::<f32>();
        ids.sort_unstable_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
    };
    for axis in 0..3 {
        sort(ids, axis);
        let left = areas(f, ids.iter().copied());
        let right = areas(f, ids.iter().rev().copied());
        let margin = (n / 16).max(1);
        for i in margin..=n - margin {
            let score = left[i - 1] + right[n - 1 - i];
            if score < cost {
                best = (axis, i);
                cost = score;
            }
        }
    }
    sort(ids, best.0);
    best.1
}
