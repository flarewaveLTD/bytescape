//! The one window.

use bytescape_core::model::Theme;
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

/// Opens it as `tauri.conf.json` says. No theme: as the system looks.
pub fn open(handle: &AppHandle, theme: Option<Theme>) -> tauri::Result<()> {
    for config in &handle.config().app.windows {
        let window = WebviewWindowBuilder::from_config(handle, config)?
            .theme(theme.map(frame))
            .initialization_script(tell_page(theme));
        #[cfg(windows)]
        let window = behind_splash(
            window,
            (config.width, config.height),
            theme.map_or_else(prefers_dark, |theme| theme == Theme::Dark),
        );
        window.build()?;
    }
    Ok(())
}

/// The page keeps the theme too, to have it at once. Said again before it looks, so
/// that the two cannot differ. The name is that of `THEME_KEY` in `theme.ts`.
fn tell_page(theme: Option<Theme>) -> &'static str {
    match theme {
        Some(Theme::Light) => r#"localStorage.setItem("diskviz.theme", "light")"#,
        Some(Theme::Dark) => r#"localStorage.setItem("diskviz.theme", "dark")"#,
        None => r#"localStorage.removeItem("diskviz.theme")"#,
    }
}

/// The same, for the title bar.
pub fn frame(theme: Theme) -> tauri::Theme {
    match theme {
        Theme::Light => tauri::Theme::Light,
        Theme::Dark => tauri::Theme::Dark,
    }
}

pub fn show(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Keeps the window hidden until it has something to show, and grey shapes in its
/// place until then.
#[cfg(windows)]
fn behind_splash<'a, M: Manager<tauri::Wry>>(
    window: WebviewWindowBuilder<'a, tauri::Wry, M>,
    size: (f64, f64),
    dark: bool,
) -> WebviewWindowBuilder<'a, tauri::Wry, M> {
    use tauri::{PhysicalPosition, PhysicalSize, webview::PageLoadEvent};

    let Some(splash) = crate::splash::Splash::show(size, dark) else { return window };
    let splash = std::sync::Mutex::new(Some(splash));
    let grey = if dark { (42, 42, 45) } else { (230, 231, 235) };
    window.visible(false).background_color(grey.into()).on_page_load(move |window, page| {
        if page.event() != PageLoadEvent::Finished {
            return;
        }
        let Some(splash) = splash.lock().expect("nothing panics while holding this").take() else { return };
        let place = splash.place();
        let _ = window.set_position(PhysicalPosition::<i32>::from(place.position));
        let _ = window.set_size(PhysicalSize::<u32>::from(place.inner_size));
        if place.is_maximized {
            let _ = window.maximize();
        }
        let _ = window.show();
        let _ = window.set_focus();
        splash.close();
    })
}

/// What the user chose in the Windows settings, under Colors.
#[cfg(windows)]
fn prefers_dark() -> bool {
    use windows_sys::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        w,
    };

    let mut uses_light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // Leaves the value alone if there is no such setting.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut uses_light).cast(),
            &raw mut size,
        )
    };
    uses_light == 0
}
