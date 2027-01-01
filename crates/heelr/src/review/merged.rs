//! What a round holds from its base branches. A review keeps round 1's base, so once the
//! run's branch merges a base branch, the change from the review's base holds that
//! branch's work too. A round names each commit the branch merged in from a base branch,
//! and the files that are as that commit has them, so a reviewer can tell the run's own
//! work from the base branches'. The engineer's side leaves the base branches' work out.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Round;
use crate::git::{self, Change};
use crate::run::worktree;
use crate::state::Space;

/// What one commit merged in from a base branch gives a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merged {
    /// A base branch, such as `main`.
    pub branch: String,
    /// The commit of it that the run's branch merged in.
    pub commit: String,
    /// The files that differ from the review's base and are as `commit` has them, so their
    /// change came from the base branch and isn't the run's. A file is listed under the
    /// newest commit that has it so, and no other.
    pub files: Vec<String>,
}

impl Merged {
    /// Whether the round holds the file at `path` as the base branch had it.
    pub fn holds(&self, path: &str) -> bool {
        self.files.iter().any(|file| file == path)
    }
}

/// What the round that froze `snapshot` holds from its base branches, for a review whose
/// base is `base` and a worktree whose `HEAD` was at `head`: an entry for each commit a merge
/// since `base` brought in, newest first. The base branches are the one the run's worktree
/// at `root` started from, as `space` recorded it, and the repository's default branch.
pub(crate) fn of(
    space: &Space,
    root: &Path,
    base: &str,
    head: Option<&str>,
    snapshot: &str,
) -> anyhow::Result<Vec<Merged>> {
    let Some(head) = head else {
        return Ok(Vec::new());
    };
    let recorded = recorded_branch(space, root)?;
    let merges = git::merged_in(root, base, head, recorded.as_deref())?;
    if merges.is_empty() {
        return Ok(Vec::new());
    }
    let changed = git::changes(root, base, snapshot)?;
    let mut parts = Vec::new();
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    for (branch, commit) in merges {
        let own: BTreeSet<String> = git::changes(root, &commit, snapshot)?
            .into_iter()
            .flat_map(paths)
            .collect();
        let files = changed
            .iter()
            .map(|change| change.path.clone())
            .filter(|path| !own.contains(path) && !claimed.contains(path))
            .collect::<Vec<String>>();
        claimed.extend(files.iter().cloned());
        parts.push(Merged {
            branch,
            commit,
            files,
        });
    }
    Ok(parts)
}

/// The newest of `merges`, when its commit holds every other one. Git decides, because two
/// commits named for one branch can come from different lines.
pub(crate) fn newest<'a>(root: &Path, merges: &'a [Merged]) -> anyhow::Result<Option<&'a Merged>> {
    let Some((newest, older)) = merges.split_first() else {
        return Ok(None);
    };
    let older: Vec<&str> = older.iter().map(|merged| merged.commit.as_str()).collect();
    Ok(git::holds_each(root, &newest.commit, &older)?.then_some(newest))
}

/// The commit [`Round::own_from`] records: the [`newest`] of `merges`, when it holds `base` too.
/// The diff from one that doesn't would show the base's own work as the run's.
pub(super) fn own_from(
    root: &Path,
    base: &str,
    merges: &[Merged],
) -> anyhow::Result<Option<String>> {
    let Some(newest) = newest(root, merges)? else {
        return Ok(None);
    };
    Ok(git::holds_each(root, &newest.commit, &[base])?.then(|| newest.commit.clone()))
}

/// The files [`Round::left_out`] records: each that's as a merged commit has it, when taking
/// that copy undid no work of another merged commit or of `base`.
pub(super) fn left_out(
    root: &Path,
    base: &str,
    snapshot: &str,
    merges: &[Merged],
) -> anyhow::Result<Vec<String>> {
    let mut left_out = Vec::new();
    if merges.is_empty() {
        return Ok(left_out);
    }
    let changes = git::changes(root, base, snapshot)?;
    for merged in merges.iter().filter(|merged| !merged.files.is_empty()) {
        let mut undone = BTreeSet::new();
        let others = merges.iter().map(|other| other.commit.as_str());
        for other in others.chain([base]) {
            undone.extend(undone_of(root, &merged.commit, other)?);
        }
        for change in changes.iter().filter(|change| merged.holds(&change.path)) {
            let undoes = paths(change.clone()).any(|path| undone.contains(&path));
            // Git can read a file the run removed as renamed to a merged one.
            let removes = match &change.old_path {
                Some(old) => git::lines(root, &merged.commit, old)?.is_some(),
                None => false,
            };
            if !undoes && !removes {
                left_out.push(change.path.clone());
            }
        }
    }
    Ok(left_out)
}

/// The files whose copy in `kept` lacks work that `other` did since the two parted.
fn undone_of(root: &Path, kept: &str, other: &str) -> anyhow::Result<BTreeSet<String>> {
    let parted = git::merge_bases(root, kept, other)?;
    if parted.iter().any(|commit| commit == other) {
        return Ok(BTreeSet::new());
    }
    let between = |from: &str| -> anyhow::Result<BTreeSet<String>> {
        let changes = git::changes(root, from, other)?;
        Ok(changes.into_iter().flat_map(paths).collect())
    };
    let differs = between(kept)?;
    if parted.is_empty() {
        return Ok(differs);
    }
    let mut worked_on = BTreeSet::new();
    for commit in &parted {
        worked_on.extend(between(commit)?);
    }
    Ok(differs.intersection(&worked_on).cloned().collect())
}

impl Round {
    /// The commit the engineer's side of the review compares the round with, which the old
    /// side's lines are counted in.
    pub fn compared_with(&self) -> &str {
        self.own_from.as_deref().unwrap_or(&self.base)
    }

    /// The files the run itself changed, from [`Round::compared_with`].
    pub(crate) fn own_changes(&self) -> anyhow::Result<Vec<Change>> {
        let changes = git::changes(&self.root, self.compared_with(), &self.snapshot)?;
        Ok(self.own_among(changes))
    }

    /// [`Round::own_changes`], among the `changes` git gave from [`Round::compared_with`].
    pub(super) fn own_among(&self, mut changes: Vec<Change>) -> Vec<Change> {
        changes.retain(|change| !self.leaves_out(change));
        changes
    }

    /// Whether `change`, one from [`Round::compared_with`], is a base branch's and not the
    /// run's, as [`left_out`] found when the round opened.
    pub(crate) fn leaves_out(&self, change: &Change) -> bool {
        self.left_out.contains(&change.path)
    }

    /// The files that changed since the round `before`, without those only a merge changed. A
    /// file the run had changed by either round stays, so its counts can hold merged lines.
    pub(crate) fn changed_since(&self, before: &Self) -> anyhow::Result<Vec<Change>> {
        let changes = git::changes(&self.root, &before.snapshot, &self.snapshot)?;
        self.changed_since_among(before, changes)
    }

    /// [`Round::changed_since`], among the `changes` git gave from the snapshot of `before`.
    pub(super) fn changed_since_among(
        &self,
        before: &Self,
        changes: Vec<Change>,
    ) -> anyhow::Result<Vec<Change>> {
        let commits = |round: &Self| -> Vec<String> {
            let merges = round.merges.iter();
            merges.map(|merged| merged.commit.clone()).collect()
        };
        if commits(self) == commits(before) {
            return Ok(changes);
        }
        let mut own = before.own_changes()?;
        if self.own_from.is_some() {
            own.extend(self.own_changes()?);
        }
        let own: BTreeSet<String> = own.into_iter().flat_map(paths).collect();
        let mut kept = Vec::new();
        for change in changes {
            let runs = paths(change.clone()).any(|path| own.contains(&path));
            // With no one commit to compare with, only a file the round leaves out is known
            // not to be the run's.
            let merged = self.own_from.is_some()
                || (self.leaves_out(&change) && self.merge_removed_old(&change)?);
            if runs || !merged {
                kept.push(change);
            }
        }
        Ok(kept)
    }

    /// Whether the merged commit `change` came from removed its old name too, if it has one,
    /// and undid nobody's work there. Otherwise the run removed the old file.
    fn merge_removed_old(&self, change: &Change) -> anyhow::Result<bool> {
        let (Some(old), Some(merged)) = (&change.old_path, self.from_base(&change.path)) else {
            return Ok(true);
        };
        let others = self.merges.iter().map(|other| other.commit.as_str());
        for other in others.chain([self.base.as_str()]) {
            if undone_of(&self.root, &merged.commit, other)?.contains(old) {
                return Ok(false);
            }
        }
        Ok(git::lines(&self.root, &merged.commit, old)?.is_none())
    }

    /// What the engineer reads when the round merged base branches and compares with the
    /// review's base all the same, because no one commit leaves out what they brought in.
    pub(crate) fn merged_note(&self) -> Option<String> {
        if self.own_from.is_some() || self.merges.is_empty() {
            return None;
        }
        let mut branches: Vec<String> = Vec::new();
        for merged in &self.merges {
            let branch = format!("`{}`", merged.branch);
            if !branches.contains(&branch) {
                branches.push(branch);
            }
        }
        Some(format!(
            "The branch merged {}, so this list can hold merged work, and can leave out a file the run put back as it was.",
            branches.join(" and ")
        ))
    }
}

/// The path of `change`, and the one it had before a rename.
fn paths(change: Change) -> impl Iterator<Item = String> {
    [Some(change.path), change.old_path].into_iter().flatten()
}

/// The branch the newest worktree Heelr made at `root` started from, when it recorded one.
pub(super) fn recorded_branch(space: &Space, root: &Path) -> anyhow::Result<Option<String>> {
    Ok(worktree::made_at(space, root)?.and_then(|made| made.from_branch))
}
