//! Running a scan: every folder is a job for a pool of threads, and adds the
//! folders it finds as new jobs.

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use rayon::{Scope, ThreadPoolBuilder};

use crate::{
    disk,
    entries::EntryRecord,
    model::{Event, LogLevel, ScanError, ScanStatus},
    paths::display,
    scan::{Listing, Options, Scan},
    tree::{FolderId, Tree},
};

/// How often the UI hears how far the scan is.
const TICK: Duration = Duration::from_millis(250);
/// How often progress is saved, for other processes that look at the scan.
const SAVE_EVERY: Duration = Duration::from_secs(1);
/// Scan data usually lands on the drive being scanned; filling it up would
/// break other programs too.
const MIN_FREE_BYTES: u64 = 512 * 1024 * 1024;

struct Task {
    id: FolderId,
    path: PathBuf,
    depth: u32,
}

struct Scanner<'a> {
    scan: &'a Scan,
    options: Options,
    skipped: HashSet<PathBuf>,
    /// The folder listed last, to show.
    current: Mutex<PathBuf>,
    /// What ended the scan early.
    failure: OnceLock<io::Error>,
}

/// Scans to the end, then saves the result. Blocks until it is done.
pub fn run(scan: &Scan, options: Options, emit: &(dyn Fn(Event) + Sync)) {
    let meta = scan.meta();
    let root = PathBuf::from(&meta.root_path);
    let log = |level, message: String| {
        emit(Event::Log { scan_id: meta.id.clone(), at: disk::now_ms(), level, message });
    };
    log(LogLevel::Info, format!("started {}", meta.root_path));
    emit(Event::ScanUpdate { scan: meta.clone() });

    let scanner = Scanner {
        scan,
        options,
        skipped: firmlink_twins(&root),
        current: Mutex::new(root.clone()),
        failure: OnceLock::new(),
    };
    scanner.run(root, |folder| {
        log(LogLevel::Scan, display(&folder));
        emit(Event::ScanUpdate { scan: scan.meta() });
    });

    let (status, error, out_of_space) = match scanner.failure.into_inner() {
        Some(error) if error.kind() == io::ErrorKind::StorageFull => {
            (ScanStatus::Failed, Some(out_of_space_message(scan)), true)
        }
        Some(error) => (ScanStatus::Failed, Some(error.to_string()), false),
        None if scan.is_stopping() => (ScanStatus::Cancelled, Some("Scan cancelled".to_owned()), false),
        None => (ScanStatus::Complete, None, false),
    };
    if let Err(error) = scan.finish(status, error.clone(), out_of_space) {
        // It can still be browsed until the app quits.
        log(LogLevel::Error, format!("could not save the scan: {error}"));
    }
    let root = &meta.root_path;
    match status {
        ScanStatus::Cancelled => log(LogLevel::Warn, format!("cancelled {root}")),
        ScanStatus::Failed => log(LogLevel::Error, format!("failed {root}: {}", error.unwrap_or_default())),
        _ => log(LogLevel::Success, format!("finished {root}")),
    }
    emit(Event::ScanUpdate { scan: scan.meta() });
}

/// Listing folders waits on the disk and the system more than on the processor;
/// past about eight threads they only get in each other's way.
fn thread_count() -> usize {
    thread::available_parallelism().map_or(4, |count| count.get().saturating_sub(1).clamp(2, 8))
}

fn out_of_space_message(scan: &Scan) -> String {
    let store = display(scan.store().parent().unwrap_or(scan.store()));
    format!(
        "Stopped: the drive holding scan data ({store}) is almost full. Choose another location and scan again."
    )
}

impl Scanner<'_> {
    fn run(&self, root: PathBuf, tick: impl Fn(PathBuf) + Send) {
        let pool = match ThreadPoolBuilder::new().num_threads(thread_count()).build() {
            Ok(pool) => pool,
            Err(error) => return self.fail(io::Error::other(error)),
        };
        thread::scope(|threads| {
            let (scanning, ended) = mpsc::channel::<()>();
            threads.spawn(move || self.report(&ended, tick));
            pool.scope(|scope| self.visit(scope, Task { id: Tree::ROOT, path: root, depth: 0 }));
            drop(scanning); // tells the reporting thread
        });
    }

    fn visit<'scope>(&'scope self, scope: &Scope<'scope>, task: Task) {
        if self.failure.get().is_some() || self.scan.is_stopping() {
            return;
        }
        match self.list(&task) {
            Ok(found) => found.into_iter().for_each(|task| scope.spawn(move |scope| self.visit(scope, task))),
            Err(error) => self.fail(error),
        }
        *self.current.lock().expect("nothing panics while holding this") = task.path;
    }

    /// Ends the scan; the first reason counts.
    fn fail(&self, error: io::Error) {
        let _ = self.failure.set(error);
    }

    fn list(&self, task: &Task) -> io::Result<Vec<Task>> {
        let describe = |path: String, error: &io::Error| ScanError {
            path,
            code: disk::error_code(error).to_owned(),
            message: error.to_string(),
        };
        let mut listed = match disk::list(&task.path) {
            Ok(listed) => listed,
            Err(error) => {
                let errors = vec![describe(display(&task.path), &error)];
                let is_hidden = disk::error_code(&error) == disk::PROTECTED;
                self.scan.record(task.id, Listing { entries: &[], errors, is_hidden })?;
                return Ok(Vec::new());
            }
        };
        listed.retain(|entry| self.options.include_hidden || !entry.name.starts_with('.'));
        if !self.skipped.is_empty() {
            listed.retain(|entry| !self.skipped.contains(&task.path.join(&entry.name)));
        }
        let errors = listed
            .iter()
            .filter_map(|entry| Some(describe(display(&task.path.join(&entry.name)), entry.error.as_ref()?)))
            .collect();
        let entries: Vec<_> = listed
            .iter()
            .map(|entry| EntryRecord {
                kind: entry.kind,
                size: entry.size,
                modified_ms: entry.modified_ms,
                name: &entry.name,
            })
            .collect();
        let folders = self.scan.record(task.id, Listing { entries: &entries, errors, is_hidden: false })?;
        let depth = task.depth + 1;
        if depth >= self.options.max_depth {
            return Ok(Vec::new());
        }
        Ok(folders.into_iter().map(|(id, name)| Task { id, path: task.path.join(name), depth }).collect())
    }

    /// Next to the scan until it ends: reports, saves progress, and keeps an eye
    /// on the free space.
    fn report(&self, ended: &mpsc::Receiver<()>, tick: impl Fn(PathBuf)) {
        let mut saved = Instant::now();
        while ended.recv_timeout(TICK) == Err(mpsc::RecvTimeoutError::Timeout) {
            tick(self.current.lock().expect("nothing panics while holding this").clone());
            if saved.elapsed() < SAVE_EVERY {
                continue;
            }
            saved = Instant::now();
            if disk::free_bytes(self.scan.store()).is_ok_and(|free| free < MIN_FREE_BYTES) {
                self.fail(io::ErrorKind::StorageFull.into());
            }
            if let Err(error) = self.scan.save_meta() {
                self.fail(error);
            }
        }
    }
}

/// On a Mac, /Users, /Applications and more are the same folders as their twins
/// under /System/Volumes/Data, without being links: a scan of / would count the
/// whole drive twice. These are the twins that `root` would reach both ways.
fn firmlink_twins(root: &Path) -> HashSet<PathBuf> {
    if !cfg!(target_os = "macos") {
        return HashSet::new();
    }
    let list = std::fs::read_to_string("/usr/share/firmlinks").unwrap_or_default();
    let pairs = list.lines().filter_map(|line| line.split_once('\t'));
    pairs
        .map(|(path, on_data)| {
            (PathBuf::from(path), PathBuf::from("/System/Volumes/Data").join(on_data.trim()))
        })
        .filter(|(path, twin)| path.starts_with(root) && twin.starts_with(root))
        .map(|(_, twin)| twin)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_folders_are_not_listed() {
        let data = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let root = target.path().to_owned();
        for name in ["seen/a", "twin/b"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        let options = Options::default();
        let scan = Scan::create(data.path(), root.clone(), options).unwrap();
        let scanner = Scanner {
            scan: &scan,
            options,
            skipped: HashSet::from([root.join("twin")]),
            current: Mutex::default(),
            failure: OnceLock::new(),
        };
        scanner.run(root.clone(), |_| {});
        let folders: Vec<_> = scan.folders().into_iter().map(|folder| PathBuf::from(folder.path)).collect();
        assert_eq!(folders, [root.clone(), root.join("seen"), root.join("seen/a")]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_whole_mac_drive_is_counted_once() {
        let twins = firmlink_twins(Path::new("/"));
        assert!(twins.contains(Path::new("/System/Volumes/Data/Users")));
        assert!(!twins.contains(Path::new("/Users")));
        // Reached only one way from here, so nothing may be skipped.
        for root in ["/Users", "/System/Volumes/Data", "/System/Volumes/Data/Users"] {
            assert_eq!(firmlink_twins(Path::new(root)), HashSet::new(), "{root}");
        }
    }
}
