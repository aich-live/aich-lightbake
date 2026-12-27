// Read a baked atlas on the surfaces of its quads, as a renderer shows it.
use super::model::Quad;
use super::place::Patch;
use glam::Vec3;

/// A map is read at points this far apart, in metres.
const PITCH: f32 = 0.01;

pub struct Map {
    pub size: usize,
    pub quads: Vec<Quad>,
    /// Two coordinates for each of the six vertices of a quad.
    pub uv: Vec<f32>,
    /// One RGBE image for each group.
    pub groups: Vec<Vec<u8>>,
}

fn edges(quad: &Quad) -> [Vec3; 3] {
    let [a, b, _, d] = quad.map(Vec3::from);
    [a, b - a, d - a]
}

fn inside(quad: &Quad, p: Vec3) -> Option<[f32; 2]> {
    let [a, s, t] = edges(quad);
    let part = |edge: Vec3| (p - a).dot(edge) / edge.length_squared();
    let place = [part(s), part(t)];
    let near = (a + s * place[0] + t * place[1]).distance(p) < 1e-5;
    (near && place.iter().all(|v| (-1e-5..=1.00001).contains(v))).then_some(place)
}

/// The one face that holds a patch.
pub fn find(quads: &[Quad], patch: &Patch) -> usize {
    let holds = |quad: &Quad| {
        let [_, s, t] = edges(quad);
        let corners = [patch.lo, patch.hi].map(Vec3::from);
        s.cross(t)[patch.axis] * patch.sign > 0.
            && corners.iter().all(|&p| inside(quad, p).is_some())
    };
    let found: Vec<_> = (0..quads.len()).filter(|&i| holds(&quads[i])).collect();
    assert_eq!(found.len(), 1, "faces that hold {patch:?}");
    found[0]
}

impl Map {
    fn texel(&self, group: usize, x: usize, y: usize) -> f32 {
        let map = &self.groups[group];
        let i = map.len() - 4 * self.size * self.size + 4 * (y * self.size + x);
        map[i] as f32 * 2f32.powi(map[i + 3] as i32 - 136)
    }

    // Integer coordinates denote texel centres.
    fn pixel(&self, quad: usize, [s, t]: [f32; 2]) -> [f32; 2] {
        let corner = |i: usize, k: usize| self.uv[12 * quad + 2 * i + k];
        [0, 1].map(|k| {
            let a = corner(0, k);
            let uv = a + s * (corner(1, k) - a) + t * (corner(5, k) - a);
            uv * self.size as f32 - 0.5
        })
    }

    /// Count texel centres in a rectangular patch of an axis-aligned chart, before interpolation.
    pub fn centres(&self, patch: &Patch) -> usize {
        let quad = find(&self.quads, patch);
        let pixels = patch.quad(0.).map(|p| {
            let st = inside(&self.quads[quad], p.into()).unwrap();
            self.pixel(quad, st)
        });
        let count = |axis: usize| {
            let coords = pixels.map(|p| p[axis]);
            let low = coords.into_iter().fold(f32::INFINITY, f32::min);
            let high = coords.into_iter().fold(f32::NEG_INFINITY, f32::max);
            assert!(coords.iter().all(|&x| x == low || x == high));
            (high.floor() - low.ceil() + 1.).max(0.) as usize
        };
        count(0) * count(1)
    }

    /// The bilinear value at a place given in the edges of a quad.
    pub fn at(&self, group: usize, quad: usize, place: [f32; 2]) -> f32 {
        let [u, v] = self.pixel(quad, place);
        let (x, y, fu, fv) = (u as usize, v as usize, u.fract(), v.fract());
        let row = |y| (1. - fu) * self.texel(group, x, y) + fu * self.texel(group, x + 1, y);
        (1. - fv) * row(y) + fv * row(y + 1)
    }

    /// The mean over a patch for each group.
    pub fn mean(&self, patch: &Patch) -> Vec<f32> {
        let quad = find(&self.quads, patch);
        let [a, s, t] = edges(&patch.quad(0.));
        let count = |edge: Vec3| (edge.length() / PITCH).round().max(1.) as usize;
        let (n, m) = (count(s), count(t));
        let points = (0..n * m).map(|i| {
            let step = |i: usize, n: usize| (i as f32 + 0.5) / n as f32;
            a + s * step(i % n, n) + t * step(i / n, m)
        });
        let places: Vec<_> = points
            .map(|p| inside(&self.quads[quad], p).unwrap())
            .collect();
        let mean = |group| {
            let sum: f64 = places.iter().map(|&p| self.at(group, quad, p) as f64).sum();
            (sum / places.len() as f64) as f32
        };
        (0..self.groups.len()).map(mean).collect()
    }
}
