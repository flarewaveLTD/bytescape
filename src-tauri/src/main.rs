//! The desktop app: a window around `bytescape-core`.

// No console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_server;
mod commands;
#[cfg(windows)]
mod splash;
mod tray;
mod window;

use std::{sync::Arc, thread, time::Duration};

use bytescape_core::{
    app::{App, Setup},
    model::Event,
};
use log::LevelFilter;
use tauri::{Emitter, Manager, RunEvent, Wry, plugin::TauriPlugin};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

use agent_server::AgentServer;

/// The event the window listens to; see `Event` in the core for what it carries.
const EVENT: &str = "bytescape";
const CLEAN_UP_EVERY: Duration = Duration::from_secs(60 * 60);
const MAX_LOG_BYTES: u128 = 1024 * 1024;

fn main() {
    let Some(setup) = Setup::of_this_user() else {
        eprintln!("Bytescape needs a home folder");
        std::process::exit(1);
    };
    run(setup);
}

fn run(setup: Setup) {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| window::show(handle)))
        .plugin(log_file())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(commands::all())
        .setup(move |tauri| {
            let print = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |panic| {
                log::error!("{panic}");
                print(panic);
            }));
            let handle = tauri.handle().clone();
            // Fails only when there is no window left to hear it.
            let app = Arc::new(App::new(setup, move |event| {
                // The user has to see it, wherever they are.
                if matches!(event, Event::TrashAsked { .. }) {
                    window::show(&handle);
                }
                drop(handle.emit(EVENT, event));
            }));
            tauri.manage(AgentServer::new(Arc::clone(&app)));
            tauri.manage(Arc::clone(&app));
            window::open(tauri.handle(), app.theme())?;
            tray::install(tauri.handle())?;
            // Not here: the window would stay empty until it is done.
            thread::spawn(move || {
                app.open_saved();
                loop {
                    thread::sleep(CLEAN_UP_EVERY);
                    app.clean_up();
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the window could not be created")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                handle.state::<Arc<App>>().quit();
            }
        });
}

/// One small file for problems, in the temporary folder. It starts over when it
/// is full, so it never needs cleaning.
fn log_file() -> TauriPlugin<Wry> {
    let folder = std::env::temp_dir().join("bytescape-logs");
    tauri_plugin_log::Builder::new()
        .level(LevelFilter::Warn)
        .max_file_size(MAX_LOG_BYTES)
        .rotation_strategy(RotationStrategy::KeepOne)
        .targets([
            Target::new(TargetKind::Stderr),
            Target::new(TargetKind::Folder { path: folder, file_name: Some("bytescape".to_owned()) }),
        ])
        .build()
}
