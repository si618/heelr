//! What a round holds from its base branch. A review keeps round 1's base, so once the
//! run's branch merges its base branch, the change from the review's base holds the base
//! branch's work too. A round names the commit of the base branch that the branch last
//! merged, and the files that are as that commit has them, so a reviewer can tell the
//! run's own work from the base branch's.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::git;
use crate::run::worktree;
use crate::state::Space;

/// The base branch's part of a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merged {
    /// The branch a run's worktree starts from, such as `main`.
    pub branch: String,
    /// The commit of it that the run's branch last merged.
    pub commit: String,
    /// The files that differ from the review's base and are as `commit` has them, so their
    /// change came from the base branch and isn't the run's.
    pub files: Vec<String>,
}

impl Merged {
    /// Whether the round holds the file at `path` as the base branch had it.
    pub fn holds(&self, path: &str) -> bool {
        self.files.iter().any(|file| file == path)
    }
}

/// What the round that froze `snapshot` holds from its base branch, for a review whose base
/// is `base` and a worktree whose `HEAD` was at `head`. The base branches are the one the
/// run's worktree at `root` started from, as `space` recorded it, and the repository's
/// default branch. `None` when no merge since `base` brought in either.
pub(crate) fn of(
    space: &Space,
    root: &Path,
    base: &str,
    head: Option<&str>,
    snapshot: &str,
) -> Result<Option<Merged>, Error> {
    let Some(head) = head else {
        return Ok(None);
    };
    let recorded = recorded_branch(space, root)?;
    let Some((branch, commit)) = git::last_merged(root, base, head, recorded.as_deref())? else {
        return Ok(None);
    };
    let own: BTreeSet<String> = git::changes(root, &commit, snapshot)?
        .into_iter()
        .flat_map(|change| [Some(change.path), change.old_path])
        .flatten()
        .collect();
    let files = git::changes(root, base, snapshot)?
        .into_iter()
        .map(|change| change.path)
        .filter(|path| !own.contains(path))
        .collect();
    Ok(Some(Merged {
        branch,
        commit,
        files,
    }))
}

/// The branch the newest worktree Heelr made at `root` started from, when it recorded one.
fn recorded_branch(space: &Space, root: &Path) -> Result<Option<String>, Error> {
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    Ok(worktree::recorded(space)?
        .into_iter()
        .rev()
        .find(|made| same(&made.folder, root))
        .and_then(|made| made.from_branch))
}
