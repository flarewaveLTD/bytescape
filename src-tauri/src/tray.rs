//! The icon next to the clock.

use tauri::{
    AppHandle,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::window;

const SHOW: &str = "show";

pub fn install(handle: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(handle, SHOW, "Show Window", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(handle)?;
    let quit = PredefinedMenuItem::quit(handle, Some("Quit Bytescape"))?;
    TrayIconBuilder::new()
        .icon(Image::from_bytes(include_bytes!("../../build/tray@2x.png"))?)
        .tooltip("Bytescape")
        .menu(&Menu::with_items(handle, &[&show, &separator, &quit])?)
        .on_menu_event(|handle, event| {
            if event.id() == SHOW {
                window::show(handle);
            }
        })
        .build(handle)?;
    Ok(())
}
