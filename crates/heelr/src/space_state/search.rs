//! `heelr state --search <text>`: where a text is in a space's state folder, in the names
//! of its folders and files and in the lines of its files, for the debug dialog's search.
//! It reads and never writes, and it reads nothing outside the state folder: it walks the
//! folder as `heelr state --files` lists it, and follows no link.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[cfg(doc)]
use crate::error::Error;
use crate::state::Space;
use crate::text::size_text;

use super::SCHEMA;
use super::raw::{Entry, EntryKind, entries, failed, text_of};

/// The most matches `heelr state --search` returns. The dialog draws each, and a mod has 50
/// ms to render.
pub const MOST_FOUND: usize = 200;

/// The largest file whose lines are searched, in bytes. A larger one is searched by its
/// name alone, and `unread` names it.
pub const MOST_SEARCHED: u64 = 4 * 1024 * 1024;

/// How many characters of a line a match shows before the text it found, and how many
/// from its start on.
const BEFORE: usize = 60;
const FROM: usize = 140;

/// Where a text is in a space's state folder, as `heelr state --search` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StateSearch"))]
pub struct Search {
    pub schema: u32,
    /// The text searched for. Case is ignored.
    pub text: String,
    /// Each match, in the order `heelr state --files` lists the entries, and by line in a
    /// file.
    pub matches: Vec<Found>,
    /// Why `matches` isn't all of them, such as "the first 200 matches". `None` when it is.
    pub cut: Option<String>,
    /// The files too large for their lines to be searched, by path.
    pub unread: Vec<String>,
}

/// A folder or file whose name holds the text, or a line of a file that does.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StateFound"))]
pub struct Found {
    /// The path `heelr state --file` takes for the file, or the folder's.
    pub path: String,
    pub kind: EntryKind,
    /// The line it's on, counted from 1. `None` when the name holds the text.
    pub line: Option<usize>,
    /// The name, or the part of the line around the text, with `…` where it was cut.
    pub text: String,
}

impl Search {
    /// The matches as a person reads them in a terminal: `path:line: text`, a line each.
    pub fn to_text(&self) -> String {
        let mut out: Vec<String> = self
            .matches
            .iter()
            .map(|found| match found.line {
                Some(line) => format!("{}:{line}: {}", found.path, found.text),
                None => found.path.clone(),
            })
            .collect();
        if out.is_empty() {
            out.push(format!("nothing in the state folder holds {:?}", self.text));
        }
        if let Some(cut) = &self.cut {
            out.push(format!("(shows {cut})"));
        }
        for path in &self.unread {
            out.push(format!(
                "(didn't search the lines of {path}: it's over {})",
                size_text(MOST_SEARCHED)
            ));
        }
        out.join("\n")
    }
}

/// Where `needle`, already in lowercase, is in `line`, ignoring case: the byte range of the
/// text it matched. A character whose lowercase is longer than one character, such as `İ`,
/// matches as its lowercase does.
fn find(line: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() || !line.to_lowercase().contains(needle) {
        return None;
    }
    for (start, _) in line.char_indices() {
        let mut folded = String::new();
        for (offset, ch) in line[start..].char_indices() {
            folded.extend(ch.to_lowercase());
            if folded.len() >= needle.len() {
                if folded.starts_with(needle) {
                    return Some((start, start + offset + ch.len_utf8()));
                }
                break;
            }
            if !needle.starts_with(&folded) {
                break;
            }
        }
    }
    None
}

/// The part of `line` around the match that starts at byte `start`: at most `BEFORE`
/// characters before it and `FROM` from it, with `…` where the line goes on.
fn excerpt(line: &str, start: usize) -> String {
    let head = &line[..start];
    let skipped = head.chars().count().saturating_sub(BEFORE);
    let from = head.char_indices().nth(skipped).map_or(start, |(at, _)| at);
    let tail = &line[start..];
    let end = tail
        .char_indices()
        .nth(FROM)
        .map_or(line.len(), |(at, _)| start + at);
    format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        &line[from..end],
        if end < line.len() { "…" } else { "" }
    )
}

/// What the walk has found so far, and whether it's full.
struct Walk {
    needle: String,
    matches: Vec<Found>,
    unread: Vec<String>,
    /// Whether a match was found after `MOST_FOUND`.
    more: bool,
}

impl Walk {
    /// Adds a match, and says whether the walk goes on.
    fn add(&mut self, found: Found) -> bool {
        if self.matches.len() == MOST_FOUND {
            self.more = true;
            return false;
        }
        self.matches.push(found);
        true
    }

    /// Searches `list`, whose folder is `folder`. Says whether the walk goes on.
    fn entries(&mut self, folder: &Path, list: &[Entry]) -> anyhow::Result<bool> {
        for entry in list {
            // A link isn't followed, so nothing outside the state folder is read.
            if entry.kind == EntryKind::Link {
                continue;
            }
            let place = folder.join(&entry.name);
            if find(&entry.name, &self.needle).is_some()
                && !self.add(Found {
                    path: entry.path.clone(),
                    kind: entry.kind,
                    line: None,
                    text: entry.name.clone(),
                })
            {
                return Ok(false);
            }
            let goes_on = if entry.kind == EntryKind::Folder {
                self.entries(&place, &entry.children)?
            } else {
                self.lines(&place, entry)?
            };
            if !goes_on {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Searches the lines of the file `entry`, at `place`. A binary file has none, and nor
    /// does one that went after the folder was listed, such as a `.partial` file a write
    /// renamed away. Says whether the walk goes on.
    fn lines(&mut self, place: &PathBuf, entry: &Entry) -> anyhow::Result<bool> {
        if entry.size > MOST_SEARCHED {
            self.unread.push(entry.path.clone());
            return Ok(true);
        }
        let bytes = match fs::read(place) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
            Err(source) => return Err(failed(place, source).into()),
        };
        let Some(text) = text_of(&bytes) else {
            return Ok(true);
        };
        for (at, line) in text.lines().enumerate() {
            if let Some((start, _)) = find(line, &self.needle)
                && !self.add(Found {
                    path: entry.path.clone(),
                    kind: entry.kind,
                    line: Some(at + 1),
                    text: excerpt(line, start),
                })
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Where `text` is in the state folder of `space`, ignoring case: the names of its folders
/// and files, and the lines of its files. Keeps the first `MOST_FOUND` matches. Text that's
/// empty, or only spaces, matches nothing.
///
/// # Errors
///
/// Returns [`Error::State`] when a folder or a file in the space's state folder can't be read.
pub fn search(space: &Space, text: &str) -> anyhow::Result<Search> {
    let mut walk = Walk {
        needle: text.trim().to_lowercase(),
        matches: Vec::new(),
        unread: Vec::new(),
        more: false,
    };
    if !walk.needle.is_empty() {
        let list = entries(space.dir(), "")?;
        walk.entries(space.dir(), &list)?;
    }
    Ok(Search {
        schema: SCHEMA,
        text: text.to_string(),
        cut: walk.more.then(|| format!("the first {MOST_FOUND} matches")),
        matches: walk.matches,
        unread: walk.unread,
    })
}

#[cfg(test)]
mod tests;
