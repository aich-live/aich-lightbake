// Exercise the executable probe used before baking.
// Match the installed crate version exactly.
#[test]
fn version_probe() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_lightbake-native"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        concat!("lightbake-native ", env!("CARGO_PKG_VERSION"))
    );
}
