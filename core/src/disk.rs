//! Listing a folder with everything a scan needs about each entry.

use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::model::NodeKind;

pub struct Entry {
    pub name: String,
    pub kind: NodeKind,
    /// Space on disk, as Finder and `du` count it: sparse disk images and
    /// compressed files use less than their length. Zero unless a file.
    pub size: u64,
    pub modified_ms: f64,
    /// Why the entry could not be read; its kind is then `Inaccessible`.
    pub error: Option<io::Error>,
}

pub fn milliseconds(time: SystemTime) -> f64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs_f64() * 1000.0,
        Err(before) => before.duration().as_secs_f64() * -1000.0,
    }
}

pub fn now_ms() -> u64 {
    milliseconds(SystemTime::now()) as u64
}

/// What macOS answers for folders it protects, unlike for those of other users.
/// Only the user can change that, in the settings.
pub const PROTECTED: &str = "EPERM";

/// Short code for an error, as people search for it: "EACCES".
pub fn error_code(error: &io::Error) -> &'static str {
    if cfg!(target_os = "macos") && error.raw_os_error() == Some(1) {
        return PROTECTED;
    }
    match error.kind() {
        io::ErrorKind::PermissionDenied => "EACCES",
        io::ErrorKind::NotFound => "ENOENT",
        io::ErrorKind::StorageFull => "ENOSPC",
        io::ErrorKind::TimedOut => "ETIMEDOUT",
        _ => "ERROR",
    }
}

/// Bytes this user can still write next to `path`, which may not exist yet.
pub fn free_bytes(path: &Path) -> io::Result<u64> {
    let existing = path.ancestors().find(|above| above.exists());
    fs4::available_space(existing.unwrap_or(path))
}

#[cfg(unix)]
pub fn list(folder: &Path) -> io::Result<Vec<Entry>> {
    use std::os::unix::fs::MetadataExt;

    let mut entries = Vec::new();
    for found in fs::read_dir(folder)? {
        let found = found?;
        let name = found.file_name().to_string_lossy().into_owned();
        entries.push(match found.metadata() {
            Ok(metadata) => {
                let kind = kind_of(metadata.file_type());
                let is_file = kind == NodeKind::File;
                Entry {
                    name,
                    kind,
                    size: if is_file { metadata.blocks() * 512 } else { 0 },
                    modified_ms: metadata.modified().map_or(0.0, milliseconds),
                    error: None,
                }
            }
            Err(error) => Entry {
                name,
                kind: NodeKind::Inaccessible,
                size: 0,
                modified_ms: now_ms() as f64,
                error: Some(error),
            },
        });
    }
    Ok(entries)
}

/// The space only this file uses: nothing if another shares it, by a second name
/// (hard link) or as a copy that a Mac made without copying the contents (clone).
pub fn own_bytes(path: &Path) -> io::Result<u64> {
    let metadata = fs::symlink_metadata(path)?;
    let is_shared = link_count(path, &metadata)? > 1 || clone_count(path)? > 1;
    Ok(if is_shared { 0 } else { bytes_on_disk(&metadata) })
}

#[cfg(unix)]
fn bytes_on_disk(metadata: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(metadata) * 512
}

#[cfg(windows)]
fn bytes_on_disk(metadata: &fs::Metadata) -> u64 {
    metadata.len()
}

#[cfg(unix)]
fn link_count(_: &Path, metadata: &fs::Metadata) -> io::Result<u64> {
    Ok(std::os::unix::fs::MetadataExt::nlink(metadata))
}

#[cfg(windows)]
fn link_count(path: &Path, _: &fs::Metadata) -> io::Result<u64> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};

    // Asks for no access to the contents, so a virus scanner has nothing to check.
    let file = fs::OpenOptions::new().access_mode(0).open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open, and `info` is the struct the call fills.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info.nNumberOfLinks.into())
}

/// How many files share these contents, this one included.
#[cfg(target_os = "macos")]
fn clone_count(path: &Path) -> io::Result<u32> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    /// From sys/attr.h; the libc crate does not have it.
    const ATTR_CMNEXT_CLONE_REFCNT: libc::attrgroup_t = 0x1000;

    #[repr(C)]
    #[derive(Default)]
    struct Answer {
        length: u32,
        clones: u32,
    }

    let path = CString::new(path.as_os_str().as_bytes())?;
    let mut wanted = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: ATTR_CMNEXT_CLONE_REFCNT,
    };
    let mut answer = Answer::default();
    // SAFETY: the path ends in a zero byte, and the answer is as long as stated.
    let result = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut wanted).cast(),
            (&raw mut answer).cast(),
            size_of::<Answer>(),
            libc::FSOPT_ATTR_CMN_EXTENDED | libc::FSOPT_NOFOLLOW,
        )
    };
    // Drives that are not APFS have no clones, and say so with an error.
    Ok(if result == 0 { answer.clones } else { 1 })
}

#[cfg(not(target_os = "macos"))]
fn clone_count(_: &Path) -> io::Result<u32> {
    Ok(1)
}

#[cfg(unix)]
fn kind_of(file_type: fs::FileType) -> NodeKind {
    if file_type.is_symlink() {
        NodeKind::Symlink
    } else if file_type.is_dir() {
        NodeKind::Directory
    } else if file_type.is_file() {
        NodeKind::File
    } else {
        NodeKind::Other
    }
}

/// `std::fs::read_dir` leaves out the space on disk, and asking per file is
/// slow, so this reads the folder's own table, which has it for every entry.
#[cfg(windows)]
pub fn list(folder: &Path) -> io::Result<Vec<Entry>> {
    use std::{
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        ptr, slice,
    };
    use windows_sys::Win32::{
        Foundation::ERROR_NO_MORE_FILES,
        Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FULL_DIR_INFO, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE, FileFullDirectoryInfo, GetFileInformationByHandleEx,
        },
    };

    let handle = fs::OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(folder)?;
    let mut entries = Vec::new();
    // u64 items keep the records aligned.
    let mut buffer = vec![0u64; 8 * 1024];
    let bytes = size_of_val(buffer.as_slice()) as u32;
    loop {
        // SAFETY: the handle is open and the buffer is as long as stated.
        let filled = unsafe {
            GetFileInformationByHandleEx(
                handle.as_raw_handle(),
                FileFullDirectoryInfo,
                buffer.as_mut_ptr().cast(),
                bytes,
            )
        };
        if filled == 0 {
            let error = io::Error::last_os_error();
            let is_end = error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32);
            return if is_end { Ok(entries) } else { Err(error) };
        }
        let mut offset = 0;
        loop {
            // SAFETY: the system filled the buffer with a chain of records, each
            // `NextEntryOffset` after the last, with its name right behind it.
            let (record, name) = unsafe {
                let start = buffer.as_ptr().cast::<u8>().add(offset);
                let record = start.cast::<FILE_FULL_DIR_INFO>();
                let name = ptr::addr_of!((*record).FileName).cast::<u16>();
                let length = (*record).FileNameLength as usize / 2;
                (&*record, slice::from_raw_parts(name, length))
            };
            let name = String::from_utf16_lossy(name);
            if name != "." && name != ".." {
                entries.push(windows_entry(record, name));
            }
            if record.NextEntryOffset == 0 {
                break;
            }
            offset += record.NextEntryOffset as usize;
        }
    }
}

#[cfg(windows)]
fn windows_entry(
    record: &windows_sys::Win32::Storage::FileSystem::FILE_FULL_DIR_INFO,
    name: String,
) -> Entry {
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT};

    const SYMLINK: u32 = 0xA000_000C;
    const JUNCTION: u32 = 0xA000_0003;
    /// 100 ns steps between 1601, where Windows starts counting, and 1970.
    const UNIX_EPOCH_STEPS: i64 = 116_444_736_000_000_000;

    let has = |attribute| record.FileAttributes & attribute != 0;
    // For these entries the size field holds the kind of link. Others, such as
    // OneDrive placeholders, are ordinary files and folders to the user.
    let kind = if has(FILE_ATTRIBUTE_REPARSE_POINT) && matches!(record.EaSize, SYMLINK | JUNCTION) {
        NodeKind::Symlink
    } else if has(FILE_ATTRIBUTE_DIRECTORY) {
        NodeKind::Directory
    } else {
        NodeKind::File
    };
    let is_file = kind == NodeKind::File;
    Entry {
        name,
        kind,
        size: if is_file { record.AllocationSize.max(0) as u64 } else { 0 },
        modified_ms: (record.LastWriteTime - UNIX_EPOCH_STEPS) as f64 / 10_000.0,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_files_folders_and_their_space_on_disk() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("Файл 🎬.txt"), vec![7; 100_000]).unwrap();
        fs::create_dir(folder.path().join("inner")).unwrap();
        for index in 0..3000 {
            fs::write(folder.path().join(format!("{index}")), "").unwrap();
        }
        let entries = list(folder.path()).unwrap();
        assert_eq!(entries.len(), 3002);
        let file = entries.iter().find(|entry| entry.name == "Файл 🎬.txt").unwrap();
        assert_eq!(file.kind, NodeKind::File);
        assert!((100_000..200_000).contains(&file.size), "{}", file.size);
        assert!((now_ms() as f64 - file.modified_ms).abs() < 60_000.0);
        let inner = entries.iter().find(|entry| entry.name == "inner").unwrap();
        assert_eq!((inner.kind, inner.size), (NodeKind::Directory, 0));
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let error = list(&folder.path().join("gone")).err().unwrap();
        assert_eq!(error_code(&error), "ENOENT");
        assert!(free_bytes(&folder.path().join("gone/deeper")).unwrap() > 0);
    }
}
