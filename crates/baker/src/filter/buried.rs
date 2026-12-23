// Texels inside another solid receive no light, yet rasterization shows them along
// shared edges. They take the values of the nearest lit texel outside every solid.
use crate::{atlas::Point, trace::World};
use glam::Vec3;
use rayon::prelude::*;

// Count the rays leaving a texel that meet the inside of a face first. A dark room
// shows its front faces, so its texels count none.
fn enclosed(world: &World, q: &Point) -> usize {
    let axis = if q.n.x.abs() > 0.8 { Vec3::Y } else { Vec3::X };
    let x = q.n.cross(axis).normalize();
    let y = q.n.cross(x);
    let faces = &world.scene.faces;
    let origin = q.p + q.n * 0.0005;
    let inside = [Vec3::ZERO, x, -x, y, -y].into_iter().filter(|tilt| {
        let ray = (q.n + tilt).normalize();
        let hit = world.tree.hit(faces, origin, ray, f32::INFINITY, false);
        hit.is_some_and(|hit| faces[hit.id].n.dot(ray) > 0.)
    });
    inside.count()
}

// Prefer the surface the texel belongs to: a handle hides part of a cabinet front.
fn donor(ids: &[usize], points: &[Point], q: &Point) -> usize {
    let mut near = [(f32::INFINITY, usize::MAX); 16];
    super::query(ids, points, 0, q.p, &mut near);
    let coplanar = near.iter().find(|&&(_, j)| {
        j != usize::MAX && points[j].n.dot(q.n) > 0.9 && (points[j].p - q.p).dot(q.n).abs() < 0.02
    });
    coplanar.unwrap_or(&near[0]).1
}

pub fn fill(world: &World, points: &[Point], raw: &[Vec3], values: &mut [Vec3]) {
    let count = world.groups.len();
    let lit = |i: usize| {
        raw[i * count..(i + 1) * count]
            .iter()
            .any(|v| *v != Vec3::ZERO)
    };
    // One enclosed ray is enough for a texel without any light: coincident faces let
    // the other rays escape along the joint.
    let hidden: Vec<bool> = (0..points.len())
        .into_par_iter()
        .map(|i| {
            let least = if lit(i) { 3 } else { 1 };
            points[i].n != Vec3::ZERO && enclosed(world, &points[i]) >= least
        })
        .collect();
    let mut ids: Vec<_> = (0..points.len())
        .filter(|&i| points[i].n != Vec3::ZERO && !hidden[i] && lit(i))
        .collect();
    if ids.is_empty() {
        return;
    }
    super::build(&mut ids, points, 0);
    let donors: Vec<_> = (0..points.len())
        .into_par_iter()
        .filter(|&i| hidden[i])
        .map(|i| (i, donor(&ids, points, &points[i])))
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

    fn run(outward: bool) -> [Vec3; 4] {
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
        // The nearest outside texel is dark, the next faces away, the last is coplanar.
        let points = [(0., 0.), (30., 0.), (0., 40.), (0., 50.)];
        let points = points.map(|(x, y)| Point {
            p: Vec3::new(x, y, 0.),
            n: if y == 40. { Vec3::Y } else { Vec3::X },
            step: 0.01,
            index: 0,
            owner: None,
        });
        let raw = [0., 0., 1., 2.].map(Vec3::splat);
        let mut values = raw;
        fill(&world, &points, &raw, &mut values);
        values
    }

    #[test]
    fn a_texel_inside_a_solid_takes_light_from_its_own_plane() {
        assert_eq!(run(true), [2., 0., 1., 2.].map(Vec3::splat));
    }

    #[test]
    fn a_texel_in_a_dark_room_stays_dark() {
        assert_eq!(run(false), [0., 0., 1., 2.].map(Vec3::splat));
    }
}
