//! Space by kind of file, and the largest files of a kind.

use std::{collections::HashMap, io, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    model::NodeKind,
    paths::display,
    scan::{Found, Scan},
    top_list::TopList,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Images,
    Videos,
    Audio,
    Archives,
    Documents,
    Code,
    Data,
    Apps,
    Other,
}

const CATEGORIES: [(Category, &str, &[&str]); 9] = [
    (
        Category::Images,
        "Images",
        &["jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "tif", "tiff", "bmp", "svg", "ico"],
    ),
    (Category::Videos, "Videos", &["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "flv", "mpg", "mpeg"]),
    (Category::Audio, "Audio", &["mp3", "wav", "flac", "aac", "m4a", "ogg", "opus", "aif", "aiff"]),
    (
        Category::Archives,
        "Archives",
        &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "zst", "dmg", "iso", "pkg"],
    ),
    (
        Category::Documents,
        "Documents",
        &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pages", "numbers", "key", "rtf", "txt", "md"],
    ),
    (
        Category::Code,
        "Code",
        &[
            "js", "jsx", "ts", "tsx", "mjs", "cjs", "py", "rb", "go", "rs", "java", "kt", "swift", "c", "cc",
            "cpp", "h", "hpp", "cs", "php", "sh", "zsh", "bash", "html", "css", "scss", "sass",
        ],
    ),
    (
        Category::Data,
        "Data",
        &[
            "json", "xml", "yaml", "yml", "csv", "tsv", "sqlite", "sqlite3", "db", "log", "ndjson",
            "parquet", "avro",
        ],
    ),
    (Category::Apps, "Apps", &["app", "exe", "apk", "ipa", "bin", "dylib", "so", "framework"]),
    (Category::Other, "Other", &[]),
];

/// The extension in lower case, without its dot; empty if there is none.
pub fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn category(extension: &str) -> Category {
    CATEGORIES
        .iter()
        .find(|(.., extensions)| extensions.contains(&extension))
        .map_or(Category::Other, |&(category, ..)| category)
}

/// Which files to look at. Empty: all of them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filter {
    pub category: Option<Category>,
    /// Part of an extension, with or without the dot.
    pub extension: String,
    /// `extension` is the whole extension, or empty for files without one.
    pub exact: bool,
}

impl Filter {
    fn wanted(&self) -> impl Fn(&str, Category) -> bool {
        let part = self.extension.trim().trim_start_matches('.').to_lowercase();
        let (wanted, exact) = (self.category, self.exact);
        move |extension, category| {
            let fits = if exact { extension == part } else { extension.contains(&part) };
            fits && wanted.is_none_or(|wanted| wanted == category)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Total {
    pub count: u64,
    pub total_size: u64,
}

impl Total {
    fn add(&mut self, size: u64) {
        self.count += 1;
        self.total_size += size;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CategoryTotal {
    pub category: Category,
    pub label: &'static str,
    #[serde(flatten)]
    pub total: Total,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionTotal {
    pub extension: String,
    pub category: Category,
    pub category_label: &'static str,
    #[serde(flatten)]
    pub total: Total,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileTypes {
    /// Of the whole scan, whatever the filter.
    pub all: Total,
    pub categories: Vec<CategoryTotal>,
    /// Those the filter lets through, largest first.
    pub extensions: Vec<ExtensionTotal>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_at: f64,
    pub category: Category,
    pub extension: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Files {
    #[serde(flatten)]
    pub total: Total,
    /// Largest first.
    pub files: Vec<FileRecord>,
}

pub fn file_types(scan: &Scan, filter: &Filter, limit: usize) -> io::Result<FileTypes> {
    let mut by_extension: HashMap<String, Total> = HashMap::new();
    scan.visit(|found| {
        if found.kind == NodeKind::File {
            by_extension.entry(extension(found.name)).or_default().add(found.size);
        }
    })?;
    let mut all = Total::default();
    let mut categories = CATEGORIES
        .map(|(category, label, _)| CategoryTotal { category, label, total: Total::default() })
        .to_vec();
    let mut extensions = Vec::new();
    let is_wanted = filter.wanted();
    for (extension, total) in by_extension {
        let category = category(&extension);
        let of_category = &mut categories[category as usize];
        for sum in [&mut all, &mut of_category.total] {
            sum.count += total.count;
            sum.total_size += total.total_size;
        }
        if is_wanted(&extension, category) {
            extensions.push(ExtensionTotal { extension, category, category_label: of_category.label, total });
        }
    }
    extensions.sort_by(|a, b| {
        let largest = b.total.total_size.cmp(&a.total.total_size);
        largest.then(b.total.count.cmp(&a.total.count)).then_with(|| a.extension.cmp(&b.extension))
    });
    extensions.truncate(limit);
    Ok(FileTypes { all, categories, extensions })
}

/// The largest files the filter lets through, after skipping the first `offset`.
pub fn largest_files(scan: &Scan, filter: &Filter, offset: usize, limit: usize) -> io::Result<Files> {
    let is_wanted = filter.wanted();
    let mut total = Total::default();
    let mut files = TopList::new(offset + limit, |a: &FileRecord, b: &FileRecord| {
        b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path))
    });
    scan.visit(|found| {
        if found.kind != NodeKind::File {
            return;
        }
        let extension = extension(found.name);
        let category = category(&extension);
        if is_wanted(&extension, category) {
            total.add(found.size);
            if files.has_room_for(|worst| found.size >= worst.size) {
                files.add(record(found, category, extension));
            }
        }
    })?;
    Ok(Files { total, files: files.into_vec().into_iter().skip(offset).collect() })
}

fn record(found: &Found<'_>, category: Category, extension: String) -> FileRecord {
    FileRecord {
        path: display(&found.path()),
        name: found.name.to_owned(),
        size: found.size,
        modified_at: found.modified_ms,
        category,
        extension,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_to_categories() {
        for (name, expected_extension, expected) in [
            ("Movie.MOV", "mov", Category::Videos),
            ("backup.tar.gz", "gz", Category::Archives),
            (".gitignore", "", Category::Other),
            ("README", "", Category::Other),
            ("odd.", "", Category::Other),
            ("Фото.jpg", "jpg", Category::Images),
        ] {
            assert_eq!(extension(name), expected_extension, "{name}");
            assert_eq!(category(&extension(name)), expected, "{name}");
        }
    }

    #[test]
    fn categories_are_listed_in_the_order_they_are_numbered() {
        for (index, (category, ..)) in CATEGORIES.iter().enumerate() {
            assert_eq!(*category as usize, index);
        }
    }

    #[test]
    fn filters() {
        let filter =
            |category, extension: &str, exact| Filter { category, extension: extension.into(), exact };
        assert!(Filter::default().wanted()("mov", Category::Videos));
        assert!(filter(None, " .MO", false).wanted()("mov", Category::Videos));
        assert!(!filter(None, "mo", true).wanted()("mov", Category::Videos));
        assert!(!filter(Some(Category::Audio), "", false).wanted()("mov", Category::Videos));
        assert!(filter(None, "", true).wanted()("", Category::Other));
        assert!(!filter(None, "", true).wanted()("mov", Category::Videos));
    }
}
