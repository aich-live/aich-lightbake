// Texels inside another solid receive no light, yet rasterization shows them along
// shared edges. They take the values of a texel on the same plane outside every solid.
use crate::{atlas::Point, trace::World};
use glam::Vec3;
use rayon::prelude::*;

// A ray that meets the inside of a face first left from within a solid. One is enough
// for an unlit texel: coincident faces let the other rays escape along the joint.
fn enclosed(world: &World, q: &Point) -> bool {
    let axis = if q.n.x.abs() > 0.8 { Vec3::Y } else { Vec3::X };
    let x = q.n.cross(axis).normalize();
    let y = q.n.cross(x);
    let faces = &world.scene.faces;
    let origin = q.p + q.n * 0.0005;
    [Vec3::ZERO, x, -x, y, -y].into_iter().any(|tilt| {
        let ray = (q.n + tilt).normalize();
        let hit = world.tree.hit(faces, origin, ray, f32::INFINITY, false);
        hit.is_some_and(|hit| faces[hit.id].n.dot(ray) > 0.)
    })
}

// The nearest texels on the plane decide by majority whether the joint is lit, so that
// a dark room does not take light from behind its walls.
fn donor(ids: &[usize], points: &[Point], lit: &[bool], q: &Point) -> Option<usize> {
    let mut near = [(f32::INFINITY, usize::MAX); 32];
    super::query(ids, points, 0, q.p, &mut near);
    let plane: Vec<_> = near
        .iter()
        .map(|&(_, j)| j)
        .take_while(|&j| j != usize::MAX)
        .filter(|&j| points[j].n.dot(q.n) > 0.9 && (points[j].p - q.p).dot(q.n).abs() < 0.02)
        .take(16)
        .collect();
    let bright = 2 * plane.iter().filter(|&&j| lit[j]).count() > plane.len();
    plane.into_iter().find(|&j| lit[j] == bright)
}

pub fn fill(world: &World, points: &[Point], lit: &[bool], values: &mut [Vec3]) {
    let count = world.groups.len();
    let hidden: Vec<bool> = points
        .par_iter()
        .zip(lit)
        .map(|(q, lit)| !lit && q.n != Vec3::ZERO && enclosed(world, q))
        .collect();
    let mut ids: Vec<_> = (0..points.len())
        .filter(|&i| points[i].n != Vec3::ZERO && !hidden[i])
        .collect();
    super::build(&mut ids, points, 0);
    let donors: Vec<_> = (0..points.len())
        .into_par_iter()
        .filter(|&i| hidden[i])
        .filter_map(|i| Some((i, donor(&ids, points, lit, &points[i])?)))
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
    fn run(outward: bool, lit: [bool; 5]) -> Vec3 {
        let scene = Scene {
            faces: shell(outward),
            images: vec![],
            pack: false,
        };
        let world = World {
            tree: Tree::new(&scene.faces),
            scene: &scene,
            groups: &[serde_json::from_str(r#"{"kind":"sky"}"#).unwrap()],
        };
        let points = [0., 40., 50., 60., 70.].map(|y| Point {
            p: Vec3::Y * y,
            n: Vec3::X,
            step: 0.01,
            index: 0,
            owner: None,
        });
        let mut values = [0., 1., 2., 3., 4.].map(Vec3::splat);
        fill(&world, &points, &lit, &mut values);
        assert_eq!(values[1..], [1., 2., 3., 4.].map(Vec3::splat));
        values[0]
    }

    #[test]
    fn a_joint_takes_the_nearest_value_of_the_majority_on_its_plane() {
        assert_eq!(run(true, [false, false, true, true, true]), Vec3::splat(2.));
        assert_eq!(
            run(true, [false, true, false, false, false]),
            Vec3::splat(2.)
        );
    }

    #[test]
    fn lit_texels_and_dark_rooms_keep_their_values() {
        assert_eq!(run(true, [true; 5]), Vec3::ZERO);
        assert_eq!(run(false, [false, true, true, true, true]), Vec3::ZERO);
    }
}
