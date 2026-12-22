use std::{
    collections::HashSet,
    path::{Component, Path, PathBuf},
};

/// The folder someone typed, as an absolute path. Relative paths start at home:
/// where the app was launched from means nothing to them.
pub fn typed_folder(input: &str, home: &Path) -> PathBuf {
    let input = input.trim();
    let in_home = input.strip_prefix('~').filter(|rest| rest.is_empty() || rest.starts_with(['/', '\\']));
    let path = match in_home {
        Some(rest) => home.join(rest.trim_start_matches(['/', '\\'])),
        None => home.join(whole_drive(input)),
    };
    without_dots(&path)
}

/// Windows reads "C:" as the current folder on that drive; people mean the drive.
fn whole_drive(input: &str) -> String {
    match input.as_bytes() {
        [letter, b':', rest @ ..]
            if cfg!(windows)
                && letter.is_ascii_alphabetic()
                && !matches!(rest.first(), Some(b'\\' | b'/')) =>
        {
            format!("{}\\{}", &input[..2], &input[2..])
        }
        _ => input.to_owned(),
    }
}

/// Resolves "." and ".." by name, without asking the disk.
pub fn without_dots(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            // C:\ and c:\ are one drive: keep one spelling, so a rescan matches.
            Component::Prefix(prefix) => clean.push(prefix.as_os_str().to_ascii_uppercase()),
            _ => clean.push(part),
        }
    }
    clean
}

/// Whether `path`, or any folder above it, is in `set`.
pub fn is_covered_by(path: &Path, set: &HashSet<PathBuf>) -> bool {
    !set.is_empty() && path.ancestors().any(|above| set.contains(above))
}

/// Text for the UI. A name that is not valid Unicode shows with replacement marks.
pub fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn typed_folders_on_mac_and_linux() {
        let typed = |input| typed_folder(input, Path::new("/home/me"));
        assert_eq!(typed("~"), Path::new("/home/me"));
        assert_eq!(typed(""), Path::new("/home/me"));
        assert_eq!(typed("~/Downloads/"), Path::new("/home/me/Downloads"));
        assert_eq!(typed("Downloads"), Path::new("/home/me/Downloads"));
        assert_eq!(typed("  /tmp/../usr/. "), Path::new("/usr"));
        assert_eq!(typed("~other"), Path::new("/home/me/~other"));
        assert_eq!(typed("/../.."), Path::new("/"));
    }

    #[cfg(windows)]
    #[test]
    fn typed_folders_on_windows() {
        let typed = |input| typed_folder(input, Path::new(r"C:\Users\me"));
        assert_eq!(typed("C:"), Path::new(r"C:\"));
        assert_eq!(typed(r"d:\"), Path::new(r"D:\"));
        assert_eq!(typed("C:Games"), Path::new(r"C:\Games"));
        assert_eq!(typed("c:/Users/me/../you"), Path::new(r"C:\Users\you"));
        assert_eq!(typed(r"~\Downloads"), Path::new(r"C:\Users\me\Downloads"));
    }

    #[test]
    fn covered_by_a_folder_above_but_not_by_a_similar_name() {
        let set = HashSet::from([PathBuf::from("/a")]);
        assert!(is_covered_by(Path::new("/a/b/c"), &set));
        assert!(is_covered_by(Path::new("/a"), &set));
        assert!(!is_covered_by(Path::new("/ab/c"), &set));
        assert!(!is_covered_by(Path::new("/a"), &HashSet::new()));
    }
}
