// Randomly shifted Halton pairs for the receiver and four diffuse bounces.
// Index by path even when earlier paths terminated before this dimension.
use super::{Stream, Vec3};

pub(super) struct Sequence([[f32; 2]; 5]);

fn coordinate<const BASE: usize>(mut i: usize, shift: f32) -> f32 {
    let mut scale = 1.;
    let mut value = shift;
    while i > 0 {
        scale *= 1. / BASE as f32;
        value += (i % BASE) as f32 * scale;
        i /= BASE;
    }
    value.fract()
}

fn pair<const A: usize, const B: usize>(i: usize, shift: [f32; 2]) -> (f32, f32) {
    (coordinate::<A>(i, shift[0]), coordinate::<B>(i, shift[1]))
}

impl Sequence {
    pub(super) fn new(index: usize) -> Self {
        let mut shifts = Stream(index as u64 ^ 0x6a09e667f3bcc909);
        Self(std::array::from_fn(|_| [shifts.next(), shifts.next()]))
    }

    pub(super) fn direction(&self, n: Vec3, depth: u8, i: usize) -> Vec3 {
        let shift = self.0[depth as usize];
        let (u, angle) = match depth {
            0 => pair::<2, 3>(i, shift),
            1 => pair::<5, 7>(i, shift),
            2 => pair::<11, 13>(i, shift),
            3 => pair::<17, 19>(i, shift),
            4 => pair::<23, 29>(i, shift),
            _ => unreachable!(),
        };
        Stream::project(n, u, angle)
    }
}

#[test]
fn first_bounce_integrates_a_linear_sky() {
    use crate::{atlas::Point, bvh::Tree, scene::Scene, tests::wall, trace::World};

    // A white floor reflects the whole downward hemisphere back toward L(y) = y.
    let mut floor = wall(0.);
    floor.p = [
        Vec3::new(-10000., 0., -10000.),
        Vec3::new(0., 0., 10000.),
        Vec3::new(10000., 0., -10000.),
    ];
    floor.n = Vec3::Y;
    floor.color = Vec3::ONE;
    let scene = Scene {
        faces: vec![floor],
        images: vec![],
        pack: false,
    };
    let world = World {
        tree: Tree::new(&scene.faces),
        scene: &scene,
        groups: &[serde_json::from_str(r#"{"kind":"sky","profile":[[0,0],[1,1]]}"#).unwrap()],
    };
    for index in 0..16 {
        let point = Point {
            p: Vec3::Y,
            n: -Vec3::Y,
            step: 0.01,
            owner: None,
            index,
        };
        let mut out = [Vec3::ZERO];
        world.trace_depth(point, 625, &mut out, &mut [0.], 1);
        // 5^4 samples cover each equal-area radial interval once after rotation.
        assert!((out[0].x - 2. / 3.).abs() < 0.002);
    }
}
