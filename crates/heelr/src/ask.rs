//! A question the engineer asks about a round while they read it. `heelr review ask`
//! records it as a comment and sends it to the run's worker at once, so no submission
//! sends it. Heelr writes the question to a file, and sends the worker one line that
//! names `heelr review read --ask <id>`, which prints the file. The worker answers with
//! `heelr review reply`. `heelr review follow-up --now` sends a follow-up on an answered
//! comment or on a finding the same way, with `heelr review read --follow-up <id>`.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::comments::{self, Comment, Said, place};
use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::fixes::{self, Parcel, Sent};
use crate::follow_ups::{self, FollowUp};
use crate::handed::{self, Handed, Reach, Work};
use crate::hc::{Hc, live_terminals, task_not_sent};
use crate::marks::{self, Mark};
use crate::review::{self, Round};
use crate::state::{Moves, Space};
use crate::subjects::{self, Subject};
use crate::submit::{by_hand, started_again};
use crate::verifier::fence;

/// What `heelr review ask` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Asked {
    pub schema: u32,
    pub worktree: String,
    #[serde(flatten)]
    pub comment: Comment,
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
            "asked {}\nsent to run `{}` in terminal {}{}",
            self.comment.to_line(),
            sent.run,
            sent.address,
            started_again(sent.reached)
        );
        if !sent.line_sent {
            text.push('\n');
            text.push_str(&task_not_sent(&sent.address, sent.reason.as_deref()));
        }
        text
    }
}

/// Asks the worker a question about a round of the review of the worktree `folder` is in:
/// the round `said` names, or the latest. It goes to the worker of the run last delivered
/// in the worktree, and a worker that has stopped is started again. A worker that can't be
/// reached leaves nothing recorded, and so does a worktree no run was delivered in.
///
/// # Errors
///
/// Returns the errors [`comments::add`] gives for a comment that doesn't fit the round, such as
/// [`Error::NoRound`] or [`Error::CommentEmpty`], and [`Error::AskNobody`] when no run was
/// delivered in the worktree. Returns [`Error::WorkerShell`] or [`Error::SubmitEarly`] when the
/// worker can't take the line yet, and the error `hc` reports when it can't reach the worker.
pub fn ask(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    said: Said,
    at: u64,
) -> anyhow::Result<Asked> {
    let draft = comments::draft(space, folder, said)?;
    let (worktree, round) = (&draft.worktree, &draft.round);
    let Some(run) = fixes::run_in(space, round)? else {
        return Err(Error::AskNobody {
            worktree: worktree.clone(),
        }
        .advise("keep the question pending with `heelr review comment`"));
    };

    // The id counts the comments in the log, so they're read and the question is written
    // under one lock. The question is in the log before the worker is sent its line, so
    // the worker never reads an id the log doesn't hold, and a line that can't go takes
    // the question out again. Nothing in here reads the threads log again: that would
    // wait on this lock for ever.
    space.threads(worktree).append_then(
        |entries: Vec<Entry>| {
            let comment = draft.comment(&entries, at, true);
            Ok((Entry::Comment(comment.clone()), comment))
        },
        |comment| {
            let path = space.question(worktree, &comment.id);
            let parcel = Parcel {
                path: &path,
                text: &text(worktree, round, &comment),
                pointer: &pointer(round, &comment),
            };
            let live = live_terminals(hc, space_id)?;
            let sent = fixes::send(hc, space, space_id, live, worktree, round, run, &parcel)
                .map_err(by_hand("heelr review ask"))?;
            Ok(Asked {
                schema: review::SCHEMA,
                worktree: worktree.clone(),
                comment,
                path,
                sent,
            })
        },
    )
}

/// The line the worker is sent.
fn pointer(round: &Round, comment: &Comment) -> String {
    format!(
        "The engineer asks a question about round {n} of your work. Run `heelr review read --ask {id}` in {root}, and answer it.",
        n = round.n,
        id = comment.id,
        root = round.root.display()
    )
}

/// The file a worker reads: the question, with the code it's about, and how to answer.
fn text(worktree: &str, round: &Round, comment: &Comment) -> String {
    let (n, id) = (round.n, &comment.id);
    let mut text = format!(
        "# The engineer's question: {worktree}, round {n}\n\n\
         The engineer is reading your work as round {n} froze it, and has a question. The \
         work is in {root}. A line number counts from 1 in the file as its round froze it, \
         so the code may have moved since.\n\n\
         ## {id}: {place}\n\n{body}\n",
        root = round.root.display(),
        place = place(comment, n),
        body = comment.body
    );
    if let Some(code) = &comment.code {
        let fence = fence(code);
        let _ = write!(text, "\n{fence}\n{code}\n{fence}\n");
    }
    let _ = write!(
        text,
        "\n## What to do\n\n\
         Answer it now: `heelr review reply {id} --answered --note \"<the answer>\"`. \
         Don't change the code, and don't deliver again. The engineer is still reading the \
         round, and says what to change when they submit it. If it asks for a change you \
         agree to, reply `--will-change --note \"<what you'll change>\"` in place of \
         `--answered`, and make the change when the submission tells you to.\n"
    );
    text
}

/// What `heelr review follow-up --now` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FollowedUp {
    pub schema: u32,
    pub worktree: String,
    #[serde(flatten)]
    pub follow_up: FollowUp,
    /// The file the worker reads.
    pub path: PathBuf,
    /// The worker that was sent the file.
    pub sent: Sent,
}

impl FollowedUp {
    /// The result as the engineer reads it in a terminal.
    pub fn to_text(&self) -> String {
        let sent = &self.sent;
        let mut text = format!(
            "followed up on {}\nsent to run `{}` in terminal {}{}",
            self.follow_up.on,
            sent.run,
            sent.address,
            started_again(sent.reached)
        );
        if !sent.line_sent {
            text.push('\n');
            text.push_str(&task_not_sent(&sent.address, sent.reason.as_deref()));
        }
        text
    }
}

/// Sends the worker a follow-up on the comment or the finding `id` of the review of the worktree `folder`
/// is in, at once. The worker is found as it is for a question, and one that can't be
/// reached leaves nothing recorded. A pending follow-up on the comment gives way to this
/// one. A thumb down or a question mark on the answer goes with it.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, [`Error::CommentEmpty`] for an
/// empty body, and the error that says why `id` can't be followed up. Returns [`Error::AskNobody`]
/// when no run was delivered in the worktree, [`Error::WorkerShell`] or [`Error::SubmitEarly`] when
/// the worker can't take the line yet, and the error `hc` reports when it can't reach the worker.
pub fn follow_up(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    id: &str,
    body: &str,
    at: u64,
) -> anyhow::Result<FollowedUp> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::CommentEmpty.advise(advice::COMMENT_EMPTY));
    }
    // The thread's round says which run's worker is asked, so it's read before the lock.
    let entries: Vec<Entry> = space.threads(&worktree).read()?.records;
    let made_on = Subject::find(&entries, id, &worktree)?.round();
    let round = rounds
        .iter()
        .find(|round| round.n == made_on)
        .ok_or_else(|| {
            Error::NoRound {
                worktree: worktree.clone(),
                round: made_on,
            }
            .advise(advice::NO_ROUND)
        })?;
    let Some(run) = fixes::run_in(space, round)? else {
        return Err(Error::AskNobody {
            worktree: worktree.clone(),
        }
        .advise("keep the follow-up pending with `heelr review follow-up`, without `--now`"));
    };

    // As for a question: the follow-up is in the log before the worker is sent its line,
    // and a line that can't go takes it out again. It says what the pending one was going
    // to, so the same step takes that out, and a line that can't go puts it back.
    space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            // It's on the thread, under the id of the finding the thread shows.
            let id = follow_ups::followable(entries, id, &worktree)?.id();
            let follow_up = FollowUp {
                on: id.to_string(),
                at,
                body: body.to_string(),
                asked: true,
            };
            let remove = follow_ups::pending_places(entries, id);
            let mut thread: Vec<Entry> = entries
                .iter()
                .enumerate()
                .filter(|(at, _)| !remove.contains(at))
                .map(|(_, entry)| entry.clone())
                .collect();
            thread.push(Entry::FollowUp(follow_up.clone()));
            let subject = Subject::find(&thread, id, &worktree)?;
            let text = follow_up_text(&worktree, round, &thread, subject);
            let pointer = follow_up_pointer(round, &thread, id);
            let id = id.to_string();
            let moves = Moves {
                remove,
                append: vec![Entry::FollowUp(follow_up.clone())],
            };
            Ok((moves, (follow_up, text, pointer, id)))
        },
        |(follow_up, text, pointer, id)| {
            let path = space.follow_up(&worktree, &id);
            let parcel = Parcel {
                path: &path,
                text: &text,
                pointer: &pointer,
            };
            // The drover hears of the follow-up once its line went, so the record goes first,
            // and a line that doesn't go takes it back.
            let live = live_terminals(hc, space_id)?;
            let handed = Handed {
                worktree: worktree.clone(),
                run: run.clone(),
                work: Work::FollowUp { on: id.clone() },
                at,
                reach: Some(Reach::of(&live, &run)),
            };
            // The watcher leaves the work until the line's outcome is known.
            let handing = handed::handing(space)?;
            handed::keep(space, &handed)?;
            let sent = fixes::send(hc, space, space_id, live, &worktree, round, run, &parcel)
                .map_err(by_hand("heelr review follow-up --now"));
            let went = sent.as_ref().is_ok_and(|sent| sent.line_sent);
            handed::sent(hc, space, space_id, &handed, went, handing)?;
            let sent = sent?;
            Ok(FollowedUp {
                schema: review::SCHEMA,
                worktree: worktree.clone(),
                follow_up,
                path,
                sent,
            })
        },
    )
}

/// The line the worker is sent with a follow-up. A finding the worker hasn't answered has
/// no answer to follow up on.
fn follow_up_pointer(round: &Round, entries: &[Entry], id: &str) -> String {
    let on = if subjects::answered(entries, id) {
        format!("your answer to {id}")
    } else {
        format!("the finding {id}")
    };
    format!(
        "The engineer followed up on {on}. Run `heelr review read --follow-up {id}` in {root}, and answer it.",
        root = round.root.display()
    )
}

/// The file a worker reads with a follow-up: the thread in order, and how to answer. A
/// thumb down on a finding the worker hasn't answered disputes the finding, so the file
/// then says to leave the code and to reply `--wontfix`.
fn follow_up_text(worktree: &str, round: &Round, entries: &[Entry], subject: Subject) -> String {
    let (n, id) = (round.n, subject.id());
    let answered = subjects::answered(entries, id);
    let read = if answered {
        format!("your answer to {id} and has more to say")
    } else {
        format!("the finding {id} and has something to say about it")
    };
    let mut text = format!(
        "# The engineer's follow-up: {worktree}, round {n}\n\n\
         The engineer read {read}. The work is in {root}. A \
         line number counts from 1 in the file as its round froze it, so the code may have \
         moved since. The thread is in the order it was said, and the engineer's follow-up \
         is last.\n\n",
        root = round.root.display()
    );
    text.push_str(&follow_ups::exchange(entries, subject, n, "##", false));
    let disputed =
        !answered && marks::latest(entries, id).is_some_and(|latest| latest.mark == Mark::Down);
    if disputed {
        let _ = write!(
            text,
            "\n## What to do\n\n\
             The engineer disputes {id}, so don't fix it. Leave the code as it is for this \
             finding, and reply now on the same id: `heelr review reply {id} --wontfix --note \
             \"<that the engineer disputed it, and what you'd add>\"`. Don't deliver again. \
             The engineer is still reading the round, and says what to change when they \
             submit it.\n"
        );
    } else {
        let _ = write!(
            text,
            "\n## What to do\n\n\
             Answer the follow-up now, on the same id: `heelr review reply {id} --answered --note \
             \"<the answer>\"`. Don't change the code, and don't deliver again. The engineer is \
             still reading the round, and says what to change when they submit it. If it asks \
             for a change you agree to, reply `--will-change --note \"<what you'll change>\"` \
             in place of `--answered`, and make the change when the submission tells you \
             to.\n"
        );
    }
    text
}

/// The thread of the comment or the finding `id` of the review of the worktree `folder`
/// is in, as its worker was last sent it with a follow-up. The id must be one the review's
/// log holds, so it names no other file, and only a follow-up that went at once has a file.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::NoFollowUpSent`] when
/// no follow-up on `id` went at once. Returns [`Error::State`] when the threads log or the
/// follow-up's file can't be read.
pub fn read_follow_up(space: &Space, folder: &Path, id: &str) -> anyhow::Result<Read> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let none = || {
        Error::NoFollowUpSent {
            id: id.to_string(),
            worktree: worktree.clone(),
        }
        .advise("`heelr review read --submission <id>` prints a follow-up that a submission sent")
    };
    let entries: Vec<Entry> = space.threads(&worktree).read()?.records;
    // The file is named after the id the worker was sent, which named the thread then.
    let subject = Subject::find(&entries, id, &worktree).map_err(|_| none())?;
    let path = space.follow_up(&worktree, id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(none()),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(Read {
        schema: review::SCHEMA,
        round: subject.round(),
        question: id.to_string(),
        worktree,
        path,
        text,
    })
}

/// What `heelr review read --ask` and `--follow-up` print: a question as the engineer
/// asked it, or a comment's or a finding's thread with the engineer's follow-up.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Read {
    pub schema: u32,
    pub worktree: String,
    /// The comment id of the question, or the id of the thread: `C1` or `F1`.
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

/// The question with the comment id `id` of the review of the worktree `folder` is in, as
/// its worker reads it. The id must be a comment the review's log holds, so it names no
/// other file, and only a question has a file.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::NoQuestion`] when `id`
/// names no question. Returns [`Error::State`] when the threads log or the question's file can't be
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
    let question = entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Comment(comment) if comment.id == id => Some(comment),
            _ => None,
        })
        .ok_or_else(none)?;
    let path = space.question(&worktree, &question.id);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(none()),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    Ok(Read {
        schema: review::SCHEMA,
        round: question.round,
        question: question.id.clone(),
        worktree,
        path,
        text,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use tempfile::TempDir;

    use super::*;
    use crate::error::error_of;
    use crate::fixes::Reached;
    use crate::fixes::fixture::{deliver, stopped, with_worker, without_worker};
    use crate::hc::Detail;
    use crate::reviewer::fixture::{name_of, reviewed};
    use crate::submit::{self, Verdict};

    fn on_line(line: u32, body: &str) -> Said {
        Said {
            file: Some("work.txt".to_string()),
            line: Some(line),
            body: body.to_string(),
            ..Said::default()
        }
    }

    /// A review whose round 1 adds `work.txt`, from the run `fix-anchors`.
    fn delivered() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = reviewed();
        deliver(&space, "fix-anchors", repo.path(), 0);
        (state, repo, space)
    }

    fn questions(space: &Space, repo: &TempDir) -> Vec<Comment> {
        comments::of_round(space, &name_of(repo), 1).unwrap()
    }

    #[test]
    fn ask_records_a_question_and_sends_the_worker_one_line_that_names_its_file() {
        let (_state, repo, space) = delivered();
        let hc = with_worker();

        let asked = ask(
            &hc,
            &space,
            "sp1",
            repo.path(),
            on_line(2, " why beta? "),
            7,
        )
        .unwrap();

        let path = space.question(&name_of(&repo), "C1");
        assert_eq!(asked.comment.id, "C1");
        assert_eq!(asked.comment.body, "why beta?");
        assert!(asked.comment.asked);
        assert_eq!(asked.path, path);
        let sent = Sent {
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            reached: Reached::Live,
            line_sent: true,
            reason: None,
            turn: 1,
        };
        assert_eq!(asked.sent, sent);
        let line = format!(
            "The engineer asks a question about round 1 of your work. Run `heelr review read --ask C1` in {}, and answer it.",
            crate::git::root(repo.path()).unwrap().display()
        );
        assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
        let written = fs::read_to_string(path).unwrap();
        assert!(
            written.starts_with("# The engineer's question: "),
            "{written}"
        );
        assert!(
            written.contains("## C1: `work.txt:2`\n\nwhy beta?\n\n```\nbeta\n```\n"),
            "{written}"
        );
        assert!(
            written.contains("`heelr review reply C1 --answered --note \"<the answer>\"`"),
            "{written}"
        );
        assert_eq!(questions(&space, &repo), [asked.comment]);
        let log = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();
        assert!(log.trim_end().ends_with(r#""asked":true}"#), "{log}");
    }

    #[test]
    fn ask_refuses_a_worktree_no_run_was_delivered_in() {
        let (_state, repo, space) = reviewed();

        let result = ask(
            &with_worker(),
            &space,
            "sp1",
            repo.path(),
            on_line(2, "why?"),
            7,
        );

        let error = result.unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            format!(
                "keep the question pending with `heelr review comment`: no run was delivered in {}, so there's nobody to ask",
                name_of(&repo)
            )
        );
        assert_eq!(questions(&space, &repo), []);
    }

    #[test]
    fn ask_checks_the_place_as_a_comment_does() {
        let (_state, repo, space) = delivered();
        let hc = with_worker();

        let off = ask(&hc, &space, "sp1", repo.path(), on_line(9, "why?"), 7);
        let empty = ask(&hc, &space, "sp1", repo.path(), on_line(2, "  "), 7);

        assert_matches!(error_of(&off), Some(Error::FindingPlace { .. }));
        assert_matches!(error_of(&empty), Some(Error::CommentEmpty));
        assert_eq!(*hc.sent.borrow(), []);
    }

    #[test]
    fn a_line_that_cannot_be_sent_leaves_nothing_asked() {
        let (_state, repo, space) = delivered();
        comments::add(&space, repo.path(), on_line(1, "held"), 6).unwrap();
        let hc = with_worker();
        hc.refuse_send.set(true);
        let before = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();

        let refused = ask(&hc, &space, "sp1", repo.path(), on_line(2, "why?"), 7).unwrap_err();

        assert_matches!(
            refused.downcast_ref::<Error>(),
            Some(Error::HcFailed { .. })
        );
        let after = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();
        assert_eq!(after, before);
        assert!(!space.question(&name_of(&repo), "C2").exists());
    }

    #[test]
    fn a_worker_that_cannot_be_reached_leaves_nothing_asked() {
        let (_state, repo, space) = delivered();
        let mut starting = without_worker();
        starting.terminals.push(Detail {
            turn: 0,
            ..stopped("t3", "fix-anchors")
        });
        let mut left = without_worker();
        left.terminals.push(stopped("t3", "fix-anchors"));
        let said = || on_line(2, "why?");

        let early = ask(&starting, &space, "sp1", repo.path(), said(), 7).unwrap_err();
        let shell = ask(&left, &space, "sp1", repo.path(), said(), 7).unwrap_err();

        assert_eq!(
            format!("{early:#}"),
            "run `heelr review ask` again once the worker reports: the worker of run `fix-anchors` is still starting, so nothing was sent"
        );
        assert_eq!(
            format!("{shell:#}"),
            "end that terminal with `hc kill t3`, then run `heelr review ask` again, and Heelr starts the worker again: the agent of run `fix-anchors` left terminal t3 for a shell"
        );
        assert_eq!(questions(&space, &repo), []);
        assert!(!space.question(&name_of(&repo), "C1").exists());
    }

    #[test]
    fn no_submission_sends_a_question() {
        let (_state, repo, space) = delivered();
        let hc = with_worker();
        ask(&hc, &space, "sp1", repo.path(), on_line(2, "why?"), 7).unwrap();
        let submit = |verdict| {
            let said = submit::Said {
                round: None,
                verdict,
                body: None,
            };
            submit::submit(&hc, &space, "sp1", repo.path(), said, 9)
        };

        let alone = submit(Verdict::Comment);
        comments::add(&space, repo.path(), on_line(1, "name this"), 8).unwrap();
        let with_comment = submit(Verdict::Comment).unwrap();

        assert_matches!(error_of(&alone), Some(Error::SubmitEmpty));
        assert_eq!(with_comment.submission.comments, ["C2"]);
    }

    #[test]
    fn show_lists_a_question_apart_from_the_pending_comments_with_its_answer() {
        let (_state, repo, space) = delivered();
        let hc = with_worker();
        ask(&hc, &space, "sp1", repo.path(), on_line(2, "why?"), 7).unwrap();
        comments::add(&space, repo.path(), on_line(1, "name this"), 8).unwrap();
        let answered = findings::Proposal::Answered;
        findings::reply(&space, repo.path(), "C1", answered, "it sorts last", 9).unwrap();

        let shown = review::show(&space, "sp1", repo.path()).unwrap();

        let text = shown.to_text();
        let tail: Vec<&str> = text.lines().skip(3).collect();
        assert_eq!(
            tail,
            [
                "1 comment pending on the round",
                "  C2 at work.txt:1: name this",
                "1 question asked",
                "  C1 at work.txt:2: why?",
                "    the worker proposes answered: it sorts last"
            ]
        );
    }

    #[test]
    fn read_prints_the_file_of_a_question_and_of_nothing_else() {
        let (_state, repo, space) = delivered();
        let hc = with_worker();
        let asked = ask(&hc, &space, "sp1", repo.path(), on_line(2, "why?"), 7).unwrap();
        comments::add(&space, repo.path(), on_line(1, "name this"), 8).unwrap();

        let question = read(&space, repo.path(), "C1").unwrap();
        let held = read(&space, repo.path(), "C2");
        let unknown = read(&space, repo.path(), "C7");

        assert_eq!(question.question, "C1");
        assert_eq!(question.round, 1);
        assert_eq!(question.path, asked.path);
        assert!(
            question
                .to_text()
                .ends_with("and make the change when the submission tells you to.")
        );
        assert_matches!(error_of(&held), Some(Error::NoQuestion { id, .. }) if id == "C2");
        assert_eq!(
            format!("{:#}", unknown.unwrap_err()),
            format!(
                "`heelr review show` lists each question the engineer asked: the review of {} holds no question C7",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn asked_to_text_says_who_was_sent_the_question() {
        let (_state, repo, space) = delivered();
        let asked = ask(
            &with_worker(),
            &space,
            "sp1",
            repo.path(),
            on_line(2, "why?"),
            7,
        )
        .unwrap();
        let told = asked.to_text();

        let unsent = Asked {
            sent: Sent {
                reached: Reached::Resumed,
                line_sent: false,
                reason: Some("a dialogue waits".to_string()),
                ..asked.sent
            },
            ..asked
        };

        assert_eq!(
            told,
            "asked C1 at work.txt:2: why?\nsent to run `fix-anchors` in terminal t3"
        );
        assert_eq!(
            unsent.to_text(),
            "asked C1 at work.txt:2: why?\nsent to run `fix-anchors` in terminal t3, which Heelr started again with the session it had\nthe task wasn't sent: a dialogue waits\ncheck its screen with `hc read t3`"
        );
    }

    /// A review whose worker answered C1, a pending comment on line 2 of `work.txt`.
    fn answered() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = delivered();
        comments::add(&space, repo.path(), on_line(2, "name this"), 6).unwrap();
        let fixed = findings::Proposal::Fixed;
        findings::reply(&space, repo.path(), "C1", fixed, "named it `total`", 7).unwrap();
        (state, repo, space)
    }

    fn log(space: &Space, repo: &TempDir) -> String {
        fs::read_to_string(space.threads(&name_of(repo)).path()).unwrap()
    }

    #[test]
    fn follow_up_records_it_and_sends_the_worker_one_line_that_names_the_thread() {
        let (_state, repo, space) = answered();
        let hc = with_worker();

        let followed =
            follow_up(&hc, &space, "sp1", repo.path(), "C1", " total of what? ", 8).unwrap();

        let path = space.follow_up(&name_of(&repo), "C1");
        let said = FollowUp {
            on: "C1".to_string(),
            at: 8,
            body: "total of what?".to_string(),
            asked: true,
        };
        assert_eq!(followed.follow_up, said);
        assert_eq!(followed.path, path);
        assert_eq!(
            path.file_name().unwrap().to_string_lossy(),
            format!("{}.follow-up-C1.md", name_of(&repo))
        );
        assert_eq!(followed.sent.address, "t3");
        let root = crate::git::root(repo.path()).unwrap();
        let line = format!(
            "The engineer followed up on your answer to C1. Run `heelr review read --follow-up C1` in {}, and answer it.",
            root.display()
        );
        assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
        let written = fs::read_to_string(path).unwrap();
        assert!(
            written.starts_with(&format!(
                "# The engineer's follow-up: {}, round 1\n\nThe engineer read your answer to C1 and has more to say.",
                name_of(&repo)
            )),
            "{written}"
        );
        assert!(
            written.contains(
                "\n\n## C1: `work.txt:2`\n\nThe engineer said:\n\nname this\n\n```\nbeta\n```\n\nYou proposed fixed:\n\nnamed it `total`\n\nThe engineer followed up:\n\ntotal of what?\n\n## What to do\n\nAnswer the follow-up now, on the same id: `heelr review reply C1 --answered --note \"<the answer>\"`. Don't change the code"
            ),
            "{written}"
        );
        assert_eq!(
            log(&space, &repo).lines().last().unwrap(),
            r#"{"record":"follow-up","on":"C1","at":8,"body":"total of what?","asked":true}"#
        );
        assert_eq!(
            followed.to_text(),
            "followed up on C1\nsent to run `fix-anchors` in terminal t3"
        );
    }

    #[test]
    fn follow_up_takes_the_place_of_the_pending_one() {
        let (_state, repo, space) = answered();
        follow_ups::add(&space, repo.path(), "C1", "total of what?", 8).unwrap();

        follow_up(
            &with_worker(),
            &space,
            "sp1",
            repo.path(),
            "C1",
            "of rows?",
            9,
        )
        .unwrap();

        let entries: Vec<Entry> = space.threads(&name_of(&repo)).read().unwrap().records;
        let said: Vec<(String, bool)> = follow_ups::listed(&entries, "C1")
            .into_iter()
            .map(|one| (one.body, one.asked))
            .collect();
        assert_eq!(said, [("of rows?".to_string(), true)]);
        let written = fs::read_to_string(space.follow_up(&name_of(&repo), "C1")).unwrap();
        assert!(!written.contains("total of what?"), "{written}");
    }

    #[test]
    fn follow_up_shows_the_worker_the_mark_its_answer_has() {
        let (_state, repo, space) = answered();
        let question = Some(crate::marks::Mark::Question);
        crate::marks::give(&space, repo.path(), "C1", question, 8).unwrap();

        follow_up(
            &with_worker(),
            &space,
            "sp1",
            repo.path(),
            "C1",
            "of rows?",
            9,
        )
        .unwrap();

        let written = fs::read_to_string(space.follow_up(&name_of(&repo), "C1")).unwrap();
        assert!(
            written.contains(
                "named it `total`\n\nThe engineer marked that answer ❓: the engineer can't tell what your answer means.\n\nThe engineer followed up:\n\nof rows?\n"
            ),
            "{written}"
        );
        let nothing = submit::Said {
            round: None,
            verdict: Verdict::Comment,
            body: None,
        };
        // C1 is still pending, so the submission sends it, and the mark went already.
        let submitted =
            submit::submit(&with_worker(), &space, "sp1", repo.path(), nothing, 10).unwrap();
        assert_eq!(submitted.submission.comments, ["C1"]);
        assert_eq!(submitted.submission.marks, Vec::<String>::new());
    }

    #[test]
    fn follow_up_refuses_what_it_cannot_follow_up_on() {
        let (_state, repo, space) = answered();
        comments::add(&space, repo.path(), on_line(1, "and this"), 8).unwrap();
        let hc = with_worker();
        let before = log(&space, &repo);

        let unanswered = follow_up(&hc, &space, "sp1", repo.path(), "C2", "why?", 9);
        let unknown = follow_up(&hc, &space, "sp1", repo.path(), "C7", "why?", 9);
        let empty = follow_up(&hc, &space, "sp1", repo.path(), "C1", " ", 9);

        assert_matches!(error_of(&unanswered), Some(Error::NoAnswer { id, .. }) if id == "C2");
        assert_matches!(error_of(&unknown), Some(Error::NoComment { id, .. }) if id == "C7");
        assert_matches!(error_of(&empty), Some(Error::CommentEmpty));
        assert_eq!(log(&space, &repo), before);
        assert_eq!(*hc.sent.borrow(), []);
    }

    #[test]
    fn follow_up_refuses_a_worktree_no_run_was_delivered_in() {
        let (_state, repo, space) = reviewed();
        comments::add(&space, repo.path(), on_line(2, "name this"), 6).unwrap();
        let fixed = findings::Proposal::Fixed;
        findings::reply(&space, repo.path(), "C1", fixed, "named it", 7).unwrap();
        let before = log(&space, &repo);

        let result = follow_up(&with_worker(), &space, "sp1", repo.path(), "C1", "why?", 8);
        let unknown = follow_up(&with_worker(), &space, "sp1", repo.path(), "C7", "why?", 8);

        assert_eq!(
            format!("{:#}", result.unwrap_err()),
            format!(
                "keep the follow-up pending with `heelr review follow-up`, without `--now`: no run was delivered in {}, so there's nobody to ask",
                name_of(&repo)
            )
        );
        assert_matches!(error_of(&unknown), Some(Error::NoComment { id, .. }) if id == "C7");
        assert_eq!(log(&space, &repo), before);
    }

    #[test]
    fn a_line_that_cannot_be_sent_leaves_no_follow_up_and_keeps_the_pending_one() {
        let (_state, repo, space) = answered();
        follow_ups::add(&space, repo.path(), "C1", "total of what?", 8).unwrap();
        let hc = with_worker();
        hc.refuse_send.set(true);
        let before = log(&space, &repo);

        let refused = follow_up(&hc, &space, "sp1", repo.path(), "C1", "of rows?", 9).unwrap_err();

        assert_matches!(
            refused.downcast_ref::<Error>(),
            Some(Error::HcFailed { .. })
        );
        assert_eq!(log(&space, &repo), before);
        assert!(!space.follow_up(&name_of(&repo), "C1").exists());
    }

    #[test]
    fn follow_up_records_the_work_for_the_watcher_once_its_line_went() {
        let (_state, repo, space) = answered();

        follow_up(
            &with_worker(),
            &space,
            "sp1",
            repo.path(),
            "C1",
            "of rows?",
            9,
        )
        .unwrap();

        let untold = handed::went(&space);
        assert_eq!(
            untold,
            [Handed {
                worktree: name_of(&repo),
                run: "fix-anchors".to_string(),
                work: Work::FollowUp {
                    on: "C1".to_string()
                },
                at: 9,
                reach: Some(Reach {
                    address: "t3".to_string(),
                    turn: 1,
                }),
            }]
        );
    }

    #[test]
    fn a_follow_up_whose_line_cannot_be_sent_leaves_no_work_for_the_watcher() {
        let (_state, repo, space) = answered();
        let hc = with_worker();
        hc.refuse_send.set(true);

        let refused = follow_up(&hc, &space, "sp1", repo.path(), "C1", "of rows?", 9);

        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(
            handed::untold(&space).unwrap().unwrap(),
            [],
            "the record was taken back"
        );
    }

    #[test]
    fn follow_up_names_its_own_command_when_the_worker_cannot_be_reached() {
        let (_state, repo, space) = answered();
        let mut starting = without_worker();
        starting.terminals.push(Detail {
            turn: 0,
            ..stopped("t3", "fix-anchors")
        });

        let early = follow_up(&starting, &space, "sp1", repo.path(), "C1", "why?", 9).unwrap_err();

        assert_eq!(
            format!("{early:#}"),
            "run `heelr review follow-up --now` again once the worker reports: the worker of run `fix-anchors` is still starting, so nothing was sent"
        );
    }

    #[test]
    fn read_follow_up_prints_the_thread_that_was_sent_and_nothing_else() {
        let (_state, repo, space) = answered();
        comments::add(&space, repo.path(), on_line(1, "and this"), 8).unwrap();
        let hc = with_worker();
        let followed = follow_up(&hc, &space, "sp1", repo.path(), "C1", "of rows?", 9).unwrap();

        let thread = read_follow_up(&space, repo.path(), "C1").unwrap();
        let none = read_follow_up(&space, repo.path(), "C2");
        let unknown = read_follow_up(&space, repo.path(), "C7");

        assert_eq!((thread.question.as_str(), thread.round), ("C1", 1));
        assert_eq!(thread.path, followed.path);
        assert!(
            thread
                .to_text()
                .ends_with("and make the change when the submission tells you to."),
            "{}",
            thread.to_text()
        );
        assert_eq!(
            format!("{:#}", none.unwrap_err()),
            format!(
                "`heelr review read --submission <id>` prints a follow-up that a submission sent: the review of {} holds no follow-up that was sent at once on C2",
                name_of(&repo)
            )
        );
        assert_matches!(error_of(&unknown), Some(Error::NoFollowUpSent { id, .. }) if id == "C7");
    }

    /// The review of `answered`, with the finding F1 on line 2 of `work.txt`, which the
    /// worker hasn't answered.
    fn found() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = answered();
        let finding = crate::reviewer::fixture::a_finding();
        findings::record(&space, repo.path(), None, finding, 7).unwrap();
        (state, repo, space)
    }

    #[test]
    fn follow_up_on_a_disputed_finding_tells_the_worker_not_to_fix_it() {
        let (_state, repo, space) = found();
        let hc = with_worker();
        crate::marks::give(&space, repo.path(), "F1", Some(Mark::Down), 8).unwrap();

        follow_up(&hc, &space, "sp1", repo.path(), "F1", "main reads beta", 9).unwrap();

        let root = crate::git::root(repo.path()).unwrap();
        let line = format!(
            "The engineer followed up on the finding F1. Run `heelr review read --follow-up F1` in {}, and answer it.",
            root.display()
        );
        assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
        let read = read_follow_up(&space, repo.path(), "F1").unwrap();
        assert_eq!((read.question.as_str(), read.round), ("F1", 1));
        assert!(
            read.text.contains(
                "\n\nThe engineer read the finding F1 and has something to say about it. The work is in"
            ),
            "{}",
            read.text
        );
        assert!(
            read.text.contains(
                "The engineer marked the finding 👎: the engineer disputes the finding, so don't change the code for it, and reply `--wontfix`.\n\nThe engineer followed up:\n\nmain reads beta\n\n## What to do\n\nThe engineer disputes F1, so don't fix it. Leave the code as it is for this finding, and reply now on the same id: `heelr review reply F1 --wontfix --note"
            ),
            "{}",
            read.text
        );
        let entries: Vec<Entry> = space.threads(&name_of(&repo)).read().unwrap().records;
        let none = std::collections::BTreeSet::new();
        assert_eq!(crate::marks::to_send(&entries, &none), []);
    }

    #[test]
    fn follow_up_on_a_finding_with_no_thumb_down_asks_for_an_answer_and_no_change() {
        let (_state, repo, space) = found();
        let hc = with_worker();
        crate::marks::give(&space, repo.path(), "F1", Some(Mark::Question), 8).unwrap();

        follow_up(&hc, &space, "sp1", repo.path(), "F1", "which caller?", 9).unwrap();

        let read = read_follow_up(&space, repo.path(), "F1").unwrap();
        assert!(
            read.text.contains(
                "## What to do\n\nAnswer the follow-up now, on the same id: `heelr review reply F1 --answered --note"
            ),
            "{}",
            read.text
        );
    }

    #[test]
    fn follow_up_on_an_answered_finding_names_the_workers_answer() {
        let (_state, repo, space) = found();
        let hc = with_worker();
        let fixed = findings::Proposal::Fixed;
        findings::reply(&space, repo.path(), "F1", fixed, "read beta", 8).unwrap();
        crate::marks::give(&space, repo.path(), "F1", Some(Mark::Down), 9).unwrap();

        follow_up(&hc, &space, "sp1", repo.path(), "F1", "main drops it", 10).unwrap();

        let sent = hc.sent.borrow();
        assert!(
            sent[0]
                .1
                .starts_with("The engineer followed up on your answer to F1. "),
            "{sent:?}"
        );
        let read = read_follow_up(&space, repo.path(), "F1").unwrap();
        assert!(
            read.text
                .contains("The engineer read your answer to F1 and has more to say."),
            "{}",
            read.text
        );
        assert!(
            read.text
                .contains("`heelr review reply F1 --answered --note"),
            "{}",
            read.text
        );
    }
}
