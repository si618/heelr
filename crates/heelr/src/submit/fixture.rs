//! What tests share of finishing a review: the list read and the button pressed at once.

use super::*;

/// Finishes the review in `folder` as its finish list stands, by `approves`.
pub(crate) fn finish(
    hc: &impl Hc,
    space: &Space,
    folder: &Path,
    approves: bool,
    at: u64,
) -> anyhow::Result<Submitted> {
    let seen = finish::of(space, folder)?.stamp;
    let verdict = if approves {
        Verdict::Approve
    } else {
        Verdict::Send
    };
    submit(hc, space, "sp1", folder, verdict, &seen, at)
}

pub(crate) fn send(
    hc: &impl Hc,
    space: &Space,
    folder: &Path,
    at: u64,
) -> anyhow::Result<Submitted> {
    finish(hc, space, folder, false, at)
}

/// Approves a round whose worker still has a change to make.
pub(crate) fn approve_anyway(
    hc: &impl Hc,
    space: &Space,
    folder: &Path,
    at: u64,
) -> anyhow::Result<Submitted> {
    let seen = finish::of(space, folder)?.stamp;
    let verdict = Verdict::ApproveAnyway;
    submit(hc, space, "sp1", folder, verdict, &seen, at)
}

pub(crate) fn approve(
    hc: &impl Hc,
    space: &Space,
    folder: &Path,
    at: u64,
) -> anyhow::Result<Submitted> {
    finish(hc, space, folder, true, at)
}
