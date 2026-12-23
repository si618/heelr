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
    /// A page, such as `report.html`, which the dialog draws rendered.
    Html,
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

/// What `place` is, without following a link. `None` when it's gone, such as a `.partial`
/// file a write renamed away after the folder was listed.
fn stat(place: &Path) -> anyhow::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(place) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(failed(place, source).into()),
    }
}

/// The entries in `folder`, whose path from the state folder is `prefix`: folders first,
/// then files and links, each by name. A link isn't followed, so nothing outside the
/// state folder is listed.
pub(crate) fn entries(folder: &Path, prefix: &str) -> anyhow::Result<Vec<Entry>> {
    let listing = match fs::read_dir(folder) {
        Ok(listing) => listing,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(failed(folder, source).into()),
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
        let Some(meta) = stat(&place)? else {
            continue;
        };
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
///
/// # Errors
///
/// Returns [`Error::State`] when a folder in the state folder, or an entry in it, can't be read.
pub fn files(space: &Space, id: &str) -> anyhow::Result<Files> {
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
fn resolve(root: &Path, asked: &Path) -> anyhow::Result<PathBuf> {
    let refused = |why| {
        Error::StatePath {
            path: asked.to_path_buf(),
            why,
        }
        .advise("name a file in the space's state folder, relative to it, as `heelr state --files` lists it")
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
        Err(source) => return Err(failed(&joined, source).into()),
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
        Some("html" | "htm") => FileKind::Html,
        _ => FileKind::Text,
    }
}

/// `bytes` as text, or `None` when they're binary: they hold a NUL, or aren't UTF-8. A
/// character that the cap cut in two at the end is dropped.
pub(super) fn text_of(bytes: &[u8]) -> Option<String> {
    if bytes.iter().take(SNIFF_BYTES).any(|&byte| byte == 0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_string()),
        #[expect(
            clippy::indexing_slicing,
            reason = "a UTF-8 error is valid up to a place within `bytes`"
        )]
        Err(error) if error.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

/// The file `asked` names in the state folder of `space`, cut to what the dialog draws. A
/// log keeps its newest `MOST_RECORDS` records from its last `MOST_BYTES`. Any other file
/// keeps its first `MOST_BYTES`.
///
/// # Errors
///
/// Returns [`Error::StatePath`] when `asked` isn't a relative path to a file in the state folder,
/// or a link takes it outside. Returns [`Error::State`] when the file can't be opened or read.
pub fn read(space: &Space, asked: &Path) -> anyhow::Result<Opened> {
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
        #[expect(clippy::indexing_slicing, reason = "`kept` is at most `lines.len()`")]
        let newest = &lines[lines.len() - kept..];
        text = newest.join("\n");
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
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::space_state::fixture::space_with;

    fn refusal(space: &Space, asked: &str) -> &'static str {
        let result = read(space, Path::new(asked));
        match error_of(&result) {
            Some(Error::StatePath { why, .. }) => why,
            _ => panic!("{asked} wasn't refused: {result:?}"),
        }
    }

    #[test]
    fn stat_gives_none_for_a_path_that_is_gone() {
        let root = tempfile::tempdir().unwrap();

        let meta = stat(&root.path().join("news.jsonl.1.partial")).unwrap();

        assert!(meta.is_none());
    }

    #[test]
    fn files_lists_folders_first_then_files_each_by_name() {
        let (_root, space) = space_with(&[
            ("news.jsonl", b"{}\n"),
            ("briefs/b.md", b"b"),
            ("briefs/a.md", b"aa"),
            ("active.json", b"{}"),
            ("reviews/x.jsonl", b""),
        ]);

        let listed = files(&space, "sp1").unwrap();

        let top: Vec<_> = listed.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(top, ["briefs", "reviews", "active.json", "news.jsonl"]);
        let briefs = &listed.entries[0];
        assert_eq!(briefs.kind, EntryKind::Folder);
        let inside: Vec<_> = briefs
            .children
            .iter()
            .map(|e| (e.path.as_str(), e.size))
            .collect();
        assert_eq!(inside, [("briefs/a.md", 2), ("briefs/b.md", 1)]);
        assert_eq!(listed.root, space.dir());
    }

    #[test]
    fn files_of_a_space_with_no_folder_is_empty() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();

        let listed = files(&space, "sp1").unwrap();

        assert_eq!(listed.entries, []);
    }

    #[cfg(unix)]
    #[test]
    fn files_lists_a_link_and_never_follows_it() {
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.md"), b"no").unwrap();
        let (_root, space) = space_with(&[("news.jsonl", b"")]);
        std::os::unix::fs::symlink(outside.path(), space.dir().join("away")).unwrap();

        let listed = files(&space, "sp1").unwrap();

        let away = listed.entries.iter().find(|e| e.name == "away").unwrap();
        assert_eq!(away.kind, EntryKind::Link);
        assert_eq!(away.children, []);
    }

    #[test]
    fn read_refuses_a_path_with_dot_dot() {
        let (_root, space) = space_with(&[("news.jsonl", b"")]);

        assert_eq!(
            refusal(&space, "../sp1/news.jsonl"),
            "`..` would leave the state folder"
        );
        assert_eq!(
            refusal(&space, "briefs/../news.jsonl"),
            "`..` would leave the state folder"
        );
    }

    #[test]
    fn read_refuses_an_absolute_path() {
        let (_root, space) = space_with(&[("news.jsonl", b"")]);
        let absolute = space.dir().join("news.jsonl");

        let refused = read(&space, &absolute);

        assert_matches!(
            error_of(&refused),
            Some(Error::StatePath {
                why: "it isn't relative to the state folder",
                ..
            })
        );
    }

    #[test]
    fn read_refuses_a_dot_an_empty_path_a_folder_and_a_missing_file() {
        let (_root, space) = space_with(&[("briefs/a.md", b"a")]);

        assert_eq!(
            refusal(&space, "./briefs/a.md"),
            "`.` isn't a name in the state folder"
        );
        assert_eq!(refusal(&space, ""), "it names no file");
        assert_eq!(refusal(&space, "briefs"), "it isn't a file");
        assert_eq!(
            refusal(&space, "gone.md"),
            "no such file is in the state folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn read_refuses_a_link_that_leaves_the_state_folder() {
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.md"), b"no").unwrap();
        let (_root, space) = space_with(&[("news.jsonl", b"")]);
        std::os::unix::fs::symlink(
            outside.path().join("secret.md"),
            space.dir().join("leak.md"),
        )
        .unwrap();
        std::os::unix::fs::symlink(outside.path(), space.dir().join("away")).unwrap();

        assert_eq!(
            refusal(&space, "leak.md"),
            "a link takes it outside the state folder"
        );
        assert_eq!(
            refusal(&space, "away/secret.md"),
            "a link takes it outside the state folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn read_follows_a_link_that_stays_in_the_state_folder() {
        let (_root, space) = space_with(&[("briefs/a.md", b"the brief")]);
        std::os::unix::fs::symlink(space.dir().join("briefs/a.md"), space.dir().join("a.md"))
            .unwrap();

        let opened = read(&space, Path::new("a.md")).unwrap();

        assert_eq!(opened.text, "the brief");
    }

    #[test]
    fn read_gives_a_file_its_kind_by_its_name() {
        let (_root, space) = space_with(&[
            ("briefs/a.md", b"# A"),
            ("news.jsonl", b"{}"),
            ("demo.json", b"{}"),
            ("report.html", b"<p>A</p>"),
            ("old.htm", b"<p>B</p>"),
            ("reviews/x.round-1.reviewers", b"security"),
        ]);

        let kinds: Vec<_> = [
            "briefs/a.md",
            "news.jsonl",
            "demo.json",
            "report.html",
            "old.htm",
            "reviews/x.round-1.reviewers",
        ]
        .iter()
        .map(|path| read(&space, Path::new(path)).unwrap().kind)
        .collect();

        assert_eq!(
            kinds,
            [
                FileKind::Markdown,
                FileKind::Jsonl,
                FileKind::Json,
                FileKind::Html,
                FileKind::Html,
                FileKind::Text
            ]
        );
    }

    #[test]
    fn read_gives_a_small_file_whole_with_the_path_asked_for() {
        let (_root, space) = space_with(&[("briefs/a.md", b"# A\n\nThe brief.\n")]);

        let opened = read(&space, Path::new("briefs/a.md")).unwrap();

        assert_eq!(
            opened,
            Opened {
                schema: SCHEMA,
                path: "briefs/a.md".to_string(),
                kind: FileKind::Markdown,
                size: 16,
                text: "# A\n\nThe brief.\n".to_string(),
                cut: None,
            }
        );
    }

    #[test]
    fn read_says_a_file_with_a_nul_or_not_in_utf8_is_binary() {
        let (_root, space) =
            space_with(&[("work.index", b"head\0\0\x02"), ("odd.txt", b"\xff\xfe a")]);

        let index = read(&space, Path::new("work.index")).unwrap();
        let odd = read(&space, Path::new("odd.txt")).unwrap();

        assert_eq!(index.kind, FileKind::Binary);
        assert_eq!(index.size, 7);
        assert_eq!(index.text, "");
        assert_eq!(odd.kind, FileKind::Binary);
    }

    #[test]
    fn read_gives_the_first_256_kib_of_a_large_file_and_says_so() {
        // One byte first, so the cap falls inside a two-byte character.
        let mut big = format!("a{}", "é".repeat(usize::try_from(MOST_BYTES).unwrap())).into_bytes();
        big.truncate(usize::try_from(MOST_BYTES).unwrap() * 2);
        let (_root, space) = space_with(&[("big.md", &big)]);

        let opened = read(&space, Path::new("big.md")).unwrap();

        assert_eq!(
            opened.kind,
            FileKind::Markdown,
            "a cut character isn't binary"
        );
        assert_eq!(opened.text.len(), usize::try_from(MOST_BYTES).unwrap() - 1);
        assert_eq!(opened.cut.as_deref(), Some("the first 256 KiB of 512 KiB"));
    }

    #[test]
    fn read_gives_the_newest_500_records_of_a_long_log_and_says_so() {
        let log: String = (0..MOST_RECORDS + 20)
            .map(|n| format!("{{\"n\":{n}}}\n"))
            .collect();
        let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

        let opened = read(&space, Path::new("news.jsonl")).unwrap();

        let lines: Vec<_> = opened.text.lines().collect();
        assert_eq!(lines.len(), MOST_RECORDS);
        assert_eq!(lines[0], "{\"n\":20}");
        assert_eq!(lines.last(), Some(&"{\"n\":519}"));
        assert_eq!(opened.cut.as_deref(), Some("the last 500 records of 4 KiB"));
    }

    #[test]
    fn read_drops_the_record_a_log_read_starts_inside() {
        let record = format!("{{\"text\":\"{}\"}}\n", "x".repeat(1000));
        let log = record.repeat(300);
        let (_root, space) = space_with(&[("watch.jsonl", log.as_bytes())]);

        let opened = read(&space, Path::new("watch.jsonl")).unwrap();

        let lines: Vec<_> = opened.text.lines().collect();
        assert!(lines.iter().all(|line| *line == record.trim_end()));
        assert_eq!(
            lines.len(),
            259,
            "256 KiB holds 259 whole records of 1,012 bytes"
        );
        assert_eq!(
            opened.cut.as_deref(),
            Some("the last 259 records of 296 KiB")
        );
    }

    #[test]
    fn read_reads_a_log_whose_cut_falls_inside_a_character_as_text() {
        // The log is 256 KiB and `at` bytes long, so its last 256 KiB starts on the second
        // byte of the `—` in the first record.
        let first = "{\"text\":\"a — b\"}\n";
        let at = first.find('—').unwrap() + 1;
        let rest = format!("{{\"text\":\"{}\"}}\n", "x".repeat(1000));
        let total = at + usize::try_from(MOST_BYTES).unwrap();
        let count = (total - first.len()) / rest.len() - 1;
        let pad = total - first.len() - count * rest.len();
        let last = format!("{{\"p\":\"{}\"}}\n", "y".repeat(pad - 9));
        let log = format!("{first}{}{last}", rest.repeat(count));
        assert_eq!(log.len(), total);
        let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

        let opened = read(&space, Path::new("news.jsonl")).unwrap();

        assert_eq!(opened.kind, FileKind::Jsonl);
        let lines: Vec<_> = opened.text.lines().collect();
        assert_eq!(lines.len(), count + 1);
        assert_eq!(lines.last(), Some(&last.trim_end()));
    }

    #[test]
    fn read_gives_a_short_log_whole_without_its_blank_lines() {
        let (_root, space) = space_with(&[("news.jsonl", b"{\"a\":1}\n\n{\"a\":2}\n")]);

        let opened = read(&space, Path::new("news.jsonl")).unwrap();

        assert_eq!(opened.text, "{\"a\":1}\n{\"a\":2}");
        assert_eq!(opened.cut, None);
    }

    #[test]
    fn size_text_words_bytes_kib_and_mib() {
        assert_eq!(size_text(812), "812 B");
        assert_eq!(size_text(1024), "1 KiB");
        assert_eq!(size_text(MOST_BYTES), "256 KiB");
        assert_eq!(size_text(1024 * 1024), "1.0 MiB");
        assert_eq!(size_text(1024 * 1024 * 5 / 4), "1.2 MiB");
    }

    #[test]
    fn to_text_draws_the_tree_and_a_files_cut() {
        let (_root, space) = space_with(&[("briefs/a.md", b"aa"), ("work.index", b"\0")]);

        let tree = files(&space, "sp1").unwrap().to_text();
        let binary = read(&space, Path::new("work.index")).unwrap().to_text();

        assert!(
            tree.ends_with("  briefs/\n    a.md  2 B\n  work.index  1 B"),
            "{tree}"
        );
        assert_eq!(binary, "a binary file of 1 B");
    }
}
