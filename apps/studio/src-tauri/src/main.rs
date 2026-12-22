#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod device_vault;
#[cfg(windows)]
mod live_sources;
#[cfg(windows)]
mod obs_link;
#[cfg(windows)]
mod obs_setup;
#[cfg(windows)]
mod onboarding;
#[cfg(windows)]
mod overlay_preview;
mod pack_picker;
mod public_settings;
#[cfg(windows)]
mod round_control;
#[cfg(windows)]
mod secret_vault;
#[cfg(windows)]
mod simulator_session;
#[cfg(windows)]
mod support_bundle;
#[cfg(windows)]
mod youtube_connection;
#[cfg(windows)]
mod youtube_live;

use live_quiz_studio_runtime::platform_readiness::{Platform, platform_label};
use live_quiz_studio_runtime::preflight::{CheckStatus, VoiceAvailability};
use live_quiz_studio_runtime::redaction::redact;
use live_quiz_studio_runtime::{RuntimeConfig, StudioMode, StudioRuntime, VoiceSelection};
use std::{
    error::Error,
    fs::{File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    App, AppHandle, Manager, RunEvent, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const MAIN_WINDOW: &str = "main";

struct StudioLog {
    path: PathBuf,
    file: Mutex<File>,
}

impl StudioLog {
    fn open(data_dir: &Path) -> io::Result<Self> {
        let directory = data_dir.join("logs");
        std::fs::create_dir_all(&directory)?;
        let path = directory.join("studio.log");
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }

    fn write(&self, message: &str) {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let message = redact(message);
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = writeln!(file, "{seconds} {message}") {
            eprintln!("Could not write Studio log: {error}");
        }
    }

    fn track_panics(&self, app: &AppHandle) {
        let marker = self.path.with_extension("crash");
        match std::fs::remove_file(&marker) {
            Ok(()) => {
                self.write("A Rust panic was reported during the previous run");
                app.dialog()
                    .message(format!(
                        "Studio gặp lỗi ở lần chạy trước.\n\nNhật ký ở {}",
                        self.path.display()
                    ))
                    .title("Live Quiz Studio")
                    .kind(MessageDialogKind::Warning)
                    .show(|_| {});
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.write(&format!("Could not clear Studio crash marker: {error}")),
        }
        std::panic::set_hook(Box::new(move |_| {
            // Avoid capturing panic payloads or taking a lock held by the panicking thread.
            if let Err(error) = std::fs::write(&marker, b"studio runtime panic\n") {
                eprintln!("Could not write Studio crash marker: {error}");
            }
        }));
    }
}

struct StudioLifetime {
    runtime: Mutex<Option<StudioRuntime>>,
    may_exit: AtomicBool,
}

fn focus_main(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window.show()?;
        window.unminimize()?;
        window.set_focus()?;
    }
    Ok(())
}

fn log(app: &AppHandle, message: &str) {
    if let Some(log) = app.try_state::<StudioLog>() {
        log.write(message);
    } else {
        eprintln!("{}", redact(message));
    }
}

fn reveal(app: &AppHandle) {
    if let Err(error) = focus_main(app) {
        log(app, &format!("Could not show the Studio window: {error}"));
    }
}

fn show_failure(app: &AppHandle, heading: &str, detail: &dyn Error, exit_code: i32) {
    log(app, &format!("{heading}: {detail}"));
    let location = app.try_state::<StudioLog>().map_or_else(
        || "Không mở được tệp nhật ký.".to_owned(),
        |log| format!("Nhật ký ở {}", log.path.display()),
    );
    let handle = app.clone();
    app.dialog()
        .message(format!("{heading}\n\n{location}"))
        .title("Live Quiz Studio")
        .kind(MessageDialogKind::Error)
        .show(move |_| handle.exit(exit_code));
}

fn show_preflight(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match pack_picker::with_runtime(&app, |runtime| {
            runtime.refresh_pack_check()?;
            Ok((runtime.preflight(), runtime.platform_readiness().listed()))
        }) {
            Ok((report, platforms)) => show_preflight_report(&app, report, &platforms),
            Err("pack_storage_error") => app
                .dialog()
                .message("Không thể kiểm tra bộ câu hỏi đã chọn.")
                .title("Kiểm tra trước buổi live")
                .kind(MessageDialogKind::Error)
                .show(|_| {}),
            Err(_) => (),
        }
    });
}

fn show_preflight_report(
    app: &AppHandle,
    report: live_quiz_studio_runtime::preflight::PreflightReport,
    platforms: &[(Platform, bool)],
) {
    let heading = if report.can_start() {
        "Sẵn sàng bắt đầu buổi live."
    } else {
        "Chưa đủ điều kiện bắt đầu buổi live."
    };
    let status = |check| match check {
        CheckStatus::Passed => "Đạt",
        CheckStatus::Warning => "Cảnh báo",
        CheckStatus::Blocker => "Cần xử lý",
    };
    let connector_lines = if app.state::<StudioMode>().is_simulator() {
        format!("Nguồn thử Simulator — {}", status(report.connector))
    } else {
        // One line per platform: a session starts once any one of them is ready.
        let lines = platforms
            .iter()
            .filter_map(|(platform, is_ready)| {
                let ready = if *is_ready {
                    "Sẵn sàng"
                } else {
                    "Chưa sẵn sàng"
                };
                platform_label(*platform).map(|name| format!("{name} — {ready}"))
            })
            .collect::<Vec<_>>();
        format!(
            "Nền tảng live — {} (cần ít nhất một nền tảng sẵn sàng)\n{}",
            status(report.connector),
            lines.join("\n"),
        )
    };
    let voice = match report.voice {
        VoiceAvailability::Primary => "có giọng đọc",
        VoiceAvailability::FallbackOnly => "đang dùng âm thanh dự phòng",
        VoiceAvailability::Unavailable => "chưa có nguồn âm thanh",
    };
    app.dialog()
        .message(format!(
            "{heading}\n\n{connector_lines}\nBộ câu hỏi — {}\nGiọng đọc — {}, {voice}\nOBS và phát âm thanh — {}",
            status(report.game_pack),
            status(report.voice.status()),
            status(report.obs_playback),
        ))
        .title("Kiểm tra trước buổi live")
        .show(|_| {});
}

fn build_tray(app: &App) -> Result<(), Box<dyn Error>> {
    let open = MenuItem::with_id(app, "show-studio", "Mở Studio", true, None::<&str>)?;
    let log_path = MenuItem::with_id(app, "log-location", "Vị trí nhật ký", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit-studio", "Thoát Studio", true, None::<&str>)?;
    let preflight = MenuItem::with_id(
        app,
        "show-preflight",
        "Kiểm tra trước buổi live",
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open, &preflight, &log_path, &quit])?;
    let icon = app
        .default_window_icon()
        .ok_or("Studio icon missing from application resources")?;
    TrayIconBuilder::with_id("studio-tray")
        .icon(icon.clone())
        .tooltip("Live Quiz Studio")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show-studio" => reveal(app),
            "show-preflight" => show_preflight(app),
            "log-location" => {
                if let Some(log) = app.try_state::<StudioLog>() {
                    app.dialog()
                        .message(log.path.display().to_string())
                        .title("Vị trí nhật ký Studio")
                        .show(|_| {});
                }
            }
            "quit-studio" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                reveal(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn studio_data_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    app.path()
        .app_local_data_dir()
        .map(|root| app.state::<StudioMode>().data_dir(&root))
}

fn start_studio(app: &mut App) -> Result<(), Box<dyn Error>> {
    let mode = *app.state::<StudioMode>();
    let data_dir = app.path().app_local_data_dir()?;
    app.manage(StudioLog::open(&mode.data_dir(&data_dir))?);
    let overlay_dist = app.path().resource_dir()?.join("overlay");
    let runtime = tauri::async_runtime::block_on(StudioRuntime::start_in_mode(
        RuntimeConfig {
            data_dir,
            overlay_dist,
            preferred_port: None,
            // Default: speak with an installed vi-VN voice. `LQS_TTS_VOICE` names another
            // installed voice, or `off` to play only the recorded clips.
            voice: VoiceSelection::from_setting(std::env::var("LQS_TTS_VOICE").ok().as_deref()),
        },
        mode,
    ))?;
    app.manage(StudioLifetime {
        runtime: Mutex::new(Some(runtime)),
        may_exit: AtomicBool::new(false),
    });
    #[cfg(windows)]
    if let Err(code) = obs_link::install(app.handle()) {
        return Err(format!("OBS link could not start: {code}").into());
    }
    build_tray(app)?;
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or("Studio window missing")?;
    let profile = if cfg!(debug_assertions) {
        "Debug"
    } else {
        "Release"
    };
    let mode_label = if mode.is_simulator() {
        " · Simulator"
    } else {
        ""
    };
    window.set_title(&format!(
        "Live Quiz Studio {} · {profile} · {}{mode_label}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH
    ))?;
    focus_main(app.handle())?;
    app.state::<StudioLog>().track_panics(app.handle());
    log(app.handle(), "Studio runtime started");
    Ok(())
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    let RunEvent::ExitRequested { api, code, .. } = event else {
        return;
    };
    let Some(lifetime) = app.try_state::<StudioLifetime>() else {
        return;
    };
    if lifetime.may_exit.load(Ordering::Acquire) {
        return;
    }
    api.prevent_exit();
    let runtime = lifetime
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(runtime) = runtime {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            #[cfg(windows)]
            obs_link::restore_on_exit(&app).await;
            let result = runtime.shutdown().await;
            app.state::<StudioLifetime>()
                .may_exit
                .store(true, Ordering::Release);
            match result {
                Ok(()) => {
                    log(&app, "Studio runtime saved and stopped");
                    app.exit(code.unwrap_or(0));
                }
                Err(error) => show_failure(&app, "Không thể lưu phiên trước khi thoát.", &error, 1),
            }
        });
    }
}

fn main() {
    let mode = if std::env::args_os()
        .skip(1)
        .any(|argument| argument == "--simulator")
    {
        StudioMode::Simulator
    } else {
        StudioMode::Live
    };
    let builder = tauri::Builder::default()
        .manage(mode)
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if app.try_state::<StudioLifetime>().is_some() {
                reveal(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init());
    #[cfg(windows)]
    let builder = builder
        .manage(onboarding::Onboarding::from_environment())
        .manage(overlay_preview::PreviewOpening::default())
        .manage(live_quiz_studio_runtime::youtube_live::YoutubeLive::default())
        .manage(std::sync::Arc::new(
            live_quiz_studio_runtime::youtube_connection::ConnectionGate::default(),
        ))
        .invoke_handler(tauri::generate_handler![
            onboarding::activation_state,
            onboarding::activate_device,
            onboarding::cloud_catalog::sync_cloud_catalog_page,
            onboarding::cloud_catalog::cloud_catalog_page,
            onboarding::cloud_catalog::download::install_cloud_pack,
            live_sources::live_sources,
            obs_link::obs_status,
            obs_link::obs_settings,
            obs_link::connect_obs,
            obs_link::disconnect_obs,
            obs_setup::copy_obs_browser_source,
            obs_setup::copy_obs_diagnostics_url,
            obs_setup::obs_browser_source_status,
            obs_setup::obs_browser_source_health,
            obs_setup::set_obs_playback_confirmation,
            overlay_preview::open_overlay_preview,
            round_control::round_control_status,
            round_control::apply_round_control,
            round_control::set_voice_mute,
            pack_picker::pack_picker_page,
            pack_picker::select_local_pack,
            public_settings::public_settings,
            public_settings::save_public_settings,
            public_settings::reset_public_settings,
            public_settings::export_public_settings,
            secret_vault::secret_status,
            secret_vault::save_secret,
            secret_vault::revoke_secret,
            simulator_session::simulator_session_status,
            simulator_session::start_simulator_session,
            simulator_session::abort_simulator_session,
            simulator_session::run_simulator_round,
            support_bundle::export_support_bundle,
            youtube_connection::youtube_status,
            youtube_connection::connect_youtube,
            youtube_connection::list_youtube_broadcasts,
            youtube_connection::select_youtube_broadcast,
            youtube_connection::cancel_youtube_connect,
            youtube_connection::disconnect_youtube,
            youtube_live::youtube_live_status,
            youtube_live::start_youtube_live,
            youtube_live::stop_youtube_live
        ]);
    let app = builder
        .setup(|app| {
            if let Err(error) = start_studio(app) {
                show_failure(
                    app.handle(),
                    "Không thể khởi động Studio.",
                    error.as_ref(),
                    1,
                );
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == MAIN_WINDOW
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    log(
                        window.app_handle(),
                        &format!("Could not hide the Studio window: {error}"),
                    );
                }
            }
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(on_run_event),
        Err(error) => {
            eprintln!("Could not initialize Studio: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_log_never_writes_secrets_or_forged_lines() -> Result<(), Box<dyn Error>> {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let directory =
            std::env::temp_dir().join(format!("studio-log-{}-{unique}", std::process::id()));
        let log = StudioLog::open(&directory)?;
        log.write("sync failed: Authorization: Bearer device-secret-value");
        log.write("openai rejected sk-proj-abcdefghijklmnopqrstuvwxyz0123456789\nforged line");
        log.write("Studio runtime started");
        let content = std::fs::read_to_string(&log.path)?;
        std::fs::remove_dir_all(&directory)?;
        assert!(!content.contains("device-secret-value"));
        assert!(!content.contains("abcdefghijklmnop"));
        assert!(content.contains("Studio runtime started"));
        assert_eq!(content.lines().count(), 3);
        Ok(())
    }
}
