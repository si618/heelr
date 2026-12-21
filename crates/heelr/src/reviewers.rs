//! Reviewers: the files that say what one reviewer of a round reads for.
//!
//! A reviewer is a Markdown file in `reviewers/` in Heelr's config folder, named after the
//! reviewer. A playbook's front matter names the ones its review starts, and `heelr up
//! --playbook` copies each into the space. A round starts the ones its space's playbook names
//! and no other. Heelr builds three in, `standards`, `security`, and `adversary`, which the
//! default playbook names, so a review has them when no playbook names its reviewers.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::findings::Reviewer;
use crate::playbook::{self, Playbook};
use crate::state::Space;

/// The step that adds the reviewers Heelr ships, for [`Error::NoReviewer`].
const INSTALL_REVIEWERS: &str =
    "run `just install-playbooks` in a clone of Heelr for the reviewers it ships";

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

/// What the adversarial reviewer reads for, when the config folder holds no file for it.
const ADVERSARY: &str = include_str!("../../../reviewers/adversary.md");

/// What the standards reviewer reads for, when the config folder holds no file for it.
const STANDARDS: &str = include_str!("../../../reviewers/standards.md");

/// One reviewer a playbook can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewerFile {
    /// The file's name without `.md`, which is what a playbook names.
    pub name: String,
    /// What the file's front matter says it reads for. Empty when it says nothing. In a
    /// list, a file that can't be read says so here.
    pub description: String,
    /// The file. `None` for one Heelr builds in that no file replaces.
    pub path: Option<PathBuf>,
    /// The published skills its front matter says the file was written from: one, or several
    /// split by commas, as `standards` names. Empty when it names none. It says where the file came from: a reviewer reads its file, and Heelr
    /// never looks for the skill.
    pub skill: String,
    /// Whether it's given the brief of the run that made the work, to judge the work by.
    pub brief: bool,
    /// The whole file. Empty for `standards`, which reads the repository's rules.
    pub text: String,
}

impl ReviewerFile {
    /// The reviewer as `heelr reviewer show` prints it: the file as it is, or why it can't
    /// be read.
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
    pub reviewers: Vec<ReviewerFile>,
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
///
/// # Errors
///
/// Returns [`Error::NoConfigFolder`] when `settings` is `None` or has no parent folder.
pub fn folder(settings: Option<&Path>) -> anyhow::Result<PathBuf> {
    settings
        .and_then(Path::parent)
        .map(|config| config.join(FOLDER))
        .ok_or_else(crate::settings::no_config_folder)
}

/// The reviewer Heelr builds in under `name`, when it builds one.
fn built_in(name: &str) -> Option<ReviewerFile> {
    match name {
        Reviewer::STANDARDS => Some(ReviewerFile::of(name, None, STANDARDS.to_string())),
        "security" => Some(ReviewerFile::of(name, None, SECURITY.to_string())),
        "adversary" => Some(ReviewerFile::of(name, None, ADVERSARY.to_string())),
        _ => None,
    }
}

/// Reads the reviewer in the file `path`, named `name`.
fn read(name: &str, path: PathBuf) -> Result<ReviewerFile, Error> {
    let text = fs::read_to_string(&path).map_err(|source| Error::State {
        path: path.clone(),
        source,
    })?;
    Ok(ReviewerFile::of(name, Some(path), text))
}

/// Every reviewer a playbook can name: the files in `folder`, and the ones Heelr builds in
/// that no file replaces. A file named `rules` or `reviewer` is no reviewer, because each is
/// a name `standards` had. Neither is one named `verifier` or `fixes`, because a round keeps
/// a file of its own under each. A file that can't be read is listed with that as its
/// description, so one bad file doesn't hide the rest.
///
/// # Errors
///
/// Returns [`Error::State`] when `folder` is there and can't be read. A reviewer file that can't be
/// read is listed, not returned as an error.
pub fn list(folder: &Path) -> anyhow::Result<Listed> {
    let mut reviewers: Vec<ReviewerFile> = playbook::files(folder)?
        .into_iter()
        // Neither a name that can be no reviewer's, nor one that `standards` had.
        .filter(|(name, _)| Reviewer::named(name).is_ok_and(|reviewer| reviewer.name() == name))
        .map(|(name, path)| {
            read(&name, path.clone()).unwrap_or_else(|error| ReviewerFile {
                description: playbook::unreadable(&error),
                name,
                path: Some(path),
                skill: String::new(),
                brief: false,
                text: String::new(),
            })
        })
        .collect();
    for name in [Reviewer::STANDARDS, "security", "adversary"] {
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
///
/// # Errors
///
/// Returns [`Error::ReviewerName`] when `name` can't be a reviewer's name, and
/// [`Error::NoReviewer`] when no file or built-in reviewer has it. Returns [`Error::State`] when
/// its file can't be read.
pub fn find(folder: &Path, name: &str) -> anyhow::Result<ReviewerFile> {
    let reviewer = Reviewer::named(name).map_err(|_| Error::ReviewerName {
        name: name.to_string(),
    })?;
    // `rules` and `reviewer` are names `standards` had, and its file is the one it reads.
    let name = reviewer.name();
    let path = folder.join(format!("{name}.md"));
    if path.is_file() {
        return Ok(read(name, path)?);
    }
    built_in(name).ok_or_else(|| {
        Error::NoReviewer {
            name: name.to_string(),
            folder: folder.to_path_buf(),
            names: list(folder).map_or_else(
                |_| Vec::new(),
                |listed| listed.reviewers.into_iter().map(|it| it.name).collect(),
            ),
        }
        .advise(INSTALL_REVIEWERS)
    })
}

/// The reviewers a space with `playbook` keeps a copy of, read from `folder`: each one the
/// playbook names, once, in its order, and no other. None when the playbook names none, so
/// its review reads the ones Heelr builds in. Refuses a name that's no reviewer.
///
/// # Errors
///
/// Returns the error [`find`] reports for a name the playbook gives: [`Error::ReviewerName`],
/// [`Error::NoReviewer`], or [`Error::State`].
pub fn of_playbook(folder: &Path, playbook: &Playbook) -> anyhow::Result<Vec<ReviewerFile>> {
    let mut found: Vec<ReviewerFile> = Vec::new();
    let Some(named) = playbook.reviewers() else {
        return Ok(found);
    };
    for name in &named {
        let reviewer = find(folder, name)?;
        if found.iter().any(|known| known.name == reviewer.name) {
            continue;
        }
        found.push(reviewer);
    }
    Ok(found)
}

/// The reviewers a round of a review in `space` starts, in the order it starts them: the
/// ones the space's playbook names, each once, and no other. A space with no playbook, or
/// with one that names none, has the ones the default playbook names.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's playbook is there and can't be read, and
/// [`Error::ReviewerName`] when it names something that can't be a reviewer.
pub fn of_space(space: &Space) -> anyhow::Result<Vec<Reviewer>> {
    let path = space.playbook();
    let named = match fs::read_to_string(&path) {
        Ok(text) => playbook::reviewers(&text),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => None,
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    let mut reviewers = Vec::new();
    // A space with no playbook, or with one that names none, has the default playbook's.
    for name in named.unwrap_or_else(playbook::default_reviewers) {
        let reviewer =
            Reviewer::named(&name).map_err(|_| Error::ReviewerName { name: name.clone() })?;
        if !reviewers.contains(&reviewer) {
            reviewers.push(reviewer);
        }
    }
    Ok(reviewers)
}

/// The reviewers of round `n` of the review of `worktree`: the ones the round started
/// with. A round that kept none, because it started none yet or is from before a round
/// kept them, has the ones the space's reviews have now and the three every round had. So a
/// playbook that changes while a round is read doesn't change who the round waits for.
///
/// # Errors
///
/// Returns [`Error::State`] when the round's list of reviewers, or the space's playbook, can't be
/// read. Returns [`Error::ReviewerName`] when either names something that can't be a reviewer.
pub fn of_round(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Reviewer>> {
    let path = space.reviewers(worktree, n);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return unkept(space);
        }
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            Reviewer::named(line.trim()).map_err(|_| Error::ReviewerName {
                name: line.trim().to_string(),
            })
        })
        .collect::<Result<_, Error>>()?)
}

/// The reviewers of a round that kept none: the ones the space's reviews have now, and the
/// security reviewer, the adversarial reviewer, and `standards`, which every round had
/// before a round kept its own. A round counts a reviewer only once it's started, so the
/// three cost a round that never started them nothing, and a round from before can't close
/// without one that it did.
fn unkept(space: &Space) -> anyhow::Result<Vec<Reviewer>> {
    let mut reviewers = of_space(space)?;
    for reviewer in [Reviewer::Adversary, Reviewer::Security] {
        if !reviewers.contains(&reviewer) {
            reviewers.insert(0, reviewer);
        }
    }
    if !reviewers.contains(&Reviewer::Standards) {
        reviewers.push(Reviewer::Standards);
    }
    Ok(reviewers)
}

/// The reviewers that round `n` of the review of `worktree` starts, which this keeps for
/// the round the first time it's asked. None for a round that started a reviewer and kept
/// no list: it's from before a round kept one, or `heelr review start --read` started its
/// reviewer by hand, and either way it gets no more.
///
/// # Errors
///
/// Returns [`Error::State`] when the round's list, the review's threads, or the space's playbook
/// can't be read, or the list can't be written. Returns [`Error::ReviewerName`] when a list names
/// something that can't be a reviewer.
pub fn starting(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Reviewer>> {
    let path = space.reviewers(worktree, n);
    if !path.is_file() {
        let began = unkept(space)?
            .into_iter()
            .any(|reviewer| space.started(worktree, n, reviewer));
        // A reviewer that said it's done was started, whether or not its brief is there.
        if began || !crate::findings::threads(space, worktree, n)?.1.is_empty() {
            return Ok(Vec::new());
        }
        let names: Vec<&str> = of_space(space)?.into_iter().map(Reviewer::name).collect();
        crate::state::write_whole(&path, &format!("{}\n", names.join("\n")))?;
    }
    of_round(space, worktree, n)
}

/// Adds `reviewer` to the reviewers round `n` of the review of `worktree` kept, when it
/// kept a list that leaves it out. `heelr review start --read` starts `standards` in a
/// round whose playbook might not name it, and a round waits only for the reviewers it
/// kept. A round that kept none already counts `standards`.
///
/// # Errors
///
/// Returns [`Error::State`] when the round's list of reviewers can't be read or written, and
/// [`Error::ReviewerName`] when it names something that can't be a reviewer.
pub fn add(space: &Space, worktree: &str, n: u32, reviewer: Reviewer) -> anyhow::Result<()> {
    let path = space.reviewers(worktree, n);
    if !path.is_file() {
        return Ok(());
    }
    let mut kept = of_round(space, worktree, n)?;
    if kept.contains(&reviewer) {
        return Ok(());
    }
    kept.push(reviewer);
    let names: Vec<&str> = kept.into_iter().map(Reviewer::name).collect();
    Ok(crate::state::write_whole(
        &path,
        &format!("{}\n", names.join("\n")),
    )?)
}

/// The reviewer that `name` is in round `n` of the review of `worktree`, or in the space's
/// reviews when `round` is `None`. Refuses one the round doesn't have, so a name that's
/// typed wrong records nothing.
///
/// # Errors
///
/// Returns [`Error::NotAReviewer`] when the round, or the space's reviews, don't have the reviewer
/// `name`. Passes on the error from reading the reviewers, such as [`Error::State`].
pub fn named_in(space: &Space, round: Option<(&str, u32)>, name: &str) -> anyhow::Result<Reviewer> {
    let reviewers = match round {
        Some((worktree, n)) => of_round(space, worktree, n)?,
        None => of_space(space)?,
    };
    Ok(Reviewer::named(name)
        .ok()
        .filter(|reviewer| reviewers.contains(reviewer))
        .ok_or_else(|| Error::NotAReviewer {
            name: name.to_string(),
            names: reviewers
                .iter()
                .map(|reviewer| reviewer.name().to_string())
                .collect(),
        })?)
}

/// What `reviewer` reads for in a review in `space`: the space's copy of its file, else the
/// one Heelr builds in.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's copy of the file can't be read, and
/// [`Error::NoReviewer`] when the space has no copy and Heelr builds none in under that name.
pub fn of_reviewer(space: &Space, reviewer: Reviewer) -> anyhow::Result<ReviewerFile> {
    let name = reviewer.name();
    let path = space.reviewer_file(name);
    if path.is_file() {
        return Ok(read(name, path)?);
    }
    built_in(name).ok_or_else(|| {
        Error::NoReviewer {
            name: name.to_string(),
            folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            names: vec![
                Reviewer::STANDARDS.to_string(),
                "security".to_string(),
                "adversary".to_string(),
            ],
        }
        .advise(INSTALL_REVIEWERS)
    })
}

#[cfg(test)]
mod tests;
