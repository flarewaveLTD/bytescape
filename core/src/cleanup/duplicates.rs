//! Files with the same contents, whatever they are called.

use std::{
    collections::HashMap,
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read},
    path::Path,
};

use serde::Serialize;

use super::{Candidate, git::Projects, is_in_git, other_disk::OtherDisk, place::Place, rebuildable};
use crate::{
    dates::OwnReads,
    disk,
    file_types::extension,
    model::NodeKind,
    paths::{display, is_covered_by},
    scan::Scan,
};

const MIN_BYTES: u64 = 1024 * 1024;
/// Enough to tell most different files apart without reading them whole.
const START_BYTES: u64 = 64 * 1024;
/// These keep the reading bearable.
const MAX_FILES_OPENED: usize = 5000;
const MAX_BYTES_COMPARED: u64 = 8 * 1024 * 1024 * 1024;
const MAX_SETS: usize = 200;

/// Two or more files with the same contents.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DuplicateSet {
    /// Oldest first: that one is most likely the original.
    pub files: Vec<DuplicateFile>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DuplicateFile {
    pub path: String,
    pub name: String,
    /// What deleting it frees; nothing if it shares its space with another file.
    pub size: u64,
}

impl DuplicateSet {
    /// If only the first one stays.
    pub fn freed(&self) -> u64 {
        self.files.iter().skip(1).map(|file| file.size).sum()
    }
}

/// The user's files that are there more than once, those that free most first.
/// All of their contents are compared: different disk images can start and end alike.
pub fn duplicates(scan: &Scan, home: &Path, own_reads: &OwnReads) -> io::Result<Vec<DuplicateSet>> {
    let other_disk = OtherDisk::of(Path::new(&scan.meta().root_path), home);
    duplicates_with(scan, home, other_disk, own_reads)
}

/// In the home folder, and on `other_disk` if the scan is there.
pub fn duplicates_with(
    scan: &Scan,
    home: &Path,
    mut other_disk: Option<OtherDisk>,
    own_reads: &OwnReads,
) -> io::Result<Vec<DuplicateSet>> {
    let place = Place { home };
    let mut projects = Projects::default();
    let rebuildable = rebuildable(scan, &place, &mut projects, disk::now_ms() as f64).all;
    let mut files = Vec::new();
    scan.visit(|found| {
        if let Some(disk) = &mut other_disk {
            disk.see(found);
        }
        if found.kind != NodeKind::File || found.size < MIN_BYTES {
            return;
        }
        let file = Candidate { path: found.path(), size: found.size, modified_ms: found.modified_ms };
        let is_possible =
            place.is_own(&file.path) || other_disk.is_some() && OtherDisk::is_personal(found.name);
        if is_possible && !is_in_git(&file.path) && !is_covered_by(&file.path, &rebuildable) {
            files.push(file);
        }
    })?;
    files.retain(|file| {
        place.is_own(&file.path) || other_disk.as_ref().is_some_and(|disk| disk.is_own(&file.path))
    });
    let by_size = grouped(files, |file| {
        Some((file.size, extension(&file.path.file_name().unwrap_or_default().to_string_lossy())))
    });
    let mut files: Vec<_> = by_size.into_iter().flatten().collect();
    projects.retain_free(&mut files, |file| &file.path);
    files.sort_by_key(|file| std::cmp::Reverse(file.size));
    files.truncate(MAX_FILES_OPENED);

    let mut alike =
        grouped(files, |file| own_reads.without_counting(&file.path, || fingerprint(&file.path)).ok());
    alike.sort_by_key(|group| std::cmp::Reverse(group[0].size));
    let mut budget = MAX_BYTES_COMPARED;
    let same = alike.into_iter().flat_map(|group| same_contents(group, own_reads, &mut budget));
    let mut sets: Vec<_> = same.filter_map(to_set).collect();
    sets.sort_by(|a, b| b.freed().cmp(&a.freed()).then_with(|| a.files[0].path.cmp(&b.files[0].path)));
    sets.truncate(MAX_SETS);
    Ok(sets)
}

/// Splits files that look alike by what is really in them, each with the oldest first.
fn same_contents(mut files: Vec<Candidate>, own_reads: &OwnReads, budget: &mut u64) -> Vec<Vec<Candidate>> {
    files.sort_by(|a, b| {
        let date = |file: &Candidate| if file.modified_ms > 0.0 { file.modified_ms } else { f64::INFINITY };
        let length = |file: &Candidate| file.path.as_os_str().len();
        date(a).total_cmp(&date(b)).then(length(a).cmp(&length(b))).then_with(|| a.path.cmp(&b.path))
    });
    let mut sets: Vec<Vec<Candidate>> = Vec::new();
    for file in files {
        // Two names of one file are not two files.
        let is_known = |known: &Candidate| same_file::is_same_file(&known.path, &file.path).unwrap_or(true);
        if sets.iter().flatten().any(is_known) {
            continue;
        }
        let same = sets.iter_mut().find(|set| {
            let first = &set[0].path;
            let Some(left) = budget.checked_sub(2 * file.size) else { return false };
            *budget = left;
            own_reads.without_counting(first, || {
                own_reads.without_counting(&file.path, || have_same_contents(first, &file.path))
            })
        });
        match same {
            Some(set) => set.push(file),
            None => sets.push(vec![file]),
        }
    }
    sets
}

/// `None` if there is no copy whose deletion frees anything.
fn to_set(files: Vec<Candidate>) -> Option<DuplicateSet> {
    let with_freed = |file: &Candidate| DuplicateFile {
        path: display(&file.path),
        name: file.path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        size: disk::own_bytes(&file.path).unwrap_or(0),
    };
    let mut files = files.iter().map(with_freed);
    let first = files.next()?;
    let copies = files.filter(|file| file.size > 0);
    let files: Vec<_> = std::iter::once(first).chain(copies).collect();
    (files.len() > 1).then_some(DuplicateSet { files })
}

/// Groups of two or more with the same key. Without a key, a file is left out.
fn grouped<K: Hash + Eq>(
    files: Vec<Candidate>,
    key: impl Fn(&Candidate) -> Option<K>,
) -> Vec<Vec<Candidate>> {
    let mut groups: HashMap<K, Vec<Candidate>> = HashMap::new();
    for file in files {
        if let Some(key) = key(&file) {
            groups.entry(key).or_default().push(file);
        }
    }
    groups.into_values().filter(|group| group.len() > 1).collect()
}

/// The same for the same contents; different for nearly all others.
fn fingerprint(path: &Path) -> io::Result<(u64, u64)> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut start = Vec::new();
    file.take(START_BYTES).read_to_end(&mut start)?;
    let mut hasher = DefaultHasher::new();
    start.hash(&mut hasher);
    Ok((length, hasher.finish()))
}

fn have_same_contents(a: &Path, b: &Path) -> bool {
    compare(a, b).unwrap_or(false)
}

fn compare(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let mut left = a.metadata()?.len();
    if left != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut from_a, mut from_b) = (vec![0; 1024 * 1024], vec![0; 1024 * 1024]);
    while left > 0 {
        let size = left.min(from_a.len() as u64) as usize;
        a.read_exact(&mut from_a[..size])?;
        b.read_exact(&mut from_b[..size])?;
        if from_a[..size] != from_b[..size] {
            return Ok(false);
        }
        left -= size as u64;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_must_match_to_the_last_byte() {
        let folder = tempfile::tempdir().unwrap();
        let mut bytes = vec![5; 2 * 1024 * 1024 + 3];
        let write = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let (a, b, shorter) = (write("a", &bytes), write("b", &bytes), write("s", &bytes[1..]));
        *bytes.last_mut().unwrap() = 6;
        let c = write("c", &bytes);
        assert!(have_same_contents(&a, &b));
        assert!(!have_same_contents(&a, &c));
        assert!(!have_same_contents(&a, &shorter));
        assert!(!have_same_contents(&a, &folder.path().join("gone")));
    }
}
