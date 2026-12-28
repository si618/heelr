//! What a worker says of a finding or a comment. When it says that it fixed a finding nobody
//! asked it to fix, that's a mark: a claim that hides nothing, which a reviewer can record over.

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Error;
use crate::findings::{self, Entry, Proposal, Replied, Reply};
use crate::git;
use crate::reviewing;
use crate::state::Space;
use crate::threads::{self, Thread};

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
    let fixed = proposes == Proposal::Fixed;
    let handed = if fixed {
        let (worktree, rounds) = findings::review_of(space, folder)?;
        reviewing::handed_back(space, &worktree, &rounds)?
    } else {
        BTreeSet::new()
    };
    let is_unasked = |entries: &[Entry]| {
        let of_id = |thread: &Thread| thread.ids.iter().any(|name| name == id);
        let all = threads::all(entries, &handed);
        let mut found = all.iter().filter(|thread| of_id(thread));
        fixed && found.any(|thread| thread.finding.is_some() && !thread.was_given)
    };
    let reply = Reply {
        on: id.to_string(),
        at,
        proposes,
        note: note.to_string(),
        commit,
        unasked: false,
    };
    findings::record_reply(space, folder, reply, is_unasked)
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

    #[test]
    fn record_reply_asks_who_was_asked_while_no_other_command_can_write() {
        let (_state, repo, space) = found(Severity::Must);
        let log = space.threads(&crate::reviewer::fixture::name_of(&repo));
        let reply = Reply {
            on: "F1".to_string(),
            at: 7,
            proposes: Proposal::Fixed,
            note: "done".to_string(),
            commit: None,
            unasked: false,
        };
        let mut is_locked = false;

        let replied = findings::record_reply(&space, repo.path(), reply, |_| {
            is_locked = crate::state::try_lock_file(log.path()).unwrap().is_none();
            true
        });

        assert!(is_locked);
        assert!(replied.unwrap().reply.unasked);
    }
}
