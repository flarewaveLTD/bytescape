//! A home folder to scan and a place for scan data, both temporary.
#![allow(dead_code, reason = "each test file uses its own part")]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

use bytescape_core::{
    app::{App, Setup},
    model::{Event, ScanMeta},
    scan::{Options, Scan},
    scanner,
    settings::STORE_FOLDER,
};
use tempfile::TempDir;

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Fixture {
    home: TempDir,
    pub data: TempDir,
}

impl Fixture {
    /// Files with their sizes, "/" between folders.
    pub fn new(files: &[(&str, usize)]) -> Self {
        let fixture = Self { home: TempDir::new().unwrap(), data: TempDir::new().unwrap() };
        files.iter().for_each(|(path, size)| fixture.write(path, &vec![1; *size], 0));
        fixture
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    pub fn path(&self, inside: &str) -> PathBuf {
        let parts = inside.split('/').filter(|part| !part.is_empty());
        parts.fold(self.home().to_owned(), |path, part| path.join(part))
    }

    pub fn write(&self, path: &str, contents: &[u8], age_days: u32) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        make_older(&path, age_days);
    }

    pub fn scan_with(&self, options: Options) -> Scan {
        let scan = Scan::create(self.data.path(), self.home().to_owned(), options).unwrap();
        scanner::run(&scan, options, &|_| {});
        scan
    }

    pub fn scan(&self) -> Scan {
        self.scan_with(Options::default())
    }

    pub fn setup(&self) -> Setup {
        Setup {
            home: self.home().to_owned(),
            settings: self.data.path().join("settings.json"),
            default_scan_root: self.data.path().join("tmp").join(STORE_FOLDER),
            undo_window: Duration::from_millis(100),
            answer_window: Duration::from_secs(20),
            // Never the real Trash.
            move_to_trash: |files| {
                files.iter().try_for_each(|path| match path.is_dir() {
                    true => fs::remove_dir_all(path).map_err(|error| error.to_string()),
                    false => fs::remove_file(path).map_err(|error| error.to_string()),
                })
            },
        }
    }

    pub fn start(&self) -> TestApp {
        self.start_with(self.setup())
    }

    pub fn start_with(&self, setup: Setup) -> TestApp {
        let events = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&events);
        let app = App::new(setup, move |event| heard.lock().unwrap().push(event));
        app.open_saved();
        TestApp { app: Arc::new(app), events }
    }
}

pub struct TestApp {
    pub app: Arc<App>,
    events: Arc<Mutex<Vec<Event>>>,
}

impl TestApp {
    pub fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    pub fn scan_home(&self) -> ScanMeta {
        let id = self.app.start_scan("~", Options::default()).unwrap().id;
        let scan = self.app.scan(&id).unwrap();
        until(|| !scan.is_running());
        // The last thing a scan does is to say so.
        until(|| self.events().contains(&Event::ScanUpdate { scan: scan.meta() }));
        scan.meta()
    }
}

pub fn until(check: impl Fn() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(started.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Sets when a file or folder was last changed.
pub fn make_older(path: &Path, days: u32) {
    let time = SystemTime::now() - DAY * days;
    let mut options = fs::File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000; // needed to open a folder
        options.write(true).custom_flags(BACKUP_SEMANTICS);
    }
    #[cfg(unix)]
    options.read(true);
    options.open(path).unwrap().set_modified(time).unwrap();
}
