//! The engineer's verdict as news of a run. `heelr review submit` records an approval, or
//! a request for changes, in the space's `inbox.jsonl`. The space's watcher makes the
//! run's news of it, tells the drover, and records that it did. A submission that only
//! comments decides nothing, so it's no news.

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::Entry;
use crate::review::Round;
use crate::state::Space;
use crate::submit::{Submission, Verdict};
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
    pub verdict: Verdict,
    /// When the engineer submitted it, in milliseconds since the Unix epoch.
    pub at: u64,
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
    },
    /// A line that says something else, such as a submission that waits for its worker.
    #[serde(other)]
    Other,
}

/// Records the verdict of `submission` for the watcher, as news of `run`, and returns
/// whether it did. A submission that only comments records nothing.
pub(crate) fn keep(
    space: &Space,
    worktree: &str,
    submission: &Submission,
    run: &str,
) -> Result<bool, Error> {
    if submission.verdict == Verdict::Comment {
        return Ok(false);
    }
    space.inbox().append(&Record::Decided(Decided {
        worktree: worktree.to_string(),
        submission: submission.id.clone(),
        round: submission.round,
        run: run.to_string(),
        verdict: submission.verdict,
        at: submission.at,
    }))?;
    Ok(true)
}

/// The verdicts in the space that the watcher hasn't made news of, the earliest first.
pub fn untold(space: &Space) -> Result<Vec<Decided>, Error> {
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

/// Records that the watcher is done with `decided`, so it's news once.
pub(crate) fn told(space: &Space, decided: &Decided, at: u64) -> Result<(), Error> {
    space.inbox().append(&Record::Told {
        worktree: decided.worktree.clone(),
        submission: decided.submission.clone(),
        at,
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

/// What `decided` is to its run now. An approval is of the work as its round froze it, so
/// one of a round that isn't the review's latest approves nothing: the worker has
/// delivered since. A request for changes is news whatever round it's on, because the
/// worker has the changes to make. A verdict whose submission the review's log doesn't
/// hold was taken out again when its worker couldn't be reached, so it's no news. The
/// next submission takes the same id, so the log's one has to be of the same moment and
/// give the same verdict.
pub(crate) fn announce(space: &Space, decided: &Decided) -> Result<Announced, Error> {
    let Decided {
        worktree,
        submission,
        round,
        run,
        ..
    } = decided;
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    let submitted = entries
        .iter()
        .any(|entry| matches!(entry, Entry::Submission(held) if held.id == *submission && held.at == decided.at && held.verdict == decided.verdict));
    if !submitted {
        return Ok(Announced::Nothing(format!(
            "review of {worktree}: submission {submission} isn't in the review's log, so it's no news of run `{run}`"
        )));
    }
    let rounds: Vec<Round> = space.review(worktree).read()?.records;
    let latest = rounds.last().map_or(*round, |last| last.n);
    Ok(match decided.verdict {
        Verdict::Approve if latest > *round => Announced::Nothing(format!(
            "review of {worktree}: submission {submission} approved round {round}, and round {latest} has opened since, so run `{run}` isn't approved"
        )),
        Verdict::Approve => Announced::News {
            kind: Kind::Approved,
            detail: format!(
                "the engineer approved round {round} of its review, in submission {submission}"
            ),
        },
        Verdict::RequestChanges => Announced::News {
            kind: Kind::ChangesRequested,
            detail: format!(
                "the engineer asked for changes on round {round} of its review, in submission {submission}"
            ),
        },
        Verdict::Comment => Announced::Nothing(format!(
            "review of {worktree}: submission {submission} gives no verdict, so it's no news of run `{run}`"
        )),
    })
}

#[cfg(test)]
mod tests;
