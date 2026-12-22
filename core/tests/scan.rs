//! Scans of real folders, from start to saved and reopened.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use bytescape_core::{
    file_types::{Category, Filter, file_types, largest_files},
    model::{Event, ScanStatus},
    scan::{Options, Scan},
    scanner,
    search::search,
};
use common::Fixture;

const FILES: &[(&str, usize)] =
    &[("big/movie.mov", 300_000), ("big/deep/er/note.txt", 5000), ("Файл 🎬.txt", 9000), (".hidden/x", 4000)];

fn names(scan: &Scan, path: &Path) -> Vec<String> {
    scan.folder(path).unwrap().children.into_iter().map(|child| child.name).collect()
}

/// Every folder's size must be the sum of what is in it, and the totals must agree.
fn assert_consistent(scan: &Scan) {
    let mut entries = 1;
    let mut errors = 0;
    for node in scan.folders() {
        let folder = scan.folder(Path::new(&node.path)).unwrap();
        assert_eq!(node.size, folder.children.iter().map(|child| child.size).sum::<u64>(), "{}", node.path);
        assert_eq!(node.total_children, folder.children.len() as u64, "{}", node.path);
        entries += node.total_children;
        errors = errors.max(node.error_count);
    }
    let meta = scan.meta();
    let root = scan.folder(Path::new(&meta.root_path)).unwrap().node;
    assert_eq!(meta.progress.bytes_scanned, root.size);
    assert_eq!(meta.progress.entries_scanned, entries);
    assert_eq!(meta.progress.dirs_scanned + 1, scan.folders().len() as u64);
    assert_eq!(meta.progress.errors, errors);
}

#[test]
fn finds_everything_with_the_largest_first() {
    let fixture = Fixture::new(FILES);
    let scan = fixture.scan();
    assert_eq!(scan.meta().status, ScanStatus::Complete);
    assert_eq!(names(&scan, fixture.home())[0], "big");
    assert_eq!(names(&scan, &fixture.path("big")), ["movie.mov", "deep"]);
    assert_eq!(names(&scan, &fixture.path("big/deep/er")), ["note.txt"]);
    assert_eq!(scan.meta().progress.files_scanned, 4);
    assert_consistent(&scan);
    assert!(scan.folder(&fixture.path("nowhere")).is_err());
}

#[test]
fn a_saved_scan_opens_the_same() {
    let fixture = Fixture::new(FILES);
    let scan = fixture.scan();
    let store = scan.store().to_owned();
    let (meta, folders) = (scan.meta(), scan.folders());
    assert!(Scan::open(&store).is_none(), "in use");
    drop(scan);
    let opened = Scan::open(&store).unwrap();
    assert_eq!(opened.meta(), meta);
    assert_eq!(opened.folders(), folders);
    assert_consistent(&opened);
}

#[test]
fn depth_and_hidden_options() {
    let fixture = Fixture::new(FILES);
    let shallow = fixture.scan_with(Options { max_depth: 1, include_hidden: false });
    assert_eq!(shallow.folders().len(), 2);
    assert_eq!(names(&shallow, fixture.home()), ["Файл 🎬.txt", "big"]);
    assert_consistent(&shallow);
}

#[test]
fn visits_each_entry_once_with_folder_totals() {
    let fixture = Fixture::new(FILES);
    let scan = fixture.scan();
    let mut found = Vec::new();
    scan.visit(|entry| found.push((entry.path(), entry.kind, entry.size))).unwrap();
    assert_eq!(found.len() as u64 + 1, scan.meta().progress.entries_scanned);
    let size_of = |path: &str| found.iter().find(|(at, ..)| *at == fixture.path(path)).unwrap().2;
    assert_eq!(size_of("big"), size_of("big/movie.mov") + size_of("big/deep/er/note.txt"));
}

#[test]
fn trashed_paths_leave_the_scan_and_its_totals() {
    let fixture = Fixture::new(FILES);
    let scan = fixture.scan();
    let before = scan.meta().progress;
    // The second is inside the first, and must not be counted twice.
    let gone = [fixture.path("big"), fixture.path("big/movie.mov"), fixture.path(".hidden/x")];
    let freed = scan.remove(&gone).unwrap();
    let after = scan.meta().progress;
    assert_eq!(before.bytes_scanned - after.bytes_scanned, freed);
    assert_eq!((after.files_scanned, after.dirs_scanned), (1, 1));
    assert_consistent(&scan);
    assert_eq!(scan.remove(&gone).unwrap(), 0, "a second time changes nothing");
    let store = scan.store().to_owned();
    drop(scan);
    let opened = Scan::open(&store).unwrap();
    assert_eq!(opened.meta().progress, after);
    assert_consistent(&opened);
}

#[test]
fn only_recorded_paths_may_go_to_trash() {
    let fixture = Fixture::new(FILES);
    let scan = fixture.scan();
    let root = fixture.home().to_owned();
    let good = [fixture.path("big"), fixture.path("Файл 🎬.txt")];
    assert_eq!(scan.missing(&good).unwrap(), Vec::<PathBuf>::new());
    let bad =
        [root.clone(), root.parent().unwrap().to_owned(), fixture.path("big/other"), PathBuf::from("/")];
    for path in bad {
        assert_eq!(scan.missing(std::slice::from_ref(&path)).unwrap(), [path]);
    }
}

#[test]
fn a_stopped_scan_is_kept_as_cancelled() {
    let fixture = Fixture::new(FILES);
    let options = Options::default();
    let scan = Scan::create(fixture.data.path(), fixture.home().to_owned(), options).unwrap();
    scan.stop();
    let events = Mutex::new(Vec::new());
    scanner::run(&scan, options, &|event| events.lock().unwrap().push(event));
    assert_eq!(scan.meta().status, ScanStatus::Cancelled);
    assert_eq!(scan.meta().progress.entries_scanned, 1, "it looked no further than the folder itself");
    assert!(scan.meta().finished_at.is_some());
    let last = events.into_inner().unwrap().pop().unwrap();
    assert_eq!(last, Event::ScanUpdate { scan: scan.meta() });
}

#[test]
fn a_damaged_store_does_not_open() {
    let fixture = Fixture::new(FILES);
    for file in ["meta.json", "folders.bin", "errors.json", "entries.bin", "lock"] {
        let store = fixture.scan().store().to_owned();
        fs::remove_file(store.join(file)).unwrap();
        assert!(Scan::open(&store).is_none(), "{file}");
    }
}

#[cfg(unix)]
#[test]
fn links_are_not_followed_and_locked_folders_are_reported() {
    use bytescape_core::model::NodeKind;
    use std::os::unix::fs::{PermissionsExt, symlink};
    let fixture = Fixture::new(FILES);
    symlink(fixture.path("big"), fixture.path("link")).unwrap();
    symlink(fixture.home(), fixture.path("big/loop")).unwrap();
    let locked = fixture.path("big/locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let can_read_anything = fs::read_dir(&locked).is_ok(); // running as root
    let scan = fixture.scan();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();

    let root = scan.folder(fixture.home()).unwrap();
    let link = root.children.iter().find(|child| child.name == "link").unwrap();
    assert_eq!((link.kind, link.size), (NodeKind::Symlink, 0));
    assert_consistent(&scan);
    if !can_read_anything {
        assert_eq!(root.node.error_count, 1);
        assert_eq!(root.errors[0].code, "EACCES");
        assert_eq!(Path::new(&root.errors[0].path), locked);
    }
}

#[test]
fn search_puts_names_that_start_with_the_query_first() {
    let fixture =
        Fixture::new(&[("Downloads/movie.mov", 9000), ("a/my-downloads.txt", 90_000), ("b/x.txt", 1)]);
    let scan = fixture.scan();
    let found =
        |query: &str| search(&scan, query, 10).unwrap().into_iter().map(|node| node.name).collect::<Vec<_>>();
    assert_eq!(found("DOWNLOADS")[0], "Downloads");
    assert!(found("downloads").contains(&"my-downloads.txt".to_owned()));
    assert_eq!(found("dwnlds mv"), Vec::<String>::new());
    assert_eq!(found("dwnlds")[0], "Downloads");
    assert_eq!(found("  "), Vec::<String>::new());
    assert_eq!(search(&scan, "o", 1).unwrap().len(), 1);
}

#[test]
fn space_by_type_and_the_largest_files() {
    let fixture = Fixture::new(&[
        ("a.mov", 50_000),
        ("b/B.MOV", 90_000),
        ("b/c.mp3", 20_000),
        ("README", 5000),
        ("d.mp4", 9000),
    ]);
    let scan = fixture.scan();
    let types = file_types(&scan, &Filter::default(), 100).unwrap();
    let progress = scan.meta().progress;
    assert_eq!((types.all.count, types.all.total_size), (progress.files_scanned, progress.bytes_scanned));
    assert_eq!(types.categories.iter().map(|item| item.total.count).sum::<u64>(), 5);
    let extensions: Vec<_> =
        types.extensions.iter().map(|item| (item.extension.as_str(), item.total.count)).collect();
    assert_eq!(extensions, [("mov", 2), ("mp3", 1), ("mp4", 1), ("", 1)]);

    let videos = Filter { category: Some(Category::Videos), ..Filter::default() };
    let names = |filter, offset, limit| {
        let found = largest_files(&scan, filter, offset, limit).unwrap();
        (found.total.count, found.files.into_iter().map(|file| file.name).collect::<Vec<_>>())
    };
    assert_eq!(names(&videos, 0, 2), (3, vec!["B.MOV".into(), "a.mov".into()]));
    assert_eq!(names(&videos, 2, 2), (3, vec!["d.mp4".into()]), "the next page");
    let no_extension = Filter { exact: true, ..Filter::default() };
    assert_eq!(names(&no_extension, 0, 9), (1, vec!["README".into()]));
}

#[test]
fn the_largest_of_many_files() {
    let fixture = Fixture::new(&[]);
    for index in 0..200 {
        // In no particular order, each larger than the one numbered before it.
        fixture.write(&format!("{index}.bin"), &vec![1; index * 77 % 200 * 5000 + 1], 0);
    }
    let found = largest_files(&fixture.scan(), &Filter::default(), 0, 3).unwrap();
    let largest = |rank: usize| (0..200).find(|index| index * 77 % 200 == 200 - rank).unwrap();
    let names: Vec<_> = found.files.into_iter().map(|file| file.name).collect();
    assert_eq!(names, [1, 2, 3].map(|rank| format!("{}.bin", largest(rank))));
    assert_eq!(found.total.count, 200);
}
