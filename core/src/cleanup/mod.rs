//! What could go to Trash, and which files are there more than once. It errs towards missing things rather than offering
//! something that cannot be made again. Only `safe` suggestions (build output and
//! known caches, unused for a month) are ticked for the user; the rest is there to
//! look through.

mod duplicates;
mod freed;
mod git;
mod other_disk;
mod place;

use std::{
    collections::HashSet,
    io,
    path::{Component, Path, PathBuf},
};

use rayon::prelude::*;
use serde::Serialize;

use crate::{
    disk,
    file_types::{Category, category, extension},
    model::{NodeKind, ScanNode},
    paths::{display, is_covered_by},
    scan::Scan,
};
pub use duplicates::{DuplicateFile, DuplicateSet, duplicates, duplicates_with};
use git::Projects;
pub use other_disk::OtherDisk;
use place::Place;

const DAY_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
/// Used in the last month: the user would miss it, or a tool make it again soon.
const UNUSED_MS: f64 = 30.0 * DAY_MS;
const OLD_FILE_MS: f64 = 90.0 * DAY_MS;
const LARGE_ARCHIVE_BYTES: u64 = 50 * 1024 * 1024;
/// Shown even if it is only a small part of what seems to be there.
const WORTH_SHOWING_BYTES: u64 = 50 * 1024 * 1024;
const MAX_LOGS: usize = 2000;
const MAX_SUGGESTIONS: usize = 100;

/// Folders that a project's own tools make again.
struct ProjectOutput {
    names: &'static [&'static str],
    /// Only this folder in it.
    part: Option<&'static str>,
    reason: &'static str,
    /// Any of these next to the folder marks a project.
    markers: &'static [&'static str],
    /// Only if git ignores it: "build" and "dist" are also names of real sources.
    must_be_ignored: bool,
}

const PROJECT_OUTPUTS: &[ProjectOutput] = &[
    ProjectOutput {
        names: &["node_modules"],
        part: None,
        reason: "Rebuildable · npm install",
        markers: &["package.json"],
        must_be_ignored: false,
    },
    ProjectOutput {
        names: &[".next", ".nuxt"],
        part: None,
        reason: "Rebuildable · build output",
        markers: &["package.json"],
        must_be_ignored: false,
    },
    ProjectOutput {
        names: &["target"],
        part: None,
        reason: "Rebuildable · build output",
        markers: &["Cargo.toml", "pom.xml"],
        must_be_ignored: false,
    },
    ProjectOutput {
        names: &["build", "dist", "out"],
        part: None,
        reason: "Rebuildable · build output",
        markers: &[
            "package.json",
            "CMakeLists.txt",
            "Makefile",
            "pyproject.toml",
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ],
        must_be_ignored: true,
    },
    ProjectOutput {
        names: &["Pods"],
        part: None,
        reason: "Rebuildable · pod install",
        markers: &["Podfile.lock"],
        must_be_ignored: true, // some projects keep it in git
    },
    ProjectOutput {
        names: &[".terraform"],
        // The rest of it remembers which workspace is chosen.
        part: Some("providers"),
        reason: "Rebuildable · terraform init",
        markers: &[".terraform.lock.hcl"],
        must_be_ignored: false,
    },
];

/// Caches by their exact place in the home folder. Only those that their tool
/// fills again by itself.
const KNOWN_CACHES: &[(&str, &str)] = &[
    (".gradle/caches", "Gradle cache · downloaded again"),
    (".npm/_cacache", "npm cache · downloaded again"),
    (".cache/uv", "uv cache · downloaded again"),
    (".cargo/registry", "Cargo cache · downloaded again"),
    (".nuget/packages", "NuGet cache · downloaded again"),
    ("go/pkg/mod", "Go cache · downloaded again"),
    // Mac
    ("Library/Developer/Xcode/DerivedData", "Xcode cache · rebuilt on next build"),
    ("Library/Developer/Xcode/iOS DeviceSupport", "Xcode cache · made again for each device you connect"),
    ("Library/Caches/Homebrew", "Homebrew cache · downloaded again"),
    ("Library/Caches/CocoaPods", "CocoaPods cache · downloaded again"),
    ("Library/Caches/Yarn", "Yarn cache · downloaded again"),
    ("Library/Caches/pip", "pip cache · downloaded again"),
    ("Library/Caches/go-build", "Go cache · rebuilt on next build"),
    ("Library/Caches/electron", "Electron cache · downloaded again"),
    ("Library/Caches/electron-builder", "Electron cache · downloaded again"),
    // Linux
    (".cache/pip", "pip cache · downloaded again"),
    (".cache/yarn", "Yarn cache · downloaded again"),
    (".cache/go-build", "Go cache · rebuilt on next build"),
    (".cache/electron", "Electron cache · downloaded again"),
    // Windows
    ("AppData/Local/npm-cache", "npm cache · downloaded again"),
    ("AppData/Local/Yarn/Cache", "Yarn cache · downloaded again"),
    ("AppData/Local/pip/Cache", "pip cache · downloaded again"),
    ("AppData/Local/uv/cache", "uv cache · downloaded again"),
    ("AppData/Local/go-build", "Go cache · rebuilt on next build"),
    ("AppData/Local/electron/Cache", "Electron cache · downloaded again"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SuggestionKind {
    Cache,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suggestion {
    /// The same each time for the same thing.
    pub id: String,
    pub name: String,
    pub path: String,
    /// What goes to Trash.
    pub paths: Vec<String>,
    /// What deleting it frees, which can be less than it seems to take.
    pub size: u64,
    pub reason: String,
    pub category: SuggestionKind,
    /// Can be made again, so it is ticked from the start.
    pub safe: bool,
}

struct Candidate {
    path: PathBuf,
    size: u64,
    modified_ms: f64,
}

impl Candidate {
    fn suggest(&self, category: SuggestionKind, reason: String, safe: bool) -> Suggestion {
        let path = display(&self.path);
        Suggestion {
            id: format!("{category:?}:{path}"),
            name: self.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            paths: vec![path.clone()],
            path,
            size: self.size,
            reason,
            category,
            safe,
        }
    }
}

/// Suggestions, largest first. `home` is the user's home folder.
pub fn suggest(scan: &Scan, home: &Path) -> io::Result<Vec<Suggestion>> {
    let now = disk::now_ms() as f64;
    let place = Place { home };
    let mut projects = Projects::default();
    let Rebuildable { all: rebuildable, unused: mut suggestions } =
        rebuildable(scan, &place, &mut projects, now);
    let covered: HashSet<PathBuf> = suggestions.iter().map(|found| PathBuf::from(&found.path)).collect();
    // One can be inside another: the outer one stays.
    suggestions
        .retain(|found| !Path::new(&found.path).parent().is_some_and(|above| is_covered_by(above, &covered)));

    let (mut archives, mut logs) = (Vec::new(), Vec::new());
    scan.visit(|found| {
        // Without a date it counts as new.
        let is_old = found.modified_ms > 0.0 && now - found.modified_ms >= OLD_FILE_MS;
        if found.kind != NodeKind::File || !is_old {
            return;
        }
        let extension = extension(found.name);
        let is_log = extension == "log";
        let is_archive = found.size >= LARGE_ARCHIVE_BYTES && category(&extension) == Category::Archives;
        // Most files stop here, before any work on their path.
        if !is_log && !is_archive {
            return;
        }
        let file = Candidate { path: found.path(), size: found.size, modified_ms: found.modified_ms };
        if is_in_git(&file.path) || is_covered_by(&file.path, &rebuildable) {
        } else if is_archive && place.is_own(&file.path) {
            archives.push(file);
        } else if is_log && place.is_own_log(&file.path) && logs.len() < MAX_LOGS {
            logs.push(file);
        }
    })?;
    projects.retain_free(&mut archives, |file| &file.path);
    projects.retain_free(&mut logs, |file| &file.path);
    suggestions.extend(archives.iter().map(|file| {
        let months = ((now - file.modified_ms) / (30.0 * DAY_MS)).round();
        let reason = format!("Large archive · {months} mo old · may be your only copy");
        file.suggest(SuggestionKind::Other, reason, false)
    }));
    suggestions.extend(old_logs(&logs));

    // The scan may be older than some deletions.
    suggestions.retain(|found| Path::new(&found.path).exists());
    let largest_first = |found: &mut Vec<Suggestion>| {
        found.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    };
    largest_first(&mut suggestions);
    suggestions.truncate(MAX_SUGGESTIONS);
    let mut suggestions: Vec<_> =
        suggestions.into_par_iter().filter_map(|found| with_freed(scan, found)).collect();
    largest_first(&mut suggestions);
    Ok(suggestions)
}

/// What tools make again: their caches, and what they build or install in projects.
struct Rebuildable {
    /// Also what is in use. Files in there are no copies or archives of the user's.
    all: HashSet<PathBuf>,
    /// To suggest. Caches are here even if they are in use, but then not ticked.
    unused: Vec<Suggestion>,
}

fn rebuildable(scan: &Scan, place: &Place<'_>, projects: &mut Projects, now: f64) -> Rebuildable {
    let caches = known_caches(scan, place.home, now);
    let all = caches.iter().map(|cache| PathBuf::from(&cache.path)).collect();
    let mut found = Rebuildable { all, unused: caches };
    add_project_outputs(&mut found, scan, place, projects, now);
    found
}

/// With the space it really frees. `None` if that is next to nothing.
fn with_freed(scan: &Scan, mut suggestion: Suggestion) -> Option<Suggestion> {
    let freed = freed::freed(scan, &suggestion.paths);
    let is_worth_it = freed > 0 && (freed >= suggestion.size / 20 || freed >= WORTH_SHOWING_BYTES);
    suggestion.size = freed;
    is_worth_it.then_some(suggestion)
}

fn is_in_git(path: &Path) -> bool {
    path.components().any(|part| part == Component::Normal(".git".as_ref()))
}

fn candidate(folder: &ScanNode) -> Candidate {
    Candidate {
        path: PathBuf::from(&folder.path),
        size: folder.size,
        modified_ms: folder.modified_at.unwrap_or(0.0),
    }
}

/// Whether nothing in a folder, at any depth, was added or removed for a month.
/// Its own date changes only with what is directly in it, so that is not enough.
fn is_unused(scan: &Scan, folder: &Path, now: f64) -> bool {
    scan.newest_change(folder).is_some_and(|newest| newest > 0.0 && now - newest >= UNUSED_MS)
}

fn known_caches(scan: &Scan, home: &Path, now: f64) -> Vec<Suggestion> {
    let cache = |&(path, reason): &(&str, &str)| {
        let folder = scan.folder_alone(&home.join(path)).filter(|folder| folder.size > 0)?;
        let folder = candidate(&folder);
        let is_unused = is_unused(scan, &folder.path, now);
        let reason = if is_unused { reason.to_owned() } else { format!("{reason} · used lately") };
        Some(folder.suggest(SuggestionKind::Cache, reason, is_unused))
    };
    KNOWN_CACHES.iter().filter_map(cache).collect()
}

fn add_project_outputs(
    found: &mut Rebuildable,
    scan: &Scan,
    place: &Place<'_>,
    projects: &mut Projects,
    now: f64,
) {
    let output_named = |name: &str| PROJECT_OUTPUTS.iter().find(|output| output.names.contains(&name));
    let is_marked = |path: &Path, output: &ProjectOutput| {
        path.parent().is_some_and(|project| output.markers.iter().any(|marker| project.join(marker).exists()))
    };
    let mut outputs: Vec<_> = scan
        .folders_named(|name| output_named(name).is_some())
        .into_iter()
        .filter_map(|folder| Some((PathBuf::from(&folder.path), output_named(&folder.name)?, folder)))
        .filter(|(path, output, _)| !is_in_git(path) && place.is_own(path) && is_marked(path, output))
        .collect();
    let to_check =
        outputs.iter().filter(|(_, output, _)| output.must_be_ignored).map(|(path, ..)| path.as_path());
    let ignored = projects.ignored(to_check);
    outputs.retain(|(path, output, _)| !output.must_be_ignored || ignored.contains(path));

    // Each after the one it is in: what is inside another goes with it.
    for (path, output, folder) in outputs {
        if is_covered_by(&path, &found.all) {
            continue;
        }
        let folder = match output.part {
            Some(part) => scan.folder_alone(&path.join(part)),
            None => Some(folder),
        };
        if let Some(folder) = folder.filter(|folder| folder.size > 0) {
            let folder = candidate(&folder);
            if is_unused(scan, &folder.path, now) {
                found.unused.push(folder.suggest(SuggestionKind::Cache, output.reason.to_owned(), true));
            }
        }
        found.all.insert(path);
    }
}

fn old_logs(logs: &[Candidate]) -> Option<Suggestion> {
    let first = logs.first()?;
    let folder = first
        .path
        .ancestors()
        .skip(1)
        .find(|folder| logs.iter().all(|log| log.path.starts_with(folder)))
        .unwrap_or(&first.path);
    Some(Suggestion {
        id: "logs".to_owned(),
        name: format!("{} old .log file{}", logs.len(), if logs.len() == 1 { "" } else { "s" }),
        path: display(folder),
        paths: logs.iter().map(|log| display(&log.path)).collect(),
        size: logs.iter().map(|log| log.size).sum(),
        reason: "Old logs · 90+ days".to_owned(),
        category: SuggestionKind::Other,
        safe: false,
    })
}
