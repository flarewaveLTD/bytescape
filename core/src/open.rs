//! Whether an item can be opened, or should only be shown in its folder.

use std::{fs, io, path::Path};

use serde::Deserialize;

use crate::file_types::extension;

/// Opening one of these would run it: an app, a script, an installer. They are
/// shown in their folder instead.
const RUNNABLE: &[&str] = &[
    "app", "command", "tool", "sh", "bash", "zsh", "csh", "fish", "py", "rb", "pl", "js", "mjs", "jar",
    "exe", "bat", "cmd", "com", "msi", "ps1", "vbs", "vbe", "wsf", "scr", "lnk", "pif", "reg", "hta",
    "appimage", "run", "bin", "desktop", "pkg", "mpkg", "workflow", "scpt", "terminal", "url", "webloc",
    "inetloc",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// A folder opens; a file is selected in its folder.
    Reveal,
    /// A file opens in its app, unless that would run it.
    Open,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Plan<'a> {
    /// In its app; a folder in the file manager.
    Open(&'a Path),
    /// Shown in its folder.
    Select(&'a Path),
}

/// What to do about a path from a scan, which may be gone by now.
pub fn plan(path: &Path, action: Action) -> io::Result<Plan<'_>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(plan_for(path, metadata.is_dir(), is_executable(&metadata), action)),
        // Deleted since the scan: show the folder it was in.
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Ok(Plan::Open(path.parent().unwrap_or(path)))
        }
        // Protected from this app, not from the file manager.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Ok(Plan::Select(path)),
        Err(error) => Err(error),
    }
}

fn plan_for(path: &Path, is_folder: bool, is_executable: bool, action: Action) -> Plan<'_> {
    let is_runnable =
        path.file_name().is_some_and(|name| RUNNABLE.contains(&extension(&name.to_string_lossy()).as_str()));
    // On a Mac an app is a folder, and opening that starts it.
    let is_plain_folder = is_folder && !(cfg!(target_os = "macos") && is_runnable);
    let is_safe_file = !is_folder && !is_runnable && !is_executable;
    if is_plain_folder || (is_safe_file && action == Action::Open) {
        Plan::Open(path)
    } else {
        Plan::Select(path)
    }
}

#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 != 0
}

#[cfg(windows)]
fn is_executable(_: &fs::Metadata) -> bool {
    false // there the extension decides
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_would_run_is_opened() {
        for (name, is_folder, is_executable, opens) in [
            ("photo.jpg", false, false, true),
            ("folder", true, true, true),
            ("Setup.EXE", false, false, false),
            ("install.command", false, false, false),
            ("tool", false, true, false),
            ("Mail.app", true, true, cfg!(not(target_os = "macos"))),
        ] {
            let path = Path::new(name);
            let expected = if opens { Plan::Open(path) } else { Plan::Select(path) };
            assert_eq!(plan_for(path, is_folder, is_executable, Action::Open), expected, "{name}");
        }
    }

    #[test]
    fn revealing_selects_files_and_opens_folders() {
        let [file, folder] = ["photo.jpg", "folder"].map(Path::new);
        assert_eq!(plan_for(file, false, false, Action::Reveal), Plan::Select(file));
        assert_eq!(plan_for(folder, true, true, Action::Reveal), Plan::Open(folder));
    }
}
