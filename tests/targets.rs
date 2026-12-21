//! The core the crates are built against is the core `targets.toml` proves the plugin against.

#[test]
fn every_core_crate_is_pinned_at_the_core_targets_toml_names() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        lemonfiber_adapter_build::core_pinned_as_targets_names(root),
        Ok(())
    );
}
