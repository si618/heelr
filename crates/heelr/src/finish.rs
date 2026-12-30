//! The finish list: what goes to whom when the engineer finishes a review, and what they
//! might have thought was going and isn't. `heelr review finish` prints it, and
//! `heelr review send` and `heelr review approve` refuse one that changed since it was read.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::change::Change;
use crate::findings::{self, Done, Entry, Judged, Reviewer, Verdict};
use crate::hc::Hc;
use crate::record::Finish;
use crate::review::{self, Round};
use crate::reviewers;
use crate::reviewing::{self, Live, Standing};
use crate::state::Space;
use crate::text::{for_terminal, one_line};
use crate::threads::{Group, Thread};

/// Where a group of the list goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Destination {
    /// To whoever wrote the change.
    Author,
    /// To nobody else: they're the engineer's own comments.
    You,
    /// Nowhere: it's listed so the engineer sees that.
    NotIncluded,
}

/// One thread of the list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FinishItem"))]
pub struct Item {
    pub id: String,
    /// What goes, such as `Fix it`, or why it doesn't, such as `undecided: not verified`.
    pub what: String,
    /// What the thread says, on one line.
    pub claim: String,
    pub place: String,
    /// What the engineer adds, or what to stop raising.
    pub note: Option<String>,
    /// Whether the drover recorded it, so `note` is its quote of the engineer.
    pub relayed: bool,
}

/// The threads with one destination.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FinishGroup"))]
pub struct Batch {
    pub to: Destination,
    pub title: String,
    pub items: Vec<Item>,
}

/// The one button that fits the list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FinishButton"))]
pub struct Button {
    /// Whether it approves the round. Otherwise it sends the fixes.
    pub approves: bool,
    pub label: String,
    /// What the worker still has to do, when approving now takes `--anyway`. The stamp leaves it
    /// out, because `heelr review approve` asks again.
    pub owed: Option<String>,
}

/// What finishing the review now would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FinishList"))]
pub struct List {
    pub schema: u32,
    pub round: u32,
    pub groups: Vec<Batch>,
    /// What isn't over in the round, one sentence each. They warn, and refuse nothing.
    pub warnings: Vec<String>,
    /// None once the round is approved and nothing waits to be sent.
    pub button: Option<Button>,
    /// What the button leads to, or why there's none.
    pub outcome: String,
    /// What the list says, as a short string that differs when any of it does. It leaves
    /// out the warnings, so a reviewer that finishes doesn't refuse a list you read.
    pub stamp: String,
    /// Who hasn't finished the round, which `warnings` then starts with.
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    reading: Vec<Reviewer>,
}

/// Why `thread` is in the list and isn't sent, if it's to be listed so.
fn left_out(thread: &Thread) -> Option<String> {
    let mut why = Vec::new();
    if matches!(thread.group, Group::Decide | Group::Marked) {
        why.push(format!("undecided: {}", thread.state));
    }
    if thread.asking {
        why.push("your question has no answer yet".to_string());
    } else if thread.group == Group::Waiting {
        why.push(format!("no answer yet: {}", thread.state));
    }
    if thread.left_by_drover() {
        why.push("left as it is, recorded by the drover".to_string());
    }
    if thread.unopened {
        why.push("you haven't opened the answer".to_string());
    }
    (!why.is_empty()).then(|| why.join(", and "))
}

/// The reviewers that were started for round `n` of the review of `worktree` and haven't said
/// they're done, among `started`, the round's own. `done` is what the round's reviewers said.
pub(crate) fn reading(
    space: &Space,
    worktree: &str,
    n: u32,
    started: &[Reviewer],
    done: &[Done],
) -> Vec<Reviewer> {
    started
        .iter()
        .copied()
        .filter(|reviewer| space.started(worktree, n, *reviewer))
        .filter(|reviewer| !done.iter().any(|done| done.reviewer == *reviewer))
        .collect()
}

/// The latest round's reviewers that haven't finished, for its finish list.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the round's reviewers or threads can't be read.
pub(crate) fn still_reading(
    space: &Space,
    worktree: &str,
    n: u32,
) -> anyhow::Result<Vec<Reviewer>> {
    let started = reviewers::of_round(space, worktree, n)?;
    let (_, done) = findings::threads(space, worktree, n)?;
    Ok(reading(space, worktree, n, &started, &done))
}

fn still_reads(reading: &[Reviewer]) -> Option<String> {
    match reading {
        [] => None,
        [one] => Some(format!("1 reviewer is still reading: `{}`", one.name())),
        many => Some(format!(
            "{} reviewers are still reading: {}",
            many.len(),
            findings::named(many)
        )),
    }
}

/// That `ended`, reviewers of a round, ended before they finished it. None when there are none.
pub(crate) fn ended_early(ended: &[Reviewer]) -> Option<String> {
    match ended {
        [] => None,
        [one] => Some(format!("the {} ended before it finished", one.title())),
        many => Some(format!(
            "{} reviewers ended before they finished",
            many.len()
        )),
    }
}

/// What isn't over in a review with `threads`, whose latest round `reading` still read: who
/// hasn't finished, what isn't verified, what's confirmed and not decided, and what the drover left.
fn warnings(threads: &[Thread], reading: &[Reviewer]) -> Vec<String> {
    let ids = |wanted: fn(&Judged) -> bool| -> Vec<String> {
        threads
            .iter()
            .filter(|thread| {
                let open = [Group::Decide, Group::Marked, Group::Waiting];
                thread.decision.is_none() && open.contains(&thread.group)
            })
            .filter(|thread| thread.finding.as_ref().is_some_and(wanted))
            .map(|thread| thread.id.clone())
            .collect()
    };
    let be = |count: usize| if count == 1 { "is" } else { "are" };
    let mut warnings: Vec<String> = still_reads(reading).into_iter().collect();
    let unverified = ids(Judged::awaits_verdict);
    if !unverified.is_empty() {
        warnings.push(format!(
            "{} {} not verified yet",
            findings::joined(&unverified),
            be(unverified.len())
        ));
    }
    let unsettled = ids(|judged| judged.verdict == Verdict::CantTell);
    if !unsettled.is_empty() {
        warnings.push(format!(
            "a verifier couldn't tell whether {} {} real",
            findings::joined(&unsettled),
            be(unsettled.len())
        ));
    }
    let confirmed = ids(|judged| judged.verdict == Verdict::Confirmed);
    if !confirmed.is_empty() {
        warnings.push(format!(
            "{} {} confirmed and not decided",
            findings::joined(&confirmed),
            be(confirmed.len())
        ));
    }
    let left: Vec<String> = threads
        .iter()
        .filter(|thread| thread.left_by_drover())
        .map(|thread| thread.id.clone())
        .collect();
    if !left.is_empty() {
        let them = if left.len() == 1 { "it" } else { "them" };
        warnings.push(format!(
            "the drover recorded `Leave it` on {}, and you haven't decided {them} in the review",
            findings::joined(&left)
        ));
    }
    warnings
}

/// The list for round `n`, from every thread of the review. `approved` is the submission that
/// approved the round, when the latest one on it did. `reading` is who still reads it.
pub(crate) fn list(
    change: Change,
    threads: &[Thread],
    n: u32,
    approved: Option<&str>,
    reading: &[Reviewer],
) -> List {
    let item = |thread: &Thread, what: String, note: Option<String>| Item {
        id: thread.id.clone(),
        what,
        claim: one_line(&thread.claim),
        place: thread.place(),
        note,
        relayed: thread
            .decision
            .as_ref()
            .is_some_and(|made| made.made.relayed.is_some()),
    };
    let mut fixes = 0;
    let mut sends = Vec::new();
    for thread in threads {
        let Some(fix) = thread.sends_fix() else {
            continue;
        };
        fixes += usize::from(fix);
        let (action, note, kind) = match (&thread.decision, &thread.comment) {
            (Some(made), _) => (
                made.made.action,
                made.made.note.clone(),
                made.made.kind.clone(),
            ),
            (None, Some(comment)) => (comment.action, None, comment.kind.clone()),
            (None, None) => continue,
        };
        let kind = kind.map(|kind| format!("don't raise this kind again: {kind}"));
        let note: Vec<String> = note.into_iter().chain(kind).collect();
        let note = (!note.is_empty()).then(|| one_line(&note.join("; ")));
        let mut goes = item(thread, change.does(action).to_string(), note);
        if goes.relayed {
            goes.what.push_str(", recorded by the drover");
        }
        sends.push(goes);
    }
    let left: Vec<Item> = threads
        .iter()
        .filter_map(|thread| {
            let quote = thread.decision.as_ref().filter(|_| thread.left_by_drover());
            let quote = quote.and_then(|made| made.made.note.as_deref().map(one_line));
            Some(item(thread, left_out(thread)?, quote))
        })
        .collect();
    let nothing_new = sends.is_empty();
    let (to, title) = change.destination();
    let mut list = List {
        schema: review::SCHEMA,
        round: n,
        groups: vec![
            Batch {
                to,
                title: title.to_string(),
                items: sends,
            },
            Batch {
                to: Destination::NotIncluded,
                title: "Not included".to_string(),
                items: left,
            },
        ],
        warnings: warnings(threads, reading),
        button: change.button(fixes, n).map(|label| Button {
            approves: fixes == 0,
            label,
            owed: None,
        }),
        outcome: change.outcome(fixes, n),
        stamp: String::new(),
        reading: reading.to_vec(),
    };
    if !change.sends() {
        list.groups
            .retain(|group| group.to != Destination::NotIncluded || !group.items.is_empty());
    }
    if let (Some(id), true) = (approved, nothing_new) {
        list.button = None;
        list.outcome = format!("You approved round {n}, in submission {id}");
    }
    list.stamp = stamp(&list, threads);
    list
}

/// What `list` holds and what was said in each of its threads, as 16 hexadecimal digits of
/// its FNV-1a hash. An answer can change what a fix asks for and leave the list as it was.
fn stamp(list: &List, threads: &[Thread]) -> String {
    let listed = |thread: &&Thread| {
        let mut items = list.groups.iter().flat_map(|group| &group.items);
        items.any(|item| item.id == thread.id)
    };
    let said: Vec<_> = threads
        .iter()
        .filter(listed)
        .map(|thread| {
            let turns = thread.said.iter().map(|said| (&said.did, &said.body));
            (&thread.claim, turns.collect::<Vec<_>>())
        })
        .collect();
    let text = format!(
        "{:?}{:?}{:?}{}{said:?}",
        list.round, list.groups, list.button, list.outcome
    );
    let hash = text
        .bytes()
        .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// The submission that approved round `n`, when no later one on the round sent it back.
pub(crate) fn approved(entries: &[Entry], n: u32) -> Option<&str> {
    findings::submissions_in(entries)
        .into_iter()
        .rfind(|sent| sent.round == n && sent.finish != Finish::Comment)
        .filter(|sent| sent.finish == Finish::Approve)
        .map(|sent| sent.id.as_str())
}

/// The finish list of the review of the worktree `folder` is in.
///
/// # Errors
///
/// Returns [`crate::error::Error::NoReview`] when the worktree has no review, and
/// [`crate::error::Error::State`] when its logs can't be read.
pub fn of(space: &Space, folder: &Path) -> anyhow::Result<List> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    Ok(read(space, &worktree, &rounds)?.0)
}

/// [`of`], with what `hc` says of the round's reviewers that haven't finished, in the space with
/// the id `space_id`, at `at`.
///
/// # Errors
///
/// Returns what [`of`] does.
pub fn asked(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    at: u64,
) -> anyhow::Result<List> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let (mut list, standing) = read(space, &worktree, &rounds)?;
    if !list.reading.is_empty()
        && !standing.is_between_agents(at)
        && let Ok(live) = Live::of_review(hc, space_id, &worktree)
    {
        list.see_agents(&live, &worktree);
    }
    Ok(list)
}

/// The finish list of the review of `worktree`, whose rounds are `rounds`, and where it stands.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the review's logs can't be read, and the error
/// `git` reports when it can't compare the work.
pub(crate) fn read(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<(List, Standing)> {
    let entries = findings::entries(space, worktree)?;
    let threads = reviewing::threads_of(space, worktree, rounds)?;
    let n = rounds.last().map_or(0, |round| round.n);
    let reading = still_reading(space, worktree, n)?;
    let approved = approved(&entries, n);
    let mut list = list(review::change_of(rounds), &threads, n, approved, &reading);
    let standing = reviewing::standing(
        space, worktree, rounds, entries, &threads, &mut list, reading,
    )?;
    Ok((list, standing))
}

impl List {
    /// Says which reviewers of the round ended before they finished it, from the `live` agents, and
    /// how the review of `worktree` goes on without them.
    pub(crate) fn see_agents(&mut self, live: &Live, worktree: &str) {
        let (reading, ended) = live.split(worktree, self.round, &self.reading);
        let Some(who) = ended_early(&ended) else {
            return;
        };
        let gone = format!(
            "{who}, so nobody carries the round on: a fix you send gets another round, and `heelr review verify` starts a verifier for what it found"
        );
        let first = still_reads(&reading).into_iter().chain([gone]);
        self.warnings.splice(..1, first);
        self.reading = reading;
    }

    /// The list as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = format!("round {}", self.round);
        for group in &self.groups {
            let _ = write!(text, "\n{} ({})", group.title, group.items.len());
            for item in &group.items {
                let _ = write!(
                    text,
                    "\n  {} at {}: {}\n    {}",
                    item.id, item.place, item.claim, item.what
                );
                if let Some(note) = &item.note {
                    let _ = write!(text, ": {note}");
                }
            }
        }
        for warning in &self.warnings {
            let _ = write!(text, "\nwarning: {warning}");
        }
        let _ = write!(text, "\n{}", self.outcome);
        if let Some(button) = &self.button {
            let command = match (button.approves, &button.owed) {
                (true, Some(_)) => "approve --anyway",
                (true, None) => "approve",
                (false, _) => "send",
            };
            if let Some(owed) = &button.owed {
                let _ = write!(text, "\n{owed}");
            }
            let _ = write!(
                text,
                "\n{}: `heelr review {command} --seen {}`",
                button.label, self.stamp
            );
        }
        for_terminal(&text)
    }
}

#[cfg(test)]
mod tests;
