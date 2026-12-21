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
        "open_overlay_preview",
        "round_control_status",
        "apply_round_control",
        "set_voice_mute",
        "pack_picker_page",
        "select_local_pack",
        "public_settings",
        "save_public_settings",
        "reset_public_settings",
        "export_public_settings",
        "secret_status",
        "save_secret",
        "revoke_secret",
        "simulator_session_status",
        "start_simulator_session",
        "abort_simulator_session",
        "run_simulator_round",
        "youtube_status",
        "connect_youtube",
        "list_youtube_broadcasts",
        "select_youtube_broadcast",
        "cancel_youtube_connect",
        "disconnect_youtube",
        "youtube_live_status",
        "start_youtube_live",
        "stop_youtube_live",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
    {
        eprintln!("Unable to build Studio capabilities: {error}");
        std::process::exit(1);
    }
}
