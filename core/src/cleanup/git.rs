//! What git knows about a file. In a project, only what git ignores can go: the
//! rest is the user's work, even if it looks like a copy or an old archive.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use rayon::prelude::*;

#[derive(Default)]
pub struct Projects {
    /// For each folder asked about, the project it is in.
    known: HashMap<PathBuf, Option<PathBuf>>,
}

impl Projects {
    /// The project a file or folder is in: the nearest folder above with a `.git`.
    fn around(&mut self, path: &Path) -> Option<PathBuf> {
        let folder = path.parent()?;
        if let Some(known) = self.known.get(folder) {
            return known.clone();
        }
        let project =
            if folder.join(".git").exists() { Some(folder.to_owned()) } else { self.around(folder) };
        self.known.insert(folder.to_owned(), project.clone());
        project
    }

    /// Those of the paths that are in a project and ignored there. Asks git once per
    /// project: starting it takes longer than its answer.
    pub fn ignored<'a>(&mut self, paths: impl IntoIterator<Item = &'a Path>) -> HashSet<PathBuf> {
        let mut in_projects: HashMap<PathBuf, Vec<&Path>> = HashMap::new();
        for path in paths {
            if let Some(project) = self.around(path) {
                in_projects.entry(project).or_default().push(path);
            }
        }
        in_projects.par_iter().flat_map_iter(|(project, paths)| ignored(project, paths)).collect()
    }

    /// Keeps what is in no project, or ignored there.
    pub fn retain_free<T>(&mut self, items: &mut Vec<T>, path: impl Fn(&T) -> &Path) {
        let ignored = self.ignored(items.iter().map(&path));
        items.retain(|item| self.around(path(item)).is_none() || ignored.contains(path(item)));
    }
}

/// Those of the paths that git ignores. None if git is missing or fails.
fn ignored(project: &Path, paths: &[&Path]) -> Vec<PathBuf> {
    let mut git = Command::new("git");
    git.arg("-C").arg(project).args(["check-ignore", "--stdin", "-z"]);
    git.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut git, CREATE_NO_WINDOW);
    }
    let Ok(mut running) = git.spawn() else { return Vec::new() };
    let input: Vec<u8> =
        paths.iter().flat_map(|path| [path.as_os_str().as_encoded_bytes(), b"\0"].concat()).collect();
    let Some(mut stdin) = running.stdin.take() else { return Vec::new() };
    std::thread::scope(|scope| {
        // Written while its answer is read: either could be waiting for the other.
        scope.spawn(move || drop(stdin.write_all(&input)));
        let Ok(output) = running.wait_with_output() else { return Vec::new() };
        let answer = output.stdout.split(|&byte| byte == 0).filter(|path| !path.is_empty());
        let answer: HashSet<OsString> =
            answer.map(|path| String::from_utf8_lossy(path).into_owned().into()).collect();
        paths.iter().filter(|path| answer.contains(path.as_os_str())).map(|path| path.to_path_buf()).collect()
    })
}
