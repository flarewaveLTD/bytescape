//! What an AI app may ask to move to Trash. The user answers in the window, every time.

use std::path::{Component, Path};

use serde::Serialize;

use crate::model::{NodeKind, ScanNode};

/// More than this nobody checks one by one.
pub const MOST_ITEMS: usize = 100;

/// Shown to the user, who decides.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashRequest {
    pub id: String,
    pub bytes: u64,
    /// The biggest first.
    pub items: Vec<TrashItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrashItem {
    pub path: String,
    pub name: String,
    pub kind: NodeKind,
    pub size: u64,
}

impl From<ScanNode> for TrashItem {
    fn from(node: ScanNode) -> Self {
        Self { path: node.path, name: node.name, kind: node.kind, size: node.size }
    }
}

/// In the home folder. What is inside can go, but nobody means all of it.
const MAIN_FOLDERS: &[&str] = &[
    "Applications",
    "Desktop",
    "Documents",
    "Downloads",
    "Dropbox",
    "Google Drive",
    "Library",
    "Library/Application Support",
    "Library/Containers",
    "Library/Group Containers",
    "Library/Keychains",
    "Library/Mail",
    "Library/Messages",
    "Library/Mobile Documents",
    "Library/Preferences",
    "Movies",
    "Music",
    "OneDrive",
    "Pictures",
    "Public",
    "Videos",
    "AppData",
    "AppData/Local",
    "AppData/LocalLow",
    "AppData/Roaming",
    ".config",
    ".gnupg",
    ".local",
    ".local/share",
    ".ssh",
];

/// At the top of the disk, for all three systems. Nothing in there is the user's to delete.
const SYSTEM_FOLDERS: &[&str] = &[
    "System",
    "Library",
    "private",
    "cores",
    "opt",
    "bin",
    "boot",
    "dev",
    "etc",
    "lib",
    "lib64",
    "proc",
    "root",
    "sbin",
    "snap",
    "srv",
    "sys",
    "usr",
    "var",
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "Recovery",
    "System Volume Information",
];

/// Whether an AI app may not even ask for it. The user can still delete it by hand.
pub fn is_off_limits(path: &Path, home: &Path) -> bool {
    if home.starts_with(path) {
        return true;
    }
    if let Ok(inside) = path.strip_prefix(home) {
        return MAIN_FOLDERS.iter().any(|folder| is_same(inside, Path::new(folder)));
    }
    let names: Vec<_> = path
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    let is_on_disk_of_home = path.components().next() == home.components().next();
    let is_in_system =
        names.first().is_some_and(|top| SYSTEM_FOLDERS.iter().any(|folder| top.eq_ignore_ascii_case(folder)));
    is_on_disk_of_home && (names.len() < 2 || is_in_system)
}

/// Disks of Macs and Windows do not tell "Library" from "library".
fn is_same(a: &Path, b: &Path) -> bool {
    a.as_os_str().len() == b.as_os_str().len()
        && a.components().zip(b.components()).all(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_folders_are_off_limits_and_what_is_in_them_is_not() {
        let (home, top) = if cfg!(windows) { (r"C:\Users\me", r"C:\") } else { ("/Users/me", "/") };
        let is_off = |path: &str| is_off_limits(&Path::new(home).join(path), Path::new(home));
        for path in ["", "Documents", "documents", "Library", "Library/Application Support", "AppData/Local"]
        {
            assert!(is_off(path), "{path}");
        }
        for path in ["Documents/old.zip", "Library/Caches", "Projects", "notes.txt", "AppData/Local/Temp"] {
            assert!(!is_off(path), "{path}");
        }
        let is_off = |path: &str| is_off_limits(&Path::new(top).join(path), Path::new(home));
        for path in ["", "Users", "Applications", "Windows", "Windows/Temp", "usr/lib/x", "swapfile"] {
            assert!(is_off(path), "{path}");
        }
        for path in ["Applications/Old.app", "Games/Old"] {
            assert!(!is_off(path), "{path}");
        }
    }
}
