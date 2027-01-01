//! The commits each round brought. A round records which they are when it opens, because the base
//! branches they're told apart from move on, and git gives their messages when a round is shown.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::merged::recorded_branch;
use super::summary::Summary;
use super::{BaseFrom, Round};
use crate::change::Change as Kind;
use crate::git::{self, commits, merges};
use crate::state::Space;

/// The most commits a round records, and the most that one diff lists over all its rounds.
const COMMITS_MOST: usize = 200;

/// The most characters and lines of one message a diff gives.
const MESSAGE_MOST: usize = 4_000;
const LINES_MOST: usize = 100;

/// How many characters of its title a diff gives for every commit it lists, room or not.
const TITLE_MOST: usize = 500;

/// The most bytes of messages a diff gives in all, before it gives titles alone.
const MESSAGES_MOST: usize = 400_000;

/// The commits a round brought, as it records them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brought {
    /// The newest [`COMMITS_MOST`] of them, newest first. A merge is one.
    pub ids: Vec<String>,
    /// How many there are in all.
    pub count: u32,
    /// Whether the branch no longer held the commit the round before was at.
    pub rewritten: bool,
    /// Whether the round froze work that no commit holds.
    pub uncommitted: bool,
}

/// What a round brought, for a surface to list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RoundCommits"))]
pub struct Commits {
    pub count: u32,
    /// Whether the branch was rewritten since the round before, as by a rebase or an amend. The
    /// commits are then those it hadn't held.
    pub rewritten: bool,
    /// Whether the round froze work that no commit holds.
    pub uncommitted: bool,
    /// How many git no longer has.
    pub gone: u32,
    /// The commits, newest first. A diff lists none for a round after its own, and stops at a
    /// most over all its rounds, so there can be fewer than `count`.
    pub listed: Vec<Commit>,
}

/// One commit of a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Commit {
    pub id: String,
    /// What its author wrote.
    pub message: String,
    /// Whether the message goes on.
    pub cut: bool,
}

impl From<&Brought> for Commits {
    fn from(brought: &Brought) -> Self {
        Self {
            count: brought.count,
            rewritten: brought.rewritten,
            uncommitted: brought.uncommitted,
            ..Self::default()
        }
    }
}

/// What a round brings that froze `snapshot` with `HEAD` at `head`, after the round `last`. The
/// commits are those the branch didn't hold then, apart from the ones its base branches hold.
pub(super) fn brought(
    space: &Space,
    root: &Path,
    (base, base_from): (&str, BaseFrom),
    head: Option<&str>,
    snapshot: &str,
    last: Option<&Round>,
) -> anyhow::Result<Brought> {
    let Some(head) = head else {
        return Ok(Brought {
            uncommitted: true,
            ..Brought::default()
        });
    };
    let uncommitted = head != snapshot && !commits::hold_the_same(root, head, snapshot)?;
    let before = last.and_then(|last| last.head.as_deref());
    if before == Some(head) {
        return Ok(Brought {
            uncommitted,
            ..Brought::default()
        });
    }
    let bases = if Kind::of(base_from).sorts_merges() {
        merges::base_tips(root, recorded_branch(space, root)?.as_deref())?
    } else {
        Vec::new()
    };
    let tips = bases.iter().flat_map(|(_, tips)| tips).map(String::as_str);
    let held: Vec<&str> = [base].into_iter().chain(before).chain(tips).collect();
    let mut ids = commits::past(root, head, &held)?;
    let count = u32::try_from(ids.len()).unwrap_or(u32::MAX);
    ids.truncate(COMMITS_MOST);
    let rewritten = match before {
        Some(before) => !git::holds_each(root, head, &[before])?,
        None => false,
    };
    Ok(Brought {
        ids,
        count,
        rewritten,
        uncommitted,
    })
}

/// Lists in `summaries`, one for each of `rounds`, the commits of round `shown` and of each
/// before it, the newest first until there are [`COMMITS_MOST`]. It starts git once at most.
pub(crate) fn list(
    root: &Path,
    rounds: &[Round],
    shown: u32,
    summaries: &mut [Summary],
) -> anyhow::Result<()> {
    let mut room = COMMITS_MOST;
    let mut wanted: Vec<(&mut Commits, &[String])> = Vec::new();
    for (round, summary) in rounds.iter().zip(summaries).rev() {
        let (Some(brought), Some(commits)) = (&round.commits, &mut summary.commits) else {
            continue;
        };
        if round.n <= shown {
            let ids = brought.ids.get(..room).unwrap_or(&brought.ids);
            room -= ids.len();
            wanted.push((commits, ids));
        }
    }
    let ids: Vec<&str> = wanted
        .iter()
        .flat_map(|(_, ids)| ids.iter().map(String::as_str))
        .collect();
    let messages = commits::messages(root, &ids, MESSAGE_MOST)?;
    let mut left = MESSAGES_MOST;
    for (commits, ids) in wanted {
        for id in ids {
            let Some(message) = messages.get(id) else {
                commits.gone += 1;
                continue;
            };
            let (message, cut) = shortened(message, left);
            left = left.saturating_sub(message.len());
            commits.listed.push(Commit {
                id: id.clone(),
                message,
                cut,
            });
        }
    }
    Ok(())
}

/// The start of `message` that's within every most, and whether it goes on. Its title stays
/// when `room`, in bytes, is less.
fn shortened(message: &str, room: usize) -> (String, bool) {
    let mut lines = 1;
    let end = message
        .char_indices()
        .enumerate()
        .find(|(count, (at, c))| {
            lines += usize::from(*c == '\n');
            if lines == 1 && *count < TITLE_MOST {
                return false;
            }
            *count >= MESSAGE_MOST || at + c.len_utf8() > room || lines > LINES_MOST
        })
        .map_or(message.len(), |(_, (at, _))| at);
    let kept = message.get(..end).unwrap_or(message);
    (kept.to_string(), end < message.len())
}

#[cfg(test)]
mod tests;
