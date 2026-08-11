#[test]
fn core_version_matches_package() {
    assert_eq!(pappus_core::version(), "0.1.0");
}
