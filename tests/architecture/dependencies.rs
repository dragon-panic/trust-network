//! Keep transitive dependency rules in the default workspace test run.
#[test]
fn package_boundaries() {
    let status = std::process::Command::new("python3")
        .arg("architecture/check.py")
        .status()
        .expect("run Cargo metadata checks");
    assert!(status.success(), "a workspace dependency rule failed");
}
