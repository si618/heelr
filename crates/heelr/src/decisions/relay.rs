//! What the drover records of a decision the engineer made in its terminal. Heelr can't check
//! that the engineer said it, so the thread shows the words as the drover's quote.

use std::path::Path;

use serde::Serialize;

use super::{said, takes_a_decision, waiting};
#[cfg(doc)]
use crate::error::Error;
use crate::findings::{self, Entry};
use crate::record::{Action, Decision, Relayed};
use crate::review;
use crate::reviewing;
use crate::state::{Moves, Space};
use crate::threads::{self, Group, Thread};
use crate::waiting as unsent;

/// A decision as the drover gives it.
#[derive(Debug, Clone)]
pub struct Relay {
    pub action: Action,
    /// The engineer's words.
    pub words: String,
    /// Whether the drover gives it to the worker itself.
    pub passed_on: bool,
}

/// What `heelr review decide` did in the drover's terminal.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Relays {
    pub schema: u32,
    pub on: String,
    /// What was recorded. None when the thread had a decision that stands.
    pub decision: Option<Decision>,
    /// Whether the worker had the thread to fix, or the decision, before this.
    pub worker_has_it: bool,
    #[serde(skip)]
    did: String,
}

impl Relays {
    /// The result as the drover reads it.
    pub fn to_text(&self) -> String {
        format!("{} {}", self.on, self.did)
    }
}

/// A decision that stands, so the drover's changes nothing.
struct Stands {
    why: String,
    worker_has_it: bool,
}

/// The decision in `thread` that stands against `relay`. One the worker has answered with a
/// question for the engineer stands no longer. `held` are the submissions a blocked worker
/// hasn't been sent.
fn standing(thread: &Thread, relay: &Relay, held: &[String]) -> Option<Stands> {
    if thread.group == Group::Decide {
        return None;
    }
    let sent = |name: &str| Stands {
        why: format!(
            "the engineer already sent `{name}` in the review, so don't pass it on: {}",
            thread.state
        ),
        worker_has_it: true,
    };
    let Some(made) = &thread.decision else {
        let comment = thread.comment.as_ref().filter(|comment| !comment.asked)?;
        return Some(sent(comment.action.name()));
    };
    let name = made.made.action.name();
    if let Some(id) = &made.sent {
        if held.contains(id) {
            return Some(Stands {
                why: format!(
                    "the engineer already sent `{name}` in {id}, which the watcher gives the worker once it isn't blocked, so don't pass it on"
                ),
                worker_has_it: false,
            });
        }
        return Some(sent(name));
    }
    if made.made.relayed.is_none() {
        return Some(Stands {
            why: format!(
                "the engineer already chose `{name}` in the review, which goes when they finish it, so don't pass it on"
            ),
            worker_has_it: false,
        });
    }
    let repeats = made.made.is_passed_on()
        && relay.passed_on
        && made.made.action == relay.action
        && made.made.note.as_deref() == Some(relay.words.trim());
    repeats.then(|| Stands {
        why: format!("you already recorded `{name}` as passed on, so don't pass it on again"),
        worker_has_it: true,
    })
}

/// Records what the drover says the engineer decided in the thread `id`, in place of one it
/// recorded there that hasn't gone. A decision of the engineer's own stands, and the result
/// says so. The caller has checked that `relay` has words.
///
/// # Errors
///
/// Returns [`Error::NoReview`], [`Error::NoComment`], or [`Error::NoFinding`] when there's no such
/// thread, and [`Error::CommentWaits`] for a comment that hasn't gone. Returns [`Error::State`]
/// when a log can't be read or written.
pub fn relay(
    space: &Space,
    folder: &Path,
    id: &str,
    relay: &Relay,
    at: u64,
) -> anyhow::Result<Relays> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    // Both are read before the threads log is locked, because each reads that log or another.
    let handed = reviewing::handed_back(space, &worktree, &rounds)?;
    let held: Vec<String> = unsent::of_worktree(space, &worktree)?
        .into_iter()
        .map(|kept| kept.submission)
        .collect();
    let round = rounds.last().map_or(0, |round| round.n);
    space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            let threads = threads::all(entries, &handed);
            let thread = takes_a_decision(threads::find_among(threads, id, &worktree)?)?;
            if let Some(stands) = standing(&thread, relay, &held) {
                let relays = Relays {
                    schema: review::SCHEMA,
                    on: thread.id,
                    decision: None,
                    worker_has_it: stands.worker_has_it,
                    did: format!("is unchanged: {}", stands.why),
                };
                return Ok((Moves { remove: Vec::new(), append: Vec::new() }, relays));
            }
            let worker_has_it = relay.action.is_fix()
                && thread.group == Group::Waiting
                && !thread.asking;
            let decision = Decision {
                on: thread.id.clone(),
                at,
                action: relay.action,
                note: said(Some(relay.words.clone())),
                kind: None,
                read: None,
                relayed: Some(Relayed {
                    round,
                    passed_on: relay.passed_on,
                }),
            };
            let name = relay.action.name();
            let mut did = if relay.passed_on {
                format!("is `{name}`, recorded as passed on, so the review won't send it")
            } else {
                format!(
                    "is `{name}`, and goes when the engineer finishes the review, so don't pass it on"
                )
            };
            if worker_has_it {
                did.push_str(
                    ". The worker already had it to fix, so pass on only what the engineer added",
                );
            }
            let moves = Moves {
                remove: waiting(entries, &thread.ids),
                append: vec![Entry::Decision(decision.clone())],
            };
            let relays = Relays {
                schema: review::SCHEMA,
                on: thread.id,
                decision: Some(decision),
                worker_has_it,
                did,
            };
            Ok((moves, relays))
        },
        Ok,
    )
}

#[cfg(test)]
mod tests;
