// Probe geometry has atlas ownership but no ray intersections.
// Check quad boundaries independently of the atlas layout.
use super::*;

#[test]
fn probe_pairs_are_absent_from_the_ray_tree() {
    let node = serde_json::json!({"extras":{"lightbakeRole":"probe"}});
    assert!(role(&Value::Null, &node, (0, 0)).unwrap() == Some(Role::Probe));
    let mut faces = [0., 1., 2., 3.].map(crate::tests::wall);
    assert!(mark_probes(&mut faces[..1], 0).is_err());
    mark_probes(&mut faces, 0).unwrap();
    assert_eq!(
        faces.each_ref().map(|t| t.probe),
        [Some(0), Some(0), Some(2), Some(2)]
    );
    let tree = crate::bvh::Tree::new(&faces);
    assert!(tree.hit(&faces, -Vec3::X, Vec3::X, 6., false).is_none());
}

#[test]
fn quad_means_keep_groups_and_pairs_separate() {
    let mut scene = Scene {
        faces: (0..4).map(|_| crate::tests::wall(0.)).collect(),
        images: vec![],
        pack: false,
    };
    mark_probes(&mut scene.faces, 0).unwrap();
    let world = crate::World {
        tree: crate::bvh::Tree::new(&scene.faces),
        scene: &scene,
        groups: &serde_json::from_str::<Vec<crate::Group>>(r#"[{"kind":"sky"},{"kind":"sky"}]"#)
            .unwrap(),
    };
    let points = [0, 1, 1, 2, 3].map(|id| crate::atlas::Point {
        p: Vec3::ZERO,
        n: Vec3::Y,
        step: 0.1,
        index: id,
        owner: Some((id, 8)),
    });
    let raw = [1., 9., 3., 6., 5., 0., 2., 1., 4., 7.].map(Vec3::splat);
    let mut out = Vec::new();
    crate::append_probes(&mut out, &raw, &points, &world);
    assert_eq!(
        out,
        [3., 5., 3., 5., 3., 5., 3., 4., 3., 4.].map(Vec3::splat)
    );
}
