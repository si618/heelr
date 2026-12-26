//! The files `heelr review start --include` added to the review of a worktree, which are part
//! of the work a run delivers there.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::git::Change;
use crate::state::{Space, worktree_name};

/// What this reads of a round. The round's own type is in a module that depends on this one.
#[derive(Deserialize)]
struct Round {
    n: u32,
    at: u64,
    root: PathBuf,
    snapshot: String,
    #[serde(default)]
    included: Vec<String>,
}

/// Keeps `included`, for an `--include` that opened no round after round `n`.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the file can't be written.
pub(crate) fn keep(
    space: &Space,
    worktree: &str,
    n: u32,
    included: &[String],
) -> anyhow::Result<()> {
    space.included(worktree, n).append(&included)?;
    Ok(())
}

/// What [`keep`] last kept since round `n`. `None` when it kept nothing.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the file can't be read.
pub(crate) fn kept(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Option<Vec<String>>> {
    Ok(space.included(worktree, n).read()?.records.pop())
}

/// The rounds of the review of the worktree at `root`, the oldest first. A log that can't be
/// read gives none, as it includes no file.
fn rounds(space: &Space, root: &Path) -> Vec<Round> {
    let mut rounds = space
        .review(&worktree_name(root))
        .read::<Round>()
        .map_or_else(|_| Vec::new(), |read| read.records);
    rounds.retain(|round| round.root == root);
    rounds
}

/// The files the review of the worktree at `root` included at `at`, or includes now.
pub(super) fn by(space: &Space, root: &Path, at: Option<u64>) -> Vec<String> {
    rounds(space, root)
        .into_iter()
        .rfind(|round| at.is_none_or(|at| round.at <= at))
        .map_or_else(Vec::new, |round| {
            let kept = kept(space, &worktree_name(root), round.n);
            kept.ok().flatten().unwrap_or(round.included)
        })
}

/// The latest round of a review that includes a file it didn't at a delivery.
pub(super) struct Since {
    /// Every file it includes.
    pub(super) included: Vec<String>,
    pub(super) snapshot: String,
    later: Vec<String>,
}

impl Since {
    /// Whether `change` is to a file that was included after the delivery.
    pub(super) fn included_later(&self, change: &Change) -> bool {
        self.later
            .iter()
            .any(|file| *file == change.path || change.old_path.as_ref() == Some(file))
    }
}

/// The latest round of the review of the worktree at `root`, when it includes a file that
/// isn't in `then`, what the review included at a delivery.
pub(super) fn since(space: &Space, root: &Path, then: &[String]) -> Option<Since> {
    let last = rounds(space, root).pop()?;
    let included = by(space, root, None);
    let mut later = included.clone();
    later.retain(|file| !then.contains(file));
    (!later.is_empty()).then_some(Since {
        included,
        snapshot: last.snapshot,
        later,
    })
}
