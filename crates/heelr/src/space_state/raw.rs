//! `heelr state --files` and `heelr state --file <path>`: the files in a space's state
//! folder as they are, for the debug dialog's `Raw` view. Both read and never write, and
//! neither reads outside the space's state folder.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::state::Space;

use super::SCHEMA;

/// The most of a file `heelr state --file` returns, in bytes: its first 256 KiB, or the last
/// 256 KiB of a log. A mod has 50 ms to render, so the dialog never gets more.
pub const MOST_BYTES: u64 = 256 * 1024;

/// The most records `heelr state --file` returns of a log: its newest 500.
pub const MOST_RECORDS: usize = 500;

/// How much of a file's start decides whether it's binary.
const SNIFF_BYTES: usize = 8 * 1024;

/// The files in a space's state folder, as `heelr state --files` prints them.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StateFiles"))]
pub struct Files {
    pub schema: u32,
    pub space: String,
    /// The space's state folder.
    pub root: PathBuf,
    /// What's in it: folders first, then files, each by name.
    pub entries: Vec<Entry>,
}

/// A folder, a file, or a link in the state folder.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StateEntry"))]
pub struct Entry {
    pub name: String,
    /// The path `heelr state --file` takes for it: relative to the state folder, with `/`
    /// between its parts on every platform.
    pub path: String,
    pub kind: EntryKind,
    /// Its size in bytes. 0 for a folder and a link.
    pub size: u64,
    /// What a folder holds, in the same order. Empty for a file and a link.
    pub children: Vec<Entry>,
}

/// What an entry is. A link is listed and never followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum EntryKind {
    Folder,
    File,
    Link,
}

/// One file of the state folder, as `heelr state --file` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StateFile"))]
pub struct Opened {
    pub schema: u32,
    /// The path as it was asked for.
    pub path: String,
    pub kind: FileKind,
    /// The whole file's size in bytes.
    pub size: u64,
    /// The file's text, or the part of it `cut` names. Empty for a binary file.
    pub text: String,
    /// What part of the file `text` holds when it isn't all of it, such as "the last 500
    /// records". `None` when `text` is the whole file.
    pub cut: Option<String>,
}

/// How the dialog shows a file, by its name and what's in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    Markdown,
    /// JSON lines: one record a line.
    Jsonl,
    Json,
    Text,
    Binary,
}

impl Files {
    /// The tree as a person reads it in a terminal, a line for each entry.
    pub fn to_text(&self) -> String {
        fn lines(entries: &[Entry], depth: usize, out: &mut Vec<String>) {
            for entry in entries {
                let indent = "  ".repeat(depth);
                match entry.kind {
                    EntryKind::Folder => out.push(format!("{indent}{}/", entry.name)),
                    EntryKind::File => {
                        out.push(format!("{indent}{}  {}", entry.name, size_text(entry.size)));
                    }
                    EntryKind::Link => out.push(format!("{indent}{} (link)", entry.name)),
                }
                lines(&entry.children, depth + 1, out);
            }
        }
        let mut out = vec![self.root.display().to_string()];
        lines(&self.entries, 1, &mut out);
        out.join("\n")
    }
}

impl Opened {
    /// The file as a person reads it in a terminal: what part of it this is, then its text.
    pub fn to_text(&self) -> String {
        let mut out = Vec::new();
        if let Some(cut) = &self.cut {
            out.push(format!("({cut})"));
        }
        if self.kind == FileKind::Binary {
            out.push(format!("a binary file of {}", size_text(self.size)));
        } else {
            out.push(self.text.trim_end().to_string());
        }
        out.join("\n")
    }
}

/// A size as the dialog words it: `812 B`, `256 KiB`, or `1.2 MiB`.
pub(crate) fn size_text(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * KIB;
    if bytes < KIB {
        format!("{bytes} B")
    } else if bytes < MIB {
        format!("{} KiB", bytes / KIB)
    } else {
        let tenths = bytes * 10 / MIB;
        format!("{}.{} MiB", tenths / 10, tenths % 10)
    }
}

pub(super) fn failed(path: &Path, source: io::Error) -> Error {
    Error::State {
        path: path.to_path_buf(),
        source,
    }
}

/// The entries in `folder`, whose path from the state folder is `prefix`: folders first,
/// then files and links, each by name. A link isn't followed, so nothing outside the
/// state folder is listed.
pub(super) fn entries(folder: &Path, prefix: &str) -> Result<Vec<Entry>, Error> {
    let listing = match fs::read_dir(folder) {
        Ok(listing) => listing,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(failed(folder, source)),
    };
    let mut found = Vec::new();
    for item in listing {
        let item = item.map_err(|source| failed(folder, source))?;
        let name = item.file_name().to_string_lossy().into_owned();
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let place = item.path();
        let meta = fs::symlink_metadata(&place).map_err(|source| failed(&place, source))?;
        let (kind, size, children) = if meta.file_type().is_symlink() {
            (EntryKind::Link, 0, Vec::new())
        } else if meta.is_dir() {
            (EntryKind::Folder, 0, entries(&place, &path)?)
        } else {
            (EntryKind::File, meta.len(), Vec::new())
        };
        found.push(Entry {
            name,
            path,
            kind,
            size,
            children,
        });
    }
    found.sort_by(|a, b| {
        (a.kind != EntryKind::Folder, &a.name).cmp(&(b.kind != EntryKind::Folder, &b.name))
    });
    Ok(found)
}

/// The files in the state folder of `space`, whose id is `id`.
pub fn files(space: &Space, id: &str) -> Result<Files, Error> {
    Ok(Files {
        schema: SCHEMA,
        space: id.to_string(),
        root: space.dir().to_path_buf(),
        entries: entries(space.dir(), "")?,
    })
}

/// The file `asked` names in the state folder `root`. Refuses a path that isn't relative,
/// one with `..` or `.` in it, one that a link takes outside the folder, and one that isn't
/// a file.
fn resolve(root: &Path, asked: &Path) -> Result<PathBuf, Error> {
    let refused = |why| Error::StatePath {
        path: asked.to_path_buf(),
        why,
    };
    let mut parts = asked.components().peekable();
    if parts.peek().is_none() {
        return Err(refused("it names no file"));
    }
    for part in parts {
        match part {
            Component::Normal(_) => {}
            Component::ParentDir => return Err(refused("`..` would leave the state folder")),
            Component::CurDir => return Err(refused("`.` isn't a name in the state folder")),
            Component::RootDir | Component::Prefix(_) => {
                return Err(refused("it isn't relative to the state folder"));
            }
        }
    }
    let real_root = fs::canonicalize(root).map_err(|source| failed(root, source))?;
    let joined = root.join(asked);
    let real = match fs::canonicalize(&joined) {
        Ok(real) => real,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(refused("no such file is in the state folder"));
        }
        Err(source) => return Err(failed(&joined, source)),
    };
    if !real.starts_with(&real_root) {
        return Err(refused("a link takes it outside the state folder"));
    }
    if !real.is_file() {
        return Err(refused("it isn't a file"));
    }
    Ok(real)
}

/// How the dialog shows a file named `name`.
fn kind_of(name: &Path) -> FileKind {
    match name.extension().and_then(|ext| ext.to_str()) {
        Some("md") => FileKind::Markdown,
        Some("jsonl") => FileKind::Jsonl,
        Some("json") => FileKind::Json,
        _ => FileKind::Text,
    }
}

/// `bytes` as text, or `None` when they're binary: they hold a NUL, or aren't UTF-8. A
/// character that the cap cut in two at the end is dropped.
pub(super) fn text_of(bytes: &[u8]) -> Option<String> {
    if bytes[..bytes.len().min(SNIFF_BYTES)].contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_string()),
        Err(error) if error.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

/// The file `asked` names in the state folder of `space`, cut to what the dialog draws. A
/// log keeps its newest `MOST_RECORDS` records from its last `MOST_BYTES`. Any other file
/// keeps its first `MOST_BYTES`.
pub fn read(space: &Space, asked: &Path) -> Result<Opened, Error> {
    let path = resolve(space.dir(), asked)?;
    let mut file = File::open(&path).map_err(|source| failed(&path, source))?;
    let size = file
        .metadata()
        .map_err(|source| failed(&path, source))?
        .len();
    let kind = kind_of(asked);
    let log = kind == FileKind::Jsonl;
    let start = if log {
        size.saturating_sub(MOST_BYTES)
    } else {
        0
    };
    file.seek(SeekFrom::Start(start))
        .map_err(|source| failed(&path, source))?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|source| failed(&path, source))?;
    let shown = asked
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");

    // A read that starts inside a log starts inside a record, and might start inside a
    // character of it, so the bytes up to the first line's end are dropped before they're
    // read as text.
    if start > 0 {
        let from = bytes
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(bytes.len(), |at| at + 1);
        bytes.drain(..from);
    }
    let Some(mut text) = text_of(&bytes) else {
        return Ok(Opened {
            schema: SCHEMA,
            path: shown,
            kind: FileKind::Binary,
            size,
            text: String::new(),
            cut: None,
        });
    };
    let mut cut = None;
    if log {
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let kept = lines.len().min(MOST_RECORDS);
        if start > 0 || lines.len() > MOST_RECORDS {
            cut = Some(format!("the last {kept} records of {}", size_text(size)));
        }
        text = lines[lines.len() - kept..].join("\n");
    } else if size > MOST_BYTES {
        cut = Some(format!(
            "the first {} of {}",
            size_text(MOST_BYTES),
            size_text(size)
        ));
    }
    Ok(Opened {
        schema: SCHEMA,
        path: shown,
        kind,
        size,
        text,
        cut,
    })
}

#[cfg(test)]
mod tests;
