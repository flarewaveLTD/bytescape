//! Created and last read dates. Read from disk when a list is shown rather than
//! saved by the scan: only a handful of rows are ever on screen.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{disk::milliseconds, model::FileDates, paths::without_dots};

const MAX_PATHS: usize = 200;

/// Confirming duplicates reads whole files, and that would then show as the last
/// time each was read. This remembers what it was before.
#[derive(Default)]
pub struct OwnReads(Mutex<HashMap<PathBuf, OwnRead>>);

#[derive(Clone, Copy)]
struct OwnRead {
    before: SystemTime,
    after: SystemTime,
}

impl OwnReads {
    /// Runs `read`, remembering when the file was last read without it.
    pub fn without_counting<T>(&self, path: &Path, read: impl FnOnce() -> T) -> T {
        let accessed = || fs::symlink_metadata(path).and_then(|file| file.accessed()).ok();
        let before = accessed().map(|time| self.corrected(path, time));
        let result = read();
        if let (Some(before), Some(after)) = (before, accessed())
            && before != after
        {
            self.lock().insert(path.to_owned(), OwnRead { before, after });
        }
        result
    }

    fn corrected(&self, path: &Path, accessed: SystemTime) -> SystemTime {
        match self.lock().get(path) {
            Some(own) if own.after == accessed => own.before,
            _ => accessed,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, OwnRead>> {
        self.0.lock().expect("nothing panics while holding this")
    }
}

/// Dates for paths inside the scanned folder; others, and those that are gone,
/// are left out. Folders get no last read: scanning a folder reads it.
pub fn file_dates(scanned: &Path, paths: &[String], own_reads: &OwnReads) -> Vec<FileDates> {
    let dates = |path: &String| {
        // Without dots first, so "<scanned>/../x" does not count as inside.
        let absolute = without_dots(Path::new(path));
        let metadata = fs::symlink_metadata(&absolute).ok().filter(|_| absolute.starts_with(scanned))?;
        let last_read = metadata.accessed().ok().filter(|_| metadata.is_file());
        Some(FileDates {
            path: path.clone(),
            // Some Linux file systems do not keep it, and say 1970.
            created_at: metadata.created().ok().filter(|&time| time > UNIX_EPOCH).map(milliseconds),
            last_read_at: last_read.map(|time| milliseconds(own_reads.corrected(&absolute, time))),
        })
    };
    paths.iter().take(MAX_PATHS).filter_map(dates).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn read_at(path: &Path, time: SystemTime) {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_times(fs::FileTimes::new().set_accessed(time)).unwrap();
    }

    #[test]
    fn dates_only_inside_the_scanned_folder() {
        let folder = tempfile::tempdir().unwrap();
        let scanned = folder.path().join("scanned");
        fs::create_dir(&scanned).unwrap();
        fs::write(scanned.join("file"), "x").unwrap();
        fs::write(folder.path().join("outside"), "x").unwrap();
        let paths = ["file", "gone", "../outside", ""].map(|name| scanned.join(name).display().to_string());
        let dates = file_dates(&scanned, &paths, &OwnReads::default());
        assert_eq!(dates.iter().map(|dates| &dates.path).collect::<Vec<_>>(), [&paths[0], &paths[3]]);
        assert!(dates[0].last_read_at.is_some());
        assert_eq!(dates[1].last_read_at, None, "a folder");
    }

    #[test]
    fn our_own_reads_do_not_count_but_later_ones_do() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        fs::write(&path, "x").unwrap();
        let text = [path.display().to_string()];
        let day = |day: u64| UNIX_EPOCH + Duration::from_secs(day * 86_400);
        let shown = |own: &OwnReads| file_dates(folder.path(), &text, own)[0].last_read_at.unwrap();
        let own = OwnReads::default();
        read_at(&path, day(100));
        own.without_counting(&path, || read_at(&path, day(200)));
        own.without_counting(&path, || read_at(&path, day(300)));
        assert_eq!(shown(&own), milliseconds(day(100)));
        read_at(&path, day(400));
        assert_eq!(shown(&own), milliseconds(day(400)));
    }
}
