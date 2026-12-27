//! What a worker says of a finding or a comment. When it says that it fixed a finding nobody
//! asked it to fix, that's a mark: a claim that hides nothing, which a reviewer can record over.

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Error;
use crate::findings::{self, Proposal, Replied, Reply};
use crate::git;
use crate::reviewing;
use crate::state::Space;
use crate::threads;

/// Records a worker's reply on the finding or the comment with the id `id`: what it proposes, and
/// a note that says what it changed or why not. `commit` names the commit that holds the fix.
///
/// # Errors
///
/// Returns the errors [`findings::review_of`] does when there's no review to record against.
/// Returns [`Error::NoComment`] or [`Error::NoFinding`] when nothing has the id `id`,
/// [`Error::FindingIncomplete`] for an empty note, [`Error::NoCommit`] when the worktree has no
/// `commit`, and [`Error::State`] when the threads can't be read or written.
pub fn reply(
    space: &Space,
    folder: &Path,
    id: &str,
    proposes: Proposal,
    note: &str,
    commit: Option<&str>,
    at: u64,
) -> anyhow::Result<Replied> {
    let commit = match commit {
        Some(named) => Some(git::commit(folder, named)?.ok_or_else(|| {
            let (revision, folder) = (named.to_string(), folder.to_path_buf());
            Error::NoCommit { revision, folder }
                .advise("name a commit `git log` lists, or leave it out")
        })?),
        None => None,
    };
    let unasked = proposes == Proposal::Fixed && {
        let (worktree, rounds) = findings::review_of(space, folder)?;
        let all = reviewing::threads_of(space, &worktree, &rounds)?;
        let thread = threads::find_among(all, id, &worktree)?;
        thread.finding.is_some() && !thread.was_given
    };
    let reply = Reply {
        on: id.to_string(),
        at,
        proposes,
        note: note.to_string(),
        commit,
        unasked,
    };
    findings::record_reply(space, folder, reply)
}

/// The findings of the review of `folder` that the worker marked fixed with nobody asking, by id.
///
/// # Errors
///
/// Returns the errors [`findings::review_of`] does when there's no review, and [`Error::State`]
/// when its threads can't be read.
pub fn marked(space: &Space, folder: &Path) -> anyhow::Result<BTreeSet<String>> {
    let (worktree, _) = findings::review_of(space, folder)?;
    Ok(threads::marked(&findings::entries(space, &worktree)?))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::findings::Severity;
    use crate::threads::fixture::{found, listed};

    #[test]
    fn reply_refuses_a_commit_the_worktree_does_not_have() {
        let (_state, repo, space) = found(Severity::Must);
        let fixed = Proposal::Fixed;

        let refused = reply(&space, repo.path(), "F1", fixed, "done", Some("nope"), 7);

        assert_matches!(error_of(&refused), Some(Error::NoCommit { revision, .. }) if revision == "nope");
        assert_eq!(listed(&space, &repo)[0].said, []);
    }
}
