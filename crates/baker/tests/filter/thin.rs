// Thin parts in front of a larger surface, with the edge of a sun patch beside them.
use super::place::{light, patch, step, Fault, Place, Side, X, Y, Z};
use super::room::*;

// Thin parts blend with the surface near them.
fn thin(mut places: Vec<Place>) -> Vec<Place> {
    for place in &mut places {
        place.fault = Some(Fault {
            issue: "#3",
            group: None,
        });
    }
    places
}

/// The same physical opening exercises two different sampling conditions in the stored benchmark.
#[test]
fn cupboard_sampling() {
    let scene = cupboard();
    let strip = scene.places[0].patches()[0];
    let [.., left, right] = scene.solids.as_slice() else {
        panic!("missing cupboard doors");
    };
    let mut gap = strip;
    gap.lo[X] = left.hi[X];
    gap.hi[X] = right.lo[X];
    assert!(gap.lo[X] < strip.lo[X] && gap.hi[X] > strip.hi[X]);

    let mut counts = vec![];
    for &size in scene.sizes {
        let map = super::bake::layout(&scene, size, super::run(None));
        let open = map.centres(&gap);
        let measured = map.centres(&strip);
        println!("cupboard {size}: {open} centres in the gap, {measured} in the measurement strip");
        assert!(measured <= open);
        counts.push((open, measured));
    }
    assert_eq!(counts.len(), 2);
    assert_eq!(
        counts[0],
        (0, 0),
        "the coarse fixture must exercise a missed gap"
    );
    assert!(
        counts[1].1 > 0,
        "the fine fixture must sample the strip directly"
    );
}

// Two 18 mm doors 1.5 mm in front of a frame. Sun on the doors for x 0.52 to 2.49, y 0.18 to 1.34.
pub fn cupboard() -> Scene {
    let mut solids = room();
    solids.extend([
        solid([0.3, 0., 2.42], [2.9, 2.25, 3.]),
        solid([0.46, 0.12, 2.4005], [1.4, 2.1, 2.4185]),
        solid([1.44, 0.12, 2.4005], [2.44, 2.1, 2.4185]),
    ]);
    let door = (Z, -1., 2.4005);
    let frame = (Z, -1., 2.42);
    let tall = [0.3, 1.2];
    Scene {
        name: "cupboard",
        sizes: BOTH,
        solids,
        groups: groups([0.2, 0.3, -1.]),
        places: thin(vec![
            light(
                "frame between the doors",
                patch(frame, (X, [1.41, 1.43]), tall),
            ),
            step("left door, left edge", door, 2.42, (X, 0.46, -1.), tall),
            step("left door, right edge", door, 2.42, (X, 1.4, 1.), tall),
            step(
                "left door, lower edge",
                door,
                2.42,
                (Y, 0.12, -1.),
                [0.6, 1.3],
            ),
            step("right door, left edge", door, 2.42, (X, 1.44, -1.), tall),
            step("right door, right edge", door, 2.42, (X, 2.44, 1.), tall),
            step(
                "right door, upper edge",
                door,
                2.42,
                (Y, 2.1, 1.),
                [1.6, 2.3],
            ),
            light(
                "left door, middle",
                patch(door, (X, [0.8, 1.1]), [0.6, 0.9]),
            ),
        ]),
    }
}

// Two doors in the south wall with architraves 70 mm wide. Sun on the wall for x 0.70 to 2.69,
// y 0 to 1.16.
pub fn architrave(name: &'static str, depth: f32) -> Scene {
    let mut solids = [vec![floor(), ceiling()], sides(), window()].concat();
    solids.extend([
        solid([0., 0., 3.12], [4., 2.6, 3.2]),
        solid([0., 0., 3.], [0.82, 2.6, 3.12]),
        solid([1.5, 0., 3.], [2., 2.6, 3.12]),
        solid([2.69, 0., 3.], [4., 2.6, 3.12]),
    ]);
    for [a, b] in [[0.82, 1.5], [2., 2.69]] {
        solids.extend([
            solid([a, 2., 3.], [b, 2.6, 3.12]),
            solid([a + 0.003, 0.006, 3.01], [b - 0.003, 1.997, 3.05]),
            solid([a - 0.07, 0., 3. - depth], [a, 2.07, 3.]),
            solid([b, 0., 3. - depth], [b + 0.07, 2.07, 3.]),
            solid([a, 2., 3. - depth], [b, 2.07, 3.]),
        ]);
    }
    let part: Side = (Z, -1., 3. - depth);
    let edge = |name, at, out| step(name, part, 3., (X, at, out), [0.2, 1.]);
    Scene {
        name,
        sizes: BOTH,
        solids,
        groups: groups([0.1, 0.3, -1.]),
        places: thin(vec![
            edge("left door, left edge", 0.75, -1.),
            edge("left door, right edge", 1.57, 1.),
            edge("right door, left edge", 1.93, -1.),
            edge("right door, right edge", 2.76, 1.),
            step("left door, upper edge", part, 3., (Y, 2.07, 1.), [0.9, 1.4]),
        ]),
    }
}

// A rug on the floor and two boards on the wall, all of one thickness. The high sun lies on the
// floor, the low sun on the wall for x 0.40 to 2.37, y 0 to 1.16.
pub fn panels(name: &'static str, depth: f32) -> Scene {
    let mut solids = room();
    solids.extend([
        wood([1., 0., 0.94], [2.35, depth, 2.24]),
        solid([0.46, 0.3, 3. - depth], [1.4, 1.09, 3.]),
        solid([1.5, 0.3, 3. - depth], [2.43, 1.22, 3.]),
    ]);
    let rug: Side = (Y, 1., depth);
    let board: Side = (Z, -1., 3. - depth);
    let mut groups = groups(HIGH);
    groups.push(("low sun", sun([0.2, 0.3, -1.])));
    Scene {
        name,
        sizes: BOTH,
        solids,
        groups,
        places: thin(vec![
            step(
                "rug, edge by the window",
                rug,
                0.,
                (Z, 0.94, -1.),
                [1.1, 2.2],
            ),
            step("rug, far edge", rug, 0., (Z, 2.24, 1.), [1.1, 1.9]),
            step("rug, left edge", rug, 0., (X, 1., -1.), [1.1, 2.1]),
            step("rug, right edge", rug, 0., (X, 2.35, 1.), [1.1, 1.5]),
            step(
                "left board, left edge",
                board,
                3.,
                (X, 0.46, -1.),
                [0.4, 1.],
            ),
            step(
                "left board, upper edge",
                board,
                3.,
                (Y, 1.09, 1.),
                [0.6, 1.3],
            ),
            step(
                "right board, right edge",
                board,
                3.,
                (X, 2.43, 1.),
                [0.4, 1.],
            ),
            step(
                "right board, upper edge",
                board,
                3.,
                (Y, 1.22, 1.),
                [1.6, 2.3],
            ),
        ]),
    }
}

// A skirting board 12 mm thick and 80 mm high on all walls.
pub fn skirting() -> Scene {
    let mut solids = room();
    solids.extend(layer(0.08, 0.012));
    let walls: [(&str, Side, f32, [f32; 2]); 4] = [
        ("west", (X, 1., 0.012), 0., [0.3, 2.7]),
        ("east", (X, -1., 3.988), 4., [0.3, 2.7]),
        ("south", (Z, -1., 2.988), 3., [0.3, 3.7]),
        ("north", (Z, 1., 0.012), 0., [1.1, 2.9]),
    ];
    let mut places = vec![];
    for (name, front, wall, along) in walls {
        let edge = format!("{name} board, upper edge");
        places.push(step(&edge, front, wall, (Y, 0.08, 1.), along));
        let face = patch(front, (Y, [0.02, 0.06]), along);
        places.push(light(&format!("{name} board, front"), face));
    }
    let mut places = thin(places);
    places.extend(beside(0.012));
    Scene {
        name: "skirting12",
        sizes: BOTH,
        solids,
        groups: groups(HIGH),
        places,
    }
}

// Floor tiles of 30 cm with 2 mm joints whose tops differ by up to 1.9 mm.
pub fn tiles() -> Scene {
    const LEVELS: [f32; 6] = [0., 0.0005, 0.0012, 0.0019, 0.0008, 0.0015];
    let top = |i: usize, j: usize| 0.01 + LEVELS[(5 * i + 7 * j) % 6];
    let corner = |i: usize, j: usize| [0.302 * i as f32 + 0.03, 0.302 * j as f32 + 0.001];
    let mut solids = room();
    for (i, j) in (0..13).flat_map(|i| (0..9).map(move |j| (i, j))) {
        let [x, z] = corner(i, j);
        solids.push(wood([x, 0., z], [x + 0.3, top(i, j), z + 0.3]));
    }
    let tile = |name: &str, i: usize, j: usize| -> Place {
        let [across, along] = corner(i, j).map(|v| [v + 0.05, v + 0.25]);
        light(name, patch((Y, 1., top(i, j)), (X, across), along))
    };
    let edge = (Z, corner(2, 5)[1] + 0.3, 1.);
    Scene {
        name: "tiles30",
        // The joints between 117 tiles do not fit an atlas of 256.
        sizes: &[512],
        solids,
        groups: groups(HIGH),
        places: thin(vec![
            tile("lowest tile, in the sun", 5, 5),
            tile("lowest tile, in the shade", 1, 1),
            tile("highest tile, in the sun", 3, 6),
            tile("highest tile, in the shade", 11, 2),
            step(
                "step of 1.1 mm, in the sun",
                (Y, 1., top(2, 5)),
                top(2, 6),
                edge,
                [0.65, 0.9],
            ),
        ]),
    }
}
