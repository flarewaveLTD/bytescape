//! What macOS kept a scan from reading, in words people know.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{disk, paths::display, scan::Scan};

/// In the home folder, those most worth seeing first.
const KNOWN: &[(&str, &str)] = &[
    ("Library/Application Support/MobileSync", "iPhone and iPad backups"),
    (".Trash", "Trash"),
    ("Library/Mail", "Mail"),
    ("Library/Messages", "Messages"),
    ("Pictures/Photos Library.photoslibrary", "Photos"),
    ("Desktop", "Desktop"),
    ("Documents", "Documents"),
    ("Downloads", "Downloads"),
    ("Library/Mobile Documents", "iCloud Drive"),
    ("Library/Safari", "Safari"),
    ("Library/Calendars", "Calendars"),
    ("Library/Application Support/AddressBook", "Contacts"),
    ("Library/Application Support/CallHistoryDB", "Call history"),
    ("Library/Application Support/FaceTime", "FaceTime"),
    ("Library/HomeKit", "Home"),
    ("Library/Shortcuts", "Shortcuts"),
    ("Library/Biome", "Siri and suggestions"),
    ("Library/Metadata/CoreSpotlight", "Search index"),
];

/// Holding one folder for each app.
const OF_APPS: &[(&str, &str)] = &[
    ("Library/Containers", "Data"),
    ("Library/Group Containers", "Shared data"),
    ("Library/Daemon Containers", "System data"),
];

/// Nearly every Mac has these, and only full access opens them. Asking for them
/// brings up no question of its own, unlike Desktop or Documents.
const CLOSED_WITHOUT_ACCESS: &[&str] =
    &["Library/Safari", "Library/Mail", "Library/Biome", "Library/Metadata/CoreSpotlight"];

/// Less than this is no news: numbers never fit exactly.
const WORTH_SAYING_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenFolders {
    /// `None` unless a whole disk was scanned: only then is there something to compare
    /// with. Can be far more, because files that share their space count twice.
    pub at_least_bytes: Option<u64>,
    pub places: Vec<HiddenPlace>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HiddenPlace {
    pub name: String,
    /// To open: the folder, or the one that all of them are in.
    pub path: String,
}

/// Whether macOS keeps parts of the home folder from this app, known without a scan.
pub fn needs_access(home: &Path) -> bool {
    CLOSED_WITHOUT_ACCESS.iter().any(|folder| {
        fs::read_dir(home.join(folder)).is_err_and(|error| disk::error_code(&error) == disk::PROTECTED)
    })
}

/// `None` if there is nothing the user could change: some folders of the system stay
/// closed to every app, but with full access none in the home folder do.
pub fn hidden(scan: &Scan, home: &Path) -> Option<HiddenFolders> {
    let folders = scan.hidden_folders();
    if !folders.iter().any(|folder| folder.starts_with(home)) {
        return None;
    }
    let root = PathBuf::from(scan.meta().root_path);
    // A disk, not a folder on it: there is nothing above.
    let used = (root.parent().is_none())
        .then(|| Some(fs4::total_space(&root).ok()?.saturating_sub(fs4::free_space(&root).ok()?)))
        .flatten();
    let missing = used.map(|used| used.saturating_sub(scan.meta().progress.bytes_scanned));
    Some(HiddenFolders {
        at_least_bytes: missing.filter(|bytes| *bytes >= WORTH_SAYING_BYTES),
        places: places(&folders, home),
    })
}

fn places(folders: &[PathBuf], home: &Path) -> Vec<HiddenPlace> {
    let mut left: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    let mut take =
        |folder: &Path| -> Vec<&Path> { left.extract_if(.., |path| path.starts_with(folder)).collect() };
    let mut found = Vec::new();
    for (path, name) in KNOWN {
        let folder = home.join(path);
        if !take(&folder).is_empty() {
            found.push(HiddenPlace { name: (*name).to_owned(), path: display(&folder) });
        }
    }
    for (path, what) in OF_APPS {
        let folder = home.join(path);
        let mut apps: Vec<_> =
            take(&folder).iter().filter_map(|path| path.strip_prefix(&folder).ok()?.iter().next()).collect();
        apps.dedup(); // they are sorted
        let name = match apps.len() {
            0 => continue,
            1 => format!("{what} of 1 app"),
            count => format!("{what} of {count} apps"),
        };
        found.push(HiddenPlace { name, path: display(&folder) });
    }
    let in_home = take(home);
    let elsewhere = take(Path::new("/"));
    for (others, whose) in [(in_home, "in your home folder"), (elsewhere, "of the system")] {
        if let Some(folder) = common_folder(&others) {
            let count = others.len();
            let folders = if count == 1 { "folder" } else { "folders" };
            found.push(HiddenPlace {
                name: format!("{count} other {folders} {whose}"),
                path: display(folder),
            });
        }
    }
    found
}

fn common_folder<'a>(paths: &[&'a Path]) -> Option<&'a Path> {
    let first = paths.first()?;
    first.ancestors().find(|folder| paths.iter().all(|path| path.starts_with(folder)))
}

// Only macOS hides folders, and its paths do not read the same on Windows.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::{
        entries::EntryRecord,
        model::NodeKind,
        scan::{Listing, Options},
        tree::Tree,
    };

    #[test]
    fn in_words_people_know() {
        let folders = [
            "/Users/me/Library/Application Support/MobileSync",
            "/Users/me/Library/Containers/com.a/Data/Documents",
            "/Users/me/Library/Containers/com.a/Data/Library",
            "/Users/me/Library/Containers/com.b",
            "/Users/me/Library/Group Containers/group.a",
            "/Users/me/Library/Mail",
            "/Users/me/Library/Odd/one",
            "/Users/me/Library/Odd/two",
            "/private/var/db/x",
        ]
        .map(PathBuf::from);
        let found = places(&folders, Path::new("/Users/me"));
        let found: Vec<_> = found.iter().map(|place| (place.name.as_str(), place.path.as_str())).collect();
        assert_eq!(
            found,
            [
                ("iPhone and iPad backups", "/Users/me/Library/Application Support/MobileSync"),
                ("Mail", "/Users/me/Library/Mail"),
                ("Data of 2 apps", "/Users/me/Library/Containers"),
                ("Shared data of 1 app", "/Users/me/Library/Group Containers"),
                ("2 other folders in your home folder", "/Users/me/Library/Odd"),
                ("1 other folder of the system", "/private/var/db/x"),
            ]
        );
    }

    #[test]
    fn says_nothing_when_only_the_system_is_closed() {
        let data = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let root = target.path().to_owned();
        let scan = Scan::create(data.path(), root.clone(), Options::default()).unwrap();
        let folder = |name| EntryRecord { kind: NodeKind::Directory, size: 0, modified_ms: 1.0, name };
        let list = |id, entries: &[EntryRecord<'_>], is_hidden| {
            scan.record(id, Listing { entries, errors: Vec::new(), is_hidden }).unwrap()
        };
        let found = list(Tree::ROOT, &[folder("home"), folder("system")], false);
        list(found[1].0, &[], true);
        assert_eq!(hidden(&scan, &root.join("home")), None);

        let inside = list(found[0].0, &[folder("Mail")], false);
        list(inside[0].0, &[], true);
        let found = hidden(&scan, &root.join("home")).unwrap();
        assert_eq!(found.at_least_bytes, None); // not a whole disk
        assert_eq!(found.places.len(), 2);
    }
}
