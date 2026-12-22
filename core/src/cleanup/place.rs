//! Whose files are these? Only the user's own are ever offered.

use std::path::{Component, Path};

/// First folders in the home folder where apps and the system keep their files.
const APP_FOLDERS: &[&str] = &["Library", "AppData", "Applications"];

/// What tools install into a project, or a game into its library. Single files
/// in there belong together: without one, the rest breaks.
const INSTALLED: &[&str] = &[
    "node_modules",
    "bower_components",
    "pods",
    "carthage",
    "vendor",
    "venv",
    "virtualenv",
    "site-packages",
    "steamapps",
    "steamlibrary",
];

/// Folders that look like one file to the user: apps, frameworks, photo and music
/// libraries, documents. Taking something out of one damages it.
const PACKAGES: &[&str] = &[
    "app",
    "framework",
    "xcframework",
    "bundle",
    "plugin",
    "appex",
    "kext",
    "dsym",
    "xcarchive",
    "xcodeproj",
    "xcworkspace",
    "playground",
    "docset",
    "photoslibrary",
    "photolibrary",
    "aplibrary",
    "musiclibrary",
    "tvlibrary",
    "localized",
    "imovielibrary",
    "fcpbundle",
    "logicx",
    "band",
    "lrdata",
    "lrlibrary",
    "cocatalog",
    "rtfd",
    "pages",
    "numbers",
    "key",
    "scriv",
    "sparsebundle",
    "backupbundle",
    "pkg",
    "mpkg",
    "workflow",
    "utm",
    "pvm",
    "vmwarevm",
];

/// Trash in a synced folder deletes on every device.
const SYNCED: &[&str] = &["dropbox", "google drive", "box", "box sync", "pcloud drive", "mega"];

/// Files a database writes ahead end in .log too.
const DATABASES: &[&str] = &["leveldb", "indexeddb", "local storage", "session storage"];

pub struct Place<'a> {
    pub home: &'a Path,
}

impl Place<'_> {
    /// In the home folder, but not where apps, tools or a sync service keep things.
    /// Only the folders above count, so `.next` itself still can be one.
    pub fn is_own(&self, path: &Path) -> bool {
        let Some(above) = path.strip_prefix(self.home).ok().and_then(Path::parent) else { return false };
        let is_in_app_folder = above
            .components()
            .next()
            .is_some_and(|first| APP_FOLDERS.iter().any(|name| first.as_os_str() == *name));
        !is_in_app_folder && !names(above).any(|folder| is_closed(&folder))
    }

    /// A log that is no database's journal.
    pub fn is_own_log(&self, path: &Path) -> bool {
        let in_database = names(path).any(|folder| DATABASES.contains(&folder.as_str()));
        !in_database && (self.is_own(path) || path.starts_with(self.home.join("Library/Logs")))
    }
}

/// The names in a path, in lower case.
fn names(path: &Path) -> impl Iterator<Item = String> {
    let named = path.components().filter(|part| matches!(part, Component::Normal(_)));
    named.map(|part| part.as_os_str().to_string_lossy().to_lowercase())
}

/// What no single file should be taken out of. In lower case.
pub fn is_closed(folder: &str) -> bool {
    let is_package = folder.rsplit_once('.').is_some_and(|(_, extension)| PACKAGES.contains(&extension));
    folder.starts_with('.')
        || is_package
        || INSTALLED.contains(&folder)
        || SYNCED.contains(&folder)
        || folder.starts_with("onedrive")
        || folder.starts_with("icloud drive")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_files_and_own_logs() {
        let home = Path::new("/home/me");
        let place = Place { home };
        for (path, is_own, is_own_log) in [
            ("Downloads/a.zip", true, true),
            ("a.zip", true, true),
            ("work/v1.2/a.zip", true, true),
            ("work/.next", true, true),
            ("work/.next/a", false, false),
            ("Library/Logs/a.log", false, true),
            ("Library/Mail/a", false, false),
            ("work/Library/a", true, true),
            ("Applications/X.app/a", false, false),
            ("work/X.app/a", false, false),
            ("work/X.framework/Versions/A/X", false, false),
            ("Pictures/Photos Library.photoslibrary/originals/1/a.heic", false, false),
            ("Music/Music/Media.localized/a.mp3", false, false),
            ("Movies/My Film.fcpbundle/a.mov", false, false),
            ("Documents/Report.pages/Data/a.jpg", false, false),
            ("Dropbox/a", false, false),
            ("OneDrive - Work/a", false, false),
            ("work/node_modules/a", false, false),
            ("work/ios/Pods/a.tar.gz", false, false),
            ("work/leveldb/000003.log", true, false),
            ("Library/Logs/x/IndexedDB/1.log", false, false),
        ] {
            assert_eq!(place.is_own(&home.join(path)), is_own, "{path}");
            assert_eq!(place.is_own_log(&home.join(path)), is_own_log, "{path}");
        }
        assert!(!place.is_own(home));
        assert!(!place.is_own(Path::new("/home/me2/a")));
    }
}
