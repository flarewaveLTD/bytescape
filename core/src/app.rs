//! What the app does, for any UI: runs scans, keeps the last one for as long as
//! the user wants, and moves files to Trash.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

use uuid::Uuid;

use crate::{
    agent_trash::{self, TrashItem, TrashRequest},
    dates::OwnReads,
    disk,
    error::{Error, Result},
    model::{Event, KeepScans, ScanMeta, StorageSettings, Theme, TrashJob, TrashStatus},
    paths::{display, typed_folder},
    scan::{Options, Scan},
    scanner,
    settings::{STORE_FOLDER, Settings},
};

/// A big scan stores about a gigabyte, usually on the drive being scanned.
const MIN_FREE_TO_START: u64 = 2 * 1024 * 1024 * 1024;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// A store this old that still cannot be read never will be.
const BEING_CREATED: Duration = Duration::from_secs(60 * 60);
/// Where versions before 2.0 wrote those.
const CRASH_REPORTS: &str = "crash-reports";
/// How long quitting waits for a running scan to stop and be saved.
const QUIT_WAIT: Duration = Duration::from_secs(3);

pub type MoveToTrash = fn(&[PathBuf]) -> std::result::Result<(), String>;

/// Where things are, and what differs in tests.
#[derive(Clone)]
pub struct Setup {
    pub home: PathBuf,
    pub settings: PathBuf,
    pub default_scan_root: PathBuf,
    pub undo_window: Duration,
    /// How long an AI app waits for the user. Not longer than such apps wait for us.
    pub answer_window: Duration,
    pub move_to_trash: MoveToTrash,
}

impl Setup {
    /// `None` for a user without a home folder.
    pub fn of_this_user() -> Option<Self> {
        let home = std::env::home_dir().filter(|home| home.is_absolute())?;
        Some(Self {
            settings: home.join(".disk-space-visualizer").join("settings.json"),
            default_scan_root: std::env::temp_dir().join(STORE_FOLDER),
            undo_window: Duration::from_secs(6),
            answer_window: Duration::from_secs(90),
            move_to_trash,
            home,
        })
    }

    pub fn scan_root(&self, settings: &Settings) -> PathBuf {
        settings.scan_root.clone().unwrap_or_else(|| self.default_scan_root.clone())
    }
}

pub struct App {
    setup: Setup,
    emit: Box<dyn Fn(Event) + Send + Sync>,
    state: Mutex<State>,
    /// Trash jobs that can still be undone: sending cancels.
    undo: Mutex<HashMap<String, mpsc::Sender<()>>>,
    /// What an AI app asked for, until the user answers.
    asked: Mutex<Option<Asked>>,
    /// Set once the saved scans are open.
    opened: OnceLock<()>,
    pub own_reads: OwnReads,
}

struct State {
    settings: Settings,
    /// Newest first.
    scans: Vec<Arc<Scan>>,
    /// What an AI app has to know to read scans. `None`: none may. Never saved,
    /// so that closing the app ends all access.
    agent_key: Option<String>,
    /// Whether an AI app may ask to move files to Trash. Never saved either.
    agents_may_trash: bool,
}

struct Asked {
    id: String,
    answer: mpsc::Sender<bool>,
}

impl App {
    /// Quick, so a window can show at once. `open_saved` has to follow.
    pub fn new(setup: Setup, emit: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let settings = Settings::load(&setup.settings);
        Self {
            setup,
            emit: Box::new(emit),
            state: Mutex::new(State {
                settings,
                scans: Vec::new(),
                agent_key: None,
                agents_may_trash: false,
            }),
            undo: Mutex::default(),
            asked: Mutex::default(),
            opened: OnceLock::new(),
            own_reads: OwnReads::default(),
        }
    }

    /// Opens the scan kept from last time, then deletes what is no longer wanted.
    /// Whoever needs to know about scans waits for the first part.
    pub fn open_saved(&self) {
        let (mut scans, broken) = saved_scans(&self.scan_root());
        let kept = match self.state().settings.keep_scans {
            KeepScans::UntilQuit => 0, // the app crashed, or was forced to quit
            _ => scans.len().min(1),
        };
        let unwanted = scans.split_off(kept);
        self.state().scans = scans;
        let _ = self.opened.set(());
        unwanted.into_iter().for_each(|scan| self.delete_store(scan));
        broken.iter().for_each(|store| report(fs::remove_dir_all(store), store));
        self.clean_up();
    }

    pub fn home(&self) -> &Path {
        &self.setup.home
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("nothing panics while holding this")
    }

    // ===== Scans =====

    pub fn scans(&self) -> Vec<ScanMeta> {
        self.opened.wait();
        self.state().scans.iter().map(|scan| scan.meta()).collect()
    }

    pub fn scan(&self, id: &str) -> Result<Arc<Scan>> {
        self.state().scans.iter().find(|scan| scan.id() == id).cloned().ok_or(Error::NoScan)
    }

    /// Starts scanning the folder someone typed, in place of the scans before.
    pub fn start_scan(self: &Arc<Self>, folder: &str, options: Options) -> Result<ScanMeta> {
        self.opened.wait();
        let target = typed_folder(folder, &self.setup.home);
        let metadata = fs::metadata(&target).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Error::FolderNotFound(display(&target)),
            io::ErrorKind::PermissionDenied => Error::NoPermission(display(&target)),
            _ => Error::Io(error),
        })?;
        if !metadata.is_dir() {
            return Err(Error::NotAFolder(display(&target)));
        }
        let root = self.scan_root();
        create_private_folder(&root)?;

        // Checked before anything is deleted, so a refusal keeps the last scan.
        // The space that one takes is about to be free.
        let finished: Vec<_> = self.state().scans.iter().filter(|scan| !scan.is_running()).cloned().collect();
        let last = finished.iter().find(|scan| scan.meta().root_path == display(&target));
        let required_bytes = MIN_FREE_TO_START.max(last.map_or(0, |scan| scan.stored_bytes() / 4 * 5));
        let reclaimed: u64 = finished.iter().map(|scan| scan.stored_bytes()).sum();
        let free_bytes = disk::free_bytes(&root)?;
        if free_bytes + reclaimed < required_bytes {
            return Err(Error::NotEnoughSpace { storage_path: display(&root), free_bytes, required_bytes });
        }
        drop(finished);
        self.delete_scans(|scan| !scan.is_running());

        let scan = Arc::new(Scan::create(&root, target, options)?);
        self.state().scans.insert(0, Arc::clone(&scan));
        let meta = scan.meta();
        let app = Arc::clone(self);
        thread::spawn(move || scanner::run(&scan, options, &app.emit));
        Ok(meta)
    }

    pub fn delete_scan(&self, id: &str) -> Result<()> {
        if self.scan(id)?.is_running() {
            return Err(Error::ScanRunning);
        }
        self.delete_scans(|scan| scan.id() == id);
        Ok(())
    }

    fn delete_scans(&self, unwanted: impl Fn(&Scan) -> bool) {
        let deleted: Vec<_> = self.state().scans.extract_if(.., |scan| unwanted(scan)).collect();
        for scan in deleted {
            let scan_id = scan.id().to_owned();
            self.delete_store(scan);
            (self.emit)(Event::ScanDeleted { scan_id });
        }
    }

    /// One that cannot be deleted now is tried again at the next start.
    fn delete_store(&self, scan: Arc<Scan>) {
        let store = scan.store().to_owned();
        // Closes its files first: some drives cannot delete an open one.
        drop(scan);
        report(fs::remove_dir_all(&store), &store);
    }

    // ===== Keeping and storing =====

    pub fn scan_root(&self) -> PathBuf {
        self.setup.scan_root(&self.state().settings)
    }

    pub fn storage(&self) -> Result<StorageSettings> {
        self.opened.wait();
        let root = self.scan_root();
        let state = self.state();
        Ok(StorageSettings {
            free_bytes: disk::free_bytes(&root)?,
            scan_root: display(&root),
            keep_scans: state.settings.keep_scans,
            store_bytes: state.scans.iter().map(|scan| scan.stored_bytes()).sum(),
        })
    }

    pub fn agent_key(&self) -> Option<String> {
        self.state().agent_key.clone()
    }

    /// Lets AI apps read scans if they know the key, until the app closes.
    pub fn allow_agents(&self) {
        self.state().agent_key.get_or_insert_with(|| Uuid::new_v4().simple().to_string());
    }

    /// AI apps that had the key need the next one.
    pub fn stop_agents(&self) {
        let mut state = self.state();
        state.agent_key = None;
        state.agents_may_trash = false;
    }

    pub fn agents_may_trash(&self) -> bool {
        self.state().agents_may_trash
    }

    /// Lets AI apps ask to move files to Trash. The user still answers each time.
    pub fn let_agents_trash(&self, may: bool) {
        self.state().agents_may_trash = may;
    }

    /// What the user chose, if anything. Known before the page is, which keeps its own copy.
    pub fn theme(&self) -> Option<Theme> {
        self.state().settings.theme
    }

    pub fn set_theme(&self, theme: Theme) -> Result<()> {
        self.change_settings(|settings| settings.theme = Some(theme))
    }

    pub fn set_keep_scans(&self, keep: KeepScans) -> Result<StorageSettings> {
        self.change_settings(|settings| settings.keep_scans = keep)?;
        self.clean_up();
        self.storage()
    }

    /// Saves scans in `folder` from now on, or in the usual place. The last scan
    /// is deleted, not moved: copying it is work, and scanning again is quick.
    pub fn set_storage_folder(&self, folder: Option<&Path>) -> Result<StorageSettings> {
        self.opened.wait();
        if self.state().scans.iter().any(|scan| scan.is_running()) {
            return Err(Error::ScanRunning);
        }
        let old = self.scan_root();
        let new =
            folder.map_or_else(|| self.setup.default_scan_root.clone(), |folder| folder.join(STORE_FOLDER));
        create_private_folder(&new)?;
        let probe = new.join(format!(".write-test-{}", Uuid::new_v4()));
        fs::write(&probe, "ok")?;
        fs::remove_file(&probe)?;
        if new != old {
            self.change_settings(|settings| {
                settings.scan_root = Some(new.clone()).filter(|new| *new != self.setup.default_scan_root);
                settings.old_scan_roots.retain(|root| *root != new && *root != old);
                settings.old_scan_roots.push(old);
            })?;
            self.delete_scans(|_| true);
            self.empty_old_roots();
        }
        self.storage()
    }

    fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut state = self.state();
        let mut settings = state.settings.clone();
        change(&mut settings);
        settings.save(&self.setup.settings)?;
        state.settings = settings;
        Ok(())
    }

    /// Deletes what is past its time. Runs at the start, and then every hour.
    pub fn clean_up(&self) {
        let max_age = match self.state().settings.keep_scans {
            KeepScans::OneDay => DAY,
            KeepScans::ThreeDays => 3 * DAY,
            KeepScans::SevenDays => 7 * DAY,
            KeepScans::UntilQuit | KeepScans::UntilNextScan => Duration::MAX,
        };
        let now = disk::now_ms();
        self.delete_scans(|scan| {
            let finished = scan.meta().finished_at;
            finished.is_some_and(|at| u128::from(now.saturating_sub(at)) > max_age.as_millis())
        });
        self.empty_old_roots();
    }

    /// Deletes this app's data where scans used to be saved. What is left, such as
    /// on a drive that is not connected, is tried again later.
    fn empty_old_roots(&self) {
        let roots = self.state().settings.old_scan_roots.clone();
        let current = self.scan_root();
        let left: Vec<_> =
            roots.iter().filter(|root| **root != current && !empty_old_root(root)).cloned().collect();
        if left != roots {
            report(self.change_settings(|settings| settings.old_scan_roots = left), &self.setup.settings);
        }
    }

    /// Stops scans and, if they are kept until quit, deletes them.
    pub fn quit(&self) {
        let scans = self.state().scans.clone();
        scans.iter().for_each(|scan| scan.stop());
        let started = Instant::now();
        while scans.iter().any(|scan| scan.is_running()) && started.elapsed() < QUIT_WAIT {
            thread::sleep(Duration::from_millis(10));
        }
        drop(scans);
        if self.state().settings.keep_scans == KeepScans::UntilQuit {
            self.delete_scans(|_| true);
        }
    }

    // ===== Trash =====

    /// Moves files to Trash after a moment in which that can be undone. Only what
    /// the scan found can go, whoever asks.
    pub fn trash(self: &Arc<Self>, scan_id: &str, paths: &[String]) -> Result<TrashJob> {
        let files = in_scan(&*self.scan(scan_id)?, paths)?;
        let window = self.setup.undo_window;
        let mut job = new_job(scan_id, &files, window);
        let (cancel, cancelled) = mpsc::channel();
        self.undo().insert(job.id.clone(), cancel);
        (self.emit)(Event::TrashUpdate { job: job.clone() });
        let pending = job.clone();
        let app = Arc::clone(self);
        thread::spawn(move || {
            let _ = cancelled.recv_timeout(window);
            // Whoever takes it out of the list decides: this thread or the user.
            if app.undo().remove(&job.id).is_some() {
                app.move_files(&mut job, &files);
            } else {
                job.status = TrashStatus::Cancelled;
            }
            (app.emit)(Event::TrashUpdate { job });
        });
        Ok(pending)
    }

    /// Whether it was in time.
    pub fn undo_trash(&self, job_id: &str) -> bool {
        let job = self.undo().remove(job_id);
        job.is_some_and(|cancel| cancel.send(()).is_ok())
    }

    fn move_files(&self, job: &mut TrashJob, files: &[PathBuf]) {
        match (self.setup.move_to_trash)(files) {
            Ok(()) => job.status = TrashStatus::Committed,
            Err(error) => (job.status, job.error) = (TrashStatus::Failed, Some(error)),
        }
        // Some may be gone even if moving one of them failed.
        let gone: Vec<_> = files.iter().filter(|path| fs::symlink_metadata(path).is_err()).cloned().collect();
        let Ok(scan) = self.scan(&job.scan_id) else { return };
        match scan.remove(&gone) {
            Ok(freed) => {
                job.freed_bytes = Some(freed);
                (self.emit)(Event::ScanUpdate { scan: scan.meta() });
            }
            Err(error) => report(Err(error), scan.store()),
        }
    }

    /// For an AI app: asks the user, waits for the answer, and moves the files only
    /// after a yes. No second chance to undo it then; they are in Trash.
    pub fn ask_to_trash(&self, scan_id: &str, paths: &[String]) -> Result<TrashJob> {
        let may = || if self.agents_may_trash() { Ok(()) } else { Err(Error::AgentsMayNotTrash) };
        may()?;
        let scan = self.scan(scan_id)?;
        let mut files = in_scan(&scan, paths)?;
        // They are sorted, so a folder comes before what is in it.
        files.dedup_by(|file, folder| file.starts_with(folder));
        if files.len() > agent_trash::MOST_ITEMS {
            return Err(Error::TooMany(agent_trash::MOST_ITEMS));
        }
        let mut items = scan.nodes(&files)?;
        // Nobody can say how much is in a folder that hides something.
        let off_limits: Vec<_> = items
            .iter()
            .filter(|node| {
                node.is_hidden
                    || node.hidden_count > 0
                    || agent_trash::is_off_limits(Path::new(&node.path), self.home())
            })
            .map(|node| node.path.clone())
            .collect();
        if !off_limits.is_empty() {
            return Err(Error::OffLimits(off_limits));
        }
        items.sort_by_key(|node| std::cmp::Reverse(node.size));
        let request = TrashRequest {
            id: Uuid::new_v4().to_string(),
            bytes: items.iter().map(|node| node.size).sum(),
            items: items.into_iter().map(TrashItem::from).collect(),
        };

        let id = request.id.clone();
        let (answer, answered) = mpsc::channel();
        {
            let mut asked = self.asked();
            if asked.is_some() {
                return Err(Error::StillAsking);
            }
            *asked = Some(Asked { id: id.clone(), answer });
        }
        (self.emit)(Event::TrashAsked { request });
        let answer = answered.recv_timeout(self.setup.answer_window);
        self.asked().take_if(|asked| asked.id == id);
        // Turned off in the meantime is a no as well.
        let moved = match answer {
            Ok(true) => may().map(|()| {
                let mut job = new_job(scan_id, &files, Duration::ZERO);
                self.move_files(&mut job, &files);
                job
            }),
            Ok(false) => Err(Error::UserSaidNo),
            Err(_) => Err(Error::NoAnswer),
        };
        (self.emit)(Event::TrashAnswered { id, job: moved.as_ref().ok().cloned() });
        moved
    }

    /// The user's answer. Nothing happens if nobody waits for it any more.
    pub fn answer_trash(&self, id: &str, yes: bool) {
        if let Some(asked) = self.asked().take_if(|asked| asked.id == id) {
            let _ = asked.answer.send(yes);
        }
    }

    fn asked(&self) -> MutexGuard<'_, Option<Asked>> {
        self.asked.lock().expect("nothing panics while holding this")
    }

    fn undo(&self) -> MutexGuard<'_, HashMap<String, mpsc::Sender<()>>> {
        self.undo.lock().expect("nothing panics while holding this")
    }
}

/// Sorted, each once. Only what the scan found is accepted, whoever asks.
fn in_scan(scan: &Scan, paths: &[String]) -> Result<Vec<PathBuf>> {
    let mut files: Vec<_> = paths.iter().map(PathBuf::from).collect();
    files.sort();
    files.dedup();
    let missing = scan.missing(&files)?;
    if files.is_empty() || !missing.is_empty() {
        return Err(Error::NotInScan(missing.iter().map(|path| display(path)).collect()));
    }
    Ok(files)
}

fn new_job(scan_id: &str, files: &[PathBuf], undo_window: Duration) -> TrashJob {
    TrashJob {
        id: Uuid::new_v4().to_string(),
        scan_id: scan_id.to_owned(),
        paths: files.iter().map(|path| display(path)).collect(),
        fires_at: disk::now_ms() + undo_window.as_millis() as u64,
        status: TrashStatus::Pending,
        error: None,
        freed_bytes: None,
    }
}

fn move_to_trash(files: &[PathBuf]) -> std::result::Result<(), String> {
    #[allow(unused_mut)]
    let mut trash = trash::TrashContext::new();
    // Its other way asks for permission to control Finder.
    #[cfg(target_os = "macos")]
    trash::macos::TrashContextExtMacos::set_delete_method(
        &mut trash,
        trash::macos::DeleteMethod::NsFileManager,
    );
    trash.delete_all(files).map_err(|error| error.to_string())
}

/// The scans in a folder, newest first, and what is not one and never will be:
/// cut short by a crash, or saved by a version before 2.0.
fn saved_scans(root: &Path) -> (Vec<Arc<Scan>>, Vec<PathBuf>) {
    let (mut scans, mut broken) = (Vec::new(), Vec::new());
    for store in entries(root).filter(|path| is_ours(path)) {
        if let Some(scan) = Scan::open(&store) {
            scans.push(Arc::new(scan));
        } else if !Scan::is_in_use(&store)
            && (Scan::has_lock(&store) || age(&store).is_some_and(|age| age > BEING_CREATED))
        {
            broken.push(store);
        }
    }
    scans.sort_by_key(|scan| std::cmp::Reverse(scan.meta().started_at));
    (scans, broken)
}

/// Whether nothing of ours is left there.
fn empty_old_root(root: &Path) -> bool {
    if !root.exists() {
        // Gone, unless its drive is just not connected.
        return root.parent().is_some_and(Path::exists);
    }
    for path in entries(root).filter(|path| is_ours(path) && !Scan::is_in_use(path)) {
        report(fs::remove_dir_all(&path), &path);
    }
    let _ = fs::remove_dir(root); // stays if other files are in there
    !entries(root).any(|path| is_ours(&path))
}

/// Named by this app: a scan, one that an older version was deleting, or crash reports.
fn is_ours(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let id = name.strip_prefix(".deleting-").unwrap_or(&name);
    (id.len() == 36 && Uuid::try_parse(id).is_ok()) || name == CRASH_REPORTS
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

fn age(path: &Path) -> Option<Duration> {
    SystemTime::now().duration_since(fs::metadata(path).ok()?.modified().ok()?).ok()
}

/// Scans list every file name, and on Linux the temporary folder is shared: only
/// this user may look inside.
fn create_private_folder(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Drives formatted for Windows have no permissions to set.
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// For work in the background, where there is nobody to tell.
fn report<E: std::fmt::Display>(result: std::result::Result<(), E>, path: &Path) {
    if let Err(error) = result {
        log::error!("{}: {error}", path.display());
    }
}
