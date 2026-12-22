//! Saves the support bundle where the person chooses (08.06). Nothing is uploaded.

use crate::{StudioLifetime, StudioLog, log, obs_link::SharedObsLink};
use live_quiz_studio_runtime::{
    StudioMode,
    support_bundle::{HostFacts, SupportBundle},
    youtube_live::YoutubeLive,
};
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

const BUNDLE_FILE_NAME: &str = "live-quiz-studio-support.json";
const EXPORT_FAILED: &str = "support_bundle_failed";

fn os_version() -> String {
    let version = windows_version::OsVersion::current();
    format!(
        "{}.{}.{}.{}",
        version.major,
        version.minor,
        version.build,
        windows_version::revision()
    )
}

fn host_facts(app: &AppHandle) -> HostFacts {
    HostFacts {
        app_version: env!("CARGO_PKG_VERSION"),
        is_debug_build: cfg!(debug_assertions),
        os_version: os_version(),
        mode: *app.state::<StudioMode>(),
        obs: app.try_state::<SharedObsLink>().map(|link| link.status()),
        youtube: app.try_state::<YoutubeLive>().map(|live| live.status()),
        log_path: app.try_state::<StudioLog>().map(|log| log.path.clone()),
    }
}

/// Returns `false` when the person closes the save dialog.
#[tauri::command]
pub(crate) async fn export_support_bundle(app: AppHandle) -> Result<bool, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(target) = app
            .dialog()
            .file()
            .set_title("Xuất gói hỗ trợ")
            .set_file_name(BUNDLE_FILE_NAME)
            .add_filter("JSON", &["json"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = target.into_path().map_err(|_| EXPORT_FAILED)?;
        let facts = {
            let lifetime = app
                .try_state::<StudioLifetime>()
                .ok_or("runtime_unavailable")?;
            let runtime = lifetime
                .runtime
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            runtime
                .as_ref()
                .ok_or("runtime_unavailable")?
                .support_facts()
        };
        let bundle = SupportBundle::collect(facts, host_facts(&app));
        for (code, cause) in bundle.missing() {
            log(
                &app,
                &format!("Support bundle is incomplete: {code}: {cause}"),
            );
        }
        bundle.write_to(&path).map_err(|error| {
            log(&app, &format!("Could not export support bundle: {error}"));
            EXPORT_FAILED
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| EXPORT_FAILED)?
}

#[cfg(test)]
mod tests {
    use super::os_version;

    #[test]
    fn os_version_has_four_numeric_parts() {
        let version = os_version();
        let parts: Vec<_> = version.split('.').map(str::parse::<u32>).collect();
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(Result::is_ok), "{version}");
    }
}
