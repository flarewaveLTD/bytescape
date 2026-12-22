//! Where to start when nothing was scanned yet.

use std::path::Path;

use crate::{
    model::{PlaceKind, StartPlace},
    paths::display,
};

/// On Windows every disk, because files are often spread over several there.
/// Elsewhere the home folder: it holds the user's files, and usually most of the space.
pub fn places(home: &Path) -> Vec<StartPlace> {
    #[cfg(windows)]
    match disks(home) {
        Ok(disks) if !disks.is_empty() => return disks,
        Ok(_) => log::error!("no disks found"),
        Err(error) => log::error!("disks: {error}"),
    }
    vec![StartPlace {
        kind: PlaceKind::Home,
        path: display(home),
        name: "Home folder".to_owned(),
        label: String::new(),
        free_bytes: fs4::available_space(home).unwrap_or(0),
        total_bytes: fs4::total_space(home).unwrap_or(0),
    }]
}

/// The one with the home folder first, the others by letter.
#[cfg(windows)]
fn disks(home: &Path) -> Result<Vec<StartPlace>, sysinfo::Error> {
    let found = sysinfo::Disks::new_with_refreshed_list()?;
    let mut disks: Vec<&sysinfo::Disk> = found.iter().filter(|disk| disk.total_space() > 0).collect();
    disks.sort_by_key(|disk| (!home.starts_with(disk.mount_point()), disk.mount_point().to_owned()));
    let place = |disk: &sysinfo::Disk| {
        let path = display(disk.mount_point());
        StartPlace {
            kind: PlaceKind::Disk,
            name: path.trim_end_matches('\\').to_owned(),
            label: disk.name().to_string_lossy().into_owned(),
            free_bytes: disk.available_space(),
            total_bytes: disk.total_space(),
            path,
        }
    };
    Ok(disks.into_iter().map(place).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_place_holds_the_home_folder() {
        let home = std::env::home_dir().unwrap();
        let places = places(&home);
        assert!(home.starts_with(&places[0].path), "{places:?}");
        for place in &places {
            assert!(Path::new(&place.path).is_dir(), "{place:?}");
            assert!(place.free_bytes <= place.total_bytes && place.total_bytes > 0, "{place:?}");
        }
        if cfg!(windows) {
            assert!(
                places.iter().all(|place| place.name.len() == 2 && place.name.ends_with(':')),
                "{places:?}"
            );
        } else {
            assert_eq!(places.len(), 1);
        }
    }
}
