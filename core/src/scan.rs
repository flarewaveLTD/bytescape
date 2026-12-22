//! One scan: its folders in memory, its files on disk, and reading both.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::OsStr,
    fs::{self, File, TryLockError},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use tempfile::NamedTempFile;
use uuid::Uuid;

use crate::{
    disk::now_ms,
    entries::{Block, EntriesFile, EntryRecord},
    error::{Error, Result},
    model::{self, NodeKind, ScanError, ScanMeta, ScanNode, ScanProgress, ScanStatus},
    paths::display,
    tree::{FolderId, Tree},
};

/// Errors kept to show; the count goes on past this.
const ERRORS_KEPT: usize = 1000;
const LOCK: &str = "lock";

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Folders below this many levels are listed but not opened.
    pub max_depth: u32,
    pub include_hidden: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { max_depth: 64, include_hidden: true }
    }
}

pub struct Scan {
    id: String,
    /// The folder holding this scan's own files.
    store: PathBuf,
    entries: EntriesFile,
    state: RwLock<State>,
    stop: AtomicBool,
    /// Held while the scan is in use, so that no other process deletes it.
    _lock: File,
}

struct State {
    meta: ScanMeta,
    tree: Tree,
    errors: VecDeque<ScanError>,
}

/// What a scan found in one folder.
pub(crate) struct Listing<'a> {
    pub entries: &'a [EntryRecord<'a>],
    pub errors: Vec<ScanError>,
    /// The system protects this folder.
    pub is_hidden: bool,
}

/// One entry while going through a whole scan.
pub struct Found<'a> {
    pub folder: &'a Path,
    pub name: &'a str,
    pub kind: NodeKind,
    /// Space on disk; for a folder, of everything in it.
    pub size: u64,
    pub modified_ms: f64,
}

impl Found<'_> {
    pub fn path(&self) -> PathBuf {
        self.folder.join(self.name)
    }
}

impl Scan {
    pub fn create(scan_root: &Path, target: PathBuf, options: Options) -> Result<Self> {
        let id = Uuid::new_v4().to_string();
        let store = scan_root.join(&id);
        fs::create_dir(&store)?;
        let modified_ms = fs::metadata(&target)?.modified().map_or(0.0, crate::disk::milliseconds);
        let meta = ScanMeta {
            id,
            status: ScanStatus::Running,
            root_path: display(&target),
            started_at: now_ms(),
            finished_at: None,
            max_depth: options.max_depth,
            include_hidden: options.include_hidden,
            error: None,
            out_of_space: false,
            progress: ScanProgress { entries_scanned: 1, ..ScanProgress::default() },
        };
        let lock = File::create_new(store.join(LOCK))?;
        lock.lock()?;
        let scan = Self {
            id: meta.id.clone(),
            entries: EntriesFile::create(&store.join("entries.bin"))?,
            state: RwLock::new(State { meta, tree: Tree::new(target, modified_ms), errors: VecDeque::new() }),
            stop: AtomicBool::new(false),
            _lock: lock,
            store,
        };
        scan.save_meta()?;
        Ok(scan)
    }

    /// A saved scan. `None` if another process is using it, or if it cannot be
    /// read: it was cut short, or an older version of the app saved it.
    pub fn open(store: &Path) -> Option<Self> {
        let lock = File::options().write(true).open(store.join(LOCK)).ok()?;
        lock.try_lock().ok()?;
        Self::read(store, lock).ok()
    }

    /// Whether this or another process has it open.
    pub fn is_in_use(store: &Path) -> bool {
        let lock = File::open(store.join(LOCK));
        lock.is_ok_and(|lock| matches!(lock.try_lock_shared(), Err(TryLockError::WouldBlock)))
    }

    /// Scans of version 2.0 and later have one from the moment they start.
    pub fn has_lock(store: &Path) -> bool {
        store.join(LOCK).exists()
    }

    fn read(store: &Path, lock: File) -> io::Result<Self> {
        let meta: ScanMeta = serde_json::from_slice(&fs::read(store.join("meta.json"))?)?;
        let errors = serde_json::from_slice(&fs::read(store.join("errors.json"))?)?;
        let folders = fs::read(store.join("folders.bin"))?;
        let tree = Tree::load(PathBuf::from(&meta.root_path), &folders)?;
        Ok(Self {
            id: meta.id.clone(),
            entries: EntriesFile::open(&store.join("entries.bin"))?,
            state: RwLock::new(State { meta, tree, errors }),
            stop: AtomicBool::new(false),
            _lock: lock,
            store: store.to_owned(),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn store(&self) -> &Path {
        &self.store
    }

    pub fn meta(&self) -> ScanMeta {
        self.state().meta.clone()
    }

    pub fn is_running(&self) -> bool {
        self.state().meta.status == ScanStatus::Running
    }

    /// Asks a running scan to end. It keeps what it found so far.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Bytes this scan takes on disk.
    pub fn stored_bytes(&self) -> u64 {
        let size = |name: &str| fs::metadata(self.store.join(name)).map_or(0, |file| file.len());
        self.entries.len() + size("folders.bin")
    }

    // ===== Filling it =====

    /// Adds what a folder holds; returns the folders in it.
    pub(crate) fn record(&self, id: FolderId, listing: Listing<'_>) -> io::Result<Vec<(FolderId, String)>> {
        // Written before the lock is taken: other threads need not wait for the disk.
        let entries_at = self.entries.append(listing.entries)?;

        let mut state = self.state_mut();
        let State { meta, tree, errors } = &mut *state;
        if !tree.is_attached(id) {
            return Ok(Vec::new()); // went to Trash meanwhile
        }
        let mut found = Vec::new();
        let (mut files, mut bytes) = (0, 0);
        for entry in listing.entries {
            match entry.kind {
                NodeKind::File => {
                    files += 1;
                    bytes += entry.size;
                }
                NodeKind::Directory => {
                    let name = entry.name.to_owned();
                    found.push((tree.add(id, name.clone(), entry.modified_ms), name));
                }
                _ => {}
            }
        }
        let failed = listing.errors.len() as u64;
        let is_hidden = listing.is_hidden;
        let folder = tree.get_mut(id);
        folder.is_hidden = is_hidden;
        folder.entries_at = Some(entries_at);
        folder.entries = listing.entries.len() as u64;
        if bytes > 0 || failed > 0 || is_hidden {
            tree.update_upwards(id, |folder| {
                folder.size += bytes;
                folder.errors += failed;
                folder.hidden += u32::from(is_hidden);
            });
        }
        let progress = &mut meta.progress;
        progress.entries_scanned += listing.entries.len() as u64;
        progress.files_scanned += files;
        progress.dirs_scanned += found.len() as u64;
        progress.bytes_scanned += bytes;
        progress.errors += failed;
        errors.extend(listing.errors);
        while errors.len() > ERRORS_KEPT {
            errors.pop_front();
        }
        Ok(found)
    }

    pub(crate) fn finish(
        &self,
        status: ScanStatus,
        error: Option<String>,
        out_of_space: bool,
    ) -> io::Result<()> {
        // Saved before the scan counts as finished, so nobody finds half of it.
        let saved = self.save_contents();
        let mut state = self.state_mut();
        let meta = &mut state.meta;
        (meta.status, meta.error, meta.out_of_space) = (status, error, out_of_space);
        meta.finished_at = Some(now_ms());
        drop(state);
        saved.and_then(|()| self.save_meta())
    }

    // ===== Reading it =====

    pub fn folder(&self, path: &Path) -> Result<model::Folder> {
        let state = self.state();
        let id = state.tree.find(path).ok_or_else(|| Error::FolderNotFound(display(path)))?;
        let block = state.tree.get(id).entries_at.map(|place| self.entries.read(place)).transpose()?;
        let entries = block.as_ref().map(Block::entries).transpose()?.unwrap_or_default();
        let folders = folders_by_name(&state.tree, id);
        let mut children: Vec<_> = entries
            .into_iter()
            .map(|entry| match folders.get(entry.name) {
                Some(&child) => folder_node(&state.tree, child),
                None => ScanNode {
                    path: display(&path.join(entry.name)),
                    name: entry.name.to_owned(),
                    kind: entry.kind,
                    size: entry.size,
                    total_children: 0,
                    error_count: u64::from(entry.kind == NodeKind::Inaccessible),
                    is_hidden: false,
                    hidden_count: 0,
                    modified_at: Some(entry.modified_ms),
                },
            })
            .collect();
        children.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        Ok(model::Folder {
            scan: state.meta.clone(),
            node: folder_node(&state.tree, id),
            children,
            errors: state.errors.iter().rev().take(200).rev().cloned().collect(),
        })
    }

    /// Files and folders by path. Those the scan does not know are left out.
    pub fn nodes(&self, paths: &[PathBuf]) -> Result<Vec<ScanNode>> {
        let mut nodes = Vec::new();
        for (parent, wanted) in by_parent(paths) {
            let children = self.folder(parent)?.children;
            nodes.extend(children.into_iter().filter(|child| wanted.contains(OsStr::new(&child.name))));
        }
        Ok(nodes)
    }

    /// Every folder. For a big scan these are millions: see `folders_named`.
    pub fn folders(&self) -> Vec<ScanNode> {
        let state = self.state();
        state.tree.downwards(Tree::ROOT).map(|id| folder_node(&state.tree, id)).collect()
    }

    /// The folders the system protects.
    pub fn hidden_folders(&self) -> Vec<PathBuf> {
        let state = self.state();
        let tree = &state.tree;
        let mut waiting = vec![Tree::ROOT];
        let mut hidden = Vec::new();
        while let Some(id) = waiting.pop() {
            // Most folders have none below them.
            waiting.extend(tree.children(id).filter(|&child| tree.get(child).hidden > 0));
            if tree.get(id).is_hidden {
                hidden.push(tree.path(id));
            }
        }
        hidden.sort();
        hidden
    }

    /// The folders with one of these names, each after the one it is in.
    pub fn folders_named(&self, is_wanted: impl Fn(&str) -> bool) -> Vec<ScanNode> {
        let state = self.state();
        let named = state.tree.downwards(Tree::ROOT).filter(|&id| is_wanted(&state.tree.get(id).name));
        named.map(|id| folder_node(&state.tree, id)).collect()
    }

    /// When anything in a folder, at any depth, was last added or removed.
    pub fn newest_change(&self, folder: &Path) -> Option<f64> {
        let state = self.state();
        let id = state.tree.find(folder)?;
        state.tree.downwards(id).map(|id| state.tree.get(id).modified_ms).max_by(f64::total_cmp)
    }

    /// Calls `each` for every file in a folder that takes space, at any depth, with
    /// the folder it is in, its name and its size; always in the same order. False
    /// if it is not a folder.
    pub fn visit_files_in(
        &self,
        folder: &Path,
        mut each: impl FnMut(FolderId, &str, u64),
    ) -> io::Result<bool> {
        let state = self.state();
        let Some(id) = state.tree.find(folder) else { return Ok(false) };
        let mut reader = self.entries.reader();
        for id in state.tree.downwards(id) {
            let Some(place) = state.tree.get(id).entries_at else { continue };
            let files = reader.read(place)?.into_iter().filter(|entry| entry.kind == NodeKind::File);
            files.filter(|file| file.size > 0).for_each(|file| each(id, file.name, file.size));
        }
        Ok(true)
    }

    pub fn folder_path(&self, id: FolderId) -> PathBuf {
        self.state().tree.path(id)
    }

    /// A folder without what is in it.
    pub fn folder_alone(&self, path: &Path) -> Option<ScanNode> {
        let state = self.state();
        Some(folder_node(&state.tree, state.tree.find(path)?))
    }

    /// Calls `each` for everything in the scan except the scanned folder itself.
    pub fn visit(&self, mut each: impl FnMut(&Found<'_>)) -> io::Result<()> {
        let mut blocks: Vec<_> = {
            let state = self.state();
            let folders = state.tree.downwards(Tree::ROOT);
            folders.filter_map(|id| Some((state.tree.get(id).entries_at?, id))).collect()
        };
        // In the order they were written, so the disk reads straight through.
        blocks.sort_unstable_by_key(|&(place, _)| place.offset());
        let mut reader = self.entries.reader();
        for (place, id) in blocks {
            let entries = reader.read(place)?;
            let state = self.state();
            let folder = state.tree.path(id);
            let folders = folders_by_name(&state.tree, id);
            for entry in entries {
                let size = folders.get(entry.name).map_or(entry.size, |&child| state.tree.get(child).size);
                let EntryRecord { name, kind, modified_ms, .. } = entry;
                each(&Found { folder: &folder, name, kind, size, modified_ms });
            }
        }
        Ok(())
    }

    /// The paths that this scan did not record. The scanned folder itself is one:
    /// it may be looked at, but never sent to Trash.
    pub fn missing(&self, paths: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
        let state = self.state();
        let mut missing = Vec::new();
        for (parent, wanted) in by_parent(paths) {
            let at = state.tree.find(parent).and_then(|id| state.tree.get(id).entries_at);
            let block = at.map(|place| self.entries.read(place)).transpose()?;
            let entries = block.as_ref().map(Block::entries).transpose()?.unwrap_or_default();
            let names: HashSet<_> = entries.iter().map(|entry| entry.name).collect();
            let absent =
                wanted.into_iter().filter(|name| !name.to_str().is_some_and(|name| names.contains(name)));
            missing.extend(absent.map(|name| parent.join(name)));
        }
        // Paths without a parent, such as "/", are in no group.
        missing.extend(paths.iter().filter(|path| path.file_name().is_none()).cloned());
        Ok(missing)
    }

    /// Takes paths that went to Trash out of the scan, and their size off every
    /// folder above them. Returns that size.
    pub fn remove(&self, paths: &[PathBuf]) -> io::Result<u64> {
        let mut state = self.state_mut();
        let State { meta, tree, .. } = &mut *state;
        let mut freed = 0;
        for (parent, gone) in by_parent(paths) {
            let Some(id) = tree.find(parent) else { continue };
            let Some(at) = tree.get(id).entries_at else { continue };
            let block = self.entries.read(at)?;
            let (removed, kept): (Vec<_>, Vec<_>) =
                block.entries()?.into_iter().partition(|entry| gone.contains(OsStr::new(entry.name)));
            if removed.is_empty() {
                continue;
            }
            let entries_at = self.entries.append(&kept)?;
            let mut lost_hidden = 0;
            let mut lost = ScanProgress { entries_scanned: removed.len() as u64, ..ScanProgress::default() };
            for entry in &removed {
                match tree.child(id, entry.name).filter(|_| entry.kind == NodeKind::Directory) {
                    Some(child) => {
                        lost.bytes_scanned += tree.get(child).size;
                        lost.errors += tree.get(child).errors;
                        lost_hidden += tree.get(child).hidden;
                        for folder in tree.downwards(child) {
                            lost.dirs_scanned += 1;
                            lost.entries_scanned += tree.get(folder).entries;
                        }
                        lost.files_scanned += self.count_files(tree, child)?;
                        tree.detach(child);
                    }
                    None => {
                        lost.bytes_scanned += entry.size;
                        lost.files_scanned += u64::from(entry.kind == NodeKind::File);
                    }
                }
            }
            let folder = tree.get_mut(id);
            (folder.entries_at, folder.entries) = (Some(entries_at), kept.len() as u64);
            tree.update_upwards(id, |folder| {
                folder.size -= lost.bytes_scanned;
                folder.errors -= lost.errors;
                folder.hidden -= lost_hidden;
            });
            let progress = &mut meta.progress;
            progress.entries_scanned -= lost.entries_scanned;
            progress.dirs_scanned -= lost.dirs_scanned;
            progress.files_scanned -= lost.files_scanned;
            progress.bytes_scanned -= lost.bytes_scanned;
            progress.errors -= lost.errors;
            freed += lost.bytes_scanned;
        }
        let is_running = meta.status == ScanStatus::Running;
        drop(state);
        if !is_running {
            self.save_contents()?;
            self.save_meta()?;
        }
        Ok(freed)
    }

    fn count_files(&self, tree: &Tree, id: FolderId) -> io::Result<u64> {
        let mut files = 0;
        for at in tree.downwards(id).filter_map(|folder| tree.get(folder).entries_at) {
            files +=
                self.entries.read(at)?.entries()?.iter().filter(|entry| entry.kind == NodeKind::File).count();
        }
        Ok(files as u64)
    }

    // ===== Saving it =====

    pub(crate) fn save_meta(&self) -> io::Result<()> {
        let meta = serde_json::to_vec(&self.state().meta)?;
        replace_file(&self.store.join("meta.json"), &meta)
    }

    fn save_contents(&self) -> io::Result<()> {
        let state = self.state();
        write_file(&self.store.join("folders.bin"), |out| state.tree.save(out))?;
        replace_file(&self.store.join("errors.json"), &serde_json::to_vec(&state.errors)?)
    }

    fn state(&self) -> std::sync::RwLockReadGuard<'_, State> {
        self.state.read().expect("no thread panics while changing a scan")
    }

    fn state_mut(&self) -> std::sync::RwLockWriteGuard<'_, State> {
        self.state.write().expect("no thread panics while changing a scan")
    }
}

/// Replaces a file in one step, so a reader or a crash never sees half of it.
pub(crate) fn replace_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    write_file(path, |out| out.write_all(contents))
}

fn write_file(path: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> io::Result<()>) -> io::Result<()> {
    let new = NamedTempFile::new_in(path.parent().unwrap_or(path))?;
    let mut out = BufWriter::new(new.as_file());
    write(&mut out)?;
    out.flush()?;
    drop(out);
    new.persist(path)?;
    Ok(())
}

fn folders_by_name(tree: &Tree, id: FolderId) -> HashMap<&str, FolderId> {
    tree.children(id).map(|child| (tree.get(child).name.as_str(), child)).collect()
}

fn folder_node(tree: &Tree, id: FolderId) -> ScanNode {
    let folder = tree.get(id);
    let path = display(&tree.path(id));
    ScanNode {
        name: if id == Tree::ROOT { path.clone() } else { folder.name.clone() },
        path,
        kind: NodeKind::Directory,
        size: folder.size,
        total_children: folder.entries,
        error_count: folder.errors,
        is_hidden: folder.is_hidden,
        hidden_count: folder.hidden - u32::from(folder.is_hidden),
        modified_at: Some(folder.modified_ms),
    }
}

/// Names grouped by the folder they are in, to look at each folder once.
fn by_parent(paths: &[PathBuf]) -> HashMap<&Path, HashSet<&OsStr>> {
    let mut groups: HashMap<&Path, HashSet<&OsStr>> = HashMap::new();
    for path in paths {
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            groups.entry(parent).or_default().insert(name);
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_trashed_before_it_was_listed_adds_nothing() {
        let data = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let scan = Scan::create(data.path(), target.path().to_owned(), Options::default()).unwrap();
        let entry = |name, kind| EntryRecord { kind, size: 10, modified_ms: 1.0, name };
        let list = |id, entries: &[EntryRecord<'_>]| {
            scan.record(id, Listing { entries, errors: Vec::new(), is_hidden: false })
        };
        let found = list(Tree::ROOT, &[entry("folder", NodeKind::Directory)]).unwrap();
        scan.remove(&[target.path().join("folder")]).unwrap();
        let before = scan.meta().progress;
        assert_eq!(before.entries_scanned, 1);
        let inside = [entry("file", NodeKind::File), entry("deeper", NodeKind::Directory)];
        assert_eq!(list(found[0].0, &inside).unwrap(), []);
        assert_eq!(scan.meta().progress, before);
    }

    #[test]
    fn protected_folders_are_marked_and_counted_above() {
        let data = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let root = target.path().to_owned();
        let scan = Scan::create(data.path(), root.clone(), Options::default()).unwrap();
        let folder = |name| EntryRecord { kind: NodeKind::Directory, size: 0, modified_ms: 1.0, name };
        let list = |id, entries: &[EntryRecord<'_>], is_hidden| {
            scan.record(id, Listing { entries, errors: Vec::new(), is_hidden }).unwrap()
        };
        let library = list(Tree::ROOT, &[folder("Library"), folder("Movies")], false)[0].0;
        let inside = list(library, &[folder("Mail"), folder("Caches")], false);
        list(inside[0].0, &[], true);
        list(inside[1].0, &[], false);

        assert_eq!(scan.hidden_folders(), [root.join("Library/Mail")]);
        let of = |path: &Path| {
            let children = scan.folder(path).unwrap().children;
            children
                .into_iter()
                .map(|node| (node.name, node.is_hidden, node.hidden_count))
                .collect::<Vec<_>>()
        };
        assert_eq!(of(&root), [("Library".to_owned(), false, 1), ("Movies".to_owned(), false, 0)]);
        assert_eq!(
            of(&root.join("Library")),
            [("Caches".to_owned(), false, 0), ("Mail".to_owned(), true, 0)]
        );

        scan.remove(&[root.join("Library/Mail")]).unwrap();
        assert_eq!(scan.hidden_folders(), Vec::<PathBuf>::new());
        assert_eq!(of(&root)[0], ("Library".to_owned(), false, 0));
    }
}
