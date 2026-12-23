// Check final encoded pixels and margin extent through the job interface.
// A buried centre can borrow a lit neighbour even through a wall.
use super::*;

fn filtered(glb: &[u8], threads: usize) -> Vec<Vec<u8>> {
    configured(glb, threads, 0, Some(false), |job| {
        job["worldFilter"] = json!({"radius":0.3});
        job["samples"] = json!(16);
    })
    .unwrap()
}

#[test]
fn fills_buried_centres_and_grows_eight_texels() {
    let glb = buried_patch(0.51);
    let maps = filtered(&glb, 1);
    assert_eq!(maps, filtered(&glb, 6));
    assert!(pixel(&maps[2], 19, 1) > 0.3);
    let clear = filtered(&input(&model("pass-through")), 2);
    assert!(pixel(&clear[2], 8, 0) > 0.3);
    assert_eq!(pixel(&clear[2], 7, 0), 0.);
}

#[test]
fn malformed_filter_is_rejected() {
    for (settings, reason) in [
        (json!({"radius":0.3,"sigma":1}), "sigma"),
        (json!({"radius":0}), "radius"),
        (json!({"radius":-1}), "radius"),
    ] {
        let error = configured(&input(&model("pass-through")), 1, 0, None, |job| {
            job["worldFilter"] = settings;
        })
        .unwrap_err();
        assert!(error.to_string().contains(reason));
    }
}
