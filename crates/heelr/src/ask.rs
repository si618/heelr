//! A question the engineer asks about a round while they read it: on a line, a file, or the
//! whole change, or in a thread. `heelr review ask` sends it to the run's worker at once, so
//! no submission sends it. Heelr writes the question to a file, and sends the worker one line
//! that names `heelr review read --ask <id>`, which prints the file. The worker answers with
//! `heelr review reply`, and changes no code for it.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::comments::{self, Said};
use crate::decisions::{self, On};
use crate::error::Error;
use crate::findings::{self, Entry};
use crate::fixes::{self, Parcel, Sent};
use crate::hc::{Hc, live_terminals, task_not_sent};
use crate::record::Question;
use crate::review::{self, Round};
use crate::state::Space;
use crate::submit::{by_hand, started_again};
use crate::text::{QUOTING, for_terminal, one_line};
use crate::threads;

/// What a question with no words asks.
pub const EXPLAIN: &str = "Explain it, and suggest a fix.";

/// What `heelr review ask` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Asked {
    pub schema: u32,
    pub worktree: String,
    /// The thread the question is in, by id: a new comment's, or the one it was asked in.
    pub id: String,
    pub body: String,
    /// The file the worker reads.
    pub path: PathBuf,
    /// The worker that was sent the file.
    pub sent: Sent,
}

impl Asked {
    /// The result as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let sent = &self.sent;
        let mut text = format!(
            "asked in {}: {}\nsent to run `{}` in terminal {}{}",
            self.id,
            one_line(&self.body),
            sent.run,
            sent.address,
            started_again(sent.reached)
        );
        if !sent.line_sent {
            text.push('\n');
            text.push_str(&task_not_sent(&sent.address, sent.reason.as_deref()));
        }
        for_terminal(&text)
    }
}

/// Asks the worker a question: in the thread `on`, or at the place `said` names. With no
/// words, it asks for an explanation and a fix, unless it's about the whole change. It goes to
/// the worker of the run last delivered in the worktree, and a worker that has stopped is
/// started again. A worker that can't be reached leaves nothing recorded, and so does a
/// worktree no run was delivered in.
///
/// # Errors
///
/// Returns the errors [`comments::add`] gives for a question that doesn't fit the round, such as
/// [`Error::NoRound`] or [`Error::CommentEmpty`], [`Error::CommentWaits`] for a comment that
/// hasn't gone, and [`Error::AskNobody`] when no run was delivered in the worktree. Returns
/// [`Error::WorkerShell`] or [`Error::SubmitEarly`] when the worker can't take the line yet, and
/// the error `hc` reports when it can't reach the worker.
pub fn ask(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    on: Option<On<'_>>,
    said: Said,
    at: u64,
) -> anyhow::Result<Asked> {
    let body = said.body.trim();
    let body = if body.is_empty() && (on.is_some() || said.file.is_some()) {
        EXPLAIN.to_string()
    } else {
        body.to_string()
    };
    let draft = comments::draft(
        space,
        folder,
        Said {
            body: body.clone(),
            ..said
        },
    )?;
    let (worktree, round) = (&draft.worktree, &draft.round);
    let Some(run) = fixes::run_in(space, round)? else {
        return Err(Error::AskNobody {
            worktree: worktree.clone(),
        }
        .advise("say what you want fixed with `heelr review comment`"));
    };

    // The question is in the log before the worker is sent its line, so the worker never
    // reads an id the log doesn't hold, and a line that can't go takes the question out
    // again. Nothing in here reads the threads log again: that would wait on this lock for
    // ever.
    space.threads(worktree).append_then(
        |mut entries: Vec<Entry>| {
            let (entry, id) = match on {
                Some(on) => {
                    let id = decisions::open_to(&entries, on.id, worktree)?.id;
                    let question = Question {
                        on: id.clone(),
                        at,
                        body: body.clone(),
                        asked: true,
                        read: on.read,
                    };
                    (Entry::Question(question), id)
                }
                None => {
                    let comment = draft.comment(&entries, at, true);
                    let id = comment.id.clone();
                    (Entry::Comment(comment), id)
                }
            };
            entries.push(entry.clone());
            let thread = threads::find(&entries, &id, worktree)?;
            Ok((entry, (id, text(worktree, round, &thread))))
        },
        |(id, text)| {
            let path = space.question(worktree, &id);
            let parcel = Parcel {
                path: &path,
                text: &text,
                pointer: &format!(
                    "The engineer asks a question about round {n} of your work. Run `heelr review read --ask {id}` in {root}, and answer it.",
                    n = round.n,
                    root = round.root.display()
                ),
            };
            let live = live_terminals(hc, space_id)?;
            let sent = fixes::send(hc, space, space_id, live, worktree, round, run, &parcel)
                .map_err(by_hand("heelr review ask"))?;
            Ok(Asked {
                schema: review::SCHEMA,
                worktree: worktree.clone(),
                id,
                body: body.clone(),
                path,
                sent,
            })
        },
    )
}

/// The file a worker reads: the thread the question is in, and how to answer.
fn text(worktree: &str, round: &Round, thread: &threads::Thread) -> String {
    let (n, id) = (round.n, &thread.id);
    format!(
        "# The engineer's question: {worktree}, round {n}\n\n\
         The engineer is reading your work as round {n} froze it, and has a question, which is \
         the last thing they say below. The work is in {root}. A line number counts from 1 in \
         the file as its round froze it, so the code may have moved since.\n\n\
         {exchange}\n\
         ## What to do\n\n\
         Answer it now, in plain words: `heelr review reply {id} --answered --note '<the \
         answer>'`. When you suggest a change, reply `--will-change --note '<the change you \
         suggest>'` in place of `--answered`. Don't change the code for it, and don't deliver \
         again: the engineer says `Fix it` when they want the change. Finish anything you were \
         already asked to fix. {QUOTING}\n",
        root = round.root.display(),
        exchange = thread.exchange(n, "##", |said| !said.waits)
    )
}

/// What `heelr review read --ask` prints: the thread of the latest question asked in it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Read {
    pub schema: u32,
    pub worktree: String,
    /// The thread's id: `C1` or `F1`.
    pub question: String,
    /// The round it's about.
    pub round: u32,
    /// The file Heelr wrote it to.
    pub path: PathBuf,
    pub text: String,
}

impl Read {
    /// The question as the worker reads it.
    pub fn to_text(&self) -> String {
        self.text.trim_end().to_string()
    }
}

/// The latest question in the thread `id` of the review of the worktree `folder` is in, as its
/// worker reads it. The id must be one the review's log holds, so it names no other file.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::NoQuestion`] when `id`
/// names no thread with a question. Returns [`Error::State`] when the threads log or the question's file can't be
/// read.
pub fn read(space: &Space, folder: &Path, id: &str) -> anyhow::Result<Read> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let none = || {
        Error::NoQuestion {
            id: id.to_string(),
            worktree: worktree.clone(),
        }
        .advise("`heelr review show` lists each question the engineer asked")
    };
    let entries: Vec<Entry> = space.threads(&worktree).read()?.records;
    let thread = threads::all(&entries, &BTreeSet::new())
        .into_iter()
        .find(|thread| thread.ids.iter().any(|name| name == id))
        .ok_or_else(none)?;
    // The file is named after the id the worker was sent, which named the thread then.
    let path = space.question(&worktree, id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(none()),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(Read {
        schema: review::SCHEMA,
        round: thread.round,
        question: id.to_string(),
        worktree,
        path,
        text,
    })
}

#[cfg(test)]
mod tests;
