//! What tests share of a review's findings: a verifier's vote.

use tempfile::TempDir;

use super::*;

/// Records a vote on the finding with the id `id`, as `heelr review vote` does.
pub(crate) fn vote(
    space: &Space,
    folder: &Path,
    id: &str,
    real: bool,
    reason: &str,
    pre_existing: bool,
    at: u64,
) -> anyhow::Result<Voted> {
    let vote = Vote {
        finding: id.to_string(),
        at,
        real,
        unsure: false,
        reason: reason.to_string(),
        pre_existing,
        same_as: None,
    };
    cast(space, folder, vote)
}

/// Records that a verifier can't tell whether `id` is real, and what would settle it.
pub(crate) fn cant_tell(space: &Space, folder: &Path, id: &str, reason: &str, at: u64) -> Voted {
    let vote = Vote {
        finding: id.to_string(),
        at,
        real: false,
        unsure: true,
        reason: reason.to_string(),
        pre_existing: false,
        same_as: None,
    };
    cast(space, folder, vote).unwrap()
}

/// Records a worker's reply on `id` that it was asked for, whether or not it was.
pub(crate) fn reply_as_asked(
    space: &Space,
    folder: &Path,
    id: &str,
    proposes: Proposal,
    note: &str,
    at: u64,
) -> anyhow::Result<Replied> {
    let reply = Reply {
        on: id.to_string(),
        at,
        proposes,
        note: note.to_string(),
        commit: None,
        unasked: false,
    };
    let (worktree, _) = review_of(space, folder)?;
    record_reply(space, worktree, reply, |_| false)
}

/// Votes on `id`, and says it's the same defect as `other`.
pub(crate) fn vote_same(space: &Space, repo: &TempDir, id: &str, other: &str, real: bool) {
    let vote = Vote {
        finding: id.to_string(),
        at: 0,
        real,
        unsure: false,
        reason: "read it".to_string(),
        pre_existing: false,
        same_as: Some(other.to_string()),
    };
    cast(space, repo.path(), vote).unwrap();
}

/// Records a finding that says more than the one [`a_finding`] gives, on the same line, so a
/// thread that joins the two shows this one.
///
/// [`a_finding`]: crate::reviewer::fixture::a_finding
pub(crate) fn record_graver(space: &Space, repo: &TempDir, at: u64) {
    let graver = Report {
        reviewer: Reviewer::Security,
        evidence: Some("read every caller".to_string()),
        ..crate::reviewer::fixture::a_finding()
    };
    record(space, repo.path(), None, graver, at).unwrap();
}
