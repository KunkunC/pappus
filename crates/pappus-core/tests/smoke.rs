#[test]
fn core_version_matches_package() {
    assert_eq!(pappus_core::version(), env!("CARGO_PKG_VERSION"));
}
