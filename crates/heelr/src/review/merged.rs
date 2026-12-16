//! What a round holds from its base branches. A review keeps round 1's base, so once the
//! run's branch merges a base branch, the change from the review's base holds that
//! branch's work too. A round names each commit the branch merged in from a base branch,
//! and the files that are as that commit has them, so a reviewer can tell the run's own
//! work from the base branches'.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::git;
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
) -> Result<Vec<Merged>, Error> {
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
            .flat_map(|change| [Some(change.path), change.old_path])
            .flatten()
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

/// The branch the newest worktree Heelr made at `root` started from, when it recorded one.
fn recorded_branch(space: &Space, root: &Path) -> Result<Option<String>, Error> {
    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
    Ok(worktree::recorded(space)?
        .into_iter()
        .rev()
        .find(|made| same(&made.folder, root))
        .and_then(|made| made.from_branch))
}
