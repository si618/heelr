//! What tests share of a review's findings: a verifier's vote.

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
        reason: reason.to_string(),
        pre_existing,
        same_as: None,
    };
    cast(space, folder, vote)
}
