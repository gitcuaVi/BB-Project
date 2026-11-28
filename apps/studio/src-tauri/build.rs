fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "activation_state",
        "activate_device",
        "sync_cloud_catalog_page",
        "cloud_catalog_page",
        "install_cloud_pack",
        "copy_obs_browser_source",
        "copy_obs_diagnostics_url",
        "obs_browser_source_status",
        "set_obs_playback_confirmation",
        "pack_picker_page",
        "select_local_pack",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
    {
        eprintln!("Unable to build Studio capabilities: {error}");
        std::process::exit(1);
    }
}
