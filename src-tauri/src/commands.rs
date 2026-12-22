//! What the window can ask for. Each command is one function in `src/api.ts`.
//! `async` keeps them off the thread that draws the window.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use bytescape_core::{
    app::App,
    cleanup::{self, DuplicateSet, Suggestion},
    dates,
    error::Error,
    file_types::{self, FileTypes, Files, Filter},
    hidden::{self, HiddenFolders},
    model::{FileDates, Folder, KeepScans, ScanMeta, StartPlace, StorageSettings, Theme, TrashJob},
    open::{self, Action, Plan},
    scan::Options,
    start,
};
use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow, ipc::Invoke};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_opener::OpenerExt;

use crate::{agent_server::AgentServer, window};

type Core<'a> = State<'a, Arc<App>>;
type Result<T> = std::result::Result<T, Failure>;

/// Why something did not work, for the window to show.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    message: String,
    /// Set when a scan needs another place for its data.
    not_enough_space: Option<NotEnoughSpace>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NotEnoughSpace {
    storage_path: String,
    free_bytes: u64,
    required_bytes: u64,
}

impl<E: Into<Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        let error = error.into();
        let message = error.to_string();
        let not_enough_space = match error {
            Error::NotEnoughSpace { storage_path, free_bytes, required_bytes } => {
                Some(NotEnoughSpace { storage_path, free_bytes, required_bytes })
            }
            _ => None,
        };
        Self { message, not_enough_space }
    }
}

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        start_places,
        scans,
        start_scan,
        stop_scan,
        delete_scan,
        folder,
        suggestions,
        duplicates,
        hidden_folders,
        needs_access,
        open_privacy_settings,
        file_types,
        files,
        file_dates,
        trash,
        undo_trash,
        open_item,
        pick_folder,
        confirm,
        storage,
        set_storage,
        set_keep_scans,
        set_theme,
        agent_message,
        allow_agents,
        stop_agents,
        agents_may_trash,
        let_agents_trash,
        answer_trash
    ]
}

// ===== Scans =====

#[tauri::command(async)]
fn start_places(app: Core<'_>) -> Vec<StartPlace> {
    start::places(app.home())
}

#[tauri::command(async)]
fn scans(app: Core<'_>) -> Vec<ScanMeta> {
    app.scans()
}

#[tauri::command(async)]
fn start_scan(app: Core<'_>, folder: String, max_depth: u32, include_hidden: bool) -> Result<ScanMeta> {
    Ok(app.start_scan(&folder, Options { max_depth, include_hidden })?)
}

#[tauri::command(async)]
fn stop_scan(app: Core<'_>, scan_id: String) -> Result<()> {
    app.scan(&scan_id)?.stop();
    Ok(())
}

#[tauri::command(async)]
fn delete_scan(app: Core<'_>, scan_id: String) -> Result<()> {
    Ok(app.delete_scan(&scan_id)?)
}

#[tauri::command(async)]
fn folder(app: Core<'_>, scan_id: String, path: String) -> Result<Folder> {
    Ok(app.scan(&scan_id)?.folder(Path::new(&path))?)
}

#[tauri::command(async)]
fn suggestions(app: Core<'_>, scan_id: String) -> Result<Vec<Suggestion>> {
    Ok(cleanup::suggest(&*app.scan(&scan_id)?, app.home())?)
}

#[tauri::command(async)]
fn duplicates(app: Core<'_>, scan_id: String) -> Result<Vec<DuplicateSet>> {
    Ok(cleanup::duplicates(&*app.scan(&scan_id)?, app.home(), &app.own_reads)?)
}

#[tauri::command(async)]
fn file_types(app: Core<'_>, scan_id: String, filter: Filter) -> Result<FileTypes> {
    const MOST_SHOWN: usize = 240;
    Ok(file_types::file_types(&*app.scan(&scan_id)?, &filter, MOST_SHOWN)?)
}

#[tauri::command(async)]
fn files(app: Core<'_>, scan_id: String, filter: Filter, offset: usize, limit: usize) -> Result<Files> {
    Ok(file_types::largest_files(&*app.scan(&scan_id)?, &filter, offset, limit)?)
}

#[tauri::command(async)]
fn file_dates(app: Core<'_>, scan_id: String, paths: Vec<String>) -> Result<Vec<FileDates>> {
    let scanned = app.scan(&scan_id)?.meta().root_path;
    Ok(dates::file_dates(Path::new(&scanned), &paths, &app.own_reads))
}

// ===== Files =====

#[tauri::command(async)]
fn trash(app: Core<'_>, scan_id: String, paths: Vec<String>) -> Result<TrashJob> {
    Ok(app.trash(&scan_id, &paths)?)
}

#[tauri::command(async)]
fn undo_trash(app: Core<'_>, job_id: String) -> bool {
    app.undo_trash(&job_id)
}

#[tauri::command(async)]
fn open_item(handle: AppHandle, path: PathBuf, action: Action) -> Result<()> {
    let opener = handle.opener();
    let opened = match open::plan(&path, action)? {
        Plan::Open(path) => opener.open_path(path.to_string_lossy(), None::<&str>),
        Plan::Select(path) => opener.reveal_item_in_dir(path),
    };
    Ok(opened.map_err(std::io::Error::other)?)
}

#[tauri::command(async)]
fn hidden_folders(app: Core<'_>, scan_id: String) -> Result<Option<HiddenFolders>> {
    Ok(hidden::hidden(&*app.scan(&scan_id)?, app.home()))
}

#[tauri::command(async)]
fn needs_access(app: Core<'_>) -> bool {
    hidden::needs_access(app.home())
}

/// Where the user can let this app read everything. macOS has no question for it that
/// an app could ask.
#[tauri::command(async)]
fn open_privacy_settings(handle: AppHandle) -> Result<()> {
    let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
    Ok(handle.opener().open_url(page, None::<&str>).map_err(std::io::Error::other)?)
}

#[tauri::command(async)]
fn pick_folder(window: WebviewWindow, title: String) -> Option<PathBuf> {
    let picked = window.dialog().file().set_parent(&window).set_title(title).blocking_pick_folder();
    picked.and_then(|folder| folder.into_path().ok())
}

/// The window's own `confirm()` does not wait for an answer here.
#[tauri::command(async)]
fn confirm(window: WebviewWindow, message: String, action: String) -> bool {
    let buttons = MessageDialogButtons::OkCancelCustom(action, "Cancel".to_owned());
    window.dialog().message(message).title("Bytescape").parent(&window).buttons(buttons).blocking_show()
}

// ===== Settings =====

#[tauri::command(async)]
fn storage(app: Core<'_>) -> Result<StorageSettings> {
    Ok(app.storage()?)
}

#[tauri::command(async)]
fn set_storage(app: Core<'_>, folder: Option<PathBuf>) -> Result<StorageSettings> {
    Ok(app.set_storage_folder(folder.as_deref())?)
}

#[tauri::command(async)]
fn set_keep_scans(app: Core<'_>, keep: KeepScans) -> Result<StorageSettings> {
    Ok(app.set_keep_scans(keep)?)
}

/// The page has changed already; this is for its frame, and for the next start.
#[tauri::command(async)]
fn set_theme(app: Core<'_>, window: WebviewWindow, theme: Theme) -> Result<()> {
    let _ = window.set_theme(Some(window::frame(theme)));
    Ok(app.set_theme(theme)?)
}

/// What the user pastes into an AI app. `None` while none may read scans.
#[tauri::command(async)]
fn agent_message(app: Core<'_>, server: State<'_, AgentServer>) -> Option<String> {
    app.agent_key().map(|key| bytescape_mcp::message(&server.url(), &key, app.agents_may_trash()))
}

/// Lets AI apps in that get the message. Copied here, not by the window: a web page
/// may only copy right after a click.
#[tauri::command(async)]
fn allow_agents(
    handle: AppHandle,
    app: Core<'_>,
    server: State<'_, AgentServer>,
    copy: bool,
) -> Result<Option<String>> {
    server.start()?;
    app.allow_agents();
    let message = agent_message(app, server);
    if let Some(text) = message.as_ref().filter(|_| copy) {
        handle.clipboard().write_text(text).map_err(std::io::Error::other)?;
    }
    Ok(message)
}

#[tauri::command(async)]
fn stop_agents(app: Core<'_>, server: State<'_, AgentServer>) {
    app.stop_agents();
    server.stop();
}

#[tauri::command(async)]
fn agents_may_trash(app: Core<'_>) -> bool {
    app.agents_may_trash()
}

#[tauri::command(async)]
fn let_agents_trash(app: Core<'_>, may: bool) {
    app.let_agents_trash(may);
}

/// The user's answer to an AI app that wants to delete something.
#[tauri::command(async)]
fn answer_trash(app: Core<'_>, id: String, yes: bool) {
    app.answer_trash(&id, yes);
}
