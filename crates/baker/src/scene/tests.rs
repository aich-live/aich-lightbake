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
