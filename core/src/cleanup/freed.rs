//! How much space deleting really gives back. Copies can share their space on
//! disk: package managers link one store into every project, and copying a file
//! on a Mac makes no second set of its contents. Deleting one then frees nothing.

use std::{
    io,
    path::{Path, PathBuf},
};

use crate::{disk, scan::Scan};

/// Large files are all looked at, of the rest only a sample: a folder can have
/// hundreds of thousands.
const LARGEST: usize = 200;
const SAMPLE: usize = 800;

/// What deleting these files and folders frees.
pub fn freed(scan: &Scan, paths: &[String]) -> u64 {
    let of_one = |path: &String| {
        let path = Path::new(path);
        match of_folder(scan, path) {
            Ok(Some(bytes)) => bytes,
            _ => disk::own_bytes(path).unwrap_or(0),
        }
    };
    paths.iter().map(of_one).sum()
}

/// `None` if it is not a folder.
fn of_folder(scan: &Scan, folder: &Path) -> io::Result<Option<u64>> {
    // Sizes first, and paths only for the files that are looked at: all of them
    // together would take hundreds of megabytes.
    let mut sizes = Vec::new();
    if !scan.visit_files_in(folder, |_, _, size| sizes.push(size))? {
        return Ok(None);
    }
    let mut largest_first: Vec<_> = (0..sizes.len()).collect();
    largest_first.sort_by_key(|&index| std::cmp::Reverse(sizes[index]));
    let (largest, rest) = largest_first.split_at(sizes.len().min(LARGEST));
    let sample: Vec<_> = rest.iter().copied().step_by(rest.len().div_ceil(SAMPLE).max(1)).collect();

    let mut wanted: Vec<_> = largest.iter().chain(&sample).copied().collect();
    wanted.sort_unstable();
    let paths = paths_of(scan, folder, &wanted)?;
    let own = |index: usize| {
        let path = wanted.binary_search(&index).ok().and_then(|at| paths.get(at));
        let is_own = path.is_some_and(|path| disk::own_bytes(path).unwrap_or(0) > 0);
        if is_own { sizes[index] } else { 0 }
    };
    let total = |indexes: &[usize]| indexes.iter().map(|&index| sizes[index]).sum::<u64>() as f64;
    let sampled = total(&sample);
    let share = if sampled > 0.0 {
        sample.iter().map(|&index| own(index)).sum::<u64>() as f64 / sampled
    } else {
        0.0
    };
    Ok(Some(largest.iter().map(|&index| own(index)).sum::<u64>() + (total(rest) * share) as u64))
}

/// The paths of some files in a folder, by their place in the order of the scan.
fn paths_of(scan: &Scan, folder: &Path, wanted: &[usize]) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::with_capacity(wanted.len());
    let mut index = 0;
    scan.visit_files_in(folder, |id, name, _| {
        if wanted.get(found.len()) == Some(&index) {
            found.push((id, name.to_owned()));
        }
        index += 1;
    })?;
    Ok(found.into_iter().map(|(id, name)| scan.folder_path(id).join(name)).collect())
}
