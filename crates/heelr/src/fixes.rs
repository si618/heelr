//! Handing a round's confirmed findings back to the worker whose run the round reviewed.
//! Heelr writes them to a file in the space's state folder, and types one line into the
//! worker's terminal that names `heelr review read`, so a long round is never pasted. A
//! worker that has stopped is started again first.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::error::{Error, advice};
use crate::findings::{Judged, Severity, Verdict};
use crate::git;
use crate::hc::{Detail, Hc, RUN_LABEL, Role, live_terminals, require_template};
use crate::review::{self, Round};
use crate::run::{self, Progress};
use crate::session::{self, Session};
use crate::state::{Space, write_whole};
use crate::text::{QUOTING, fence, one_line, under_label};
use crate::threads::Thread;

/// The least serious confirmed finding that a worker must fix. `review.must_fix` sets it
/// once the settings are read.
pub const MUST_FIX: Severity = Severity::Should;

/// The threads of a round that its run's worker must fix: the confirmed ones at or above
/// [`MUST_FIX`].
pub(crate) fn to_fix(threads: &[Judged]) -> Vec<&Judged> {
    threads
        .iter()
        .filter(|thread| {
            thread.verdict == Verdict::Confirmed && thread.finding.severity >= MUST_FIX
        })
        .collect()
}

/// Findings that went back to a run's worker.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HandedBack {
    pub run: String,
    /// The worker's terminal.
    pub address: String,
    /// The findings, by id.
    pub findings: Vec<String>,
    pub reached: Reached,
    /// Whether the line that names the findings reached the worker. When it didn't, the
    /// worker Heelr started is still running, and its screen says what it's waiting for.
    pub line_sent: bool,
    pub reason: Option<String>,
    /// The worker's turn before the line was typed: 0 for a worker Heelr started again.
    pub turn: u64,
}

/// How the findings reached the worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Reached {
    /// The worker's agent was running.
    Live,
    /// The worker had stopped, and Heelr started it again with the session it had.
    Resumed,
    /// The worker had stopped, and Heelr started it again with a new session, because it
    /// recorded none or its agent couldn't resume the one it had.
    Fresh,
}

/// The ids of the findings that the file of round `n` of the review of `worktree` holds:
/// the ones that went back to a worker, or were kept for the engineer. It's empty when
/// the round has no file.
pub(crate) fn written(space: &Space, worktree: &str, n: u32) -> anyhow::Result<BTreeSet<String>> {
    let path = space.fixes(worktree, n);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(ids_in(&text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(source) => Err(Error::State { path, source }.into()),
    }
}

/// The id in each finding's heading in `text`, which [`text`] wrote. A line of a finding's
/// code is never a heading, whatever it says: the code's fence is longer than any run of
/// backticks in it, so only the same fence closes it.
fn ids_in(text: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        match fence {
            Some(open) if line == open => fence = None,
            Some(_) => {}
            None if line.starts_with("```") => fence = Some(line),
            None => {
                if let Some((id, _)) = line
                    .strip_prefix("### ")
                    .and_then(|heading| heading.split_once(": "))
                {
                    ids.insert(id.to_string());
                }
            }
        }
    }
    ids
}

/// Hands `fixes`, threads of `round`, back to the worker of the run last delivered in the
/// round's worktree. Heelr writes them to a file first, and the file says they went back,
/// so a line that isn't sent leaves none. `written` holds the ids the round's file already
/// has: the worker's line then names only the others, and a line that isn't sent leaves
/// the file as it was. `others` are the findings still open that it doesn't ask for, which the
/// file lists. [`send`] says how they reach the worker. With no run delivered in
/// the worktree, the review was started by hand: nothing goes back, and the findings wait
/// for the engineer. Nothing goes back to a run that `heelr run done` ended either, so a
/// review still going when the run ended doesn't start its worker again.
#[expect(
    clippy::too_many_arguments,
    reason = "each caller has every part already, and a struct would only regroup them"
)]
pub(crate) fn hand_back(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    worktree: &str,
    round: &Round,
    fixes: &[&Judged],
    others: &[Thread],
    written: &BTreeSet<String>,
    clock: &impl Clock,
) -> Result<Option<HandedBack>, Error> {
    let Some(run) = run_in(space, round)? else {
        return Ok(None);
    };
    if run::done_at(space, &run)?.is_some() {
        return Ok(None);
    }
    let new: Vec<&Judged> = fixes
        .iter()
        .copied()
        .filter(|thread| !thread.is_in(written))
        .collect();
    let findings: Vec<String> = new.iter().map(|thread| thread.finding.id.clone()).collect();
    let pointer = if written.is_empty() {
        format!(
            "Round {n} of the review of your work confirmed {count} for you to fix. Run `heelr review read --round {n}` in {root}, and follow it.",
            n = round.n,
            count = counted(new.len()),
            root = round.root.display()
        )
    } else {
        format!(
            "Round {n} of the review of your work has since confirmed {ids} for you to fix as well. Run `heelr review read --round {n}` in {root}, and follow it for {ids}.",
            n = round.n,
            ids = findings.join(", "),
            root = round.root.display()
        )
    };
    let path = space.fixes(worktree, round.n);
    let text = text(worktree, round, fixes, others);
    let parcel = Parcel {
        path: &path,
        text: &text,
        pointer: &pointer,
    };
    let live = live_terminals(hc, space_id)?;
    // Written before the line goes, so a watcher that ends in between leaves the record. The clock
    // is asked here because a delivery that began earlier can't hold the fix.
    let handed = Undo::of(space.handed(worktree, round.n));
    let mut went = handed.before.clone().unwrap_or_default();
    let at = clock.now();
    for id in &findings {
        let _ = write!(went, "\n{id} {at}");
    }
    write_whole(&handed.path, &went)?;
    let sent = send(hc, space, space_id, live, worktree, round, run, &parcel)
        .inspect_err(|_| handed.undo())?;
    Ok(Some(HandedBack {
        run: sent.run,
        address: sent.address,
        findings,
        reached: sent.reached,
        line_sent: sent.line_sent,
        reason: sent.reason,
        turn: sent.turn,
    }))
}

/// A file that was written before a line went, and what it held until then.
pub(crate) struct Undo {
    pub path: PathBuf,
    pub before: Option<String>,
}

impl Undo {
    /// What `path` holds now, for a caller that writes it next.
    pub(crate) fn of(path: PathBuf) -> Self {
        let before = fs::read_to_string(&path).ok();
        Self { path, before }
    }

    /// Puts back what the file held, or removes the file when there was none.
    pub(crate) fn undo(&self) {
        let _ = match &self.before {
            Some(before) => write_whole(&self.path, before).is_ok(),
            None => fs::remove_file(&self.path).is_ok(),
        };
    }
}

/// What a worker is sent: a file in the space's state folder, and the one line that names
/// the command that prints it.
pub(crate) struct Parcel<'a> {
    pub path: &'a Path,
    pub text: &'a str,
    pub pointer: &'a str,
}

/// Why a parcel's line didn't reach a live worker that `hc` typed it into: its agent didn't
/// start a turn on it.
pub(crate) const NOT_STARTED: &str =
    "its agent didn't start a turn on the line, which might wait in its prompt";

/// A parcel that went to a run's worker. The watcher records it in `inbox.jsonl` when it
/// sends a submission that waited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Sent {
    pub run: String,
    /// The worker's terminal.
    pub address: String,
    pub reached: Reached,
    /// Whether the parcel's line reached the worker. When it didn't, the worker Heelr
    /// started is still running, and its screen says what it's waiting for.
    pub line_sent: bool,
    pub reason: Option<String>,
    /// The worker's turn before the line was typed: 0 for a worker Heelr started again.
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub turn: u64,
}

/// Sends `parcel` to the worker of `run`, which was delivered in the worktree that `round`
/// froze. `live` is the space's live terminals, as [`live_terminals`] lists them: a caller
/// that just listed them passes that listing, because each listing costs about 50 ms of
/// `hc ls`. Heelr writes the parcel's file first, and a line that isn't sent leaves the
/// file as it was, or leaves none. A worker that has stopped is started again: its terminal
/// has ended, or its agent has ended and left a shell.
#[expect(
    clippy::too_many_arguments,
    reason = "each caller has every part already, and a struct would only regroup them"
)]
pub(crate) fn send(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    live: Vec<Detail>,
    worktree: &str,
    round: &Round,
    run: String,
    parcel: &Parcel,
) -> Result<Sent, Error> {
    let worker = live
        .into_iter()
        .find(|terminal| terminal.has_role(&Role::Worker) && terminal.has_label(RUN_LABEL, &run));
    // An agent that hasn't reported yet in a terminal with no turn is still starting.
    if worker
        .as_ref()
        .is_some_and(|worker| worker.status.is_none() && worker.turn == 0)
    {
        return Err(Error::WorkerStarting { run });
    }

    let (path, pointer) = (parcel.path, parcel.pointer);
    // A line that isn't sent leaves the file saying what went back before, or leaves none.
    let before = Undo::of(path.to_path_buf());
    let removing = |_: &Error| before.undo();
    let left = space.left(worktree, round.n);
    match worker {
        Some(worker) if worker.status.is_some() => {
            let _ = fs::remove_file(&left);
            write_whole(path, parcel.text)?;
            let typed = hc.send(&worker.address, pointer).inspect_err(removing)?;
            // The line was typed, and might wait in the agent's prompt, so the file stays
            // for it. Typing it again would put it there twice.
            let not_started = typed.not_started();
            Ok(Sent {
                run,
                address: worker.address,
                reached: Reached::Live,
                line_sent: !not_started,
                reason: not_started.then(|| NOT_STARTED.to_string()),
                turn: worker.turn,
            })
        }
        stopped => {
            // Nothing ends before Heelr knows it can start the worker again.
            require_template(hc, run::template_of(space))?;
            // A shell is what a stopped agent left, and an agent that's still there
            // reports again. Heelr ends the shell's terminal only when it finds the same
            // shell a second time, a heartbeat on. The terminal still carries the run's
            // labels, so it ends before another terminal takes them.
            if let Some(shell) = &stopped {
                let seen = fs::read_to_string(&left).is_ok_and(|seen| seen == shell.address);
                if !seen {
                    write_whole(&left, &shell.address)?;
                    return Err(Error::WorkerLeft {
                        run,
                        address: shell.address.clone(),
                    });
                }
            }
            write_whole(path, parcel.text)?;
            if let Some(shell) = &stopped {
                hc.kill(&shell.address).inspect_err(removing)?;
            }
            let _ = fs::remove_file(&left);
            let again =
                restart(hc, space, space_id, &run, pointer, &round.root).inspect_err(removing)?;
            Ok(Sent {
                run,
                address: again.address,
                reached: again.reached,
                line_sent: again.line_sent,
                reason: again.reason,
                turn: 0,
            })
        }
    }
}

/// Writes `fixes`, threads of `round`, to the file `heelr review read` prints, and sends
/// nobody a line. It's for a round whose findings wait for the engineer. It returns the run
/// last delivered in the round's worktree, and writes nothing for a round started by hand.
pub(crate) fn keep(
    space: &Space,
    worktree: &str,
    round: &Round,
    fixes: &[&Judged],
) -> anyhow::Result<Option<String>> {
    let Some(run) = run_in(space, round)? else {
        return Ok(None);
    };
    write_whole(
        &space.fixes(worktree, round.n),
        &text(worktree, round, fixes, &[]),
    )?;
    Ok(Some(run))
}

/// A worker that Heelr started again.
struct Restarted {
    address: String,
    reached: Reached,
    line_sent: bool,
    reason: Option<String>,
}

/// Starts the worker of `run` again in a new terminal with the run's labels, and gives it
/// `pointer` as its task. It resumes the session the worker recorded, in the folder that
/// worker started in. A worker that recorded none, whose folder is gone, or whose agent
/// ends instead of resuming, gets a new session on the same agent and model, and is told to
/// read the run's brief first. `root` is where that one starts when the recorded folder can't
/// be used.
fn restart(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    run: &str,
    pointer: &str,
    root: &Path,
) -> Result<Restarted, Error> {
    // An agent finds its session only from the folder it began in.
    let last = session::last_session(space, run)?;
    // `heelr start` records a session before its agent runs, so a worker that has none never
    // got as far as a model.
    let runs = last.as_ref().map(Session::runs).unwrap_or_default();
    let session = last.filter(|session| session.folder.is_dir());
    if let Some(session) = &session {
        let launch = run::launch(
            space,
            space_id,
            run,
            pointer.to_string(),
            Some(session),
            &runs,
            Some(session.folder.clone()),
        );
        let (address, line_sent, reason) = hc.start(&launch)?.into_parts();
        // An agent that can't resume the session ends at once, and its terminal with it.
        // A terminal `hc` no longer knows has ended too. One that's still live might be
        // slow to resume, or wait on its screen, so it's kept.
        let ended = !line_sent
            && hc
                .terminal(&address)
                .map_or(true, |detail| detail.is_finished());
        if !ended {
            return Ok(Restarted {
                address,
                reached: Reached::Resumed,
                line_sent,
                reason,
            });
        }
    }

    let task = format!(
        "Your run is `{run}`. Its worker stopped before the run's review ended, and you take the run over: read its brief at {} for what it asked. {pointer}",
        space.brief(run).display()
    );
    let cwd = session.map_or_else(|| root.to_path_buf(), |session| session.folder);
    let launch = run::launch(space, space_id, run, task, None, &runs, Some(cwd));
    let (address, line_sent, reason) = hc.start(&launch)?.into_parts();
    Ok(Restarted {
        address,
        reached: Reached::Fresh,
        line_sent,
        reason,
    })
}

fn counted(findings: usize) -> String {
    if findings == 1 {
        "1 finding".to_string()
    } else {
        format!("{findings} findings")
    }
}

/// The run last delivered in the worktree that `round` froze. A round that opened before
/// any run was delivered there was started by hand, and reviews no run's work, so it has
/// none.
pub(crate) fn run_in(space: &Space, round: &Round) -> Result<Option<String>, Error> {
    let delivered = delivered_in(space, &round.root)?;
    let reviewed = delivered.iter().any(|progress| progress.at <= round.at);
    Ok(delivered
        .into_iter()
        .next()
        .filter(|_| reviewed)
        .map(|progress| progress.run))
}

/// [`run_in`], unless `heelr run done` ended the run, which then takes nothing more.
pub(crate) fn open_run(space: &Space, round: &Round) -> Result<Option<String>, Error> {
    match run_in(space, round)? {
        Some(run) if run::done_at(space, &run)?.is_some() => Ok(None),
        run => Ok(run),
    }
}

/// The delivery whose work `round` froze: the last one in its worktree by the time it
/// opened. A run delivered there since then isn't in the round.
pub(crate) fn delivery_of(space: &Space, round: &Round) -> Result<Option<Progress>, Error> {
    Ok(delivered_in(space, &round.root)?
        .into_iter()
        .find(|progress| progress.at <= round.at))
}

/// When each finding that round `n` of the review of `worktree` handed back went to the worker, by
/// id. None did in a round kept for the engineer. docs/review.md: "The watcher's part as built".
pub(crate) fn handed_at(
    space: &Space,
    worktree: &str,
    n: u32,
) -> anyhow::Result<BTreeMap<String, u64>> {
    let Ok(handed) = fs::read_to_string(space.handed(worktree, n)) else {
        return Ok(BTreeMap::new());
    };
    let mut went = BTreeMap::new();
    for line in handed.lines() {
        if let Some((id, at)) = line.split_once(' ') {
            went.insert(id.to_string(), at.parse()?);
        } else if let Ok(at) = line.parse() {
            // One time with no id is when the last delivery before all of them was made.
            let written = written(space, worktree, n)?.into_iter();
            went.extend(written.map(|id| (id, at)));
        }
    }
    Ok(went)
}

/// The top folder of the worktree `run` was last delivered in, when no other run was since.
pub(crate) fn delivered_at(space: &Space, run: &str) -> anyhow::Result<Option<PathBuf>> {
    let records = space.progress().read::<Progress>()?.records;
    let last = records.into_iter().rfind(|it| it.ready && it.run == run);
    let Some(root) = last.and_then(|it| git::root(&it.folder?).ok()) else {
        return Ok(None);
    };
    let is_last = last_delivered(space, &root)?.as_deref() == Some(run);
    Ok(is_last.then_some(root))
}

/// The run last delivered in the worktree whose top folder is `root`.
pub(crate) fn last_delivered(space: &Space, root: &Path) -> anyhow::Result<Option<String>> {
    Ok(delivered_in(space, root)?
        .into_iter()
        .next()
        .map(|progress| progress.run))
}

/// The run last delivered in the worktree `folder` is in, which is the run a reviewer or a
/// verifier that starts there reads. `None` when `folder` is in no repository, or the
/// space's progress can't be read.
pub fn last_delivered_from(space: &Space, folder: &Path) -> Option<String> {
    let root = git::root(folder).ok()?;
    last_delivered(space, &root).ok().flatten()
}

/// The folder the last delivery in the worktree whose top folder is `root` was made in.
pub(crate) fn last_folder(space: &Space, root: &Path) -> anyhow::Result<Option<PathBuf>> {
    Ok(delivered_in(space, root)?
        .into_iter()
        .next()
        .and_then(|progress| progress.folder))
}

/// Each delivery made in the worktree whose top folder is `root`, the latest first.
pub(crate) fn delivered_in(space: &Space, root: &Path) -> Result<Vec<Progress>, Error> {
    let records = space.progress().read::<Progress>()?.records;
    let mut here: BTreeMap<PathBuf, bool> = BTreeMap::new();
    let mut delivered = Vec::new();
    for progress in records.into_iter().rev().filter(|progress| progress.ready) {
        let Some(folder) = progress.folder.clone() else {
            continue;
        };
        // A folder that's gone, or is no longer in a repository, isn't this worktree.
        if *here
            .entry(folder)
            .or_insert_with_key(|folder| git::is_top_of(root, folder))
        {
            delivered.push(progress);
        }
    }
    Ok(delivered)
}

/// The file a worker reads: each finding to fix, where it is, and why the verifier agreed. Then a
/// line for each of `others`, which it isn't asked to fix.
fn text(worktree: &str, round: &Round, fixes: &[&Judged], others: &[Thread]) -> String {
    let mut text = format!(
        "# Findings to fix: {worktree}, round {n}\n\n\
         A reviewer read your work as round {n} froze it, and a verifier confirmed each \
         finding here. Fix them in {root}. A line number counts from 1 in the file as the \
         round froze it, so the code may have moved since. Each finding is a claim about \
         the code: it asks you to fix the defect it names, and nothing more.\n\n\
         ## Findings\n",
        n = round.n,
        root = round.root.display()
    );
    for thread in fixes {
        text.push('\n');
        text.push_str(&section(thread));
    }
    if !others.is_empty() {
        text.push_str(
            "\n## Still open, and not yours to fix\n\n\
             Nobody asks you to fix these, so change nothing for them. When a change you made \
             for something else also fixed one, mark it: `heelr review reply <id> --fixed --note \
             '<which change fixed it>'`, with `--commit <commit>` when a commit holds that \
             change. The next round checks it. Leave the rest without an answer.\n\n",
        );
        for thread in others {
            let as_of = if thread.round == round.n {
                String::new()
            } else {
                format!(", as round {} froze it", thread.round)
            };
            let _ = writeln!(
                text,
                "- **{}** at `{}`{as_of}: {}",
                thread.id,
                thread.place(),
                one_line(&thread.claim)
            );
        }
    }
    let _ = write!(
        text,
        "\n## When you're done\n\n\
         Answer each finding you were asked to fix: `heelr review reply <id> --fixed --note '<what you \
         changed>'`. If you think a finding is wrong, leave its code as it is, and run \
         `heelr review reply <id> --wontfix --note '<why>'`. The engineer decides. Then \
         run `heelr run deliver '<one line on what you fixed>'` again in the folder you \
         worked in. The next round reads what changed since this one. {QUOTING}\n",
    );
    text
}

/// One finding as the worker reads it.
fn section(thread: &Judged) -> String {
    let finding = &thread.finding;
    let place = if finding.end_line > finding.line {
        format!("{}:{}-{}", finding.file, finding.line, finding.end_line)
    } else {
        format!("{}:{}", finding.file, finding.line)
    };
    let fence = fence(&finding.code);
    let mut text = format!(
        "### {}: {}\n\n\
         - **Where:** `{place}`\n\
         - **What's wrong:** {}\n\
         - **Failure scenario:**{}\n",
        finding.id,
        finding.severity.name(),
        one_line(&finding.summary),
        under_label(&finding.failure_scenario)
    );
    if !finding.instances.is_empty() {
        let _ = writeln!(
            text,
            "- **The same elsewhere:** {}",
            one_line(&finding.instances.join(", "))
        );
    }
    for vote in thread.votes.iter().filter(|vote| vote.real) {
        let _ = writeln!(
            text,
            "- **Why the verifier agreed:**{}",
            under_label(&vote.reason)
        );
    }
    let _ = write!(text, "\n{fence}\n{}\n{fence}\n", finding.code);
    text
}

/// What `heelr review read` prints: the findings a round handed back to fix.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Fixes {
    pub schema: u32,
    pub worktree: String,
    pub round: u32,
    /// The file Heelr wrote them to.
    pub path: PathBuf,
    pub text: String,
}

impl Fixes {
    /// The findings as the worker reads them.
    pub fn to_text(&self) -> String {
        self.text.trim_end().to_string()
    }
}

/// The findings that round `round` of the review of the worktree `folder` is in handed
/// back to fix, or those of the latest round that handed any back.
///
/// # Errors
///
/// Returns [`Error::NoFixes`] when the round, or every round, handed nothing back. Returns
/// [`Error::NotARepository`] or [`Error::NoWorkTree`] when `folder` isn't in a working tree, and
/// [`Error::State`] when the findings can't be read.
pub fn read(space: &Space, folder: &Path, round: Option<u32>) -> anyhow::Result<Fixes> {
    let root = git::root(folder)?;
    let worktree = review::worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    let n = match round {
        Some(n) => n,
        None => rounds
            .iter()
            .rev()
            .map(|round| round.n)
            .find(|n| space.fixes(&worktree, *n).exists())
            .ok_or_else(|| {
                Error::NoFixes {
                    worktree: worktree.clone(),
                    round: None,
                }
                .advise(advice::REVIEW_SHOW)
            })?,
    };
    let path = space.fixes(&worktree, n);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(Error::NoFixes {
                worktree,
                round: Some(n),
            }
            .advise(advice::REVIEW_SHOW));
        }
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(Fixes {
        schema: review::SCHEMA,
        worktree,
        round: n,
        path,
        text,
    })
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
