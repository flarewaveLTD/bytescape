//! The folders of a scan, kept in memory to browse them and add up their sizes.
//! Files are not here: there are far more of them, and they stay on disk.

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::entries::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FolderId(u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub name: String,
    pub modified_ms: f64,
    /// Space on disk of everything inside, at any depth.
    pub size: u64,
    /// Things directly inside.
    pub entries: u64,
    /// Things inside, at any depth, that could not be read.
    pub errors: u64,
    /// Folders inside, at any depth, that the system protects; with this one, if it is one.
    pub hidden: u32,
    /// The system protects it: what is inside is not known.
    pub is_hidden: bool,
    /// Where its entries are in the entries file; `None` until it is listed.
    pub entries_at: Option<Place>,
    parent: Option<FolderId>,
    first_child: Option<FolderId>,
    next_sibling: Option<FolderId>,
}

pub struct Tree {
    /// The scanned folder; its record in `folders` has no name.
    root: PathBuf,
    folders: Vec<Folder>,
}

impl Tree {
    pub const ROOT: FolderId = FolderId(0);

    pub fn new(root: PathBuf, modified_ms: f64) -> Self {
        let mut tree = Self { root, folders: Vec::new() };
        tree.folders.push(Folder::new(String::new(), modified_ms, None));
        tree
    }

    pub fn root_path(&self) -> &Path {
        &self.root
    }

    pub fn get(&self, id: FolderId) -> &Folder {
        &self.folders[id.0 as usize]
    }

    pub fn get_mut(&mut self, id: FolderId) -> &mut Folder {
        &mut self.folders[id.0 as usize]
    }

    pub fn add(&mut self, parent: FolderId, name: String, modified_ms: f64) -> FolderId {
        let id = FolderId(u32::try_from(self.folders.len()).expect("fewer than 4 billion folders"));
        let mut folder = Folder::new(name, modified_ms, Some(parent));
        folder.next_sibling = self.get(parent).first_child;
        self.folders.push(folder);
        self.get_mut(parent).first_child = Some(id);
        id
    }

    /// Takes a folder, and with it everything below, out of its parent.
    pub fn detach(&mut self, id: FolderId) {
        let Some(parent) = self.get(id).parent else { return };
        let next = self.get(id).next_sibling;
        let before = self.children(parent).find(|&child| self.get(child).next_sibling == Some(id));
        match before {
            Some(before) => self.get_mut(before).next_sibling = next,
            None => self.get_mut(parent).first_child = next,
        }
        let folder = self.get_mut(id);
        (folder.parent, folder.next_sibling) = (None, None);
    }

    pub fn children(&self, id: FolderId) -> impl Iterator<Item = FolderId> {
        std::iter::successors(self.get(id).first_child, |&child| self.get(child).next_sibling)
    }

    pub fn child(&self, id: FolderId, name: &str) -> Option<FolderId> {
        self.children(id).find(|&child| self.get(child).name == name)
    }

    /// A folder and every folder above it, up to the root.
    pub fn upwards(&self, id: FolderId) -> impl Iterator<Item = FolderId> {
        std::iter::successors(Some(id), |&folder| self.get(folder).parent)
    }

    /// False for a folder that was detached, or is below one.
    pub fn is_attached(&self, id: FolderId) -> bool {
        self.upwards(id).last() == Some(Self::ROOT)
    }

    /// Changes a folder and every folder above it.
    pub fn update_upwards(&mut self, id: FolderId, mut change: impl FnMut(&mut Folder)) {
        let mut next = Some(id);
        while let Some(folder) = next {
            change(self.get_mut(folder));
            next = self.get(folder).parent;
        }
    }

    /// Every folder at or below `id`, each after its parent.
    pub fn downwards(&self, id: FolderId) -> impl Iterator<Item = FolderId> {
        let mut waiting = vec![id];
        std::iter::from_fn(move || {
            let folder = waiting.pop()?;
            waiting.extend(self.children(folder));
            Some(folder)
        })
    }

    pub fn path(&self, id: FolderId) -> PathBuf {
        let names: Vec<_> = self.upwards(id).map(|folder| self.get(folder).name.as_str()).collect();
        let mut path = self.root.clone();
        // The last one is the root, whose name is empty.
        path.extend(names[..names.len() - 1].iter().rev());
        path
    }

    pub fn find(&self, path: &Path) -> Option<FolderId> {
        let inside = path.strip_prefix(&self.root).ok()?;
        inside.iter().try_fold(Self::ROOT, |folder, name| self.child(folder, name.to_str()?))
    }

    pub fn save(&self, out: impl Write) -> io::Result<()> {
        postcard::to_io(&self.folders, out).map(drop).map_err(io::Error::other)
    }

    pub fn load(root: PathBuf, saved: &[u8]) -> io::Result<Self> {
        let folders: Vec<Folder> = postcard::from_bytes(saved).map_err(io::Error::other)?;
        // Every link has to lead somewhere, or following one would crash.
        let exists = |link: Option<FolderId>| link.is_none_or(|id| (id.0 as usize) < folders.len());
        let is_whole = |folder: &Folder| {
            [folder.parent, folder.first_child, folder.next_sibling].into_iter().all(exists)
        };
        if folders.is_empty() || !folders.iter().all(is_whole) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self { root, folders })
    }
}

impl Folder {
    fn new(name: String, modified_ms: f64, parent: Option<FolderId>) -> Self {
        Self {
            name,
            modified_ms,
            size: 0,
            entries: 0,
            errors: 0,
            hidden: 0,
            is_hidden: false,
            entries_at: None,
            parent,
            first_child: None,
            next_sibling: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// /root with a (holding b, holding c) and "Файл 🎬".
    fn sample() -> (Tree, [FolderId; 4]) {
        let mut tree = Tree::new(PathBuf::from("/root"), 1.5);
        let a = tree.add(Tree::ROOT, "a".into(), 2.0);
        let b = tree.add(a, "b".into(), 3.0);
        let c = tree.add(b, "c".into(), 4.0);
        let film = tree.add(Tree::ROOT, "Файл 🎬".into(), 5.0);
        tree.update_upwards(c, |folder| folder.size += 10);
        tree.update_upwards(a, |folder| folder.size += 1);
        (tree, [a, b, c, film])
    }

    fn all_paths(tree: &Tree) -> Vec<PathBuf> {
        let mut paths: Vec<_> = tree.downwards(Tree::ROOT).map(|id| tree.path(id)).collect();
        paths.sort();
        paths
    }

    #[test]
    fn sizes_reach_every_folder_above() {
        let (tree, [a, b, c, film]) = sample();
        let sizes = [Tree::ROOT, a, b, c, film].map(|id| tree.get(id).size);
        assert_eq!(sizes, [11, 11, 10, 10, 0]);
    }

    #[test]
    fn finds_folders_by_path() {
        let (tree, [.., c, film]) = sample();
        assert_eq!(tree.path(c), Path::new("/root/a/b/c"));
        assert_eq!(tree.find(Path::new("/root/a/b/c")), Some(c));
        assert_eq!(tree.find(Path::new("/root/Файл 🎬")), Some(film));
        assert_eq!(tree.find(Path::new("/root")), Some(Tree::ROOT));
        for missing in ["/root/x", "/rootless", "/", "/root/a/c"] {
            assert_eq!(tree.find(Path::new(missing)), None, "{missing}");
        }
    }

    #[test]
    fn a_detached_folder_is_gone_with_everything_below() {
        for remove_first in [true, false] {
            let (mut tree, [a, .., film]) = sample();
            let (gone, kept) = if remove_first { (film, "/root/a") } else { (a, "/root/Файл 🎬") };
            tree.detach(gone);
            assert_eq!(tree.children(Tree::ROOT).count(), 1);
            assert!(tree.find(Path::new(kept)).is_some());
            assert_eq!(tree.find(Path::new("/root/a/b")).is_some(), remove_first);
            assert!(!tree.is_attached(gone));
        }
    }

    #[test]
    fn survives_a_save_and_load() {
        let (mut tree, [_, b, ..]) = sample();
        tree.detach(b);
        let mut saved = Vec::new();
        tree.save(&mut saved).unwrap();
        let loaded = Tree::load(PathBuf::from("/root"), &saved).unwrap();
        assert_eq!(loaded.folders, tree.folders);
        assert_eq!(all_paths(&loaded), all_paths(&tree));
        assert_eq!(all_paths(&loaded).len(), 3);
    }

    #[test]
    fn refuses_a_damaged_file() {
        let (tree, _) = sample();
        let mut saved = Vec::new();
        tree.save(&mut saved).unwrap();
        for damaged in [&saved[..saved.len() - 1], &saved[..4], b"something else entirely", b"", b"\0"] {
            assert!(Tree::load(PathBuf::from("/root"), damaged).is_err());
        }
    }
}
