// Finish layers over solids that meet behind them, and rooms without a thin part.
use super::place::{light, patch, step, Fault, Side, X, Y, Z};
use super::room::*;

/// The filter lifts the sun in a shaded strip.
const SHADE: Option<Fault> = Some(Fault {
    issue: "#6",
    group: Some("sun"),
});

// A 10 mm finish on three walls. The floor slab runs on below the walls.
pub fn finish() -> Scene {
    let mut solids = room();
    solids.extend(&layer(2.6, 0.01)[..3]);
    let mut places: Vec<_> = beside(0.01).into();
    places[0].fault = SHADE;
    let further = patch(FLOOR, (X, [0.05, 0.07]), [0.3, 2.7]);
    places.push(light("floor 5 cm from the west wall", further));
    let foot = patch((X, 1., 0.01), (Y, [0.01, 0.03]), [0.3, 2.7]);
    places.push(light("foot of the west wall", foot));
    Scene {
        name: "finish10",
        sizes: BOTH,
        solids,
        groups: groups(HIGH),
        places,
    }
}

// The same finish in a room without an opening. All light on the floor is a fault.
pub fn sealed() -> Scene {
    let mut solids = [vec![floor(), ceiling(), back()], sides()].concat();
    solids.push(solid([0., 0., -0.15], [4., 2.6, 0.]));
    solids.extend(layer(2.6, 0.01));
    let mut groups = groups(HIGH);
    groups.retain(|(name, _)| *name != "lamp");
    let mut places: Vec<_> = beside(0.01).into();
    let whole = patch(FLOOR, (X, [0.02, 3.98]), [0.02, 2.98]);
    places.push(light("whole floor", whole));
    Scene {
        name: "sealed10",
        sizes: BOTH,
        solids,
        groups,
        places,
    }
}

// The floor slab runs on as a terrace to the west and south. A 15 mm skirting board inside.
pub fn terrace() -> Scene {
    let mut solids = room();
    solids[0] = wood([-1.5, -0.15, -0.15], [4.15, 0., 4.5]);
    solids.extend(layer(0.1, 0.015));
    let mut places: Vec<_> = beside(0.015).into();
    let west = patch(FLOOR, (X, [-0.18, -0.16]), [0.3, 2.7]);
    let south = patch(FLOOR, (Z, [3.16, 3.18]), [0.3, 3.7]);
    let mut west = light("terrace by the west wall", west);
    west.fault = SHADE;
    places.push(west);
    places.push(light("terrace by the south wall", south));
    Scene {
        name: "terrace15",
        sizes: BOTH,
        solids,
        groups: groups(HIGH),
        places,
    }
}

// The room alone.
pub fn plain() -> Scene {
    let mut places: Vec<_> = beside(0.).into();
    let ceiling: Side = (Y, -1., 2.6);
    places.extend([
        light(
            "floor, in the sun",
            patch(FLOOR, (X, [1.2, 1.6]), [1.4, 1.8]),
        ),
        light(
            "floor, in the shade",
            patch(FLOOR, (X, [3.2, 3.6]), [2.4, 2.8]),
        ),
        light(
            "ceiling, middle",
            patch(ceiling, (X, [1.8, 2.2]), [1.3, 1.7]),
        ),
        light(
            "south wall, middle",
            patch((Z, -1., 3.), (X, [1.8, 2.2]), [1.1, 1.5]),
        ),
        light(
            "wall beside the window",
            patch((Z, 1., 0.), (X, [0.97, 0.99]), [1., 2.]),
        ),
    ]);
    Scene {
        name: "plain",
        sizes: BOTH,
        solids: room(),
        groups: groups(HIGH),
        places,
    }
}

// The floor is made of two slabs that meet at x = 2.003.
pub fn slabs() -> Scene {
    let mut solids = room();
    solids[0] = wood([-0.15, -0.15, -0.15], [2.003, 0., 3.15]);
    solids.push(wood([2.003, -0.15, -0.15], [4.15, 0., 3.15]));
    let joint = |name, along| step(name, FLOOR, 0., (X, 2.003, 1.), along);
    let mut places = vec![
        joint("joint, in the sun", [1.2, 2.]),
        joint("joint, in the shade", [0.2, 0.8]),
    ];
    let [west, east, ..] = beside(0.);
    places.extend([west, east]);
    Scene {
        name: "slabs",
        sizes: BOTH,
        solids,
        groups: groups(HIGH),
        places,
    }
}
