// The room that every scene starts from. Lengths are metres.
use super::model::Solid;
use super::place::{light, patch, Place, Side, X, Y, Z};
use serde_json::{json, Value};

pub struct Scene {
    pub name: &'static str,
    /// Atlas widths, coarse first.
    pub sizes: &'static [usize],
    pub solids: Vec<Solid>,
    pub groups: Vec<(&'static str, Value)>,
    pub places: Vec<Place>,
}

pub const BOTH: &[usize] = &[256, 512];
pub fn solid(lo: [f32; 3], hi: [f32; 3]) -> Solid {
    Solid { lo, hi, color: 0.7 }
}

pub fn wood(lo: [f32; 3], hi: [f32; 3]) -> Solid {
    Solid { lo, hi, color: 0.5 }
}

// A room of 4 x 2.6 x 3 m with walls 15 cm thick and a window of 2 x 1.2 m in the wall at z = 0.
pub fn floor() -> Solid {
    wood([-0.15, -0.15, -0.15], [4.15, 0., 3.15])
}

pub fn ceiling() -> Solid {
    solid([-0.15, 2.6, -0.15], [4.15, 2.75, 3.15])
}

pub fn sides() -> Vec<Solid> {
    vec![
        solid([-0.15, 0., -0.15], [0., 2.6, 3.15]),
        solid([4., 0., -0.15], [4.15, 2.6, 3.15]),
    ]
}

pub fn back() -> Solid {
    solid([0., 0., 3.], [4., 2.6, 3.15])
}

pub fn window() -> Vec<Solid> {
    vec![
        solid([0., 0., -0.15], [1., 2.6, 0.]),
        solid([3., 0., -0.15], [4., 2.6, 0.]),
        solid([1., 0., -0.15], [3., 0.9, 0.]),
        solid([1., 2.1, -0.15], [3., 2.6, 0.]),
    ]
}

pub fn room() -> Vec<Solid> {
    [vec![floor(), ceiling(), back()], sides(), window()].concat()
}

// A layer on the west, east, south and north walls, in this order.
pub fn layer(height: f32, depth: f32) -> [Solid; 4] {
    [
        solid([0., 0., 0.], [depth, height, 3.]),
        solid([4. - depth, 0., 0.], [4., height, 3.]),
        solid([depth, 0., 3. - depth], [4. - depth, height, 3.]),
        solid([depth, 0., 0.], [4. - depth, height, depth]),
    ]
}

pub fn sun(direction: [f32; 3]) -> Value {
    json!({"kind": "sun", "direction": direction})
}

pub fn groups(direction: [f32; 3]) -> Vec<(&'static str, Value)> {
    vec![
        (
            "sky",
            json!({"kind": "sky", "profile": [[-1, 0.3], [0, 0.8], [1, 1]]}),
        ),
        ("sun", sun(direction)),
        (
            "lamp",
            json!({"kind": "lamp", "points": [[2, 1.9, 1.4]], "power": 60}),
        ),
    ]
}

/// Sun on the floor for z 1.00 to 2.18.
pub const HIGH: [f32; 3] = [0.35, 0.9, -1.];

pub const FLOOR: Side = (Y, 1., 0.);

// Floor strips beside a layer of the given depth on the west, east, south and north walls.
pub fn beside(depth: f32) -> [Place; 4] {
    let [a, b] = [depth + 0.01, depth + 0.03];
    [
        light(
            "floor by the west wall",
            patch(FLOOR, (X, [a, b]), [0.3, 2.7]),
        ),
        light(
            "floor by the east wall",
            patch(FLOOR, (X, [4. - b, 4. - a]), [0.3, 2.7]),
        ),
        light(
            "floor by the south wall",
            patch(FLOOR, (Z, [3. - b, 3. - a]), [0.3, 3.7]),
        ),
        light(
            "floor by the north wall",
            patch(FLOOR, (Z, [a, b]), [0.3, 3.7]),
        ),
    ]
}
