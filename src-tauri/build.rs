fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "bio_available", "bio_accounts", "bio_stage", "bio_pending", "bio_discard", "bio_commit", "bio_unlock", "bio_forget",
    ])))
    .expect("failed to run tauri-build");
}
