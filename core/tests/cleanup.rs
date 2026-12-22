//! What is offered for cleanup in a home folder with a bit of everything.

mod common;

use std::{fs, process::Command};

use bytescape_core::{
    cleanup::{OtherDisk, Suggestion, duplicates, duplicates_with, suggest},
    dates::{OwnReads, file_dates},
};
use common::{Fixture, make_older};

const MB: usize = 1024 * 1024;

/// A folder with one file in it, untouched for some days.
fn folder(home: &Fixture, path: &str, age_days: u32) {
    home.write(&format!("{path}/file.bin"), &[1; 5000], age_days);
    make_older(&home.path(path), age_days);
}

fn suggestions(home: &Fixture) -> Vec<Suggestion> {
    suggest(&home.scan(), home.home()).unwrap()
}

/// For each set the paths of its files inside the home folder.
fn duplicate_sets(home: &Fixture) -> Vec<Vec<String>> {
    let sets = duplicates(&home.scan(), home.home(), &OwnReads::default()).unwrap();
    let inside = |path: &str| {
        let path = std::path::Path::new(path).strip_prefix(home.home()).unwrap();
        path.iter().map(|name| name.to_str().unwrap()).collect::<Vec<_>>().join("/")
    };
    sets.iter().map(|set| set.files.iter().map(|file| inside(&file.path)).collect()).collect()
}

fn offered(home: &Fixture, suggestions: &[Suggestion], path: &str) -> bool {
    let path = home.path(path);
    suggestions
        .iter()
        .flat_map(|item| &item.paths)
        .any(|offered| std::path::Path::new(offered).starts_with(&path))
}

#[test]
fn old_project_output_is_offered_once_and_ticked() {
    let home = Fixture::new(&[("app/package.json", 1), ("repo/package.json", 1)]);
    folder(&home, "app/node_modules/nested/node_modules", 90);
    make_older(&home.path("app/node_modules/nested"), 90);
    make_older(&home.path("app/node_modules"), 90);
    home.write("repo/.gitignore", b"build\n", 0);
    folder(&home, "repo/build", 90);
    folder(&home, "repo/dist", 90);
    assert!(Command::new("git").args(["init", "-q"]).arg(home.path("repo")).status().unwrap().success());

    let found = suggestions(&home);
    let mut reasons: Vec<_> =
        found.iter().map(|item| (item.name.as_str(), item.reason.as_str(), item.safe)).collect();
    reasons.sort();
    // Not dist: git does not ignore it, so it could be sources.
    assert_eq!(
        reasons,
        [("build", "Rebuildable · build output", true), ("node_modules", "Rebuildable · npm install", true)]
    );
}

#[test]
fn output_in_use_synced_or_of_a_tool_is_left_alone() {
    let home = Fixture::new(&[
        ("recent/package.json", 1),
        ("Dropbox/app/package.json", 1),
        (".tool/app/package.json", 1),
    ]);
    folder(&home, "recent/node_modules", 90);
    folder(&home, "recent/node_modules/used-today", 0);
    make_older(&home.path("recent/node_modules"), 90);
    folder(&home, "no-project/node_modules", 90);
    folder(&home, "Dropbox/app/node_modules", 90);
    folder(&home, ".tool/app/node_modules", 90);
    // A copy in there is part of a build, not one of the user's files.
    for path in ["recent/node_modules/used-today/lib.bin", "lib.bin"] {
        home.write(path, &vec![1; 2 * MB], 3);
    }
    assert_eq!(duplicate_sets(&home), Vec::<Vec<String>>::new());
}

#[test]
fn known_caches_are_ticked_only_if_nothing_used_them_lately() {
    let home = Fixture::new(&[(".npm/_cacache/x", 5000)]);
    let of_npm = || {
        let found = suggestions(&home);
        assert_eq!(found.len(), 1);
        (found[0].reason.clone(), found[0].safe)
    };
    assert_eq!(of_npm(), ("npm cache · downloaded again · used lately".to_owned(), false));
    make_older(&home.path(".npm/_cacache"), 40);
    assert_eq!(of_npm(), ("npm cache · downloaded again".to_owned(), true));
}

#[test]
fn only_the_providers_of_terraform_go_not_the_chosen_workspace() {
    let home = Fixture::new(&[("infra/.terraform.lock.hcl", 1), ("infra/.terraform/environment", 10)]);
    folder(&home, "infra/.terraform/providers", 90);
    let found = suggestions(&home);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].path, home.path("infra/.terraform/providers").display().to_string());
    assert!(found[0].safe);
}

/// A git project with these files ignored.
fn project(home: &Fixture, path: &str, ignored: &str) {
    home.write(&format!("{path}/.gitignore"), ignored.as_bytes(), 0);
    assert!(Command::new("git").args(["init", "-q"]).arg(home.path(path)).status().unwrap().success());
}

#[test]
fn the_files_of_a_project_are_left_alone_unless_git_ignores_them() {
    let home = Fixture::new(&[]);
    project(&home, "work", "/output\n");
    let (clip, archive) = (vec![1; 2 * MB], vec![2; 51 * MB]);
    home.write("clip.mov", &clip, 90);
    for folder in ["work/data", "work/output/Фото"] {
        home.write(&format!("{folder}/clip.mov"), &clip, 3);
        home.write(&format!("{folder}/old.zip"), &archive, 120 + folder.len() as u32);
        home.write(&format!("{folder}/old.log"), &[3; 5000], 120);
    }
    let found = suggestions(&home);
    assert!(!offered(&home, &found, "work/data"), "{found:?}");
    for name in ["old.zip", "old.log"] {
        assert!(offered(&home, &found, &format!("work/output/Фото/{name}")), "{name}");
    }
    assert_eq!(duplicate_sets(&home), [["clip.mov", "work/output/Фото/clip.mov"]]);
}

#[test]
fn space_that_is_shared_is_not_promised() {
    let home = Fixture::new(&[("app/package.json", 1), ("linked/package.json", 1)]);
    fs::create_dir_all(home.path("store")).unwrap();
    for index in 0..1500 {
        // One in four files of the app is its own, the others are links to a store.
        let name = format!("{index}.js");
        home.write(&format!("store/{name}"), &[1; 5000], 90);
        let link = |project: &str| {
            let folder = home.path(&format!("{project}/node_modules"));
            fs::create_dir_all(&folder).unwrap();
            fs::hard_link(home.path(&format!("store/{name}")), folder.join(&name)).unwrap();
        };
        link("linked");
        if index % 4 == 0 {
            home.write(&format!("app/node_modules/{name}"), &[1; 5000], 90);
        } else {
            link("app");
        }
    }
    for project in ["app", "linked"] {
        make_older(&home.path(&format!("{project}/node_modules")), 90);
    }
    let found = suggestions(&home);
    assert_eq!(found.len(), 1, "one frees nothing at all: {found:?}");
    assert_eq!(found[0].path, home.path("app/node_modules").display().to_string());
    let one_file = home.scan().folder(&home.path("store")).unwrap().children[0].size;
    let (own, promised) = (375.0 * one_file as f64, found[0].size as f64);
    assert!((promised / own - 1.0).abs() < 0.1, "{promised} instead of about {own}");
}

#[cfg(target_os = "macos")]
#[test]
fn a_copy_that_shares_its_space_is_not_offered() {
    let home = Fixture::new(&[]);
    home.write("Movies/clip.mov", &vec![1; 2 * MB], 90);
    // The way Finder copies.
    let copied = Command::new("cp")
        .arg("-c")
        .args([home.path("Movies/clip.mov"), home.path("clip copy.mov")])
        .status();
    assert!(copied.unwrap().success());
    assert_eq!(duplicate_sets(&home), Vec::<Vec<String>>::new());
    fs::write(home.path("clip 3.mov"), fs::read(home.path("Movies/clip.mov")).unwrap()).unwrap();
    // One of the two that share their space stands for both.
    let sets = duplicate_sets(&home);
    assert_eq!((sets.len(), sets[0].len(), sets[0][1].as_str()), (1, 2, "clip 3.mov"), "{sets:?}");
}

#[test]
fn only_large_old_archives_of_the_user_are_offered_and_never_ticked() {
    let home = Fixture::new(&[]);
    let large = vec![1; 51 * MB];
    home.write("Downloads/old.zip", &large, 120);
    home.write("Downloads/new.zip", &large, 5);
    home.write("Downloads/small.zip", &large[..MB], 120);
    home.write("Library/App/data.zip", &large, 120);
    let found = suggestions(&home);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].reason, "Large archive · 4 mo old · may be your only copy");
    assert!(!found[0].safe);
}

#[test]
fn copies_are_found_whatever_their_name_with_the_oldest_first() {
    let home = Fixture::new(&[("tiny/a.mov", 1000), ("tiny/b/a.mov", 1000)]);
    let clip = vec![1; 2 * MB];
    let mut almost = clip.clone();
    *almost.last_mut().unwrap() = 2;
    home.write("Movies/clip.mov", &clip, 30);
    home.write("Desktop/clip (1).mov", &clip, 3);
    home.write("Desktop/Фильм.mov", &clip, 9);
    home.write("Desktop/other/clip.mov", &almost, 3);
    home.write("Downloads/large.zip", &vec![3; 3 * MB], 5);
    home.write("Downloads/large (2).zip", &vec![3; 3 * MB], 4);
    // Taking a file out of these would break them.
    home.write("Pictures/Photos Library.photoslibrary/originals/clip.mov", &clip, 3);
    home.write("work/ios/React.framework/Versions/A/clip.mov", &clip, 3);
    // One file with two names.
    fs::create_dir_all(home.path("linked")).unwrap();
    fs::hard_link(home.path("Desktop/other/clip.mov"), home.path("linked/clip.mov")).unwrap();
    assert_eq!(
        duplicate_sets(&home),
        [
            vec!["Movies/clip.mov", "Desktop/Фильм.mov", "Desktop/clip (1).mov"],
            vec!["Downloads/large.zip", "Downloads/large (2).zip"],
        ]
    );
}

#[test]
fn finding_duplicates_does_not_change_when_they_were_read() {
    let home = Fixture::new(&[("a.mov", 2 * MB), ("b.mov", 2 * MB)]);
    let paths = ["a.mov", "b.mov"].map(|name| home.path(name).display().to_string());
    let own_reads = OwnReads::default();
    let shown = || file_dates(home.home(), &paths, &own_reads);
    let before = shown();
    assert_eq!(duplicates(&home.scan(), home.home(), &own_reads).unwrap().len(), 1);
    assert_eq!(shown(), before);
}

#[test]
fn old_logs_are_offered_together_but_never_those_of_a_database() {
    let home = Fixture::new(&[]);
    for (path, age) in
        [("logs/a/1.log", 100), ("logs/2.log", 100), ("logs/new.log", 2), ("db/leveldb/3.log", 100)]
    {
        home.write(path, &[1; 3000], age);
    }
    let found = suggestions(&home);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].name.as_str(), found[0].paths.len(), found[0].safe), ("2 old .log files", 2, false));
    assert_eq!(found[0].path, home.path("logs").display().to_string());
}

#[test]
fn what_is_gone_since_the_scan_is_not_offered() {
    let home = Fixture::new(&[(".npm/_cacache/x", 5000), (".gradle/caches/x", 90_000)]);
    let scan = home.scan();
    let names = || suggest(&scan, home.home()).unwrap().into_iter().map(|item| item.name);
    assert_eq!(names().collect::<Vec<_>>(), ["caches", "_cacache"], "largest first");
    fs::remove_dir_all(home.path(".npm")).unwrap();
    assert_eq!(names().collect::<Vec<_>>(), ["caches"]);
    assert!(offered(&home, &suggest(&scan, home.home()).unwrap(), ".gradle"));
}

#[test]
fn on_another_disk_only_personal_files_outside_programs_are_duplicates() {
    // Stands in for D:, with the home folder somewhere else.
    let disk = Fixture::new(&[
        ("Racer/racer.exe", 1),
        ("Work/MyGame/MyGame.uproject", 1),
        ("Downloads/setup.exe", 1),
        ("Tool/lib/tool.dll", 1),
    ]);
    let film = vec![7; 2 * MB];
    for path in [
        "Photos/film.mov",
        "Downloads/film (1).mov",
        "Racer/media/film.mov",
        "Work/MyGame/Content/film.mov",
        "Program Files/App/film.mov",
        "Games/Other/film.mov",
        "Tool/lib/film.mov",
    ] {
        disk.write(path, &film, 5);
    }
    // Not something people make.
    disk.write("a/level.dat", &vec![8; 2 * MB], 5);
    disk.write("b/level.dat", &vec![8; 2 * MB], 5);

    let home = std::path::Path::new("/nobody");
    let found = |scan: &bytescape_core::scan::Scan, scanned: &std::path::Path| {
        let other = OtherDisk::with_top(disk.home().to_owned(), scanned);
        let sets = duplicates_with(scan, home, Some(other), &OwnReads::default()).unwrap();
        let mut paths: Vec<_> = sets.into_iter().flat_map(|set| set.files).map(|file| file.path).collect();
        paths.sort();
        paths
    };
    let scan = disk.scan();
    let path = |path: &str| bytescape_core::paths::display(&disk.path(path));
    assert_eq!(found(&scan, disk.home()), [path("Downloads/film (1).mov"), path("Photos/film.mov")]);
    // Without a disk of that kind, only the home folder counts.
    assert_eq!(duplicates_with(&scan, home, None, &OwnReads::default()).unwrap(), []);

    // Only a folder of the game is scanned: what marks it is above that.
    disk.write("Racer/media/again.mov", &film, 5);
    let media = disk.path("Racer/media");
    let app = disk.start();
    let id = app.app.start_scan(&media.to_string_lossy(), Default::default()).unwrap().id;
    let scan = app.app.scan(&id).unwrap();
    while scan.is_running() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(found(&scan, &media), Vec::<String>::new());
}
