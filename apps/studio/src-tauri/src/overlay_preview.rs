use crate::StudioLifetime;
use std::sync::{Mutex, PoisonError};
use tauri::{
    AppHandle, Manager, State, Theme, Url, WebviewUrl, WebviewWindowBuilder,
    webview::{Color, NewWindowResponse},
};

const PREVIEW_WINDOW: &str = "overlay-preview";
/// Stands in for the video: the Overlay page is transparent and its dark tiles need to stand out.
const STAGE_COLOR: Color = Color(0x33, 0x42, 0x5c, 0xff);

#[derive(Default)]
pub(crate) struct PreviewOpening(Mutex<()>);

#[tauri::command]
pub(crate) async fn open_overlay_preview(
    app: AppHandle,
    opening: State<'_, PreviewOpening>,
) -> Result<(), &'static str> {
    let _opening = opening.0.try_lock().map_err(|_| "preview_opening")?;
    if let Some(window) = app.get_webview_window(PREVIEW_WINDOW) {
        window.unminimize().map_err(|_| "preview_unavailable")?;
        return window.set_focus().map_err(|_| "preview_unavailable");
    }
    let url = preview_url(&app)?;
    let origin = url.origin().ascii_serialization();
    WebviewWindowBuilder::new(&app, PREVIEW_WINDOW, WebviewUrl::External(url))
        .title("Xem trước Overlay")
        .inner_size(396.0, 704.0)
        .min_inner_size(216.0, 384.0)
        .theme(Some(Theme::Dark))
        .background_color(STAGE_COLOR)
        .incognito(true)
        .devtools(false)
        .on_navigation(move |target| permits_navigation(target, &origin))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
        .map_err(|_| "preview_unavailable")?;
    Ok(())
}

fn permits_navigation(target: &Url, origin: &str) -> bool {
    target.origin().ascii_serialization() == origin
        && target.path() == "/overlay/"
        && target.query().is_none()
        && target.username().is_empty()
        && target.password().is_none()
}

fn preview_url(app: &AppHandle) -> Result<Url, &'static str> {
    let lifetime = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let mut runtime = lifetime
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let url = runtime
        .as_mut()
        .ok_or("runtime_unavailable")?
        .overlay_preview_url()
        .map_err(|_| "preview_unavailable")?;
    Url::parse(url.expose()).map_err(|_| "preview_unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_preview_reload_and_denies_navigation_outside_the_preview_route()
    -> Result<(), Box<dyn std::error::Error>> {
        let preview = Url::parse("http://127.0.0.1:17860/overlay/#preview=test")?;
        let origin = preview.origin().ascii_serialization();
        assert!(permits_navigation(&preview, &origin));
        for destination in [
            "http://127.0.0.1:17861/overlay/",
            "http://127.0.0.1:17860/control/commands",
            "http://127.0.0.1:17860/overlay/?client=obs",
            "http://user@127.0.0.1:17860/overlay/",
            "https://example.test/overlay/",
        ] {
            assert!(!permits_navigation(&Url::parse(destination)?, &origin));
        }
        Ok(())
    }
}
