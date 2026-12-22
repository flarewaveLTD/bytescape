//! Keeping, deleting and moving scan data, and moving files to Trash.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    slice,
};

use bytescape_core::{
    agent_trash::TrashRequest,
    app::App,
    error::Error,
    model::{Event, KeepScans, NodeKind, ScanStatus, Theme, TrashJob, TrashStatus},
    scan::Options,
    settings::{STORE_FOLDER, Settings},
};
use common::{Fixture, TestApp, make_older, until};

const FILES: &[(&str, usize)] = &[("a/one.txt", 9000), ("a/two.txt", 5000), ("b/three.txt", 7000)];

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// Makes the saved scan look `days` old.
fn age_scan(store: &Path, days: u64) {
    let path = store.join("meta.json");
    let mut meta: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for field in ["startedAt", "finishedAt"] {
        meta[field] = (meta[field].as_u64().unwrap() - days * 24 * 60 * 60 * 1000).into();
    }
    fs::write(path, meta.to_string()).unwrap();
}

/// Scans, closes the app, and returns where the scan is.
fn saved_scan(fixture: &Fixture, keep: KeepScans) -> PathBuf {
    let TestApp { app, .. } = {
        let test = fixture.start();
        test.app.set_keep_scans(keep).unwrap();
        test.scan_home();
        test
    };
    app.scan(&app.scans()[0].id).unwrap().store().to_owned()
}

#[test]
fn the_last_scan_is_there_again_at_the_next_start() {
    let fixture = Fixture::new(FILES);
    let first = fixture.start();
    first.app.set_keep_scans(KeepScans::OneDay).unwrap();
    let meta = first.scan_home();
    assert_eq!(meta.status, ScanStatus::Complete);
    assert_eq!(meta.progress.files_scanned, 3);
    first.app.quit();
    drop(first);
    assert_eq!(fixture.start().app.scans(), [meta]);
}

#[test]
fn a_new_scan_replaces_the_one_before() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let first = test.scan_home();
    let second = test.scan_home();
    assert_eq!(test.app.scans(), std::slice::from_ref(&second));
    assert_eq!(names(&test.app.scan_root()), [second.id]);
    assert!(test.events().contains(&Event::ScanDeleted { scan_id: first.id }));
}

#[test]
fn a_folder_that_cannot_be_scanned_keeps_the_last_scan() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let meta = test.scan_home();
    let start = |folder: &str| test.app.start_scan(folder, Options::default()).unwrap_err();
    assert!(matches!(start("~/nowhere"), Error::FolderNotFound(_)));
    assert!(matches!(start("~/a/one.txt"), Error::NotAFolder(_)));
    assert_eq!(test.app.scans(), [meta]);
}

#[test]
fn scans_are_kept_as_long_as_chosen() {
    for (keep, age, is_kept) in [
        (KeepScans::OneDay, 0, true),
        (KeepScans::OneDay, 2, false),
        (KeepScans::ThreeDays, 2, true),
        (KeepScans::ThreeDays, 4, false),
        (KeepScans::SevenDays, 6, true),
        (KeepScans::SevenDays, 8, false),
        (KeepScans::UntilNextScan, 300, true),
        (KeepScans::UntilQuit, 0, false),
    ] {
        let fixture = Fixture::new(FILES);
        let store = saved_scan(&fixture, keep);
        age_scan(&store, age);
        let test = fixture.start();
        assert_eq!(test.app.scans().len(), usize::from(is_kept), "{keep:?} after {age} days");
        assert_eq!(store.exists(), is_kept, "{keep:?} after {age} days");
    }
}

#[test]
fn of_several_saved_scans_the_newest_stays() {
    // Two copies of the app each keep the scan they have open.
    for newest_first in [true, false] {
        let fixture = Fixture::new(FILES);
        let copies = [fixture.start(), fixture.start()];
        copies[0].app.set_keep_scans(KeepScans::OneDay).unwrap();
        let stores = copies.each_ref().map(|copy| {
            let id = copy.scan_home().id;
            copy.app.scan(&id).unwrap().store().to_owned()
        });
        drop(copies);
        let [older, newer] = if newest_first { [&stores[1], &stores[0]] } else { [&stores[0], &stores[1]] };
        age_scan(older, 1);
        age_scan(newer, 0);
        let kept = fixture.start().app.scans();
        assert_eq!(kept.iter().map(|scan| newer.ends_with(&scan.id)).collect::<Vec<_>>(), [true]);
        assert!(!older.exists());
    }
}

#[test]
fn nothing_stays_on_disk_after_quitting_unless_asked() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    test.scan_home();
    assert_eq!(names(&test.app.scan_root()).len(), 1);
    test.app.quit();
    assert_eq!(names(&test.app.scan_root()), Vec::<String>::new());
}

#[test]
fn only_what_is_not_in_use_and_not_readable_is_deleted() {
    let fixture = Fixture::new(FILES);
    let root = fixture.setup().default_scan_root;
    // Another copy of the app, with a scan open.
    let other = fixture.start();
    let in_use = other.scan_home().id;
    let folder = |name: &str, file: &str, days| {
        let path = root.join(name);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(file), "x").unwrap();
        make_older(&path, days);
        name.to_owned()
    };
    folder("00000000-0000-4000-8000-000000000001", "lock", 0); // cut short by a crash
    folder("00000000-0000-4000-8000-000000000002", "dirs.bin", 1); // from version 1
    folder(".deleting-00000000-0000-4000-8000-000000000003", "dirs.bin", 1);
    let maybe_in_use = folder("00000000-0000-4000-8000-000000000004", "dirs.bin", 0);
    let not_ours = folder("holiday photos", "a.jpg", 90);
    folder("crash-reports", "old.json", 1);

    let test = fixture.start();
    assert_eq!(test.app.scans(), []);
    let mut left = vec![maybe_in_use, not_ours, in_use];
    left.sort();
    assert_eq!(names(&root), left);
}

#[test]
fn moving_storage_takes_our_data_away_and_leaves_the_rest() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    test.scan_home();
    let first = test.app.scan_root();
    let chosen = fixture.data.path().join("R&D");
    let neighbour = fixture.data.path().join("R");
    fs::create_dir_all(&neighbour).unwrap();
    test.app.set_storage_folder(Some(&chosen)).unwrap();
    assert!(!first.exists());
    assert_eq!(test.app.scans(), []);

    let meta = test.scan_home();
    let second = test.app.scan_root();
    assert_eq!(second, chosen.join(STORE_FOLDER));
    assert_eq!(names(&second), [meta.id]);
    fs::write(second.join("mine.txt"), "keep me").unwrap();
    test.app.set_storage_folder(None).unwrap();
    assert_eq!(names(&second), ["mine.txt"]);
    assert!(neighbour.exists());
    assert_eq!(test.app.scan_root(), first);
    assert_eq!(Settings::load(&fixture.setup().settings), Settings::default());
}

#[test]
fn a_place_on_a_missing_drive_is_emptied_once_it_is_back() {
    let fixture = Fixture::new(FILES);
    let settings = fixture.setup().settings;
    let old = fixture.data.path().join("drive").join(STORE_FOLDER);
    Settings { old_scan_roots: vec![old.clone()], ..Settings::default() }.save(&settings).unwrap();
    fixture.start();
    assert_eq!(Settings::load(&settings).old_scan_roots, std::slice::from_ref(&old));
    fs::create_dir_all(old.join("00000000-0000-4000-8000-000000000001")).unwrap();
    fixture.start();
    assert!(!old.exists());
    assert_eq!(Settings::load(&settings), Settings::default());
}

#[cfg(unix)]
#[test]
fn other_users_cannot_read_scan_data() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    test.scan_home();
    assert_eq!(fs::metadata(test.app.scan_root()).unwrap().permissions().mode() & 0o777, 0o700);
}

// ===== Trash =====

fn last_trash_status(test: &TestApp) -> Option<TrashStatus> {
    test.events().into_iter().rev().find_map(|event| match event {
        Event::TrashUpdate { job } => Some(job.status),
        _ => None,
    })
}

#[test]
fn trashed_files_leave_the_disk_and_the_scan() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let scan = test.scan_home();
    let path = fixture.path("a").display().to_string();
    let job = test.app.trash(&scan.id, &[path.clone(), path]).unwrap();
    assert_eq!((job.status, job.paths.len()), (TrashStatus::Pending, 1));
    assert!(fixture.path("a").exists(), "it can still be undone");
    until(|| last_trash_status(&test) == Some(TrashStatus::Committed));
    assert!(!fixture.path("a").exists());
    assert_eq!(test.app.scans()[0].progress.files_scanned, 1);
    assert!(!test.app.undo_trash(&job.id), "too late");
}

#[test]
fn an_undone_job_touches_nothing() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let scan = test.scan_home();
    let job = test.app.trash(&scan.id, &[fixture.path("a").display().to_string()]).unwrap();
    assert!(test.app.undo_trash(&job.id));
    until(|| last_trash_status(&test) == Some(TrashStatus::Cancelled));
    std::thread::sleep(fixture.setup().undo_window * 2);
    assert!(fixture.path("a/one.txt").exists());
    assert_eq!(test.app.scans(), [scan]);
}

#[test]
fn a_failed_move_is_reported_and_the_scan_stays_right() {
    let fixture = Fixture::new(FILES);
    let mut setup = fixture.setup();
    setup.move_to_trash = |files| {
        fs::remove_dir_all(&files[0]).unwrap();
        Err("the second one failed".into())
    };
    let (send, events) = std::sync::mpsc::channel();
    let app = std::sync::Arc::new(App::new(setup, move |event| drop(send.send(event))));
    app.open_saved();
    let id = app.start_scan("~", Options::default()).unwrap().id;
    until(|| !app.scan(&id).unwrap().is_running());
    app.trash(&id, &["a", "b"].map(|name| fixture.path(name).display().to_string())).unwrap();
    let failed = events.iter().find_map(|event| match event {
        Event::TrashUpdate { job } if job.status == TrashStatus::Failed => Some(job),
        _ => None,
    });
    assert_eq!(failed.unwrap().error.unwrap(), "the second one failed");
    assert_eq!(app.scans()[0].progress.files_scanned, 1, "only what is still there");
}

#[test]
fn nothing_outside_the_scan_can_go_to_trash() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let scan = test.scan_home();
    let outside = fixture.setup().settings.display().to_string();
    let inside = fixture.path("a").display().to_string();
    for paths in
        [vec![], vec![outside.clone()], vec![inside, outside], vec![fixture.home().display().to_string()]]
    {
        assert!(matches!(test.app.trash(&scan.id, &paths), Err(Error::NotInScan(_))), "{paths:?}");
    }
    assert!(matches!(test.app.trash("no such scan", &[]), Err(Error::NoScan)));
}

// ===== AI apps asking to delete =====

const FOR_AGENTS: &[(&str, usize)] =
    &[("Movies/old.mov", 90_000), ("Movies/new.mov", 5000), ("build/a/x.o", 7000), ("build/y.o", 2000)];

fn last_request(test: &TestApp) -> Option<TrashRequest> {
    test.events().into_iter().rev().find_map(|event| match event {
        Event::TrashAsked { request } => Some(request),
        _ => None,
    })
}

/// Asks the way an AI app does, and answers the way the user does.
fn asked(test: &TestApp, paths: &[String], yes: bool) -> Result<TrashJob, Error> {
    let scan = test.app.scans()[0].id.clone();
    let before = last_request(test);
    std::thread::scope(|threads| {
        let answer = threads.spawn(|| test.app.ask_to_trash(&scan, paths));
        until(|| last_request(test) != before || answer.is_finished());
        if let Some(request) = last_request(test).filter(|request| Some(request) != before.as_ref()) {
            test.app.answer_trash("another one", !yes);
            test.app.answer_trash(&request.id, yes);
        }
        answer.join().unwrap()
    })
}

#[test]
fn an_agent_deletes_only_what_the_user_says_yes_to() {
    let fixture = Fixture::new(FOR_AGENTS);
    let test = fixture.start();
    test.scan_home();
    let [movie, build, inside] =
        ["Movies/old.mov", "build", "build/a"].map(|path| fixture.path(path).display().to_string());

    let refused = asked(&test, slice::from_ref(&movie), true);
    assert!(matches!(refused, Err(Error::AgentsMayNotTrash)), "off at the start");
    assert_eq!(last_request(&test), None, "so the user is not even asked");

    test.app.let_agents_trash(true);
    assert!(matches!(asked(&test, slice::from_ref(&movie), false), Err(Error::UserSaidNo)));
    assert!(fixture.path("Movies/old.mov").exists());

    let wanted = [inside.clone(), build.clone(), movie.clone(), build.clone()];
    let job = asked(&test, &wanted, true).unwrap();
    assert_eq!((job.status, job.paths), (TrashStatus::Committed, vec![movie.clone(), build.clone()]));
    let request = last_request(&test).unwrap();
    let shown: Vec<_> = request.items.iter().map(|item| (item.name.as_str(), item.kind)).collect();
    assert_eq!(
        shown,
        [("old.mov", NodeKind::File), ("build", NodeKind::Directory)],
        "biggest first, each once"
    );
    assert_eq!(request.bytes, request.items.iter().map(|item| item.size).sum::<u64>());
    assert_eq!(job.freed_bytes, Some(request.bytes));
    assert!(!fixture.path("Movies/old.mov").exists() && !fixture.path("build").exists());
    assert!(fixture.path("Movies/new.mov").exists());
    assert_eq!(test.app.scans()[0].progress.files_scanned, 1);
    assert!(matches!(asked(&test, &[movie], true), Err(Error::NotInScan(_))), "gone already");

    test.app.stop_agents();
    assert!(!test.app.agents_may_trash(), "ending access ends this too");
    let saved = fs::read_to_string(fixture.setup().settings).unwrap_or_default();
    assert!(!saved.to_lowercase().contains("trash"), "never saved: off again at the next start");
}

#[test]
fn an_agent_cannot_even_ask_for_some_things() {
    let mut files = vec![("Documents/plan.txt", 100)];
    let many: Vec<_> = (0..=100).map(|number| format!("many/{number}.txt")).collect();
    files.extend(many.iter().map(|name| (name.as_str(), 10)));
    let fixture = Fixture::new(&files);
    let test = fixture.start();
    test.scan_home();
    test.app.let_agents_trash(true);
    let path = |inside: &str| fixture.path(inside).display().to_string();
    assert!(matches!(asked(&test, &[path("Documents")], true), Err(Error::OffLimits(_))));
    let mixed = [path("Documents"), path("many/1.txt")];
    assert!(matches!(asked(&test, &mixed, true), Err(Error::OffLimits(_))), "all or nothing");
    assert!(matches!(asked(&test, &[], true), Err(Error::NotInScan(_))));
    assert!(matches!(asked(&test, &[path("")], true), Err(Error::NotInScan(_))), "the scanned folder itself");
    let around =
        format!("{}/../{}/Documents/plan.txt", path(""), fixture.home().file_name().unwrap().display());
    assert!(matches!(asked(&test, &[around], true), Err(Error::NotInScan(_))));
    let many: Vec<_> = many.iter().map(|name| path(name)).collect();
    assert!(matches!(asked(&test, &many, true), Err(Error::TooMany(100))));
    assert_eq!(last_request(&test), None);
    assert!(fixture.path("Documents/plan.txt").exists());
}

#[test]
fn no_answer_is_a_no() {
    let fixture = Fixture::new(FOR_AGENTS);
    let mut setup = fixture.setup();
    setup.answer_window = std::time::Duration::from_millis(300);
    let test = fixture.start_with(setup);
    let scan = test.scan_home();
    test.app.let_agents_trash(true);
    let path = [fixture.path("build").display().to_string()];
    std::thread::scope(|threads| {
        let first = threads.spawn(|| test.app.ask_to_trash(&scan.id, &path));
        until(|| last_request(&test).is_some());
        assert!(matches!(test.app.ask_to_trash(&scan.id, &path), Err(Error::StillAsking)));
        assert!(matches!(first.join().unwrap(), Err(Error::NoAnswer)));
    });
    let request = last_request(&test).unwrap();
    assert!(test.events().contains(&Event::TrashAnswered { id: request.id.clone(), job: None }));
    test.app.answer_trash(&request.id, true);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(fixture.path("build/y.o").exists(), "a yes that comes too late does nothing");

    // Turned off while the question is still open.
    let request = std::thread::scope(|threads| {
        let answer = threads.spawn(|| test.app.ask_to_trash(&scan.id, &path));
        until(|| last_request(&test).as_ref() != Some(&request));
        let request = last_request(&test).unwrap();
        test.app.let_agents_trash(false);
        test.app.answer_trash(&request.id, true);
        assert!(matches!(answer.join().unwrap(), Err(Error::AgentsMayNotTrash)));
        request
    });
    assert!(test.events().contains(&Event::TrashAnswered { id: request.id, job: None }));
    assert!(fixture.path("build/y.o").exists());
}

#[test]
fn a_window_can_show_before_the_saved_scan_is_open() {
    let fixture = Fixture::new(FILES);
    let last = fixture.start();
    last.app.set_keep_scans(KeepScans::OneDay).unwrap();
    let meta = last.scan_home();
    drop(last);
    let app = std::sync::Arc::new(App::new(fixture.setup(), |_| {}));
    let (send, scans) = std::sync::mpsc::channel();
    let asked = std::sync::Arc::clone(&app);
    std::thread::spawn(move || send.send(asked.scans()));
    // Waits for the answer instead of saying that there is none.
    assert!(scans.recv_timeout(std::time::Duration::from_millis(100)).is_err());
    app.open_saved();
    assert_eq!(scans.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), [meta]);
}

#[test]
fn the_look_is_known_at_the_next_start() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    assert_eq!(test.app.theme(), None, "as the system looks");
    test.app.set_theme(Theme::Light).unwrap();
    drop(test);
    // Before anything else is: the window needs it first.
    assert_eq!(App::new(fixture.setup(), |_| {}).theme(), Some(Theme::Light));
}
