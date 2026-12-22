//! Which files on another disk than the one with the home folder are the user's?
//!
//! There is no home folder to go by, and games and programs may be anywhere. So
//! this says yes only to what people make or collect, outside anything that looks
//! like a program or a project.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use super::place::is_closed;
use crate::{
    file_types::{Category, category, extension},
    scan::Found,
};

/// At the top of a disk: Windows, and programs installed there.
const OF_THE_SYSTEM: &[&str] = &[
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "program files (arm)",
    "programdata",
    "system volume information",
    "recovery",
    "msocache",
    "perflogs",
    "boot",
    "efi",
];

/// At any depth: where stores and people put games and programs.
const OF_PROGRAMS: &[&str] = &[
    "appdata",
    "windowsapps",
    "modifiablewindowsapps",
    "wpsystem",
    "wudownloadcache",
    "programs",
    "portableapps",
    "games",
    "xboxgames",
    "epic games",
    "epicgames",
    "gog games",
    "gog galaxy",
    "ea games",
    "origin games",
    "ubisoft",
    "ubisoft game launcher",
    "riot games",
    "rockstar games",
    "battle.net",
    "blizzard",
    "unreal projects",
    "unreal engine",
    "unrealengine",
    "unity projects",
];

/// Files that come with a program or game, and mean that the rest around them does too.
const PROGRAM_PARTS: &[&str] =
    &["exe", "dll", "sys", "ocx", "pak", "ucas", "utoc", "vpk", "bsa", "ba2", "rpf", "assets"];

/// Projects find their files by where they are: code, games, and also films, music and 3D.
const PROJECT_FILES: &[&str] = &[
    "uproject", "uplugin", "sln", "slnx", "csproj", "vcxproj", "godot", "prproj", "aep", "drp", "veg",
    "kdenlive", "blend", "c4d", "flp", "als", "rpp", "cpr",
];
const PROJECT_NAMES: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    ".plastic",
    ".p4config",
    "projectsettings",
    "package.json",
    "cargo.toml",
    "cmakelists.txt",
    "pom.xml",
    "build.gradle",
    "go.mod",
    "pyproject.toml",
];

/// Installers lie around here next to everything else.
const MIXED: &[&str] = &["downloads", "download", "desktop", "installers"];

pub struct OtherDisk {
    /// `D:\`
    top: PathBuf,
    /// Folders with something in them that marks a program or a project.
    marked: HashSet<PathBuf>,
}

impl OtherDisk {
    /// `None` if the scan is on the disk with the home folder, or on one that has no
    /// Trash: a stick, or a drive in the network. Only Windows has disks side by side.
    pub fn of(scanned: &Path, home: &Path) -> Option<Self> {
        let top = other_disk(scanned, home)?;
        Some(Self::with_top(top, scanned))
    }

    pub fn with_top(top: PathBuf, scanned: &Path) -> Self {
        let mut disk = Self { top, marked: HashSet::new() };
        // The scan knows nothing about the folders it is in.
        let above = scanned.ancestors().skip(1).filter(|folder| folder.starts_with(&disk.top));
        for folder in above.map(Path::to_owned).collect::<Vec<_>>() {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                disk.look_at(&folder, &entry.file_name().to_string_lossy());
            }
        }
        disk
    }

    /// Has to see everything in the scan before `is_own` can answer.
    pub fn see(&mut self, found: &Found<'_>) {
        self.look_at(found.folder, found.name);
    }

    fn look_at(&mut self, folder: &Path, name: &str) {
        let extension = extension(name);
        let is_mark = PROGRAM_PARTS.contains(&extension.as_str())
            || PROJECT_FILES.contains(&extension.as_str())
            || PROJECT_NAMES.iter().any(|known| known.eq_ignore_ascii_case(name));
        if is_mark && !self.marked.contains(folder) {
            self.marked.insert(folder.to_owned());
        }
    }

    /// The kinds of files people make or collect. Quick, for a first choice.
    pub fn is_personal(name: &str) -> bool {
        use Category::{Archives, Audio, Documents, Images, Videos};
        matches!(category(&extension(name)), Images | Videos | Audio | Documents | Archives)
    }

    pub fn is_own(&self, path: &Path) -> bool {
        let Some(above) = path.strip_prefix(&self.top).ok().and_then(Path::parent) else { return false };
        let mut folder = self.top.clone();
        for (depth, part) in above.components().enumerate() {
            folder.push(part);
            let name = part.as_os_str().to_string_lossy().to_lowercase();
            let is_known = name.starts_with('$')
                || is_closed(&name)
                || OF_PROGRAMS.contains(&name.as_str())
                || (depth == 0 && OF_THE_SYSTEM.contains(&name.as_str()));
            if is_known || (self.marked.contains(&folder) && !MIXED.contains(&name.as_str())) {
                return false;
            }
        }
        true
    }
}

#[cfg(not(windows))]
fn other_disk(_scanned: &Path, _home: &Path) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn other_disk(scanned: &Path, home: &Path) -> Option<PathBuf> {
    use std::path::{Component, Prefix};

    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;

    /// As Windows calls it.
    const FIXED: u32 = 3;

    let letter = |path: &Path| match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter.to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    };
    let disk = letter(scanned).filter(|disk| letter(home) != Some(*disk))?;
    let top = format!("{}:\\", char::from(disk));
    let wide: Vec<u16> = top.encode_utf16().chain([0]).collect();
    let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
    (kind == FIXED).then(|| scanned.ancestors().last().unwrap_or(scanned).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_people_make_or_collect() {
        for (name, is_personal) in [
            ("film.mov", true),
            ("Photo.JPG", true),
            ("song.mp3", true),
            ("letter.pdf", true),
            ("backup.zip", true),
            ("setup.exe", false),
            ("engine.dll", false),
            ("level1.pak", false),
            ("save.dat", false),
            ("no extension", false),
        ] {
            assert_eq!(OtherDisk::is_personal(name), is_personal, "{name}");
        }
    }

    #[test]
    fn not_where_programs_games_and_projects_are() {
        let top = Path::new("/d");
        let mut disk = OtherDisk::with_top(top.to_owned(), top);
        for marked in [
            "install.res.dll", // some installers leave this at the top: it says nothing
            "Stuff/Racer/racer.exe",
            "Stuff/Shooter/Game/Content/Paks/game.pak",
            "Tools/editor/bin/core.DLL",
            "Downloads/setup.exe",
            "Downloads/tool/tool.exe",
            "Work/MyGame/MyGame.uproject",
            "Work/Unity/ProjectSettings",
            "Work/site/package.json",
            "Films/cut/cut.prproj",
        ] {
            let path = top.join(marked);
            disk.look_at(path.parent().unwrap(), &path.file_name().unwrap().to_string_lossy());
        }
        for (path, is_own) in [
            ("film.mov", true),
            ("Photos/2024/a.jpg", true),
            ("Downloads/film.mov", true),
            ("Downloads/Holiday/film.mov", true),
            ("Stuff/film.mov", true),
            ("Films/film.mov", true),
            ("Photos/Windows/a.jpg", true),
            ("Stuff/Racer/intro.mp4", false),
            ("Stuff/Racer/media/intro.mp4", false),
            ("Stuff/Shooter/Game/Content/Paks/intro.mp4", false),
            ("Tools/editor/bin/sub/help.pdf", false),
            ("Downloads/tool/manual.pdf", false),
            ("Work/MyGame/Content/a.wav", false),
            ("Work/Unity/Assets/a.png", false),
            ("Work/site/public/a.png", false),
            ("Films/cut/media/a.mov", false),
            ("Windows/Web/a.jpg", false),
            ("Program Files/App/a.pdf", false),
            ("program files (x86)/App/a.pdf", false),
            ("Games/Racer/a.mp4", false),
            ("Old/Games/a.mp4", false),
            ("SteamLibrary/steamapps/common/x/a.mp4", false),
            ("Epic Games/x/a.mp4", false),
            ("$RECYCLE.BIN/S-1/a.mov", false),
            ("Users/bob/AppData/Local/a.jpg", false),
            ("OneDrive - Work/a.pdf", false),
            ("web/node_modules/x/a.png", false),
            (".cache/a.jpg", false),
        ] {
            assert_eq!(disk.is_own(&top.join(path)), is_own, "{path}");
        }
        assert!(!disk.is_own(Path::new("/e/film.mov")));
    }
}
