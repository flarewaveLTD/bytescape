//! Finding files and folders by name, forgiving gaps: "dwnl" finds Downloads.

use std::{cmp::Ordering, io, path::MAIN_SEPARATOR, path::PathBuf};

use crate::{
    model::ScanNode,
    paths::display,
    scan::{Found, Scan},
    top_list::TopList,
};

struct Match {
    /// Its name starts with the query.
    is_prefix: bool,
    score: usize,
    node: ScanNode,
}

fn best_first(a: &Match, b: &Match) -> Ordering {
    let by_name = b.is_prefix.cmp(&a.is_prefix).then(b.score.cmp(&a.score));
    by_name.then(b.node.size.cmp(&a.node.size)).then_with(|| a.node.path.cmp(&b.node.path))
}

pub fn search(scan: &Scan, query: &str, limit: usize) -> io::Result<Vec<ScanNode>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut best = TopList::new(limit, best_first);
    // Entries of one folder come together: its path is worked out once.
    let mut folder = PathBuf::new();
    let mut path = String::new();
    let mut folder_length = 0;
    scan.visit(|found| {
        if folder.as_os_str() != found.folder.as_os_str() {
            folder = found.folder.to_owned();
            path = display(found.folder).to_lowercase();
            if !path.ends_with(MAIN_SEPARATOR) {
                path.push(MAIN_SEPARATOR);
            }
            folder_length = path.len();
        }
        let name = found.name.to_lowercase();
        path.truncate(folder_length);
        path.push_str(&name);
        let score = (score(&name, &query) * 2).max(score(&path, &query));
        if score > 0 {
            best.add(Match { is_prefix: name.starts_with(&query), score, node: node(found) });
        }
    })?;
    Ok(best.into_vec().into_iter().map(|found| found.node).collect())
}

fn node(found: &Found<'_>) -> ScanNode {
    ScanNode {
        path: display(&found.path()),
        name: found.name.to_owned(),
        kind: found.kind,
        size: found.size,
        total_children: 0,
        error_count: 0,
        is_hidden: false,
        hidden_count: 0,
        modified_at: Some(found.modified_ms),
    }
}

/// How well `query` fits `text`, both in lower case. Zero: not all of its
/// letters are there in order. Letters in a row and at the start of a word count more.
fn score(text: &str, query: &str) -> usize {
    if text == query {
        return 10_000;
    }
    if let Some(at) = text.find(query) {
        return 7000_usize.saturating_sub(at).max(1);
    }
    let mut score = 0;
    let mut rest = text.chars();
    let mut before = None;
    for wanted in query.chars() {
        let mut skipped = false;
        loop {
            let Some(letter) = rest.next() else { return 0 };
            let starts_word = before.is_none_or(|before| "/\\-_.".contains(before));
            before = Some(letter);
            if letter == wanted {
                score += if skipped { 2 } else { 8 } + if starts_word { 5 } else { 0 };
                break;
            }
            skipped = true;
        }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn better_fits_score_higher() {
        let texts = ["note", "note.txt", "my-note", "n-o-t-e", "nxoxtxe", "eton"];
        let scores = texts.map(|text| score(text, "note"));
        assert!(scores.is_sorted_by(|a, b| a > b), "{scores:?}");
        assert_eq!(scores[5], 0);
    }

    #[test]
    fn other_alphabets_and_very_long_paths() {
        assert!(score("мои фильмы", "фильм") > 6000);
        assert!(score("мои фильмы", "мфм") > 0);
        assert!(score(&format!("{}note", "x".repeat(9000)), "note") > 0);
    }
}
