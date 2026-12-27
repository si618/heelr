//! Finishing a review: `heelr review send` sends the run's worker what the engineer decided
//! and asks for fixes, and `heelr review approve` approves the round. Each records a
//! submission in the review's threads log, writes what the worker reads to a file in the
//! space's state folder, and types one line into the worker's terminal that names
//! `heelr review read --submission`. A worker that has stopped is started again first.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clock::Clock;
use crate::comments::Comment;
pub use crate::drover_label::DroverLabel;
use crate::drover_label::tell_drover;
use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::finish;
use crate::fixes::{self, Parcel, Reached, Sent};
use crate::hc::{Detail, Hc, Role, live_terminals, task_not_sent};
use crate::reach::Reach;
pub use crate::record::{Finish, Submission};
use crate::review::{self, Round};
use crate::reviewing;
use crate::state::{Space, write_whole};
use crate::text::QUOTING;
use crate::threads::{self, Thread};
use crate::verdicts;
use crate::waiting::{self, Waiting};

/// How the engineer finishes a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Sends it back with fixes to make.
    Send,
    /// Approves it, unless its worker still has a change to make.
    Approve,
    /// Approves it whatever its worker still has to do.
    ApproveAnyway,
}

/// What `heelr review send` or `heelr review approve` did.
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
    /// Whether the space's drover was labelled with the submission, so the watcher tells it at
    /// once. `None` when there was nothing to tell the watcher.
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
        let mut text = format!("submission {}", self.submission.to_line());
        if let Some(DroverLabel::Failed { reason }) = &self.drover_label {
            let _ = write!(
                text,
                "\nthe drover wasn't told at once, so the watcher tells it at its next heartbeat: {reason}"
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
                    "\nno run is open in {}, so no worker was sent it: `heelr review read --submission {}` prints it",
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

/// Finishes the latest round of the review of the worktree `folder` is in: approves it, or
/// sends it back with fixes to make. Every decision and comment that waits goes with it, to
/// the worker of the run last delivered in the worktree. `seen` is the stamp of the finish
/// list the engineer read, so a list that changed since is refused. A worker that can't be
/// reached leaves nothing submitted. With no run open there, the submission is recorded and
/// written, and nobody is sent it.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review,
/// [`Error::ListChanged`] when `seen` isn't the list's stamp, and [`Error::NotThatFinish`] when the
/// list's button does something else. Returns [`Error::StillOwed`] for a [`Verdict::Approve`] while
/// the worker has a change to make. It passes on failures to read or write the state folder,
/// list the space, or reach the worker.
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
    verdict: Verdict,
    seen: &str,
    clock: impl Clock,
) -> anyhow::Result<Submitted> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let round = rounds
        .last()
        .expect("`review_of` should refuse a review with no round");
    let approves = verdict != Verdict::Send;
    let handed = reviewing::handed_back(space, &worktree, &rounds)?;
    let command = if approves {
        "heelr review approve"
    } else {
        "heelr review send"
    };

    // The list is made again and the submission is written under one lock, so nothing lands
    // between the two. The submission is in the log before the worker is sent its line, so
    // the worker never reads an id the log doesn't hold, and a line that can't go takes the
    // submission out again. Nothing in here reads the threads log again: that would wait on
    // this lock for ever.
    let (mut submitted, kept, listed) = space.threads(&worktree).append_then(
        |entries: Vec<Entry>| {
            let threads = threads::all(&entries, &handed);
            // The stamp leaves the warnings out, so who still reads isn't read here.
            let approved = finish::approved(&entries, round.n);
            let list = finish::list(round.change(), &threads, round.n, approved, &[]);
            if list.stamp != seen {
                return Err(Error::ListChanged.advise(advice::FINISH_LIST));
            }
            if list.button.as_ref().map(|button| button.approves) != Some(approves) {
                return Err(Error::NotThatFinish {
                    fits: list.button.map(|button| button.label),
                    outcome: list.outcome,
                }
                .advise(advice::FINISH_LIST));
            }
            if verdict == Verdict::Approve
                && let Some(owed) =
                    reviewing::owed(space, &worktree, &rounds, entries.clone(), &threads)?
            {
                return Err(Error::StillOwed { owed }.advise(advice::ANYWAY));
            }
            let sends: Vec<Thread> = threads
                .into_iter()
                .filter(|thread| thread.sends_fix().is_some())
                .collect();
            let ids = |of: fn(&&Thread) -> bool| {
                sends.iter().filter(of).map(|it| it.id.clone()).collect()
            };
            // An approval with nothing to say tells a worker nothing it can act on. With no open
            // run, the file is written, and no worker is sent it or started again.
            let run = fixes::open_run(space, round)?;
            let live = match &run {
                Some(_) if !sends.is_empty() => Some(live_terminals(hc, space_id)?),
                _ => None,
            };
            // Asked once the worker is found, because a delivery that began before the line goes
            // can't hold what it asks for.
            let at = clock.now();
            let submission = Submission {
                id: format!("S{}", findings::submissions_in(&entries).len() + 1),
                round: round.n,
                at,
                finish: if approves {
                    Finish::Approve
                } else {
                    Finish::Send
                },
                comments: ids(|it| it.decision.is_none()),
                decisions: ids(|it| it.decision.is_some()),
                body: None,
                marks: Vec::new(),
                follow_ups: Vec::new(),
                agreed: Vec::new(),
            };
            let entry = Entry::Submission(submission.clone());
            Ok((entry, (submission, sends, run, live)))
        },
        |(submission, sends, run, mut live)| {
            let path = (!sends.is_empty()).then(|| space.submission(&worktree, &submission.id));
            let mut waits = None;
            // The drover, when the space is listed to reach the worker, so it isn't listed
            // again for the label.
            let mut listed = None;
            // The submission is recorded for the watcher before the worker is sent its line,
            // so a record that can't be written leaves nothing sent.
            let reach = live
                .as_deref()
                .zip(run.as_deref())
                .map(|(live, run)| Reach::of(live, run));
            let kept = match &run {
                Some(run) => {
                    verdicts::keep(space, &worktree, &submission, run, reach)?;
                    true
                }
                None => false,
            };
            let sent = match (&path, run, live.take()) {
                (Some(path), Some(run), Some(live)) => {
                    let text = text(&worktree, round, &submission, &sends);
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
                            at: submission.at,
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
                                .map_err(by_hand(command))?;
                        Some(sent)
                    }
                }
                (Some(path), _, _) => {
                    write_whole(path, &text(&worktree, round, &submission, &sends))?;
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
                drover_label: None,
            };
            Ok((submitted, kept, listed))
        },
    )?;
    // The label is set once the submission stands, outside the log's lock, because an
    // `hc` call can take a while when a machine can't be reached.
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
/// Each submission the watcher is told of has its own, so two in the same millisecond still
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
    let said = match submission.finish {
        Finish::Send | Finish::Comment => "reviewed round {n} of your work and asks for fixes",
        Finish::Approve => "approved round {n} of your work, and says what to leave as it is",
    };
    format!(
        "The engineer {said}. Run `heelr review read --submission {id}` in {root}, and follow it.",
        said = said.replace("{n}", &round.n.to_string()),
        id = submission.id,
        root = round.root.display()
    )
}

/// The file a worker reads: the thread of each fix the engineer asks for, then each thing
/// they leave as it is, then what to do.
fn text(worktree: &str, round: &Round, submission: &Submission, sends: &[Thread]) -> String {
    let n = round.n;
    let (fixes, leaves): (Vec<&Thread>, Vec<&Thread>) = sends
        .iter()
        .partition(|thread| thread.sends_fix() == Some(true));
    let verdict = match submission.finish {
        Finish::Send | Finish::Comment => "asks for fixes",
        Finish::Approve => "approves it",
    };
    let mut text = format!(
        "# The engineer's review: {worktree}, round {n}\n\n\
         The engineer read your work as round {n} froze it, and {verdict}. The work is in \
         {root}. A line number counts from 1 in the file as its round froze it, so the \
         code may have moved since.\n",
        root = round.root.display()
    );
    for (heading, threads) in [("Fix", &fixes), ("Leave as it is", &leaves)] {
        if threads.is_empty() {
            continue;
        }
        let _ = write!(text, "\n## {heading}\n");
        for thread in threads {
            let _ = write!(text, "\n{}", thread.exchange(n, "###", |_| true));
            let kind = thread.comment.as_ref().and_then(|it| it.kind.as_ref());
            if let Some(kind) = kind.filter(|_| thread.decision.is_none()) {
                let _ = write!(text, "\nDon't raise this kind again: {kind}\n");
            }
        }
    }
    text.push_str("\n## What to do\n\n");
    if !fixes.is_empty() {
        let _ = writeln!(
            text,
            "- **Fix each thread under Fix.** Read it in order. Make the change its latest \
             suggestion gives, yours or a reviewer's, with what the engineer adds. Reply on its \
             id: `heelr review reply <id> --fixed --note '<what you changed>'`. If you think a \
             change is wrong, leave the code as it is and reply `--wontfix --note '<why>'`, and \
             the engineer decides. {QUOTING}",
        );
    }
    if !leaves.is_empty() {
        text.push_str(
            "- **Change nothing for a thread under Leave as it is,** and don't reply to it. Undo \
             nothing you've already changed for it. When it names a kind, don't change or \
             suggest anything of that kind for the rest of this run.\n",
        );
    }
    text.push_str(if fixes.is_empty() {
        "- **Don't deliver again.** End your turn.\n"
    } else {
        "- **Deliver again** once you've replied to each fix: run `heelr run deliver '<one line \
         on what you changed>'` in the folder you worked in. The next round reads what changed \
         since this one.\n"
    });
    text
}

/// The submissions that say something of round `n`, the
/// earliest first: each one on the round, and each later one that sent something in one of
/// its threads.
pub(crate) fn of_round(entries: &[Entry], threads: &[Thread], n: u32) -> Vec<Submission> {
    let made_on_round = |id: &String| {
        threads
            .iter()
            .any(|thread| thread.round == n && thread.ids.contains(id))
    };
    findings::submissions_in(entries)
        .into_iter()
        .filter(|sent| {
            let ids = [
                &sent.comments,
                &sent.decisions,
                &sent.marks,
                &sent.follow_ups,
            ];
            sent.round == n || ids.into_iter().flatten().any(made_on_round)
        })
        .cloned()
        .collect()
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
    /// The threads that ask for a fix, by id, for the worker to answer.
    pub fixes: Vec<String>,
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
    let submission = findings::submissions_in(&entries)
        .into_iter()
        .find(|submission| submission.id == id)
        .ok_or_else(none)?;
    let path = space.submission(&worktree, &submission.id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(none()),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    // The log as it stood then, because the engineer might have decided a thread again since.
    #[expect(
        clippy::indexing_slicing,
        reason = "`at` is the position of an entry in `entries`"
    )]
    let then = entries
        .iter()
        .position(|entry| matches!(entry, Entry::Submission(sent) if sent.id == id))
        .map_or(&entries[..], |at| &entries[..=at]);
    let fixes = threads::all(then, &BTreeSet::new())
        .into_iter()
        .filter(|thread| {
            let decided = |made: &threads::Made| {
                made.sent.as_ref() == Some(&submission.id) && made.made.action.is_fix()
            };
            let said = |comment: &Comment| {
                submission.comments.contains(&comment.id) && comment.action.is_fix()
            };
            thread.decision.as_ref().is_some_and(decided)
                || thread.comment.as_ref().is_some_and(said)
        })
        .map(|thread| thread.id)
        .collect();
    Ok(Read {
        schema: review::SCHEMA,
        round: submission.round,
        submission: submission.id.clone(),
        fixes,
        worktree,
        path,
        text,
    })
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
