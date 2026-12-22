use std::io;

use thiserror::Error;

/// Everything that can go wrong, worded for the person using the app.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Scan not found")]
    NoScan,
    #[error("Folder not found: {0}")]
    FolderNotFound(String),
    #[error("No permission to open {0}")]
    NoPermission(String),
    #[error("Not a folder: {0}")]
    NotAFolder(String),
    #[error("Not part of the scan: {}", first_few(.0))]
    NotInScan(Vec<String>),
    #[error("Wait for the running scan to finish, or stop it first")]
    ScanRunning,
    // The next ones are for AI apps, which pass them on to the user.
    #[error(
        "Deleting is turned off. The user can turn on \"Let AI delete files for you\" in the Ask AI tab of Bytescape. Do not delete the files in another way."
    )]
    AgentsMayNotTrash,
    #[error("Too important to delete for an AI app: {}. Choose single files or folders in there.", first_few(.0))]
    OffLimits(Vec<String>),
    #[error("Too many at once. Ask for at most {0} files or folders.")]
    TooMany(usize),
    #[error("Bytescape is still waiting for the user to answer the last request")]
    StillAsking,
    #[error("The user said no. Nothing was deleted. Do not ask for the same files again.")]
    UserSaidNo,
    #[error(
        "The user did not answer in time. Nothing was deleted. Ask them to look at Bytescape, then try again."
    )]
    NoAnswer,
    /// Starting a scan would fill the drive that holds scan data.
    #[error("Not enough free space for scan data in {storage_path}")]
    NotEnoughSpace { storage_path: String, free_bytes: u64, required_bytes: u64 },
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

fn first_few(paths: &[String]) -> String {
    let more = if paths.len() > 3 { "…" } else { "" };
    format!("{}{more}", paths[..paths.len().min(3)].join(", "))
}
