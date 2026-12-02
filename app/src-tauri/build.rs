fn main() {
    // `generate_context!` embeds the frontend build and fails when the directory is missing, so a
    // fresh checkout (or CI) that has not built the UI yet still compiles.
    std::fs::create_dir_all("../../ui/dist").expect("create ui/dist");
    // tauri-build requires the sidecar file for the target to exist. Debug builds and CI get an empty
    // placeholder; a release build must come after scripts/build-helper.sh, so it fails instead.
    let triple = std::env::var("TARGET").expect("TARGET");
    let helper = std::path::PathBuf::from(format!("binaries/reminders-helper-{triple}"));
    // CI also runs `cargo check --release` without a Swift toolchain, so it gets the placeholder too.
    let lenient =
        std::env::var_os("CI").is_some() || std::env::var("PROFILE").is_ok_and(|p| p != "release");
    if lenient {
        if !helper.exists() {
            std::fs::create_dir_all("binaries").expect("create binaries");
            std::fs::write(&helper, []).expect("write helper placeholder");
        }
    } else {
        // The placeholder is empty, so a leftover one must not be bundled into a release.
        let size = std::fs::metadata(&helper).map_or(0, |m| m.len());
        assert!(
            size > 0,
            "{} is missing or empty: run scripts/build-helper.sh before a release build",
            helper.display()
        );
    }
    tauri_build::build();
}
