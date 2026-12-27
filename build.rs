use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    // Manifest: DPI per-monitor + dukungan Windows 10/11 (wajib untuk layered child window).
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest(new_manifest("Xenora")).expect("gagal menanam manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
