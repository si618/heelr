//! The engineer's verdict as news of a run. `heelr review submit` records an approval, a
//! request for changes, or a submission that sends the worker something, in the space's
//! `inbox.jsonl`. The space's watcher makes the run's news of it, tells the drover, and
//! records that it did. A comment decides nothing, so it's news only of the work it sends.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::error::Error;
use crate::findings::Entry;
use crate::handed::Reach;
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

/// Records the verdict of `submission` for the watcher, as news of `run`, and returns
/// whether it did. A verdict that `repeats` one the round already had, and a comment, are
/// recorded only when the submission sends the worker something.
pub(crate) fn keep(
    space: &Space,
    worktree: &str,
    submission: &Submission,
    run: &str,
    repeats: bool,
    reach: Option<Reach>,
) -> anyhow::Result<bool> {
    let decides = submission.verdict != Verdict::Comment && !repeats;
    if !decides && sent(submission).is_none() {
        return Ok(false);
    }
    space.inbox().append(&Record::Decided(Decided {
        worktree: worktree.to_string(),
        submission: submission.id.clone(),
        round: submission.round,
        run: run.to_string(),
        verdict: submission.verdict,
        at: submission.at,
        reach,
    }))?;
    Ok(true)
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
/// reach, as [`crate::handed::told`] does.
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

/// What `submission` sends its worker besides its verdict, as the news says it, such as
/// `comments C1 and C2, and a note on the round`. `None` when it sends nothing.
fn sent(submission: &Submission) -> Option<String> {
    let listed = |ids: &[String], one: &str, many: &str| match ids {
        [] => None,
        [id] => Some(format!("{one} {id}")),
        ids => Some(format!("{many} {}", joined(ids))),
    };
    let parts: Vec<String> = [
        listed(&submission.comments, "comment", "comments"),
        listed(&submission.marks, "a mark on", "marks on"),
        listed(&submission.follow_ups, "a follow-up on", "follow-ups on"),
        listed(
            &submission.agreed,
            "the change it agreed to on",
            "the changes it agreed to on",
        ),
        submission
            .body
            .as_ref()
            .map(|_| "a note on the round".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| joined(&parts))
}

/// `items` as a sentence lists them: `a`, `a and b`, or `a, b, and c`.
fn joined(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// What `decided` is to its run now, in the order the drover hears it: the verdict, then
/// the work it sent. An approval is of the work as its round froze it, so one of a round
/// that isn't the review's latest approves nothing: the worker has delivered since. A
/// request for changes is news whatever round it's on, because the worker has the changes
/// to make, and its news says what was sent. A comment, and a verdict the round already
/// had, decide nothing. A submission that sends the worker something besides a request for
/// changes is news that the run has work again, which the watcher makes only of a run that
/// waits on the engineer. A verdict whose submission the review's log doesn't hold was
/// taken out again when its worker couldn't be reached, so it's no news. The next
/// submission takes the same id, so the log's one has to be of the same moment and give
/// the same verdict.
pub(crate) fn announce(space: &Space, decided: &Decided) -> anyhow::Result<Vec<Announced>> {
    let Decided {
        worktree,
        submission,
        round,
        run,
        ..
    } = decided;
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    let submissions: Vec<&Submission> = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Submission(held) => Some(held),
            _ => None,
        })
        .collect();
    let Some(place) = submissions.iter().position(|held| {
        held.id == *submission && held.at == decided.at && held.verdict == decided.verdict
    }) else {
        return Ok(vec![Announced::Nothing(format!(
            "review of {worktree}: submission {submission} isn't in the review's log, so it's no news of run `{run}`"
        ))]);
    };
    let held = submissions[place];
    // The verdict that stood on the round before this one, as `heelr review submit` found it.
    let repeats = submissions[..place]
        .iter()
        .rfind(|earlier| earlier.round == *round && earlier.verdict != Verdict::Comment)
        .is_some_and(|earlier| earlier.verdict == decided.verdict);
    let sent = sent(held);
    let rounds: Vec<Round> = space.review(worktree).read()?.records;
    let latest = rounds.last().map_or(*round, |last| last.n);
    let verdict = match decided.verdict {
        Verdict::Approve | Verdict::RequestChanges if repeats => None,
        Verdict::Approve if latest > *round => Some(Announced::Nothing(format!(
            "review of {worktree}: submission {submission} approved round {round}, and round {latest} has opened since, so run `{run}` isn't approved"
        ))),
        Verdict::Approve => Some(Announced::News {
            kind: Kind::Approved,
            detail: format!(
                "the engineer approved round {round} of its review, in submission {submission}"
            ),
        }),
        Verdict::RequestChanges => {
            let mut detail = format!(
                "the engineer asked for changes on round {round} of its review, in submission {submission}"
            );
            if let Some(sent) = &sent {
                let _ = write!(detail, ", with {sent}");
            }
            return Ok(vec![Announced::News {
                kind: Kind::ChangesRequested,
                detail,
            }]);
        }
        Verdict::Comment => None,
    };
    let work = sent.map(|sent| Announced::News {
        kind: Kind::WorkSent,
        detail: format!(
            "the engineer sent its worker {sent}, in submission {submission} on round {round} of its review"
        ),
    });
    Ok(verdict.into_iter().chain(work).collect())
}

#[cfg(test)]
mod tests;
