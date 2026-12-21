//! Submitting a round: the engineer's verdict on it, with the comments that were pending
//! until now. `heelr review submit` records the verdict in the review's threads log, writes the
//! comments to a file in the space's state folder, and types one line into the terminal of
//! the run's worker that names `heelr review read --submission`, as a round's findings go
//! back. A worker that has stopped is started again first.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::comments::{Comment, place};
pub use crate::drover_label::DroverLabel;
use crate::drover_label::tell_drover;
use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::fixes::{self, Parcel, Reached, Sent};
use crate::follow_ups;
use crate::handed::Reach;
use crate::hc::{Detail, Hc, Role, live_terminals, task_not_sent};
use crate::marks::{self, Mark, On};
use crate::review::{self, Round};
use crate::reviewing;
use crate::state::{Moves, Space, write_whole};
use crate::subjects::Subject;
use crate::verdicts;
use crate::verifier::{fence, one_line};
use crate::waiting::{self, Waiting};

/// What the engineer decides about a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SubmitVerdict"))]
pub enum Verdict {
    /// The worker has changes to make before the round can pass.
    RequestChanges,
    /// The engineer says something, and decides nothing.
    Comment,
    /// The round passes as it is.
    Approve,
}

impl Verdict {
    /// The words the engineer gives for each.
    pub const NAMES: [&str; 3] = ["request-changes", "comment", "approve"];

    /// What the engineer did to the round, to go before `round <n>`.
    const fn did(self) -> &'static str {
        match self {
            Self::RequestChanges => "asked for changes on",
            Self::Comment => "commented on",
            Self::Approve => "approved",
        }
    }
}

impl FromStr for Verdict {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "request-changes" => Ok(Self::RequestChanges),
            "comment" => Ok(Self::Comment),
            "approve" => Ok(Self::Approve),
            other => Err(format!("`{other}` isn't one of {}", Self::NAMES.join(", "))),
        }
    }
}

/// A round as the engineer submitted it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Submission {
    /// `S1`, `S2`, and so on, counted across the review's rounds.
    pub id: String,
    /// The round the verdict is on.
    pub round: u32,
    pub at: u64,
    pub verdict: Verdict,
    /// What the engineer says about the round as a whole.
    pub body: Option<String>,
    /// The comments that went with it, by id: each one pending on this round or an
    /// earlier one, which no submission had sent.
    pub comments: Vec<String>,
    /// The comments and the findings whose thread the engineer marked with a thumb down
    /// or a question mark, which went to the worker with it, by id. A log written before
    /// a mark could go has none.
    #[serde(default)]
    pub marks: Vec<String>,
    /// The comments and the findings whose thread the engineer followed up on, by id: each
    /// one with a pending follow-up, which went to the worker with it. A log written before
    /// a thread could have a follow-up has none.
    #[serde(default)]
    pub follow_ups: Vec<String>,
    /// The comments and the findings with a change the worker had agreed to make and held
    /// for this submission, by id. A verdict that asks for changes has the worker make
    /// them, and any other lets them go.
    #[serde(default)]
    pub agreed: Vec<String>,
}

impl Submission {
    /// One line for a person: the id, the verdict, the comments, and the body with its
    /// lines joined.
    pub fn to_line(&self) -> String {
        let mut line = format!("{} {} round {}", self.id, self.verdict.did(), self.round);
        if !self.comments.is_empty() {
            let _ = write!(line, ", with {}", self.comments.join(", "));
        }
        if !self.marks.is_empty() {
            let joins = if self.comments.is_empty() {
                "with"
            } else {
                "and"
            };
            let _ = write!(line, ", {joins} your marks on {}", self.marks.join(", "));
        }
        if !self.follow_ups.is_empty() {
            let joins = if self.comments.is_empty() && self.marks.is_empty() {
                "with"
            } else {
                "and"
            };
            let _ = write!(
                line,
                ", {joins} your follow-ups on {}",
                self.follow_ups.join(", ")
            );
        }
        if !self.agreed.is_empty() {
            let (joins, count) = (
                if self.verdict == Verdict::RequestChanges {
                    "with"
                } else {
                    "without"
                },
                if self.agreed.len() == 1 {
                    "change"
                } else {
                    "changes"
                },
            );
            let _ = write!(
                line,
                ", {joins} the {count} its worker agreed to on {}",
                self.agreed.join(", ")
            );
        }
        if let Some(body) = &self.body {
            let _ = write!(line, ": {}", one_line(body));
        }
        line
    }
}

/// What the engineer submits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The round the verdict is on. `None` is the latest.
    pub round: Option<u32>,
    pub verdict: Verdict,
    pub body: Option<String>,
}

/// What `heelr review submit` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Submitted {
    pub schema: u32,
    pub worktree: String,
    #[serde(flatten)]
    pub submission: Submission,
    /// The file a worker reads. An approval that says nothing has none.
    pub path: Option<PathBuf>,
    /// The worker that was sent the file. `None` when there's no file, or no run was
    /// delivered in the worktree.
    pub sent: Option<Sent>,
    /// The worker the submission waits for, because it's blocked. `None` when the
    /// submission went, or had nobody to go to.
    pub waits: Option<Waits>,
    /// The submission that already gave this verdict on the round, such as `S1`, when one
    /// did. The verdict was news of the run then, so only what this one sends is news.
    pub repeats: Option<String>,
    /// Whether the space's drover was labelled with the verdict, so the watcher tells it at
    /// once. `None` when the submission recorded no verdict for the watcher.
    pub drover_label: Option<DroverLabel>,
}

/// A blocked worker that a submission waits for.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Waits {
    pub run: String,
    /// The worker's terminal.
    pub address: String,
    /// Whether the space has a watcher, which sends the submission once the worker isn't
    /// blocked.
    pub watched: bool,
}

impl Submitted {
    /// The result as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = format!("submitted {}", self.submission.to_line());
        if let Some(DroverLabel::Failed { reason }) = &self.drover_label {
            let _ = write!(
                text,
                "\nthe drover wasn't told at once, so the watcher tells it at its next heartbeat: {reason}"
            );
        }
        if let Some(first) = &self.repeats {
            let _ = write!(
                text,
                "\nsubmission {first} already {} round {}, so only what this one sends is news of its run",
                self.submission.verdict.did(),
                self.submission.round
            );
        }
        if let Some(waits) = &self.waits {
            let _ = write!(
                text,
                "\nrun `{}` is blocked in terminal {}, so it wasn't sent yet: {}",
                waits.run,
                waits.address,
                if waits.watched {
                    "the space's watcher sends it once the worker isn't blocked"
                } else {
                    "the space has no watcher to send it once the worker isn't blocked, and `heelr up` starts one"
                }
            );
            return text;
        }
        match (&self.sent, &self.path) {
            (Some(sent), _) => {
                let _ = write!(
                    text,
                    "\nsent to run `{}` in terminal {}{}",
                    sent.run,
                    sent.address,
                    started_again(sent.reached)
                );
                if !sent.line_sent {
                    text.push('\n');
                    text.push_str(&task_not_sent(&sent.address, sent.reason.as_deref()));
                }
            }
            (None, Some(_)) => {
                let _ = write!(
                    text,
                    "\nno run was delivered in {}, so no worker was sent it: `heelr review read --submission {}` prints it",
                    self.worktree, self.submission.id
                );
            }
            (None, None) => {}
        }
        text
    }
}

/// How a line says that Heelr started a stopped worker again.
pub(crate) fn started_again(reached: Reached) -> &'static str {
    match reached {
        Reached::Live => "",
        Reached::Resumed => ", which Heelr started again with the session it had",
        Reached::Fresh => ", which Heelr started again with a new session",
    }
}

/// The submissions in `entries`, the earliest first.
fn submissions_in(entries: &[Entry]) -> Vec<&Submission> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Submission(submission) => Some(submission),
            _ => None,
        })
        .collect()
}

/// The verdict that stands on round `n`: the submission in `entries` that last approved
/// it or asked for changes on it. One that only comments decides nothing.
fn standing(entries: &[Entry], n: u32) -> Option<&Submission> {
    submissions_in(entries)
        .into_iter()
        .rfind(|submission| submission.round == n && submission.verdict != Verdict::Comment)
}

/// The comments in `entries` pending on round `n` or an earlier one: the ones no
/// submission has sent.
pub(crate) fn pending(entries: &[Entry], n: u32) -> Vec<&Comment> {
    let submissions = submissions_in(entries);
    entries
        .iter()
        .filter_map(|entry| match entry {
            // A question went to the worker when the engineer asked it.
            Entry::Comment(comment) if comment.round <= n && !comment.asked => Some(comment),
            _ => None,
        })
        .filter(|comment| {
            !submissions
                .iter()
                .any(|submission| submission.comments.contains(&comment.id))
        })
        .collect()
}

/// An answer of the worker's that the engineer marked, as a submission sends it.
struct MarkedAnswer {
    comment: Comment,
    mark: Mark,
    /// What the worker proposed, and its note.
    answer: findings::Reply,
}

/// The marks in `to_send` that are on an answer to a comment, each with its comment and
/// that answer. A mark in a finding's thread goes with the thread.
fn marked(entries: &[Entry], to_send: &[marks::LatestMark]) -> Vec<MarkedAnswer> {
    to_send
        .iter()
        .filter_map(|mark| {
            let comment = entries.iter().find_map(|entry| match entry {
                Entry::Comment(comment) if comment.id == mark.on => Some(comment.clone()),
                _ => None,
            })?;
            let answer = entries.iter().rev().find_map(|entry| match entry {
                Entry::Reply(reply) if reply.on == mark.on => Some(reply.clone()),
                _ => None,
            })?;
            Some(MarkedAnswer {
                comment,
                mark: mark.mark,
                answer,
            })
        })
        .collect()
}

/// Submits a round of the review of the worktree `folder` is in, with the engineer's
/// verdict: the round `said` names, or the latest. Every comment pending on that round or an
/// earlier one goes with it, to the worker of the run last delivered in the worktree. A
/// worker that can't be reached leaves nothing submitted, so the comments stay pending. With
/// no run delivered there, the submission is recorded and nobody is sent it.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review, and
/// [`Error::NoRound`] when `said` names a round the review lacks. Returns [`Error::SubmitEmpty`] or
/// [`Error::SubmitRepeats`] when the submission says nothing new. It passes on failures to read or
/// write the state folder, list the space, or reach the worker.
///
/// # Panics
///
/// Panics when the review has no round. That can't happen, because `findings::review_of` refuses
/// such a review first.
pub fn submit(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    said: Said,
    at: u64,
) -> anyhow::Result<Submitted> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let round = match said.round {
        Some(n) => rounds.iter().find(|round| round.n == n).ok_or_else(|| {
            Error::NoRound {
                worktree: worktree.clone(),
                round: n,
            }
            .advise(advice::NO_ROUND)
        })?,
        None => rounds
            .last()
            .expect("`review_of` should refuse a review with no round"),
    };
    let body = said
        .body
        .map(|body| body.trim().to_string())
        .filter(|body| !body.is_empty());

    // What the worker was handed says whether a thumb up on a finding asks for a fix.
    let handed = reviewing::handed_back(space, &worktree, &rounds)?;

    // The id counts the submissions in the log, and the comments are the ones no
    // submission has sent, so both are read and the new line is written under one lock.
    // The submission is in the log before the worker is sent its line, so the worker never
    // reads an id the log doesn't hold, even when this process is stopped in between. A
    // line that can't go takes the submission out again. Nothing in here reads the threads
    // log again: that would wait on this lock for ever.
    let (submitted, kept, listed) = space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            let comments: Vec<Comment> = pending(entries, round.n).into_iter().cloned().collect();
            let marks_to_send = marks::to_send(entries, &handed);
            let marks = marked(entries, &marks_to_send);
            let follow_ups = follow_ups::to_send(entries);
            // A change the worker agreed to and holds is something to send: asking for
            // changes has the worker make it, and any other verdict lets it go.
            let agreed = findings::agreed(entries);
            let says_nothing = comments.is_empty()
                && marks_to_send.is_empty()
                && follow_ups.is_empty()
                && agreed.is_empty()
                && body.is_none();
            if says_nothing && said.verdict != Verdict::Approve {
                return Err(Error::SubmitEmpty.advise(
                    "add a comment with `heelr review comment`, or say what you want with `--body`. Only `--verdict approve` needs neither",
                ));
            }
            // A verdict the round already has decides nothing new. An approval that says
            // nothing more is refused, because Enter in a review pane gave it by mistake.
            // One that says something still goes to the worker, and is no second news.
            let repeats = standing(entries, round.n)
                .filter(|first| first.verdict == said.verdict)
                .map(|first| first.id.clone());
            if let (true, Some(first)) = (says_nothing, &repeats) {
                return Err(Error::SubmitRepeats {
                    round: round.n,
                    submission: first.clone(),
                }
                .advise("say something with `--body` to send the worker more, or give another verdict"));
            }
            let submission = Submission {
                id: format!("S{}", submissions_in(entries).len() + 1),
                round: round.n,
                at,
                verdict: said.verdict,
                body,
                comments: comments.iter().map(|comment| comment.id.clone()).collect(),
                marks: marks_to_send.into_iter().map(|mark| mark.on).collect(),
                follow_ups,
                agreed,
            };
            // A pending follow-up goes after every answer the worker gave before it was sent,
            // so each one moves to the end of the log, before the submission.
            let remove: Vec<usize> = submission
                .follow_ups
                .iter()
                .flat_map(|id| follow_ups::pending_places(entries, id))
                .collect();
            let mut append: Vec<Entry> = remove.iter().map(|at| entries[*at].clone()).collect();
            let mut entries: Vec<Entry> = entries
                .iter()
                .enumerate()
                .filter(|(at, _)| !remove.contains(at))
                .map(|(_, entry)| entry.clone())
                .collect();
            entries.extend(append.iter().cloned());
            append.push(Entry::Submission(submission.clone()));
            // Each thread is written from the log as it is now, with its pending follow-up.
            let threads: Vec<String> = entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Comment(comment) if submission.follow_ups.contains(&comment.id) => {
                        let comment = Subject::Comment(comment);
                        Some(follow_ups::exchange(
                            &entries, comment, round.n, "###", true,
                        ))
                    }
                    _ => None,
                })
                .collect();
            // A finding's thread says what its mark is on, so each finding with a mark or
            // a follow-up to send is written as its thread.
            let findings: Vec<String> = entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Finding(finding)
                        if submission.marks.contains(&finding.id)
                            || submission.follow_ups.contains(&finding.id) =>
                    {
                        let finding = Subject::Finding(finding);
                        Some(follow_ups::exchange(
                            &entries, finding, round.n, "###", true,
                        ))
                    }
                    _ => None,
                })
                .collect();
            // A thread shows the mark on its answer, so the mark isn't listed again.
            let marks: Vec<MarkedAnswer> = marks
                .into_iter()
                .filter(|marked| !submission.follow_ups.contains(&marked.comment.id))
                .collect();
            // A thread starts with its comment, so the comment isn't listed again.
            let comments: Vec<Comment> = comments
                .into_iter()
                .filter(|comment| !submission.follow_ups.contains(&comment.id))
                .collect();
            // A thread the engineer also followed up on is already written above.
            let agreed: Vec<String> = Subject::all(&entries)
                .into_iter()
                .filter(|subject| {
                    let id = subject.id().to_string();
                    submission.agreed.contains(&id) && !submission.follow_ups.contains(&id)
                })
                .map(|subject| follow_ups::exchange(&entries, subject, round.n, "###", true))
                .collect();
            let said = Contents {
                comments,
                marks,
                threads,
                findings,
                agreed,
            };
            Ok((Moves { remove, append }, (submission, said, repeats)))
        },
        |(submission, said, repeats)| {
            // An approval with nothing to say tells a worker nothing it can act on.
            let says_something = !said.is_empty() || submission.body.is_some();
            let path = says_something.then(|| space.submission(&worktree, &submission.id));
            let mut waits = None;
            // The drover, when the space is listed to reach the worker, so it isn't listed
            // again for the label.
            let mut listed = None;
            // A run that `heelr run done` ended takes nothing more, as a review started by
            // hand doesn't: the file is written, and no worker is sent it or started again.
            let run = match fixes::run_in(space, round)? {
                Some(run) if crate::run::done_at(space, &run)?.is_some() => None,
                run => run,
            };
            // The verdict is recorded before the worker is sent its line, so a record
            // that can't be written leaves nothing sent. The watcher makes no news of a
            // submission that a line that can't go takes out again. A verdict the round
            // already had was news when it was first given, and only what this one sends
            // is news now.
            // The space is listed first when the worker is sent a line, so the record says
            // where the worker was.
            let mut live = match (&path, &run) {
                (Some(_), Some(_)) => Some(live_terminals(hc, space_id)?),
                _ => None,
            };
            let reach = live
                .as_deref()
                .zip(run.as_deref())
                .map(|(live, run)| Reach::of(live, run));
            let kept = match &run {
                Some(run) => {
                    verdicts::keep(space, &worktree, &submission, run, repeats.is_some(), reach)?
                }
                None => false,
            };
            let sent = match (&path, run, live.take()) {
                (Some(path), Some(run), Some(live)) => {
                    let text = text(&worktree, round, &submission, &said);
                    let pointer = pointer(round, &submission);
                    listed = Some(drover_in(&live));
                    if let Some(worker) = waiting::blocked(&live, &run) {
                        // `hc` refuses to type into a blocked program, so the submission
                        // waits for the watcher.
                        write_whole(path, &text)?;
                        let kept = Waiting {
                            worktree: worktree.clone(),
                            root: round.root.clone(),
                            submission: submission.id.clone(),
                            round: round.n,
                            run: run.clone(),
                            pointer,
                            at,
                        };
                        waiting::keep(space, &kept).inspect_err(|_| {
                            let _ = fs::remove_file(path);
                        })?;
                        waits = Some(Waits {
                            run,
                            address: worker.address.clone(),
                            watched: live.iter().any(|terminal| terminal.has_role(&Role::Watch)),
                        });
                        None
                    } else {
                        let parcel = Parcel {
                            path,
                            text: &text,
                            pointer: &pointer,
                        };
                        // `send` finds the worker in the listing made above, so the space
                        // isn't listed a second time.
                        let sent =
                            fixes::send(hc, space, space_id, live, &worktree, round, run, &parcel)
                                .map_err(by_hand("heelr review submit"))?;
                        Some(sent)
                    }
                }
                (Some(path), _, _) => {
                    let text = text(&worktree, round, &submission, &said);
                    write_whole(path, &text)?;
                    None
                }
                (None, _, _) => None,
            };
            let submitted = Submitted {
                schema: review::SCHEMA,
                worktree: worktree.clone(),
                submission,
                path,
                sent,
                waits,
                repeats,
                drover_label: None,
            };
            Ok((submitted, kept, listed))
        },
    )?;
    // The label is set once the submission stands, outside the log's lock, because an
    // `hc` call can take a while when a machine can't be reached.
    let mut submitted = submitted;
    if kept {
        let value = verdict_value(&submitted.worktree, &submitted.submission);
        submitted.drover_label = Some(tell_drover(hc, space_id, listed, &value));
    }
    Ok(submitted)
}

/// The address of the drover among `live`, if one is.
fn drover_in(live: &[Detail]) -> Option<String> {
    live.iter()
        .find(|terminal| terminal.has_role(&Role::Drover))
        .map(|terminal| terminal.address.clone())
}

/// The value of the `heelr.verdict` label for `submission` in the review of `worktree`:
/// the review, the submission's id, and when it was made, such as `fix-anchors:S2:1765`.
/// Each verdict the watcher is told of has its own, so two in the same millisecond still
/// change the label.
fn verdict_value(worktree: &str, submission: &Submission) -> String {
    format!("{worktree}:{}:{}", submission.id, submission.at)
}

/// An error of [`fixes::send`] as the engineer who ran `command` reads it. The watcher
/// tries again at its next heartbeat, and a command runs once.
pub(crate) fn by_hand(command: &'static str) -> impl Fn(Error) -> anyhow::Error {
    move |error| match error {
        Error::WorkerLeft { run, address } => worker_shell(run, address, command),
        Error::WorkerStarting { run } => Error::SubmitEarly { run }
            .advise(format!("run `{command}` again once the worker reports")),
        other => other.into(),
    }
}

/// [`Error::WorkerShell`] for the worker of `run` in `address`, with the steps that start it
/// again for the engineer who ran `command`.
pub(crate) fn worker_shell(run: String, address: String, command: &str) -> anyhow::Error {
    let advice = format!(
        "end that terminal with `hc kill {address}`, then run `{command}` again, and Heelr starts the worker again"
    );
    Error::WorkerShell { run, address }.advise(advice)
}

/// The line the worker is sent.
fn pointer(round: &Round, submission: &Submission) -> String {
    let said = match submission.verdict {
        Verdict::RequestChanges => "reviewed round {n} of your work and asks for changes",
        Verdict::Comment => "reviewed round {n} of your work and left comments",
        Verdict::Approve => "approved round {n} of your work, and has something to say",
    };
    format!(
        "The engineer {said}. Run `heelr review read --submission {id}` in {root}, and follow it.",
        said = said.replace("{n}", &round.n.to_string()),
        id = submission.id,
        root = round.root.display()
    )
}

/// What a submission sends to the worker besides its verdict and its body.
struct Contents {
    /// The comments no submission had sent.
    comments: Vec<Comment>,
    /// The marked answers whose comment has no follow-up going with them.
    marks: Vec<MarkedAnswer>,
    /// The thread of each comment the engineer followed up on, as the worker reads it.
    threads: Vec<String>,
    /// The thread of each finding the engineer marked or followed up on.
    findings: Vec<String>,
    /// The thread of each change the worker agreed to make and held, which no other part
    /// holds.
    agreed: Vec<String>,
}

impl Contents {
    fn is_empty(&self) -> bool {
        self.comments.is_empty()
            && self.marks.is_empty()
            && self.threads.is_empty()
            && self.findings.is_empty()
            && self.agreed.is_empty()
    }
}

/// The file a worker reads: the verdict, what the engineer says, each comment with the
/// code it's about, each answer of the worker's that the engineer marked, each thread
/// the engineer followed up on, and each finding the engineer marked or followed up on.
fn text(worktree: &str, round: &Round, submission: &Submission, sent: &Contents) -> String {
    let Contents {
        comments,
        marks,
        threads,
        findings,
        agreed,
    } = sent;
    let n = round.n;
    let verdict = match submission.verdict {
        Verdict::RequestChanges => "asks for changes",
        Verdict::Comment => "has something to say, and gives no verdict",
        Verdict::Approve => "approves it",
    };
    let mut text = format!(
        "# The engineer's review: {worktree}, round {n}\n\n\
         The engineer read your work as round {n} froze it, and {verdict}. The work is in \
         {root}. A line number counts from 1 in the file as its round froze it, so the \
         code may have moved since.\n",
        root = round.root.display()
    );
    if let Some(body) = &submission.body {
        let _ = write!(text, "\n## What the engineer says\n\n{body}\n");
    }
    if !comments.is_empty() {
        text.push_str("\n## Comments\n");
    }
    for comment in comments {
        let _ = write!(
            text,
            "\n### {}: {}\n\n{}\n",
            comment.id,
            place(comment, n),
            comment.body
        );
        if let Some(code) = &comment.code {
            let fence = fence(code);
            let _ = write!(text, "\n{fence}\n{code}\n{fence}\n");
        }
    }
    if !marks.is_empty() {
        text.push_str("\n## Your answers the engineer marked\n");
    }
    for marked in marks {
        let MarkedAnswer {
            comment,
            mark,
            answer,
        } = marked;
        let _ = write!(
            text,
            "\n### {}: {} {}\n\nThe engineer said, on {}:\n\n{}\n\nYou proposed {}:\n\n{}\n",
            comment.id,
            mark.emoji(),
            mark.says(On::Answer),
            place(comment, n),
            comment.body,
            answer.proposes.name(),
            answer.note
        );
    }
    if !threads.is_empty() {
        text.push_str("\n## Your answers the engineer followed up on\n");
    }
    for thread in threads {
        let _ = write!(text, "\n{thread}");
    }
    if !findings.is_empty() {
        text.push_str("\n## Findings the engineer marked or followed up on\n");
    }
    for thread in findings {
        let _ = write!(text, "\n{thread}");
    }
    if !agreed.is_empty() {
        text.push_str("\n## Changes you said you'd make\n");
    }
    for thread in agreed {
        let _ = write!(text, "\n{thread}");
    }
    text.push_str("\n## What to do\n\n");
    // A comment has an id to answer. What the engineer says about the whole round has
    // none, so the worker answers that when it ends its turn.
    let how_to_answer = "by its id: `heelr review reply <id> --fixed --note \"<what you \
         changed>\"`, `--wontfix --note \"<why>\"` when you leave the code as it is, or \
         `--answered --note \"<the answer>\"` for a question. ";
    let mut answer = match (comments.is_empty(), marks.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("Answer each comment {how_to_answer}"),
        (comments_empty, false) => format!(
            "For each answer the engineer marked, read the comment, your answer, and the \
             code as it is now, and work out what the answer missed: 👎 says it doesn't \
             settle the comment, and ❓ that the engineer can't tell what it means. Then \
             answer {what} {how_to_answer}",
            what = if comments_empty {
                "it again"
            } else {
                "it again, and each comment,"
            }
        ),
    };
    if !threads.is_empty() {
        let how = if answer.is_empty() {
            how_to_answer
        } else {
            "on the thread's id, in the same way. "
        };
        let _ = write!(
            answer,
            "For each follow-up, read its thread in order, and answer what the engineer \
             said last, {how}"
        );
    }
    if !findings.is_empty() {
        // A thumb down on a finding the worker hasn't answered stops a fix, so the file
        // says so here as well as under the finding.
        answer.push_str(
            "For each finding here, read its thread in order. A 👍 on a finding you \
             haven't answered says the engineer agrees with it: fix it, and reply `heelr \
             review reply <id> --fixed --note \"<what you changed>\"`. A 👎 on a finding you \
             haven't answered says the engineer disputes it: don't fix it, leave the code \
             as it is for that finding, and reply `heelr review reply <id> --wontfix --note \
             \"<that the engineer disputed it>\"`. A ❓ there asks you to explain the \
             finding: change nothing for it, and reply `--answered --note \"<what the \
             finding means>\"`. A 👎 or a ❓ on an answer of yours says the answer doesn't \
             settle the finding, or that the engineer can't tell what it means: work out \
             what it missed, and answer again on the finding's id. Answer a follow-up on \
             its finding's id too. ",
        );
    }
    // The worker held each change until this submission, which says whether to make it.
    if !submission.agreed.is_empty() {
        let ids = submission.agreed.join(", ");
        if submission.verdict == Verdict::RequestChanges {
            let _ = write!(
                answer,
                "You said you'd change the code for {ids} once the engineer submitted the round, and now they have: make each of those changes, and reply on its id with `--fixed --note \"<what you changed>\"`. "
            );
        } else {
            let _ = write!(
                answer,
                "You said you'd change the code for {ids}, and the engineer didn't ask for changes: don't make them. "
            );
        }
    }
    let comments_empty = sent.is_empty();
    match submission.verdict {
        Verdict::RequestChanges => {
            let _ = writeln!(
                text,
                "Make each change the engineer asks for. {answer}Then run `heelr run deliver \
                 \"<one line on what you changed>\"` again in the folder you worked in, and the \
                 next round reads what changed since this one. If you think a change is wrong, \
                 leave the code as it is and say why{how}.",
                how = if comments_empty {
                    " when you end your turn. Answer a question the same way"
                } else {
                    " with `--wontfix`"
                }
            );
        }
        Verdict::Comment | Verdict::Approve => {
            let _ = writeln!(
                text,
                "Change the code only where the engineer asks you to. {answer}If you change \
                 anything, run `heelr run deliver \"<one line on what you changed>\"` again in \
                 the folder you worked in, and the next round reads what changed since this \
                 one. If you change nothing, {nothing}don't deliver again.",
                nothing = if comments_empty {
                    "answer what the engineer asks when you end your turn, and "
                } else {
                    ""
                }
            );
        }
    }
    text
}

/// The submissions that say something of round `n` of the review of `worktree`, the
/// earliest first: each one whose verdict is on the round, and each later one that sent
/// a comment made on it, or a mark or a follow-up on one of its comments or findings.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads log can't be read.
pub fn of_round(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Submission>> {
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    let made_on_round = |id: &String| {
        Subject::all(&entries)
            .into_iter()
            .any(|subject| subject.id() == id && subject.round() == n)
    };
    Ok(submissions_in(&entries)
        .into_iter()
        .filter(|submission| {
            let sent = [
                &submission.comments,
                &submission.marks,
                &submission.follow_ups,
            ];
            submission.round == n || sent.into_iter().flatten().any(made_on_round)
        })
        .cloned()
        .collect())
}

/// The comments pending on a round before round `n` of the review of `worktree`, which no
/// submission has sent, the earliest first. A submission of round `n` sends them with
/// the round's own.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads log can't be read.
pub fn pending_before(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Comment>> {
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    Ok(pending(&entries, n)
        .into_iter()
        .filter(|comment| comment.round < n)
        .cloned()
        .collect())
}

/// What `heelr review read --submission` prints: a round as the engineer submitted it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Read {
    pub schema: u32,
    pub worktree: String,
    pub submission: String,
    /// The round the verdict is on.
    pub round: u32,
    /// The file Heelr wrote it to.
    pub path: PathBuf,
    /// The comments it sent, by id, for the worker to answer.
    pub comments: Vec<String>,
    /// The comments and the findings whose thread the engineer marked, by id, for the
    /// worker to answer.
    pub marks: Vec<String>,
    /// The comments and the findings the engineer followed up on, by id, for the worker to
    /// answer.
    pub follow_ups: Vec<String>,
    pub text: String,
}

impl Read {
    /// The submission as the worker reads it.
    pub fn to_text(&self) -> String {
        self.text.trim_end().to_string()
    }
}

/// The submission with the id `id` of the review of the worktree `folder` is in, as its
/// worker reads it. The id must be one the review's log holds, so it names no other file.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review, and
/// [`Error::NoSubmission`] when the review has no submission `id`. Returns [`Error::State`] when
/// the log or the submission's file can't be read.
pub fn read(space: &Space, folder: &Path, id: &str) -> anyhow::Result<Read> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let none = || {
        Error::NoSubmission {
            id: id.to_string(),
            worktree: worktree.clone(),
        }
        .advise("`heelr review show` lists each submission")
    };
    let entries: Vec<Entry> = space.threads(&worktree).read()?.records;
    let submission = submissions_in(&entries)
        .into_iter()
        .find(|submission| submission.id == id)
        .ok_or_else(none)?;
    let path = space.submission(&worktree, &submission.id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(none()),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(Read {
        schema: review::SCHEMA,
        round: submission.round,
        submission: submission.id.clone(),
        comments: submission.comments.clone(),
        marks: submission.marks.clone(),
        follow_ups: submission.follow_ups.clone(),
        worktree,
        path,
        text,
    })
}

#[cfg(test)]
mod tests;
