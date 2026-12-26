//! What the engineer and a round's agents are told of the new files the round holds back.

use std::fmt::Write as _;

use super::Round;
use crate::git::HeldBack;
use crate::git::held_back::listed;
use crate::state::Space;
use crate::text::one_line;

/// Keeps what a start that opened no round after `round` held back.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the file can't be read or written.
pub(super) fn keep(
    space: &Space,
    worktree: &str,
    round: &Round,
    held_back: &[HeldBack],
) -> anyhow::Result<()> {
    if latest(space, worktree, round)? != held_back {
        space.held_back(worktree, round.n).append(&held_back)?;
    }
    Ok(())
}

/// The new files held back when the worktree was last frozen, while `round` was the latest.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the file can't be read.
pub(crate) fn latest(
    space: &Space,
    worktree: &str,
    round: &Round,
) -> anyhow::Result<Vec<HeldBack>> {
    let kept = space.held_back(worktree, round.n).read()?.records.pop();
    Ok(kept.unwrap_or_else(|| round.held_back.clone()))
}

/// Which files `held_back` names and why. `None` when nothing is held back.
pub(crate) fn said(held_back: &[HeldBack]) -> Option<String> {
    Some(format!(
        "{} held back: {}",
        counted(held_back)?,
        listed(held_back)
    ))
}

/// What the engineer reads of `held_back`: which files no reviewer reads, and how to add one.
/// `None` when nothing is held back.
pub(crate) fn note(held_back: &[HeldBack]) -> Option<String> {
    let said = said(held_back)?;
    let them = if held_back.len() == 1 { "it" } else { "them" };
    Some(format!(
        "{said}. No reviewer reads {them}. To add a file, run `heelr review start --include <path> --read` in the worktree."
    ))
}

/// Adds to the brief of a reviewer or a verifier what the round holds back, so it doesn't
/// report a file as missing that's in the worktree, or read a secret.
pub(crate) fn tell(brief: &mut String, held_back: &[HeldBack]) {
    if let Some(counted) = counted(held_back) {
        let _ = writeln!(
            brief,
            "\n{counted} held back from the round for the size or the name: {}. The worktree has \
             each one, so a file listed here isn't missing or deleted, whatever the diff shows. \
             Don't open one that's named like a secret.",
            one_line(&listed(held_back))
        );
    }
}

fn counted(held_back: &[HeldBack]) -> Option<String> {
    match held_back.len() {
        0 => None,
        1 => Some("1 new file is".to_string()),
        files => Some(format!("{files} new files are")),
    }
}
