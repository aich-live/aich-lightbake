// Texels inside another solid receive no light, yet rasterization shows them along
// shared edges. They take the values of a texel on the same plane outside every solid.
use crate::{atlas::Point, trace::World};
use glam::Vec3;
use rayon::prelude::*;

// Directions off the axes of typical models, so that lines rarely run along an edge.
const LINES: [Vec3; 5] = [
    Vec3::new(1., 0.13, 0.37),
    Vec3::new(-0.41, 0.17, 1.),
    Vec3::new(0.73, -0.11, -0.79),
    Vec3::new(0.5, 1., 0.3),
    Vec3::new(-0.3, 1., -0.62),
];

// A point lies within a solid if most lines leave one at both ends. Single sheets
// such as curtains cannot satisfy that.
fn enclosed(world: &World, origin: Vec3) -> bool {
    let depth = |ray| world.tree.depth(&world.scene.faces, origin, ray);
    let votes = LINES.iter().filter(|&&r| depth(r) > 0 && depth(-r) > 0);
    votes.count() > LINES.len() / 2
}

// Coincident faces can hide a solid from the count. For a texel without light one ray
// that reaches the inside of a face first is enough.
fn behind(world: &World, q: &Point, origin: Vec3) -> bool {
    let axis = if q.n.x.abs() > 0.8 { Vec3::Y } else { Vec3::X };
    let x = q.n.cross(axis).normalize();
    let y = q.n.cross(x);
    let faces = &world.scene.faces;
    [Vec3::ZERO, x, -x, y, -y].into_iter().any(|tilt| {
        let ray = (q.n + tilt).normalize();
        let hit = world.tree.hit(faces, origin, ray, f32::INFINITY, false);
        hit.is_some_and(|hit| faces[hit.id].n.dot(ray) > 0.)
    })
}

// An isolated back face can also belong to a sheet in an unlit room. For this weaker
// signal, fill only nearby edge cells. A confirmed solid keeps its original search.
fn reach(world: &World, q: &Point, lit: bool) -> Option<f32> {
    if q.n == Vec3::ZERO {
        return None;
    }
    let origin = q.p + q.n * 0.0005;
    if enclosed(world, origin) {
        return Some(f32::INFINITY);
    }
    (!lit && behind(world, q, origin)).then_some(3. * q.step)
}

// Prefer the same plane. The side of a panel that touches the next one has no such texel
// and shows through hairline gaps, so it takes the nearest one of any face.
fn donor(ids: &[usize], points: &[Point], q: &Point, radius: f32) -> Option<usize> {
    let mut near = [(radius * radius, usize::MAX); 32];
    super::query(ids, points, 0, q.p, &mut near);
    let mut near = near
        .into_iter()
        .map(|(_, j)| j)
        .take_while(|&j| j != usize::MAX);
    let coplanar =
        |j: &usize| points[*j].n.dot(q.n) > 0.9 && (points[*j].p - q.p).dot(q.n).abs() < 0.02;
    near.clone().find(coplanar).or_else(|| near.next())
}

pub fn fill(world: &World, points: &[Point], lit: &[bool], values: &mut [Vec3]) {
    let count = world.groups.len();
    let radii: Vec<_> = points
        .par_iter()
        .zip(lit)
        .map(|(q, &lit)| reach(world, q, lit))
        .collect();
    let mut ids: Vec<_> = (0..points.len())
        .filter(|&i| points[i].n != Vec3::ZERO && radii[i].is_none())
        .collect();
    super::build(&mut ids, points, 0);
    let donors: Vec<_> = (0..points.len())
        .into_par_iter()
        .filter_map(|i| Some((i, donor(&ids, points, &points[i], radii[i]?)?)))
        .collect();
    // A donor is never hidden, so the order of the copies does not matter.
    for (i, j) in donors {
        values.copy_within(j * count..(j + 1) * count, i * count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bvh::Tree, scene::Scene, scene::Triangle, tests::wall};

    // Six large triangles around the origin; `outward` faces enclose a solid.
    fn shell(outward: bool) -> Vec<Triangle> {
        let mut faces = vec![];
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for side in [axis, -axis] {
                let u = side.any_orthonormal_vector();
                let v = side.cross(u);
                let mut face = wall(0.);
                face.p = [u * 9. - v * 9., v * 18., -u * 9. - v * 9.].map(|p| p + side);
                face.n = if outward { side } else { -side };
                faces.push(face);
            }
        }
        faces
    }

    // The first texel lies in the shell, the others outside it on the same plane.
    fn run(faces: Vec<Triangle>, lit: bool) -> Vec3 {
        run_facing(faces, lit, Vec3::X)
    }

    fn run_facing(faces: Vec<Triangle>, lit: bool, nearest: Vec3) -> Vec3 {
        let scene = Scene {
            faces,
            images: vec![],
            pack: false,
        };
        let world = World {
            tree: Tree::new(&scene.faces),
            scene: &scene,
            groups: &[serde_json::from_str(r#"{"kind":"sky"}"#).unwrap()],
        };
        let points = [(0., Vec3::X), (40., nearest), (50., nearest)].map(|(y, n)| Point {
            p: Vec3::Y * y,
            n,
            step: 0.01,
            index: 0,
            owner: None,
        });
        let mut values = [0., 1., 2.].map(Vec3::splat);
        fill(&world, &points, &[lit, false, true], &mut values);
        assert_eq!(values[1..], [1., 2.].map(Vec3::splat));
        values[0]
    }

    #[test]
    fn a_texel_in_a_solid_takes_the_nearest_value_outside() {
        assert_eq!(run(shell(true), false), Vec3::ONE);
        assert_eq!(run(shell(true), true), Vec3::ONE);
    }

    #[test]
    fn a_panel_side_without_its_own_plane_takes_the_nearest_face() {
        assert_eq!(run_facing(shell(true), false, Vec3::Z), Vec3::ONE);
    }

    #[test]
    fn a_smaller_solid_ahead_does_not_hide_the_one_around() {
        let mut faces = shell(true);
        for mut face in shell(true) {
            face.p = face.p.map(|p| p * 0.05 + Vec3::X * 0.7);
            faces.push(face);
        }
        assert_eq!(run(faces, true), Vec3::ONE);
    }

    #[test]
    fn a_distant_plane_cannot_displace_a_nearby_edge_in_a_bounded_search() {
        let points = [(0., Vec3::X), (0.02, Vec3::Z), (0.04, Vec3::X)].map(|(y, n)| Point {
            p: Vec3::Y * y,
            n,
            step: 0.01,
            index: 0,
            owner: None,
        });
        let mut ids = [1, 2];
        super::super::build(&mut ids, &points, 0);
        let q = &points[0];
        assert_eq!(donor(&ids, &points, q, q.step), None);
        assert_eq!(donor(&ids, &points, q, 3. * q.step), Some(1));
        assert_eq!(donor(&ids, &points, q, f32::INFINITY), Some(2));
    }

    #[test]
    fn rooms_and_single_sheets_hide_nothing() {
        assert_eq!(run(shell(false), true), Vec3::ZERO);
        assert_eq!(run(shell(false), false), Vec3::ZERO);
        assert_eq!(run(vec![wall(0.5)], true), Vec3::ZERO);
    }
}
