//! Choices that outlive the app.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use crate::{
    model::{KeepScans, Theme},
    scan::replace_file,
};

/// The folder scans are saved in, inside whatever place the user picks.
pub const STORE_FOLDER: &str = "disk-space-visualizer-scans";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// `None`: the system's temporary folder.
    #[serde(deserialize_with = "or_default")]
    pub scan_root: Option<PathBuf>,
    #[serde(deserialize_with = "or_default")]
    pub keep_scans: KeepScans,
    /// `None`: as the system looks.
    #[serde(deserialize_with = "or_default")]
    pub theme: Option<Theme>,
    /// Places moved away from, whose data is not all deleted yet.
    #[serde(deserialize_with = "or_default")]
    pub old_scan_roots: Vec<PathBuf>,
}

/// One value that makes no sense should not cost the user the others.
fn or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(input: D) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(input)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Settings {
    /// The saved settings, or the defaults where there are none.
    pub fn load(path: &Path) -> Self {
        let saved = fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok());
        let mut settings: Self = saved.unwrap_or_default();
        settings.scan_root = settings.scan_root.filter(|root| root.is_absolute());
        // Scan data in these gets deleted: accept only folders this app names.
        settings.old_scan_roots.retain(|root| root.is_absolute() && root.ends_with(STORE_FOLDER));
        settings
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        replace_file(path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn come_back_as_saved() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let settings = Settings {
            scan_root: Some(folder.path().to_owned()),
            keep_scans: KeepScans::OneDay,
            theme: Some(Theme::Dark),
            old_scan_roots: vec![folder.path().join(STORE_FOLDER)],
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }

    #[test]
    fn a_bad_value_does_not_cost_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(
            &path,
            r#"{"scanRoot": null, "keepScans": 9, "theme": "pink", "new": 1, "oldScanRoots": ["x", "/", "/tmp/other"]}"#,
        )
        .unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
