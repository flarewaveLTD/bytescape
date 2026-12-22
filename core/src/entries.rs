//! The entries file: everything a scan found, one block per folder.
//!
//! A home folder can hold 13 million files, so they are written here as they are
//! found and read back only when needed. A block is never changed: a folder that
//! loses an entry to the Trash gets a new block, and the old one is left unused.

use std::{
    fs::{File, OpenOptions},
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::model::NodeKind;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryRecord<'a> {
    pub kind: NodeKind,
    /// Space on disk. Zero for a folder: its size is in the tree.
    pub size: u64,
    pub modified_ms: f64,
    pub name: &'a str,
}

/// Where a block is in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    at: u64,
    length: u32,
}

impl Place {
    /// For reading many in the order they are on disk.
    pub fn offset(self) -> u64 {
        self.at
    }
}

/// The entries of one folder, as read from the file.
pub struct Block(Vec<u8>);

impl Block {
    pub fn entries(&self) -> io::Result<Vec<EntryRecord<'_>>> {
        decode(&self.0)
    }
}

fn decode(block: &[u8]) -> io::Result<Vec<EntryRecord<'_>>> {
    postcard::from_bytes(block).map_err(io::Error::other)
}

/// Reads many blocks in the order they are on disk. Most are tiny, so it reads
/// ahead: asking the system for each one takes longer than the reading.
pub struct Reader<'a> {
    entries: &'a EntriesFile,
    ahead: Vec<u8>,
    /// Where `ahead` starts in the file.
    start: u64,
}

const READ_AHEAD: u64 = 1024 * 1024;

impl Reader<'_> {
    pub fn read(&mut self, place: Place) -> io::Result<Vec<EntryRecord<'_>>> {
        let end = place.at.saturating_add(place.length.into());
        if place.at < self.start || end > self.start + self.ahead.len() as u64 {
            let file_end = self.entries.len();
            if end > file_end {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let length = u64::from(place.length).max(READ_AHEAD).min(file_end - place.at);
            self.ahead.clear(); // holds nothing valid if the read fails
            let mut ahead = std::mem::take(&mut self.ahead);
            ahead.resize(length as usize, 0);
            read_at(&self.entries.file, &mut ahead, place.at)?;
            (self.ahead, self.start) = (ahead, place.at);
        }
        let from = (place.at - self.start) as usize;
        decode(&self.ahead[from..from + place.length as usize])
    }
}

/// Can be written and read from many threads at once.
pub struct EntriesFile {
    file: File,
    end: AtomicU64,
}

impl EntriesFile {
    pub fn create(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).create_new(true).open(path)?;
        Ok(Self { file, end: AtomicU64::new(0) })
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let end = AtomicU64::new(file.metadata()?.len());
        Ok(Self { file, end })
    }

    /// Bytes on disk.
    pub fn len(&self) -> u64 {
        self.end.load(Ordering::Relaxed)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Writes a folder's entries and returns where they are. Only then can anyone
    /// look for them, so nobody reads a block that is still being written.
    pub fn append(&self, entries: &[EntryRecord<'_>]) -> io::Result<Place> {
        let block = postcard::to_stdvec(entries).map_err(io::Error::other)?;
        let length = u32::try_from(block.len()).map_err(io::Error::other)?;
        let at = self.end.fetch_add(length.into(), Ordering::Relaxed);
        write_at(&self.file, &block, at)?;
        Ok(Place { at, length })
    }

    pub fn reader(&self) -> Reader<'_> {
        Reader { entries: self, ahead: Vec::new(), start: 0 }
    }

    pub fn read(&self, place: Place) -> io::Result<Block> {
        // Checked first: a damaged index must not ask for gigabytes of memory.
        if place.at.saturating_add(place.length.into()) > self.len() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let mut block = vec![0; place.length as usize];
        read_at(&self.file, &mut block, place.at)?;
        Ok(Block(block))
    }
}

#[cfg(unix)]
fn write_at(file: &File, bytes: &[u8], at: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(file, bytes, at)
}

#[cfg(unix)]
fn read_at(file: &File, bytes: &mut [u8], at: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, bytes, at)
}

#[cfg(windows)]
fn write_at(file: &File, mut bytes: &[u8], mut at: u64) -> io::Result<()> {
    while !bytes.is_empty() {
        let written = std::os::windows::fs::FileExt::seek_write(file, bytes, at)?;
        if written == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        bytes = &bytes[written..];
        at += written as u64;
    }
    Ok(())
}

#[cfg(windows)]
fn read_at(file: &File, mut bytes: &mut [u8], mut at: u64) -> io::Result<()> {
    while !bytes.is_empty() {
        let read = std::os::windows::fs::FileExt::seek_read(file, bytes, at)?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        bytes = &mut bytes[read..];
        at += read as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, size: u64) -> EntryRecord<'_> {
        EntryRecord { kind: NodeKind::File, size, modified_ms: 1.5, name }
    }

    #[test]
    fn blocks_written_from_many_threads_read_back_whole() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("entries.bin");
        let file = EntriesFile::create(&path).unwrap();
        let written: Vec<(Place, u64)> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8u64)
                .map(|thread| {
                    let file = &file;
                    let write = move |size| {
                        (file.append(&[entry("a", size), entry("Файл 🎬", size + 1)]).unwrap(), size)
                    };
                    scope
                        .spawn(move || (0..200).map(|index| write(thread * 1000 + index)).collect::<Vec<_>>())
                })
                .collect();
            threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
        });
        let reopened = EntriesFile::open(&path).unwrap();
        assert_eq!(reopened.len(), file.len());
        for (place, size) in written {
            let block = reopened.read(place).unwrap();
            assert_eq!(block.entries().unwrap(), [entry("a", size), entry("Файл 🎬", size + 1)]);
        }
    }

    #[test]
    fn reading_ahead_gives_the_same_as_block_by_block() {
        let folder = tempfile::tempdir().unwrap();
        let file = EntriesFile::create(&folder.path().join("entries.bin")).unwrap();
        // Blocks of many sizes, some larger than what is read ahead.
        let sizes = [1, 3000, 0, 40_000, 2, 60_000, 5, 20_000, 1];
        let names: Vec<_> = (0..60_000).map(|index| format!("file number {index}")).collect();
        let places: Vec<_> = sizes
            .iter()
            .map(|&size| {
                let entries: Vec<_> = names[..size].iter().map(|name| entry(name, size as u64)).collect();
                file.append(&entries).unwrap()
            })
            .collect();
        assert!(places.iter().any(|place| u64::from(place.length) > READ_AHEAD));
        let mut reader = file.reader();
        // Forwards, and one step back.
        for &place in places.iter().chain([&places[1]]) {
            assert_eq!(reader.read(place).unwrap(), file.read(place).unwrap().entries().unwrap());
        }
        assert!(reader.read(Place { at: file.len(), length: 1 }).is_err());
        assert_eq!(reader.read(places[0]).unwrap().len(), 1, "still fine after an error");
    }

    #[test]
    fn a_cut_off_file_is_an_error_not_a_crash() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("entries.bin");
        let file = EntriesFile::create(&path).unwrap();
        let place = file.append(&[entry("name", 5)]).unwrap();
        File::options().write(true).open(&path).unwrap().set_len(file.len() - 1).unwrap();
        let cut = EntriesFile::open(&path).unwrap();
        assert!(cut.read(place).is_err());
        assert!(cut.read(Place { at: u64::MAX, length: u32::MAX }).is_err());
    }
}
