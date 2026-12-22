//! The tools themselves. The first line of each comment is what the agent reads.

use std::{path::Path, sync::Arc};

use bytescape_core::{
    app::App,
    cleanup::{self, DuplicateSet, Suggestion},
    error::Error,
    file_types::{self, Category, FileRecord, Filter},
    model::{NodeKind, ScanMeta, ScanNode},
    scan::Scan,
    search,
};
use jiff::Timestamp;
use rmcp::{
    ServerHandler, handler::server::wrapper::Parameters, schemars, schemars::JsonSchema, tool, tool_handler,
    tool_router,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone)]
pub struct Tools {
    app: Arc<App>,
}

const MOVE_TO_TRASH: &str = "move_to_trash";

/// What a tool sends back: JSON as text, or why it did not work.
type Answer = Result<String, String>;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct OneScan {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FolderOfScan {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
    /// Absolute folder path inside the scan. Defaults to the scan root.
    path: Option<String>,
    /// Max children to return (1-500, default 50).
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SearchInScan {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
    /// Name or path fragment.
    query: String,
    /// Max results (1-200, default 40).
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FilesOfScan {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
    /// File category: images, videos, audio, archives, documents, code, data, apps or other. Default all.
    #[serde(rename = "type")]
    category: Option<String>,
    /// Extension filter, e.g. mp4.
    extension: Option<String>,
    /// Max files (1-50, default 20).
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct TypesOfScan {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
    /// Max extension groups (1-500, default 40).
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FilesToTrash {
    /// Scan id from list_scans. Defaults to the most recent scan.
    scan_id: Option<String>,
    /// Absolute paths of files or folders, exactly as the other tools give them. At most 100.
    paths: Vec<String>,
}

fn limit(asked: Option<usize>, default: usize, most: usize) -> usize {
    asked.unwrap_or(default).clamp(1, most)
}

#[tool_router]
impl Tools {
    pub fn new(app: Arc<App>) -> Self {
        Self { app }
    }

    /// `with_trash`: also the one that deletes.
    pub fn names(with_trash: bool) -> Vec<String> {
        let names = Self::tool_router().list_all().into_iter().map(|tool| tool.name.into_owned());
        names.filter(|name| with_trash || name != MOVE_TO_TRASH).collect()
    }

    /// List saved disk scans, newest first, with status, root path and total size.
    #[tool]
    async fn list_scans(&self) -> Answer {
        self.answer(|app| Ok(json!({ "scans": app.scans().iter().map(scan_summary).collect::<Vec<_>>() })))
            .await
    }

    /// Status and totals of one scan (progress counts while it is still running).
    #[tool]
    async fn get_scan(&self, Parameters(asked): Parameters<OneScan>) -> Answer {
        self.answer(move |app| Ok(scan_summary(&chosen(app, asked.scan_id.as_deref())?))).await
    }

    /// Children of a folder in a scan, largest first, with sizes. Omit path for the scan root. Use it to drill down to what takes the space.
    #[tool]
    async fn list_folder(&self, Parameters(asked): Parameters<FolderOfScan>) -> Answer {
        self.answer(move |app| {
            let scan = open(app, asked.scan_id.as_deref())?;
            let path = asked.path.unwrap_or_else(|| scan.meta().root_path);
            let folder = scan.folder(Path::new(&path))?;
            let shown = folder.children.iter().take(limit(asked.limit, 50, 500));
            Ok(json!({
                "scan": scan_summary(&folder.scan),
                "folder": node_summary(&folder.node),
                "totalChildren": folder.children.len(),
                "children": shown.map(node_summary).collect::<Vec<_>>(),
            }))
        })
        .await
    }

    /// Fuzzy-search file and folder names/paths in a scan.
    #[tool]
    async fn search_scan(&self, Parameters(asked): Parameters<SearchInScan>) -> Answer {
        self.answer(move |app| {
            let scan = open(app, asked.scan_id.as_deref())?;
            let found = search::search(&scan, &asked.query, limit(asked.limit, 40, 200))?;
            Ok(json!({ "query": asked.query.trim(), "results": found.iter().map(node_summary).collect::<Vec<_>>() }))
        })
        .await
    }

    /// Largest files in a scan, optionally limited to a type or extension.
    #[tool]
    async fn largest_files(&self, Parameters(asked): Parameters<FilesOfScan>) -> Answer {
        self.answer(move |app| {
            let category =
                asked.category.and_then(|name| serde_json::from_value::<Category>(name.into()).ok());
            let filter = Filter { category, extension: asked.extension.unwrap_or_default(), exact: false };
            let scan = open(app, asked.scan_id.as_deref())?;
            let found = file_types::largest_files(&scan, &filter, 0, limit(asked.limit, 20, 50))?;
            Ok(json!({
                "matchingFiles": found.total.count,
                "matchingSize": human(found.total.total_size),
                "files": found.files.iter().map(file_summary).collect::<Vec<_>>(),
            }))
        })
        .await
    }

    /// Space used per file type and per extension in a scan.
    #[tool]
    async fn file_types(&self, Parameters(asked): Parameters<TypesOfScan>) -> Answer {
        self.answer(move |app| {
            let scan = open(app, asked.scan_id.as_deref())?;
            let found = file_types::file_types(&scan, &Filter::default(), limit(asked.limit, 40, 500))?;
            let types = found.categories.iter().filter(|item| item.total.count > 0).map(|item| {
                json!({
                    "type": item.category,
                    "label": item.label,
                    "files": item.total.count,
                    "size": human(item.total.total_size),
                    "bytes": item.total.total_size,
                })
            });
            let extensions = found.extensions.iter().map(|item| {
                json!({
                    "extension": if item.extension.is_empty() { "No extension" } else { &item.extension },
                    "type": item.category,
                    "files": item.total.count,
                    "size": human(item.total.total_size),
                    "bytes": item.total.total_size,
                })
            });
            Ok(json!({ "types": types.collect::<Vec<_>>(), "extensions": extensions.collect::<Vec<_>>() }))
        })
        .await
    }

    /// Reclaimable-space suggestions for a finished scan (caches, build output, old archives and logs). Read-only: nothing is deleted.
    #[tool]
    async fn cleanup_suggestions(&self, Parameters(asked): Parameters<OneScan>) -> Answer {
        self.answer(move |app| {
            let found = cleanup::suggest(&*open(app, asked.scan_id.as_deref())?, app.home())?;
            Ok(json!({
                "totalReclaimable": human(found.iter().map(|item| item.size).sum()),
                "suggestions": found.iter().map(suggestion_summary).collect::<Vec<_>>(),
            }))
        })
        .await
    }

    /// Files of 1 MB or more with exactly the same contents, whatever they are called. Read-only: nothing is deleted.
    #[tool]
    async fn duplicate_files(&self, Parameters(asked): Parameters<OneScan>) -> Answer {
        self.answer(move |app| {
            let found =
                cleanup::duplicates(&*open(app, asked.scan_id.as_deref())?, app.home(), &app.own_reads)?;
            let set = |set: &DuplicateSet| {
                json!({
                    "freedIfOneStays": human(set.freed()),
                    "bytes": set.freed(),
                    "oldestFirst": set.files.iter().map(|file| &file.path).collect::<Vec<_>>(),
                })
            };
            Ok(json!({ "sets": found.iter().map(set).collect::<Vec<_>>() }))
        })
        .await
    }

    /// Asks the user to move files or folders to Trash. Bytescape shows them the list, and nothing moves until they say yes there; this waits up to 90 seconds for that. Only for what the user already agreed to delete. Works only if the user turned on "Let AI delete files for you".
    #[tool(annotations(destructive_hint = true, read_only_hint = false))]
    async fn move_to_trash(&self, Parameters(asked): Parameters<FilesToTrash>) -> Answer {
        self.answer(move |app| {
            let job = app.ask_to_trash(&chosen(app, asked.scan_id.as_deref())?.id, &asked.paths)?;
            Ok(json!({
                "status": if job.error.is_some() { "failed" } else { "in Trash" },
                "error": job.error,
                "size": job.freed_bytes.map(human),
                "bytes": job.freed_bytes,
                "paths": job.paths,
                "note": "The space is free once the user empties the Trash. Until then they can put the files back.",
            }))
        })
        .await
    }

    /// Runs on a thread of its own: reading a big scan takes a while.
    async fn answer(&self, find: impl FnOnce(&App) -> Result<Value, Error> + Send + 'static) -> Answer {
        let app = Arc::clone(&self.app);
        let work = tokio::task::spawn_blocking(move || {
            if app.agent_key().is_none() {
                return Err(
                    "AI access is turned off in Bytescape. The user can turn it on in its Ask AI tab."
                        .to_owned(),
                );
            }
            find(&app).map(|found| format!("{found:#}")).map_err(|error| error.to_string())
        });
        work.await.map_err(|error| error.to_string())?
    }
}

#[tool_handler(
    name = "bytescape",
    instructions = "Access to disk scans made by Bytescape. Start with list_scans or get_scan, then list_folder to drill into what uses space. scanId defaults to the latest scan. Reading changes nothing. Files are deleted only with move_to_trash, never in another way, and only if the user allowed that."
)]
impl ServerHandler for Tools {}

/// The scan asked for, or the newest.
fn chosen(app: &App, id: Option<&str>) -> Result<ScanMeta, Error> {
    app.scans().into_iter().find(|scan| id.is_none_or(|id| scan.id == id)).ok_or(Error::NoScan)
}

fn open(app: &App, id: Option<&str>) -> Result<Arc<Scan>, Error> {
    app.scan(&chosen(app, id)?.id)
}

fn file_summary(file: &FileRecord) -> Value {
    json!({ "path": file.path, "size": human(file.size), "bytes": file.size, "type": file.category })
}

fn suggestion_summary(item: &Suggestion) -> Value {
    json!({
        "name": item.name,
        "category": item.category,
        "safeToDelete": item.safe,
        "reason": item.reason,
        "size": human(item.size),
        "bytes": item.size,
        "paths": item.paths,
    })
}

fn scan_summary(scan: &ScanMeta) -> Value {
    json!({
        "id": scan.id,
        "status": scan.status,
        "rootPath": scan.root_path,
        "startedAt": time(scan.started_at),
        "finishedAt": scan.finished_at.map(time),
        "error": scan.error,
        "totalSize": human(scan.progress.bytes_scanned),
        "bytes": scan.progress.bytes_scanned,
        "files": scan.progress.files_scanned,
        "directories": scan.progress.dirs_scanned,
        "errors": scan.progress.errors,
    })
}

fn node_summary(node: &ScanNode) -> Value {
    let mut summary =
        json!({ "path": node.path, "kind": node.kind, "size": human(node.size), "bytes": node.size });
    if node.kind == NodeKind::Directory && node.total_children > 0 {
        summary["children"] = node.total_children.into();
    }
    if node.error_count > 0 {
        summary["errors"] = node.error_count.into();
    }
    if node.is_hidden || node.hidden_count > 0 {
        summary["note"] = hidden_note(node).into();
    }
    summary
}

/// Without it a protected folder would look empty, and safe to delete.
fn hidden_note(node: &ScanNode) -> String {
    if node.is_hidden {
        return "macOS does not let Bytescape look inside, so its size is unknown. It is not empty."
            .to_owned();
    }
    format!(
        "{} folders inside are hidden by macOS, so it is bigger than this. Do not suggest deleting it.",
        node.hidden_count
    )
}

fn human(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut units = ["B", "KB", "MB", "GB", "TB"].into_iter().peekable();
    loop {
        let unit = units.next().unwrap_or_default();
        if value < 1024.0 || units.peek().is_none() {
            return if unit == "B" { format!("{value} B") } else { format!("{value:.1} {unit}") };
        }
        value /= 1024.0;
    }
}

/// "2026-12-22T09:30:00Z", from milliseconds since 1970.
fn time(ms: u64) -> Option<String> {
    let seconds = i64::try_from(ms / 1000).ok()?;
    Some(Timestamp::from_second(seconds).ok()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_times_read_well() {
        let sizes = [0, 1023, 1024, 1_610_612_736, 1 << 60].map(human);
        assert_eq!(sizes, ["0 B", "1023 B", "1.0 KB", "1.5 GB", "1048576.0 TB"]);
        assert_eq!(time(1_798_761_599_999).unwrap(), "2026-12-31T23:59:59Z");
    }

    #[test]
    fn protected_folders_do_not_read_as_empty() {
        let folder = |is_hidden, hidden_count| ScanNode {
            path: "/a".to_owned(),
            name: "a".to_owned(),
            kind: NodeKind::Directory,
            size: 0,
            total_children: 0,
            error_count: 0,
            is_hidden,
            hidden_count,
            modified_at: None,
        };
        let note = |node| node_summary(&node)["note"].as_str().map(str::to_owned);
        assert_eq!(note(folder(false, 0)), None);
        assert!(note(folder(true, 0)).unwrap().contains("not empty"));
        assert!(note(folder(false, 3)).unwrap().starts_with("3 folders inside"));
    }
}
