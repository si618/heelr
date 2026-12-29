//! The `.heelr.json` a review reads, from the commit a round's rules come from, and the model
//! it gives a review's agents. The work under review can't choose its own reviewer.

use std::path::PathBuf;

use crate::checks;
use crate::findings::Reviewer;
use crate::fixes;
use crate::git;
use crate::profile::Runs;
use crate::review::Round;
use crate::reviewers;
use crate::settings::{self, Key};
use crate::state::Space;

/// What the agent that `key` names runs for `round`, with the repository's say from
/// [`of_round`].
pub(crate) fn runs_on(space: &Space, round: &Round, key: Key) -> anyhow::Result<Runs> {
    settings::runs(space, key, || of_round(space, round))
}

/// The `.heelr.json` nearest the folder the worktree's run was last delivered in, in the commit
/// [`Round::rules_from`] gives, as its text and the name an error gives it.
pub(crate) fn of_round(space: &Space, round: &Round) -> anyhow::Result<Option<(String, PathBuf)>> {
    let folder = fixes::last_folder(space, &round.root)?;
    // A delivery's folder is in the round's worktree, or it wouldn't be one of its deliveries.
    let prefix = folder.map_or_else(String::new, |it| git::prefix_in(&round.root, &it));
    checks::nearest_in(&round.root, &prefix, &round.rules_from(space)?)
}

/// Whether `reviewer` reads `round`, by the
/// `.heelr.json` in the commit its rules come from that's nearest the folder the worktree's run was last
/// delivered in. A round no run was delivered for reads the file at the worktree's top.
/// The work under review can't turn one of its own reviewers off, so the file in the folder
/// isn't read.
pub(crate) fn reviewer_on(
    space: &Space,
    round: &Round,
    reviewer: Reviewer,
) -> anyhow::Result<bool> {
    match of_round(space, round)? {
        Some((text, shown)) => checks::reviewer_on(&text, &shown, reviewer.name()),
        None => Ok(true),
    }
}

/// The reviewers that read `round` of the review of `worktree`: the ones it kept that the base
/// leaves on, or the first of them when the base turns every one off.
pub(super) fn readers(
    space: &Space,
    worktree: &str,
    round: &Round,
) -> anyhow::Result<Vec<Reviewer>> {
    // Only `heelr review start --read` starts a reviewer in a round that kept no list.
    if !space.reviewers(worktree, round.n).is_file() {
        return Ok(vec![Reviewer::Standards]);
    }
    let kept = reviewers::of_round(space, worktree, round.n)?;
    let mut on = Vec::new();
    for reviewer in &kept {
        if reviewer_on(space, round, *reviewer)? {
            on.push(*reviewer);
        }
    }
    if on.is_empty() {
        on.extend(kept.first());
    }
    Ok(on)
}

/// Which of a round's `readers` raises again what `found` recorded and no verifier judged:
/// `found` itself, else the standards reviewer, else the first.
pub(super) fn raiser(readers: &[Reviewer], found: Reviewer) -> Option<Reviewer> {
    [found, Reviewer::Standards]
        .into_iter()
        .find(|reviewer| readers.contains(reviewer))
        .or_else(|| readers.first().copied())
}
