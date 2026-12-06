//! Reviewers: the files that say what one reader of a round reads for.
//!
//! A reviewer is a Markdown file in `reviewers/` in Heelr's config folder, named after the
//! reviewer. A playbook's front matter names the ones its review starts, and `heelr up
//! --playbook` copies each into the space. Heelr builds three in: `rules`, which judges by
//! the repository's own rules and reads every round, and `security` and `adversary`, which
//! a review has when no playbook names its reviewers.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::findings::Reader;
use crate::playbook::{self, Playbook};
use crate::state::Space;

/// The folder that holds the reviewers, beside the engineer's settings file.
pub const FOLDER: &str = "reviewers";

/// The line of a reviewer's front matter that says it's given the brief of the run that
/// made the work.
const BRIEF: &str = "brief:";

/// The line of a reviewer's front matter that names the published skill its file was
/// written from.
const SKILL: &str = "skill:";

/// What the security reviewer reads for, when the config folder holds no file for it.
const SECURITY: &str = include_str!("../../../reviewers/security.md");

/// What the adversary reads for, when the config folder holds no file for it.
const ADVERSARY: &str = include_str!("../../../reviewers/adversary.md");

/// What `heelr reviewer list` says of the reviewer that has no file.
const RULES: &str = "Judges the change by the repository's own rules, in `REVIEW.md`. Heelr builds it in, and it reads every round.";

/// One reviewer a playbook can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reviewer {
    /// The file's name without `.md`, which is what a playbook names.
    pub name: String,
    /// What the file's front matter says it reads for. Empty when it says nothing. In a
    /// list, a file that can't be read says so here.
    pub description: String,
    /// The file. `None` for one Heelr builds in that no file replaces.
    pub path: Option<PathBuf>,
    /// The published skill its front matter says the file was written from. Empty when it
    /// names none. It says where the file came from: a reviewer reads its file, and Heelr
    /// never looks for the skill.
    pub skill: String,
    /// Whether it's given the brief of the run that made the work, to judge the work by.
    pub brief: bool,
    /// The whole file. Empty for `rules`, which reads the repository's rules.
    pub text: String,
}

impl Reviewer {
    /// The reviewer as `heelr reviewer show` prints it: the file as it is, or what Heelr
    /// says of the one with no file.
    pub fn to_text(&self) -> String {
        if self.text.is_empty() {
            return self.description.clone();
        }
        self.text.trim_end().to_string()
    }

    /// What the reviewer reads for: its file without the front matter.
    pub fn reads_for(&self) -> &str {
        playbook::body(&self.text)
    }

    fn of(name: &str, path: Option<PathBuf>, text: String) -> Self {
        Self {
            name: name.to_string(),
            description: playbook::front(&text, playbook::DESCRIPTION),
            path,
            skill: playbook::front(&text, SKILL),
            brief: playbook::front(&text, BRIEF) == "true",
            text,
        }
    }
}

/// The reviewers a playbook can name, by name.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub folder: PathBuf,
    pub reviewers: Vec<Reviewer>,
}

impl Listed {
    /// The list as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let width = self
            .reviewers
            .iter()
            .map(|reviewer| reviewer.name.len())
            .max()
            .unwrap_or(0);
        let mut text = String::new();
        for reviewer in &self.reviewers {
            let _ = writeln!(
                text,
                "{:width$}  {}",
                reviewer.name,
                reviewer.description,
                width = width
            );
        }
        let _ = write!(
            text,
            "\nreviewers are in {}: a playbook names the ones its review starts with `reviewers:` in its front matter",
            self.folder.display()
        );
        text
    }
}

/// The reviewers folder that goes with the settings file `settings`. `None` when no
/// variable names a config folder.
pub fn folder(settings: Option<&Path>) -> Result<PathBuf, Error> {
    settings
        .and_then(Path::parent)
        .map(|config| config.join(FOLDER))
        .ok_or(Error::NoConfigFolder)
}

/// The reviewer Heelr builds in under `name`, when it builds one.
fn built_in(name: &str) -> Option<Reviewer> {
    match name {
        Reader::RULES => Some(Reviewer {
            name: name.to_string(),
            description: RULES.to_string(),
            path: None,
            skill: String::new(),
            brief: false,
            text: String::new(),
        }),
        "security" => Some(Reviewer::of(name, None, SECURITY.to_string())),
        "adversary" => Some(Reviewer::of(name, None, ADVERSARY.to_string())),
        _ => None,
    }
}

/// Reads the reviewer in the file `path`, named `name`.
fn read(name: &str, path: PathBuf) -> Result<Reviewer, Error> {
    let text = fs::read_to_string(&path).map_err(|source| Error::State {
        path: path.clone(),
        source,
    })?;
    Ok(Reviewer::of(name, Some(path), text))
}

/// Every reviewer a playbook can name: the files in `folder`, and the ones Heelr builds in
/// that no file replaces. A file named `rules` replaces nothing, because that reviewer
/// reads the repository's rules. Neither does one named `reviewer`, the name `rules` had.
/// One named `verifier` or `fixes` is no reviewer,
/// because a round keeps a file of its own under each of those names. A file that can't be read is listed with that as its
/// description, so one bad file doesn't hide the rest.
pub fn list(folder: &Path) -> Result<Listed, Error> {
    let mut reviewers: Vec<Reviewer> = playbook::files(folder)?
        .into_iter()
        // Neither a name that can be no reviewer's, nor one that means `rules`.
        .filter(|(name, _)| Reader::named(name).is_ok_and(|reader| reader != Reader::Reviewer))
        .map(|(name, path)| {
            read(&name, path.clone()).unwrap_or_else(|error| Reviewer {
                description: playbook::unreadable(&error),
                name,
                path: Some(path),
                skill: String::new(),
                brief: false,
                text: String::new(),
            })
        })
        .collect();
    for name in [Reader::RULES, "security", "adversary"] {
        if !reviewers.iter().any(|reviewer| reviewer.name == name) {
            reviewers.extend(built_in(name));
        }
    }
    reviewers.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Listed {
        folder: folder.to_path_buf(),
        reviewers,
    })
}

/// The reviewer named `name`: the file in `folder`, else the one Heelr builds in. The
/// error for one that's neither names those a playbook can name.
pub fn find(folder: &Path, name: &str) -> Result<Reviewer, Error> {
    let reader = Reader::named(name).map_err(|_| Error::ReviewerName {
        name: name.to_string(),
    })?;
    // `reviewer` is the name `rules` had, and neither has a file.
    if reader == Reader::Reviewer {
        return Ok(built_in(Reader::RULES).expect("Heelr builds `rules` in"));
    }
    let path = folder.join(format!("{name}.md"));
    if path.is_file() {
        return read(name, path);
    }
    built_in(name).ok_or_else(|| Error::NoReviewer {
        name: name.to_string(),
        folder: folder.to_path_buf(),
        names: list(folder).map_or_else(
            |_| Vec::new(),
            |listed| listed.reviewers.into_iter().map(|it| it.name).collect(),
        ),
    })
}

/// The reviewers that `playbook` names and a space keeps a copy of, read from `folder`:
/// each one once, in the playbook's order, without `rules`, which has no file. None when
/// the playbook names none. Refuses a name that's no reviewer.
pub fn of_playbook(folder: &Path, playbook: &Playbook) -> Result<Vec<Reviewer>, Error> {
    let mut found: Vec<Reviewer> = Vec::new();
    for name in playbook.reviewers().unwrap_or_default() {
        let reviewer = find(folder, &name)?;
        if reviewer.name == Reader::RULES || found.iter().any(|known| known.name == name) {
            continue;
        }
        found.push(reviewer);
    }
    Ok(found)
}

/// The readers a round of a review in `space` starts, in the order it starts them: the
/// ones the space's playbook names, or the security reviewer and the adversary when it
/// names none, and then the reviewer, which reads every round and is started last.
pub fn of_space(space: &Space) -> Result<Vec<Reader>, Error> {
    let path = space.playbook();
    let named = match fs::read_to_string(&path) {
        Ok(text) => playbook::reviewers(&text),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => None,
        Err(source) => return Err(Error::State { path, source }),
    };
    let mut readers = Vec::new();
    match named {
        None => readers.extend([Reader::Security, Reader::Adversary]),
        Some(names) => {
            for name in names {
                let reader =
                    Reader::named(&name).map_err(|_| Error::ReviewerName { name: name.clone() })?;
                if reader != Reader::Reviewer && !readers.contains(&reader) {
                    readers.push(reader);
                }
            }
        }
    }
    readers.push(Reader::Reviewer);
    Ok(readers)
}

/// What a playbook calls `reader`.
fn name_of(reader: Reader) -> &'static str {
    match reader {
        Reader::Reviewer => Reader::RULES,
        other => other.name(),
    }
}

/// The readers of round `n` of the review of `worktree`: the ones the round started
/// with. A round that kept none, because it started none yet or is from before a round
/// kept them, has the ones the space's reviews have now and the two every round had. So a playbook
/// that changes while a round is read doesn't change who the round waits for.
pub fn of_round(space: &Space, worktree: &str, n: u32) -> Result<Vec<Reader>, Error> {
    let path = space.readers(worktree, n);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return unkept(space);
        }
        Err(source) => return Err(Error::State { path, source }),
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            Reader::named(line.trim()).map_err(|_| Error::ReviewerName {
                name: line.trim().to_string(),
            })
        })
        .collect()
}

/// The readers of a round that kept none: the ones the space's reviews have now, and the
/// security reviewer and the adversary, which every round had before a round kept its
/// own. A round counts a reader only once it's started, so the two cost a round that never
/// started them nothing, and a round from before can't close without one that it did.
fn unkept(space: &Space) -> Result<Vec<Reader>, Error> {
    let mut readers = of_space(space)?;
    for reader in [Reader::Adversary, Reader::Security] {
        if !readers.contains(&reader) {
            readers.insert(0, reader);
        }
    }
    Ok(readers)
}

/// The readers that round `n` of the review of `worktree` starts, which this keeps for
/// the round the first time it's asked.
pub fn starting(space: &Space, worktree: &str, n: u32) -> Result<Vec<Reader>, Error> {
    let path = space.readers(worktree, n);
    if !path.is_file() {
        let names: Vec<&str> = of_space(space)?.into_iter().map(name_of).collect();
        crate::state::write_whole(&path, &format!("{}\n", names.join("\n")))?;
    }
    of_round(space, worktree, n)
}

/// The reader that `name` is in round `n` of the review of `worktree`, or in the space's
/// reviews when `round` is `None`. Refuses one the round doesn't have, so a name that's
/// typed wrong records nothing.
pub fn named_in(space: &Space, round: Option<(&str, u32)>, name: &str) -> Result<Reader, Error> {
    let readers = match round {
        Some((worktree, n)) => of_round(space, worktree, n)?,
        None => of_space(space)?,
    };
    Reader::named(name)
        .ok()
        .filter(|reader| readers.contains(reader))
        .ok_or_else(|| Error::NotAReviewer {
            name: name.to_string(),
            names: readers
                .iter()
                .map(|reader| name_of(*reader).to_string())
                .collect(),
        })
}

/// What `reader` reads for in a review in `space`: the space's copy of its file, else the
/// one Heelr builds in. `None` for the reviewer, which reads the repository's rules.
pub fn of_reader(space: &Space, reader: Reader) -> Result<Option<Reviewer>, Error> {
    if reader == Reader::Reviewer {
        return Ok(None);
    }
    let name = reader.name();
    let path = space.reviewer_file(name);
    if path.is_file() {
        return read(name, path).map(Some);
    }
    built_in(name).map(Some).ok_or_else(|| Error::NoReviewer {
        name: name.to_string(),
        folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        names: vec![
            Reader::RULES.to_string(),
            "security".to_string(),
            "adversary".to_string(),
        ],
    })
}

#[cfg(test)]
mod tests;
