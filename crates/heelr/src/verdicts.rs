//! How the engineer finished a round, as news of its run. `heelr review send` and
//! `heelr review approve` record it in the space's `inbox.jsonl`. The space's watcher makes
//! the run's news of it, tells the drover, and records that it did.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::error::Error;
use crate::findings::{Entry, joined};
use crate::reach::Reach;
use crate::record::{Action, Finish, Submission};
use crate::review::Round;
use crate::reviewing::confirmed_since;
use crate::state::Space;
use crate::threads;
use crate::watch::Kind;

/// A verdict of the engineer's that the watcher makes news of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decided {
    /// The name the review goes by.
    pub worktree: String,
    /// The submission's id, such as `S1`.
    pub submission: String,
    /// The round the verdict is on.
    pub round: u32,
    /// The run last delivered in the round's worktree, whose news it is.
    pub run: String,
    #[serde(alias = "verdict")]
    pub finish: Finish,
    /// When the engineer submitted it, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Where the submission found the run's worker, when it sent the worker something and
    /// the worker was live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
}

/// A line of `inbox.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Record {
    /// The engineer gave a verdict that the watcher makes news of.
    Decided(Decided),
    /// The watcher made its news of a verdict, or found it had none to make.
    Told {
        worktree: String,
        submission: String,
        at: u64,
        /// The run the watcher told work the submission sent as news of, whose earlier
        /// reach it ends.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        news_of: Option<String>,
    },
    /// A line that says something else, such as a submission that waits for its worker.
    #[serde(other)]
    Other,
}

/// Records `submission` for the watcher, as news of `run`.
pub(crate) fn keep(
    space: &Space,
    worktree: &str,
    submission: &Submission,
    run: &str,
    reach: Option<Reach>,
) -> anyhow::Result<()> {
    space.inbox().append(&Record::Decided(Decided {
        worktree: worktree.to_string(),
        submission: submission.id.clone(),
        round: submission.round,
        run: run.to_string(),
        finish: submission.finish,
        at: submission.at,
        reach,
    }))
}

/// The verdicts in the space that the watcher hasn't made news of, the earliest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's inbox log can't be read.
pub fn untold(space: &Space) -> anyhow::Result<Vec<Decided>> {
    let mut untold: Vec<Decided> = Vec::new();
    for record in space.inbox().read::<Record>()?.records {
        match record {
            Record::Decided(new) => untold.push(new),
            Record::Told {
                worktree,
                submission,
                ..
            } => untold.retain(|kept| kept.worktree != worktree || kept.submission != submission),
            Record::Other => {}
        }
    }
    Ok(untold)
}

/// Records that the watcher is done with `decided`, so it's news once. A verdict whose
/// work the watcher tells as news of its run, as `sends` says, ends the run's earlier
/// reach, as [`crate::reach::reaches`] does.
pub(crate) fn told(space: &Space, decided: &Decided, at: u64, sends: bool) -> anyhow::Result<()> {
    space.inbox().append(&Record::Told {
        worktree: decided.worktree.clone(),
        submission: decided.submission.clone(),
        at,
        news_of: sends.then(|| decided.run.clone()),
    })
}

/// What a verdict is to its run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Announced {
    /// News of the run, with its kind and what it says.
    News { kind: Kind, detail: String },
    /// No news, and the line that says why.
    Nothing(String),
}

/// The threads that `submission`, at `place` in `entries`, sent back to fix, and the ones it
/// left as they are. It reads each decision as it stood then.
fn outcome(entries: &[Entry], place: usize, submission: &Submission) -> [Vec<String>; 2] {
    #[expect(
        clippy::indexing_slicing,
        reason = "`place` is where `submission` is in `entries`"
    )]
    let threads = threads::all(&entries[..place], &BTreeSet::new());
    let action = |id: &String| {
        let thread = threads.iter().find(|thread| thread.ids.contains(id))?;
        let decided = thread
            .decision
            .as_ref()
            .map(|decision| decision.made.action);
        decided.or(thread.comment.as_ref().map(|comment| comment.action))
    };
    [Action::Fix, Action::Leave].map(|wanted| {
        let ids = submission.decisions.iter().chain(&submission.comments);
        ids.filter(|id| action(id) == Some(wanted))
            .cloned()
            .collect()
    })
}

/// What `decided` is to its run now, in the order the drover hears it. An approval is of the
/// work as its round froze it, so one of a round that isn't the review's latest approves
/// nothing: the worker has delivered since. One that leaves something as it is also gives the
/// run's worker a turn, so it's work the run was sent. A submission the review's log doesn't
/// hold was taken out again when its worker couldn't be reached, so it's no news. The next one
/// takes the same id, so the log's one has to be of the same moment and do the same.
pub(crate) fn announce(space: &Space, decided: &Decided) -> anyhow::Result<Vec<Announced>> {
    let Decided {
        worktree,
        submission,
        round,
        run,
        ..
    } = decided;
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    let found = entries
        .iter()
        .enumerate()
        .find_map(|(at, entry)| match entry {
            Entry::Submission(held)
                if held.id == *submission
                    && held.at == decided.at
                    && held.finish == decided.finish =>
            {
                Some((at, held))
            }
            _ => None,
        });
    let Some((place, held)) = found else {
        return Ok(vec![Announced::Nothing(format!(
            "review of {worktree}: submission {submission} isn't in the review's log, so it's no news of run `{run}`"
        ))]);
    };
    let [fixes, leaves] = outcome(&entries, place, held);
    let left = (!leaves.is_empty()).then(|| format!("left {}", joined(&leaves)));
    let on = format!("round {round} of its review, in submission {submission}");
    if decided.finish == Finish::Send {
        let sent = if fixes.is_empty() {
            "its work".to_string()
        } else {
            joined(&fixes)
        };
        let left = left.map(|left| format!(", {left}")).unwrap_or_default();
        return Ok(vec![Announced::News {
            kind: Kind::ChangesRequested,
            detail: format!("the engineer sent back {sent}{left}, on {on}"),
        }]);
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "`place` is the position of an entry in `entries`"
    )]
    let earlier = &entries[..place];
    // An approval after a finding was confirmed is news again, because it takes that finding.
    let repeats = crate::finish::approved(earlier, *round)
        .is_some_and(|id| confirmed_since(earlier, *round, id).is_empty());
    let rounds: Vec<Round> = space.review(worktree).read()?.records;
    let latest = rounds.last().map_or(*round, |last| last.n);
    let approval = if decided.finish != Finish::Approve || repeats {
        None
    } else if latest > *round {
        Some(Announced::Nothing(format!(
            "review of {worktree}: submission {submission} approved round {round}, and round {latest} has opened since, so run `{run}` isn't approved"
        )))
    } else {
        Some(Announced::News {
            kind: Kind::Approved,
            detail: format!("the engineer approved {on}"),
        })
    };
    let work = left.map(|left| Announced::News {
        kind: Kind::WorkSent,
        detail: format!("the engineer {left}, on {on}"),
    });
    Ok(approval.into_iter().chain(work).collect())
}

#[cfg(test)]
mod tests;
