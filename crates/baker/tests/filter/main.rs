// Measure how far `worldFilter` moves the light in constructed rooms and compare it with the
// stored figures of the released filter. See docs/filter-scenes.md.
mod bake;
mod layers;
mod map;
mod model;
mod place;
mod room;
mod table;
mod thin;

use bake::{Run, Tile};
use place::Place;
use room::Scene;
use std::io::Write;
use std::time::Instant;
use table::{Key, Row, Stored};

const REFERENCE: &str = include_str!("reference.tsv");
/// Scenes of the quick set, with the coarse atlas only.
const QUICK: [&str; 4] = ["cupboard", "skirting12", "finish10", "sealed10"];

fn every() -> Vec<Scene> {
    vec![
        thin::cupboard(),
        thin::architrave("architrave12", 0.012),
        thin::architrave("architrave18", 0.018),
        thin::panels("panels9", 0.009),
        thin::panels("panels11", 0.011),
        thin::skirting(),
        thin::tiles(),
        layers::finish(),
        layers::sealed(),
        layers::terrace(),
        layers::plain(),
        layers::slabs(),
    ]
}

/// The names in FILTER_SCENES, or those of all scenes.
fn chosen() -> Vec<String> {
    let all: Vec<_> = every().iter().map(|s| s.name.to_string()).collect();
    let text = std::env::var("FILTER_SCENES").unwrap_or_default();
    if text.is_empty() {
        return all;
    }
    let names: Vec<_> = text.split(' ').map(String::from).collect();
    for name in &names {
        assert!(
            all.contains(name),
            "no scene {name}, expected one of {all:?}"
        );
    }
    names
}

fn run(tile: Option<Tile>) -> Run {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    Run { threads, tile }
}

/// The rows of a scene in the order of the baked values.
fn keys(scene: &Scene, size: usize) -> Vec<Key> {
    let key = |place: &Place, group: &str| {
        let [scene, place, group] = [scene.name, &place.name, group].map(String::from);
        (scene, size, place, group)
    };
    let rows = |place| scene.groups.iter().map(move |(group, _)| key(place, group));
    scene.places.iter().flat_map(rows).collect()
}

fn measure(scene: &Scene, run: Run) -> Vec<(Key, Row)> {
    let open = bake::open(scene, run);
    let mut rows = vec![];
    for &size in scene.sizes {
        let values = open.iter().zip(bake::filtered(scene, size, run));
        let pairs = values.map(|(&open, filtered)| Row::new([open, filtered]));
        rows.extend(keys(scene, size).into_iter().zip(pairs));
    }
    rows
}

fn find<'a>(stored: &'a [(Key, Stored)], key: &Key) -> &'a Stored {
    let row = stored.iter().find(|(name, _)| name == key);
    &row.unwrap_or_else(|| panic!("no stored row for {key:?}")).1
}

/// The stored figures come from this platform.
const MEASURED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

/// Print a line. On other platforms it shows even if the test passes.
fn show(line: &str) {
    if MEASURED {
        println!("{line}");
    } else {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{line}").unwrap();
    }
}

/// Print every row with its verdict. No row may be worse on the measured platform.
fn compare(rows: &[(Key, Row)]) {
    let stored = table::parse(REFERENCE);
    let mut count = [0; 3];
    show(&table::heading());
    for (key, row) in rows {
        let old = find(&stored, key);
        show(&table::line(key, row, old));
        count[old.judge(row) as usize] += 1;
    }
    let [better, same, worse] = count;
    show(&format!("{better} better, {same} same, {worse} worse"));
    assert!(worse == 0 || !MEASURED, "{worse} places are worse");
}

#[test]
fn every_place_lies_open_on_one_face() {
    for scene in every() {
        let quads: Vec<_> = scene.solids.iter().flat_map(|s| s.quads()).collect();
        for patch in scene.places.iter().flat_map(|p| p.patches()) {
            map::find(&quads, &patch);
            let [a, _, c, _] = patch.quad(0.0001);
            let covers = |s: &model::Solid| {
                (0..3).all(|k| a[k].min(c[k]) < s.hi[k] && a[k].max(c[k]) > s.lo[k])
            };
            assert!(
                !scene.solids.iter().any(covers),
                "{}: {patch:?}",
                scene.name
            );
        }
    }
}

#[test]
fn stored_rows_match_the_scenes() {
    let stored = table::parse(REFERENCE);
    assert!(table::write(&stored).lines().eq(REFERENCE.lines()));
    let mut names = vec![];
    for scene in every() {
        names.extend(scene.sizes.iter().flat_map(|&size| keys(&scene, size)));
        for (key, row) in stored.iter().filter(|(key, _)| key.0 == scene.name) {
            assert_eq!(row.issue, row.fault(issue(&scene, key)), "{key:?}");
        }
    }
    assert!(stored.iter().map(|(key, _)| key).eq(&names));
}

fn issue(scene: &Scene, key: &Key) -> Option<&'static str> {
    let place = scene.places.iter().find(|place| place.name == key.2);
    place.unwrap().issue(&key.3)
}

/// The light without the filter is the stored one, which saves a bake for each scene.
#[test]
#[cfg_attr(debug_assertions, ignore = "needs an optimized build")]
fn quick_set() {
    let stored = table::parse(REFERENCE);
    let mut rows = vec![];
    for scene in every().iter().filter(|s| QUICK.contains(&s.name)) {
        let size = scene.sizes[0];
        let values = bake::filtered(scene, size, run(None));
        for (key, filtered) in keys(scene, size).into_iter().zip(values) {
            let open = find(&stored, &key).row.open;
            rows.push((key, Row::new([open, filtered])));
        }
    }
    compare(&rows);
}

#[test]
#[ignore = "takes minutes, run scripts/filter-scenes.sh"]
fn full_set() {
    let names = chosen();
    let mut rows = vec![];
    for scene in every().iter().filter(|s| names.contains(&s.name.into())) {
        let start = Instant::now();
        rows.extend(measure(scene, run(None)));
        println!("{}: {:.0} s", scene.name, start.elapsed().as_secs_f32());
    }
    compare(&rows);
}

/// Compare one shaded strip at several texel widths without updating the reference table.
#[test]
#[ignore = "takes minutes, run scripts/filter-scenes.sh --shade"]
fn shaded_strips() {
    let names = chosen();
    let mut count = 0;
    println!("scene map radius open filtered ratio");
    for (scene, strip) in [
        (layers::terrace(), "terrace by the west wall"),
        (layers::finish(), "floor by the west wall"),
        (layers::plain(), "floor by the west wall"),
    ] {
        if !names.iter().any(|name| name == scene.name) {
            continue;
        }
        let sun = scene.groups.iter().position(|(g, _)| *g == "sun").unwrap();
        let place = scene.places.iter().position(|p| p.name == strip).unwrap();
        let patch = scene.places[place].patches();
        assert_eq!(patch.len(), 1);
        let run = run(None);
        let open = bake::open(&scene, run)[place * scene.groups.len() + sun];
        assert!(open > 0. && open.is_finite());
        for size in [256, 512, 1024] {
            for radius in [0.3, 0.15, 0.075] {
                let map = bake::room_at_radius(&scene, size, run, radius);
                let lit = map.mean(&patch[0])[sun];
                assert!(lit.is_finite() && lit >= 0.);
                let row = Row::new([open, lit]);
                let ratio = row.ratio();
                let name = scene.name;
                println!("{name} {size} {radius:.3} {open:.6} {lit:.6} {ratio}");
                count += 1;
            }
        }
    }
    assert!(count > 0);
}

/// Replace the stored rows of the chosen scenes by the figures of the current filter.
#[test]
#[ignore = "changes the stored figures, run scripts/filter-scenes.sh --record"]
fn record() {
    let Ok(path) = std::env::var("FILTER_SCENES_RECORD") else {
        return;
    };
    let names = chosen();
    let mut old = table::parse(REFERENCE);
    let mut new = vec![];
    for scene in every() {
        if names.contains(&scene.name.into()) {
            new.extend(spread(&scene));
            println!("{}", scene.name);
        } else {
            new.extend(old.extract_if(.., |(key, _)| key.0 == scene.name));
        }
    }
    std::fs::write(path, table::write(&new)).unwrap();
}

/// The figures of a scene. The tolerance of a row is the range of its shift over the packed
/// atlas and all tiles.
fn spread(scene: &Scene) -> Vec<(Key, Stored)> {
    let maps = |threads| {
        let run = Run {
            threads,
            tile: None,
        };
        bake::room(scene, scene.sizes[0], run).groups
    };
    let same = maps(1) == maps(3);
    assert!(same, "{} depends on the thread count", scene.name);
    let base = measure(scene, run(None));
    let tiles: Vec<_> = (0..Tile::COUNT)
        .map(|i| measure(scene, run(Some(Tile(i)))))
        .collect();
    let row = |(i, (key, row)): (usize, (Key, Row))| {
        let all = tiles.iter().map(|rows| rows[i].1).chain([row]);
        let shifts: Vec<_> = all.map(|row| row.shift()).collect();
        let stored = Stored::new(row, &shifts, issue(scene, &key));
        (key, stored)
    };
    base.into_iter().enumerate().map(row).collect()
}
