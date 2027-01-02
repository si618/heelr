//! `heelr pr remove`: takes a pull request off this machine, with what the engineer wrote on
//! it. Each path it deletes is joined from Reavr's state folder and a key that's a folder
//! there, and never read from a record. A pull request's `pr.json` goes last of its folder, so
//! a removal that failed before then is still listed, and a second one finishes it. The
//! repository's `repo.json` goes after that, so a review finds the lock until then. When the
//! repository's folder is left with no pull request, a second removal takes that.

use std::env;
use std::path::{Path, PathBuf};

use reavr::Link;
use serde::Serialize;

use super::{Pull, Record, SCHEMA, SPACE_ID, find_repository, here, lock_repository, root};
use crate::error::Error;
use crate::findings::Entry;
use crate::git::pull;
use crate::state::{self, Platform, Space};

/// What `heelr pr remove` deleted, or would.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Removal {
    pub schema: u32,
    /// Whether it's gone. Without `--yes`, nothing is.
    pub removed: bool,
    /// How many of the engineer's comments go.
    pub comments: usize,
    /// Whether the repository's clone goes, because no other pull request uses it.
    pub clone: bool,
    #[serde(flatten)]
    pub gone: Gone,
}

/// What a removal is of.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Gone {
    Pull(Pull),
    /// The folder of a repository with no pull request, which a removal that failed left.
    Left {
        url: String,
        repository: String,
    },
}

impl Removal {
    /// The result as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let (line, url, goes) = match &self.gone {
            Gone::Pull(pull) => (pull.to_line(), &pull.url, self.goes(pull)),
            Gone::Left { url, repository } => (
                format!("{url} isn't open on this machine"),
                url,
                format!("  what's left of {repository}, which no pull request uses"),
            ),
        };
        if self.removed {
            format!("{line}\nremoved:\n{goes}")
        } else {
            format!(
                "{line}\nthis would delete, for good:\n{goes}\nnothing was removed: to remove it, run `heelr pr remove {url} --yes`"
            )
        }
    }

    fn goes(&self, pull: &Pull) -> String {
        let comments = match self.comments {
            0 => "the viewed marks, and you wrote no comments".to_string(),
            1 => "your 1 comment, and the viewed marks".to_string(),
            n => format!("your {n} comments, and the viewed marks"),
        };
        let clone = if self.clone {
            let repository = &pull.repository;
            format!("\n  the clone of {repository}, which no other pull request uses")
        } else {
            String::new()
        };
        format!("  {comments}\n  Heelr's copy of the pull request{clone}")
    }
}

/// How many comments the engineer wrote on the pull request `key`, kept in `folder`.
pub(super) fn comments(folder: &Path, key: &str) -> anyhow::Result<usize> {
    let log = Space::of_pull(folder.to_path_buf()).threads(key);
    let entries = log.read::<Entry>()?.records;
    let is_comment = |entry: &&Entry| matches!(entry, Entry::Comment(_));
    Ok(entries.iter().filter(is_comment).count())
}

/// Takes the pull request `text` names off this machine, or without `yes`, says what would go.
///
/// # Errors
///
/// Returns an error of [`reavr::Error`] when `text` names no pull request, and
/// [`Error::PullNotOpened`] when it isn't on this machine. Returns [`Error::PullOutside`] when a
/// link leads out of Reavr's state folder. Passes on the failures of git and the state folder.
pub fn remove(folder: Option<&Path>, text: &str, yes: bool) -> anyhow::Result<Removal> {
    let reavr = root(Platform::current(), |name| env::var_os(name))?;
    let link = Link::read(text, here(folder)?.as_deref())?;
    remove_in(&reavr, &link, yes)
}

/// Each pull request's folder with its record, and whether it's of the one `link` names.
/// A review that couldn't go on with a new clone leaves a second folder of one pull request.
fn kept(reavr: &Path, link: &Link) -> anyhow::Result<(Vec<(PathBuf, Record)>, bool)> {
    let (mut ours, mut shared) = (Vec::new(), false);
    for folder in super::folders(&reavr.join("prs"))? {
        let Some(record) = state::read_record::<Record>(&folder.join("pr.json"))? else {
            continue;
        };
        if link.is_page(&record.pull.url) {
            ours.push((folder, record));
        } else {
            let repository = &record.pull.repository;
            shared |= repository.eq_ignore_ascii_case(&link.repository());
        }
    }
    ours.sort_by_key(|(_, record)| std::cmp::Reverse(record.at));
    Ok((ours, shared))
}

/// Refuses `path` unless it's in `reavr` with every link followed.
fn check_inside(reavr: &Path, path: &Path) -> anyhow::Result<()> {
    let real = |path: &Path| {
        path.canonicalize().map_err(|source| Error::State {
            path: path.to_path_buf(),
            source,
        })
    };
    let root = real(reavr)?;
    let expected = path.strip_prefix(reavr).map(|within| root.join(within));
    if expected.ok() == Some(real(path)?) {
        return Ok(());
    }
    Err(Error::PullOutside {
        path: path.to_path_buf(),
    }
    .into())
}

pub(super) fn remove_in(reavr: &Path, link: &Link, yes: bool) -> anyhow::Result<Removal> {
    // Before any lock, because taking one makes the folders it's in.
    let found = removal(reavr, link, false)?;
    if !yes {
        return Ok(found);
    }
    // A review that's opening in this repository holds it, and is read below once it's done.
    let (repository, lock) = lock_repository(reavr, &link.repository())?;
    let removal = removal(reavr, link, true)?;
    let (ours, shared) = kept(reavr, link)?;
    let clone = repository.join("clone");
    let folders = ours.iter().map(|(folder, _)| folder);
    // Git follows a link, so a clone that is one would have it work in another repository.
    for folder in folders
        .chain([&repository, &clone])
        .filter(|it| it.exists())
    {
        check_inside(reavr, folder)?;
    }
    for (folder, _) in &ours {
        let key = folder.file_name().unwrap_or_default();
        let checkout = folder.join(key);
        state::remove_all(&checkout)?;
        if shared {
            let refs = format!("refs/heelr/{SPACE_ID}/{}/", key.to_string_lossy());
            pull::forget(&clone, &checkout, &refs)?;
        }
    }
    if !shared {
        for name in ["clone", "clone.partial"] {
            state::remove_all(&repository.join(name))?;
        }
    }
    for (folder, _) in &ours {
        let names = state::names(folder)?;
        for name in names.iter().filter(|name| *name != "pr.json") {
            state::remove_all(&folder.join(name))?;
        }
        state::remove_all(&folder.join("pr.json"))?;
        state::remove_all(folder)?;
    }
    if !shared {
        // Until this goes, a review of this repository finds its folder and waits for the lock.
        state::remove_all(&repository.join("repo.json"))?;
        // Windows keeps a folder while a file in it is open.
        drop(lock);
        // Only the lock is left, which names nothing, so it's no reason to fail.
        let _ = state::remove_all(&repository);
    }
    Ok(removal)
}

/// What removing the pull request `link` names takes, as it's kept now.
fn removal(reavr: &Path, link: &Link, removed: bool) -> anyhow::Result<Removal> {
    let (ours, shared) = kept(reavr, link)?;
    let mut written = 0;
    for (folder, _) in &ours {
        let key = folder.file_name().unwrap_or_default().to_string_lossy();
        written += comments(folder, &key)?;
    }
    let (url, repository) = (link.url(), link.repository());
    let gone = match ours.into_iter().next() {
        Some((_, record)) => Gone::Pull(record.pull),
        None if !shared && find_repository(reavr, &repository)?.is_some() => {
            Gone::Left { url, repository }
        }
        None => {
            let advice = "`heelr pr list` lists those that were";
            return Err(Error::PullNotOpened { url }.advise(advice));
        }
    };
    Ok(Removal {
        schema: SCHEMA,
        removed,
        comments: written,
        clone: !shared,
        gone,
    })
}
