//! The release and digest of the image the adapter fronts, read from `plugin.toml`, the
//! one place they are pinned.

fn main() -> Result<(), String> {
    println!(
        "cargo:rerun-if-changed={}",
        lemonfiber_adapter_build::MANIFEST
    );
    lemonfiber_adapter_build::fronted()
}
