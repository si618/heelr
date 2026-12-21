//! What the engineer makes of the latest thing said in a thread: a thumb up, a thumb
//! down, or a question mark. `heelr review mark` records it in the review's threads log,
//! and `heelr review diff` and `heelr review show` give the latest one. On a comment, a
//! mark is on the worker's latest answer. On a finding, it's on the finding until the
//! worker answers, and on the latest answer after that. The worker's next answer takes a
//! mark off. A thumb down or a question mark goes to the worker with the next
//! `heelr review submit`.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::{self, Entry, Severity, Thread, Verdict};
use crate::review;
use crate::reviewing;
use crate::state::Space;
use crate::subjects::{self, Subject};

/// What a mark is on: the latest thing said in its thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    /// The worker's latest answer, to a comment or to a finding.
    Answer,
    /// A finding the worker hasn't answered.
    Finding,
}

/// What the engineer makes of an answer, or of a finding the worker hasn't answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Mark {
    /// The answer settles its thread. On a finding, the engineer agrees with it.
    Up,
    /// The answer doesn't settle it. On a finding, the engineer disputes it.
    Down,
    /// The engineer can't tell what the answer, or the finding, means.
    Question,
}

impl Mark {
    /// Whether the worker is sent it wherever it is: an answer that settled its thread
    /// needs no second look. [`LatestMark::goes`] also counts a thumb up on a finding the
    /// worker was never handed.
    pub(crate) const fn goes(self) -> bool {
        !matches!(self, Self::Up)
    }

    /// What it tells the worker about what it's on. A thumb down on a finding the worker
    /// hasn't answered disputes the finding, so the words say what the worker does then.
    pub(crate) const fn says(self, on: On) -> &'static str {
        match (on, self) {
            (On::Answer, Self::Up) => "the answer settles it",
            (On::Answer, Self::Down) => "the engineer doesn't accept your answer",
            (On::Answer, Self::Question) => "the engineer can't tell what your answer means",
            (On::Finding, Self::Up) => "the engineer agrees with the finding",
            (On::Finding, Self::Down) => {
                "the engineer disputes the finding, so don't change the code for it, and \
                 reply `--wontfix`"
            }
            (On::Finding, Self::Question) => {
                "the engineer can't tell what the finding means, so explain it, change \
                 nothing for it, and reply `--answered`"
            }
        }
    }

    /// The emoji a person sees for it.
    pub(crate) const fn emoji(self) -> &'static str {
        match self {
            Self::Up => "👍",
            Self::Down => "👎",
            Self::Question => "❓",
        }
    }
}

/// The mark on the latest thing said in one thread, as `heelr review diff` and
/// `heelr review show` give it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LatestMark {
    /// The comment or the finding whose thread it's in, by id: `C1` or `F1`. It marks
    /// the worker's latest answer there, or the finding itself while the worker hasn't
    /// answered it.
    pub on: String,
    pub at: u64,
    pub mark: Mark,
    /// Whether a submission sends it to the worker: a thumb down or a question mark, and
    /// a thumb up on a finding the worker hasn't answered and wasn't handed to fix, which
    /// tells the worker to fix it. Any other thumb up goes to nobody.
    pub goes: bool,
    /// The submission that sent it to the worker, by id. None for a mark that goes to
    /// nobody, and for one the next submission still has to send.
    pub sent: Option<String>,
    /// Whether a follow-up that `heelr review follow-up --now` sent at once took it to
    /// the worker, so no submission sends it.
    pub asked: bool,
}

/// One line of the threads log: the engineer's mark on the latest thing said in one
/// thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marking {
    /// The comment or the finding whose thread it's in, by id: `C1` or `F1`.
    pub on: String,
    pub at: u64,
    /// The mark, or none where the engineer took a mark off.
    pub mark: Option<Mark>,
}

/// What `heelr review mark` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Marked {
    pub schema: u32,
    #[serde(flatten)]
    pub marking: Marking,
    /// Whether the mark is on an answer of the worker's. Otherwise it's on a finding the
    /// worker hasn't answered.
    pub answered: bool,
    /// Whether Heelr handed the finding to the worker to fix. False for a comment.
    pub handed: bool,
    /// Whether it's on a note, which a thumb up settles: the mark goes to nobody, and
    /// later rounds don't list the note.
    pub note: bool,
}

impl Marked {
    /// The result as the engineer sees it in a terminal. A mark on a finding the worker
    /// hasn't answered says what the worker is told, because a thumb down there stops a
    /// fix.
    pub fn to_text(&self) -> String {
        let on = &self.marking.on;
        match (self.marking.mark, self.answered) {
            (Some(mark), true) => format!("marked the worker's answer to {on} {}", mark.emoji()),
            (None, true) => format!("took your mark off the worker's answer to {on}"),
            (Some(Mark::Up), false) if self.note => {
                format!("marked {on} 👍: the note is settled, so later rounds don't list it")
            }
            (Some(Mark::Up), false) if self.handed => format!(
                "marked {on} 👍: you agree with the finding, which the worker already has to fix"
            ),
            (Some(Mark::Up), false) => format!(
                "marked {on} 👍: you agree with the finding, and your next submission tells \
                 the worker to fix it"
            ),
            (Some(Mark::Down), false) if self.handed => format!(
                "marked {on} 👎: you dispute the finding, and your next submission tells the \
                 worker not to fix it. The worker already has {on} to fix, so `heelr review \
                 follow-up {on} --now --body \"<why>\"` stops the fix sooner"
            ),
            (Some(Mark::Down), false) => format!(
                "marked {on} 👎: you dispute the finding, and your next submission tells the \
                 worker not to fix it"
            ),
            (Some(Mark::Question), false) => format!(
                "marked {on} ❓: your next submission asks the worker to explain the finding"
            ),
            (None, false) => format!("took your mark off {on}"),
        }
    }
}

/// The latest mark in the thread of the comment or the finding `id`: the latest one made
/// since the worker's latest answer, unless the engineer took it off. A submission after
/// it that names the thread in its `marks` sent it, and so did a follow-up that went at
/// once. A thread of findings is one thread, so a line on any id that names it counts,
/// and the mark is given under `id`. `goes` is what [`Mark::goes`] says: [`given`] also
/// knows what the worker was handed.
pub(crate) fn latest(entries: &[Entry], id: &str) -> Option<LatestMark> {
    let names = subjects::names(entries, id);
    let mut latest: Option<LatestMark> = None;
    for entry in entries {
        match entry {
            Entry::Reply(reply) if names.contains(&reply.on) => latest = None,
            Entry::Mark(marking) if names.contains(&marking.on) => {
                latest = marking.mark.map(|mark| LatestMark {
                    on: id.to_string(),
                    at: marking.at,
                    mark,
                    goes: mark.goes(),
                    sent: None,
                    asked: false,
                });
            }
            // A follow-up that goes at once shows the worker the mark its answer has.
            Entry::FollowUp(said) if names.contains(&said.on) && said.asked => {
                if let Some(latest) = &mut latest {
                    latest.asked = latest.mark.goes() && latest.sent.is_none();
                }
            }
            Entry::Submission(submission)
                if submission.marks.iter().any(|on| names.contains(on)) =>
            {
                if let Some(latest) = &mut latest {
                    latest.sent = Some(submission.id.clone());
                }
            }
            _ => {}
        }
    }
    latest
}

/// The latest mark in the thread of `id`, with whether a submission sends it. `handed`
/// are the findings Heelr handed to the worker to fix. A thumb up on a finding the worker
/// hasn't answered and wasn't handed goes too, because agreeing with it asks for the fix.
pub(crate) fn given(entries: &[Entry], id: &str, handed: &BTreeSet<String>) -> Option<LatestMark> {
    let mut latest = latest(entries, id)?;
    let names = subjects::names(entries, id);
    let thread = findings::thread_of(entries, id);
    // A thumb up settles a note, so it asks for no fix.
    let on_a_finding = thread
        .as_ref()
        .is_some_and(|thread| thread.finding.severity != Severity::Note);
    let unhanded = on_a_finding
        && !subjects::answered(entries, id)
        && !names.iter().any(|name| handed.contains(name));
    latest.goes = latest.mark.goes() || unhanded;
    Some(latest)
}

/// The notes of the review of `worktree` from the rounds before round `n` that are still
/// open: no verifier judged them, the worker didn't decline them, and the engineer's latest
/// mark on them isn't a thumb up, which settles a note. A later round doesn't record a note
/// again, so a round's view lists these beside its own findings, and the ready news counts
/// them. A declined one is listed with the declined.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads log can't be read.
pub fn notes_before(space: &Space, worktree: &str, n: u32) -> Result<Vec<Thread>, Error> {
    let entries = findings::entries(space, worktree)?;
    Ok(findings::every_thread(&entries)
        .filter(|thread| {
            thread.finding.round < n
                && thread.finding.severity == Severity::Note
                && thread.verdict == Verdict::Unverified
                && !thread.declined()
                && !settled(&entries, thread)
        })
        .collect())
}

/// Whether the engineer settled the note `thread` shows: its latest mark is a thumb up. A
/// thumb up on any other finding asks for its fix, and settles nothing.
pub(crate) fn settled(entries: &[Entry], thread: &Thread) -> bool {
    thread.finding.severity == Severity::Note
        && latest(entries, &thread.finding.id).is_some_and(|latest| latest.mark == Mark::Up)
}

/// The marks in `entries` that the next submission sends, in the order the log holds
/// their threads: each mark that goes and that no submission has sent. `handed` are the
/// findings Heelr handed to the worker to fix.
pub(crate) fn to_send(entries: &[Entry], handed: &BTreeSet<String>) -> Vec<LatestMark> {
    Subject::all(entries)
        .into_iter()
        .filter_map(|subject| given(entries, subject.id(), handed))
        .filter(|latest| latest.goes && latest.sent.is_none() && !latest.asked)
        .collect()
}

/// Marks the latest thing said in the thread of the comment or the finding `id` of the
/// review of the worktree `folder` is in, or takes the mark off when `mark` is none. A
/// comment the worker hasn't answered is refused, because there's nothing of the
/// worker's to mark. A finding takes a mark at once.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review, and
/// [`Error::NoComment`] or [`Error::NoFinding`] when the review has no `id`. Returns
/// [`Error::NoAnswer`] for a comment the worker hasn't answered, and [`Error::State`] when the log
/// can't be read or written.
pub fn give(
    space: &Space,
    folder: &Path,
    id: &str,
    mark: Option<Mark>,
    at: u64,
) -> Result<Marked, Error> {
    let (worktree, rounds) = findings::review_of(space, folder)?;
    let handed = reviewing::handed_back(space, &worktree, &rounds)?;
    space
        .threads(&worktree)
        .append_after(|entries: Vec<Entry>| {
            // The mark is on the thread, under the id of the finding it shows.
            let subject = Subject::find(&entries, id, &worktree)?;
            let id = subject.id();
            let names = subjects::names(&entries, id);
            let answered = subjects::answered(&entries, id);
            if !answered && !subject.opens_its_thread() {
                return Err(Error::NoAnswer {
                    id: id.to_string(),
                    nothing: "mark",
                });
            }
            let marking = Marking {
                on: id.to_string(),
                at,
                mark,
            };
            let marked = Marked {
                schema: review::SCHEMA,
                marking: marking.clone(),
                answered,
                handed: names.iter().any(|name| handed.contains(name)),
                note: findings::thread_of(&entries, id)
                    .is_some_and(|thread| thread.finding.severity == Severity::Note),
            };
            Ok((Some(Entry::Mark(marking)), marked))
        })
}

/// The latest marks in the threads of the comments and the findings `ids`, in that order.
/// `handed` are the findings Heelr handed to the worker to fix.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads log can't be read.
pub fn of(
    space: &Space,
    worktree: &str,
    ids: &[&str],
    handed: &BTreeSet<String>,
) -> Result<Vec<LatestMark>, Error> {
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    Ok(ids
        .iter()
        .filter_map(|id| given(&entries, id, handed))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::comments::{self, Said};
    use crate::findings::Proposal;
    use crate::git;
    use crate::git::fixture::{repository, run};

    /// A space, and a repository whose review has one round with the comments `C1` and
    /// `C2` on `work.txt`.
    fn commented() -> (TempDir, TempDir, Space) {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        fs::write(repo.path().join("work.txt"), "one\ntwo\n").unwrap();
        run(repo.path(), &["add", "."]);
        run(repo.path(), &["commit", "--quiet", "-m", "base"]);
        fs::write(repo.path().join("work.txt"), "one\n2\n").unwrap();
        review::start(&space, "sp1", repo.path(), Some("HEAD"), 1).unwrap();
        for line in [1, 2] {
            let said = Said {
                file: Some("work.txt".to_string()),
                line: Some(line),
                body: "name this".to_string(),
                ..Said::default()
            };
            comments::add(&space, repo.path(), said, 5).unwrap();
        }
        (state, repo, space)
    }

    fn answer(space: &Space, repo: &TempDir, id: &str, at: u64) {
        findings::reply(space, repo.path(), id, Proposal::Answered, "it counts", at).unwrap();
    }

    /// The latest marks on the round's comments, each as its comment and its mark.
    fn marks(space: &Space, repo: &TempDir) -> Vec<(String, Option<Mark>)> {
        latest_marks(space, repo)
            .into_iter()
            .map(|latest| (latest.on, Some(latest.mark)))
            .collect()
    }

    fn latest_marks(space: &Space, repo: &TempDir) -> Vec<LatestMark> {
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        let held = comments::of_round(space, &worktree, 1).unwrap();
        let mut ids: Vec<&str> = held.iter().map(|comment| comment.id.as_str()).collect();
        ids.push("F1");
        of(space, &worktree, &ids, &BTreeSet::new()).unwrap()
    }

    #[test]
    fn give_records_a_mark_on_an_answered_comment() {
        let (_state, repo, space) = commented();
        answer(&space, &repo, "C1", 6);

        let marked = give(&space, repo.path(), "C1", Some(Mark::Down), 7).unwrap();

        let marking = Marking {
            on: "C1".to_string(),
            at: 7,
            mark: Some(Mark::Down),
        };
        assert_eq!(marked.marking, marking);
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        let log = fs::read_to_string(space.threads(&worktree).path()).unwrap();
        assert_eq!(
            log.lines().last().unwrap(),
            r#"{"record":"mark","on":"C1","at":7,"mark":"down"}"#
        );
        assert_eq!(marked.to_text(), "marked the worker's answer to C1 👎");
    }

    #[test]
    fn give_refuses_a_comment_the_worker_has_not_answered() {
        let (_state, repo, space) = commented();
        answer(&space, &repo, "C2", 6);

        let result = give(&space, repo.path(), "C1", Some(Mark::Up), 7);

        let error = result.unwrap_err();
        assert!(
            matches!(&error, Error::NoAnswer { id, .. } if id == "C1"),
            "{error:?}"
        );
        assert!(
            error
                .to_string()
                .starts_with("the worker hasn't answered C1"),
            "{error}"
        );
        assert_eq!(marks(&space, &repo), []);
    }

    #[test]
    fn give_refuses_a_comment_the_review_does_not_hold() {
        let (_state, repo, space) = commented();

        let result = give(&space, repo.path(), "C7", Some(Mark::Up), 7);

        let error = result.unwrap_err();
        assert!(
            matches!(&error, Error::NoComment { id, .. } if id == "C7"),
            "{error:?}"
        );
    }

    #[test]
    fn of_gives_the_latest_mark_on_each_comment() {
        let (_state, repo, space) = commented();
        answer(&space, &repo, "C1", 6);
        answer(&space, &repo, "C2", 6);
        give(&space, repo.path(), "C2", Some(Mark::Question), 7).unwrap();
        give(&space, repo.path(), "C1", Some(Mark::Down), 7).unwrap();
        give(&space, repo.path(), "C1", Some(Mark::Up), 7).unwrap();

        let given = marks(&space, &repo);

        assert_eq!(
            given,
            [
                ("C1".to_string(), Some(Mark::Up)),
                ("C2".to_string(), Some(Mark::Question)),
            ]
        );
    }

    #[test]
    fn to_send_gives_each_thumb_down_and_question_mark_no_submission_sent() {
        let (_state, repo, space) = commented();
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        answer(&space, &repo, "C1", 6);
        answer(&space, &repo, "C2", 6);
        give(&space, repo.path(), "C2", Some(Mark::Question), 7).unwrap();
        let log = || -> Vec<Entry> { space.threads(&worktree).read().unwrap().records };
        let ids = |entries: &[Entry]| -> Vec<String> {
            to_send(entries, &BTreeSet::new())
                .into_iter()
                .map(|made| made.on)
                .collect()
        };
        let sending = |id: &str, marks: &[&str]| {
            Entry::Submission(crate::submit::Submission {
                id: id.to_string(),
                round: 1,
                at: 8,
                verdict: crate::submit::Verdict::Comment,
                body: None,
                comments: Vec::new(),
                marks: marks.iter().map(ToString::to_string).collect(),
                follow_ups: Vec::new(),
                agreed: Vec::new(),
            })
        };

        let one = ids(&log());
        give(&space, repo.path(), "C1", Some(Mark::Up), 7).unwrap();
        let up = ids(&log());
        give(&space, repo.path(), "C1", Some(Mark::Down), 7).unwrap();
        let both = ids(&log());
        space
            .threads(&worktree)
            .append(&sending("S1", &["C2"]))
            .unwrap();
        let after = ids(&log());

        assert_eq!((one, up), (vec!["C2".to_string()], vec!["C2".to_string()]));
        assert_eq!(both, ["C1", "C2"]);
        assert_eq!(after, ["C1"]);
        let sent: Vec<Option<String>> = latest_marks(&space, &repo)
            .into_iter()
            .map(|made| made.sent)
            .collect();
        assert_eq!(sent, [None, Some("S1".to_string())]);
    }

    #[test]
    fn a_mark_made_after_a_submission_sent_one_is_to_send_again() {
        let (_state, repo, space) = commented();
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        answer(&space, &repo, "C1", 6);
        give(&space, repo.path(), "C1", Some(Mark::Down), 7).unwrap();
        let sent = Entry::Submission(crate::submit::Submission {
            id: "S1".to_string(),
            round: 1,
            at: 8,
            verdict: crate::submit::Verdict::Comment,
            body: None,
            comments: Vec::new(),
            marks: vec!["C1".to_string()],
            follow_ups: Vec::new(),
            agreed: Vec::new(),
        });
        space.threads(&worktree).append(&sent).unwrap();

        give(&space, repo.path(), "C1", Some(Mark::Question), 9).unwrap();

        let made = latest_marks(&space, &repo);
        assert_eq!(made[0].mark, Mark::Question);
        assert_eq!(made[0].sent, None);
    }

    #[test]
    fn of_leaves_out_a_mark_the_engineer_took_off() {
        let (_state, repo, space) = commented();
        answer(&space, &repo, "C1", 6);
        give(&space, repo.path(), "C1", Some(Mark::Up), 7).unwrap();

        let taken = give(&space, repo.path(), "C1", None, 8).unwrap();

        assert_eq!(marks(&space, &repo), []);
        assert_eq!(
            taken.to_text(),
            "took your mark off the worker's answer to C1"
        );
    }

    #[test]
    fn of_leaves_out_a_mark_on_an_answer_the_worker_has_since_replaced() {
        let (_state, repo, space) = commented();
        answer(&space, &repo, "C1", 6);
        answer(&space, &repo, "C2", 6);
        give(&space, repo.path(), "C1", Some(Mark::Down), 7).unwrap();
        give(&space, repo.path(), "C2", Some(Mark::Down), 7).unwrap();

        answer(&space, &repo, "C1", 7);

        assert_eq!(marks(&space, &repo), [("C2".to_string(), Some(Mark::Down))]);
    }

    #[test]
    fn a_follow_up_that_went_at_once_took_the_mark_with_it() {
        let (_state, repo, space) = commented();
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        answer(&space, &repo, "C1", 6);
        answer(&space, &repo, "C2", 6);
        give(&space, repo.path(), "C1", Some(Mark::Question), 7).unwrap();
        give(&space, repo.path(), "C2", Some(Mark::Up), 7).unwrap();
        let follow_up = |on: &str, asked| {
            Entry::FollowUp(crate::follow_ups::FollowUp {
                on: on.to_string(),
                at: 8,
                body: "which rows?".to_string(),
                asked,
            })
        };
        let threads = space.threads(&worktree);
        let log = || -> Vec<Entry> { threads.read().unwrap().records };

        threads.append(&follow_up("C1", false)).unwrap();
        threads.append(&follow_up("C2", true)).unwrap();
        let to_go: Vec<String> = to_send(&log(), &BTreeSet::new())
            .into_iter()
            .map(|made| made.on)
            .collect();
        threads.append(&follow_up("C1", true)).unwrap();

        assert_eq!(to_go, ["C1"]);
        assert_eq!(to_send(&log(), &BTreeSet::new()), []);
        let asked: Vec<(Mark, bool)> = latest_marks(&space, &repo)
            .into_iter()
            .map(|made| (made.mark, made.asked))
            .collect();
        assert_eq!(asked, [(Mark::Question, true), (Mark::Up, false)]);
    }

    /// The review of `commented`, with the finding F1 on line 1 of `work.txt`.
    fn found() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = commented();
        let report = findings::Report {
            reviewer: findings::Reviewer::Standards,
            file: "work.txt".to_string(),
            line: 1,
            end_line: None,
            severity: findings::Severity::Should,
            summary: "one is never read".to_string(),
            failure_scenario: "a caller gets two".to_string(),
            evidence: None,
            instances: Vec::new(),
        };
        findings::record(&space, repo.path(), None, report, 5).unwrap();
        (state, repo, space)
    }

    #[test]
    fn give_marks_a_finding_the_worker_has_not_answered() {
        let (_state, repo, space) = found();

        let marked = give(&space, repo.path(), "F1", Some(Mark::Down), 7).unwrap();

        assert!(!marked.answered);
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        let log = fs::read_to_string(space.threads(&worktree).path()).unwrap();
        assert_eq!(
            log.lines().last().unwrap(),
            r#"{"record":"mark","on":"F1","at":7,"mark":"down"}"#
        );
        assert_eq!(marks(&space, &repo), [("F1".to_string(), Some(Mark::Down))]);
    }

    #[test]
    fn marked_says_what_a_mark_on_an_unanswered_finding_tells_the_worker() {
        let (_state, repo, space) = found();

        let texts = [Some(Mark::Up), Some(Mark::Down), Some(Mark::Question), None]
            .map(|mark| give(&space, repo.path(), "F1", mark, 7).unwrap().to_text());

        assert_eq!(
            texts,
            [
                "marked F1 👍: you agree with the finding, and your next submission tells the worker to fix it",
                "marked F1 👎: you dispute the finding, and your next submission tells the worker not to fix it",
                "marked F1 ❓: your next submission asks the worker to explain the finding",
                "took your mark off F1",
            ]
        );
    }

    #[test]
    fn a_mark_on_a_finding_lasts_until_the_worker_answers_and_the_next_is_on_the_answer() {
        let (_state, repo, space) = found();
        give(&space, repo.path(), "F1", Some(Mark::Question), 7).unwrap();

        answer(&space, &repo, "F1", 8);
        let after_the_answer = marks(&space, &repo);
        let marked = give(&space, repo.path(), "F1", Some(Mark::Down), 9).unwrap();

        assert_eq!(after_the_answer, []);
        assert!(marked.answered);
        assert_eq!(marked.to_text(), "marked the worker's answer to F1 👎");
    }

    #[test]
    fn give_refuses_a_finding_the_review_does_not_hold() {
        let (_state, repo, space) = found();

        let result = give(&space, repo.path(), "F7", Some(Mark::Up), 7);

        let error = result.unwrap_err();
        assert!(
            matches!(&error, Error::NoFinding { id, .. } if id == "F7"),
            "{error:?}"
        );
    }

    #[test]
    fn to_send_gives_a_thumb_up_only_on_a_finding_the_worker_was_not_handed() {
        let (_state, repo, space) = found();
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        let handed = BTreeSet::from(["F1".to_string()]);
        let ids = |handed: &BTreeSet<String>| -> Vec<String> {
            let entries: Vec<Entry> = space.threads(&worktree).read().unwrap().records;
            let sent = to_send(&entries, handed);
            sent.into_iter().map(|made| made.on).collect()
        };
        answer(&space, &repo, "C2", 6);
        give(&space, repo.path(), "C2", Some(Mark::Up), 7).unwrap();

        give(&space, repo.path(), "F1", Some(Mark::Up), 7).unwrap();
        let (up_handed, up_not_handed) = (ids(&handed), ids(&BTreeSet::new()));
        give(&space, repo.path(), "F1", Some(Mark::Down), 8).unwrap();
        let down_handed = ids(&handed);
        answer(&space, &repo, "F1", 9);
        give(&space, repo.path(), "F1", Some(Mark::Up), 10).unwrap();
        let up_on_an_answer = ids(&BTreeSet::new());

        assert_eq!(up_handed, Vec::<String>::new());
        assert_eq!(up_not_handed, ["F1"]);
        assert_eq!(down_handed, ["F1"]);
        assert_eq!(up_on_an_answer, Vec::<String>::new());
    }

    /// A second finding on line 1 of `work.txt`, which F1's thread then stands for or
    /// shows, by its severity.
    fn joined(space: &Space, repo: &TempDir, severity: findings::Severity) {
        let report = findings::Report {
            reviewer: findings::Reviewer::Adversary,
            file: "work.txt".to_string(),
            line: 1,
            end_line: None,
            severity,
            summary: "one is shadowed".to_string(),
            failure_scenario: "a caller gets the outer one".to_string(),
            evidence: None,
            instances: Vec::new(),
        };
        findings::record(space, repo.path(), None, report, 6).unwrap();
    }

    #[test]
    fn a_mark_is_on_its_thread_whichever_of_its_findings_names_it() {
        let (_state, repo, space) = found();
        joined(&space, &repo, findings::Severity::Note);

        let marked = give(&space, repo.path(), "F2", Some(Mark::Down), 7).unwrap();
        let before = marks(&space, &repo);
        answer(&space, &repo, "F2", 8);

        assert_eq!(marked.marking.on, "F1");
        assert_eq!(before, [("F1".to_string(), Some(Mark::Down))]);
        assert_eq!(marks(&space, &repo), []);
    }

    #[test]
    fn a_mark_stays_on_its_thread_when_a_more_serious_finding_joins_the_line() {
        let (_state, repo, space) = found();
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        give(&space, repo.path(), "F1", Some(Mark::Down), 7).unwrap();

        joined(&space, &repo, findings::Severity::Must);

        let entries: Vec<Entry> = space.threads(&worktree).read().unwrap().records;
        let shown = latest(&entries, "F2").map(|made| (made.on, made.mark));
        assert_eq!(shown, Some(("F2".to_string(), Mark::Down)));
        let sent: Vec<String> = to_send(&entries, &BTreeSet::new())
            .into_iter()
            .map(|made| made.on)
            .collect();
        assert_eq!(sent, ["F2"]);
    }

    #[test]
    fn marked_says_what_a_mark_does_on_a_finding_the_worker_already_has() {
        let (_state, repo, space) = found();
        let text = |mark, handed| {
            let marked = give(&space, repo.path(), "F1", Some(mark), 7).unwrap();
            Marked { handed, ..marked }.to_text()
        };

        assert_eq!(
            text(Mark::Up, false),
            "marked F1 👍: you agree with the finding, and your next submission tells the worker to fix it"
        );
        assert_eq!(
            text(Mark::Up, true),
            "marked F1 👍: you agree with the finding, which the worker already has to fix"
        );
        assert_eq!(
            text(Mark::Down, true),
            "marked F1 👎: you dispute the finding, and your next submission tells the worker not to fix it. The worker already has F1 to fix, so `heelr review follow-up F1 --now --body \"<why>\"` stops the fix sooner"
        );
    }

    #[test]
    fn says_tells_the_worker_what_a_mark_on_a_finding_asks_of_it() {
        let on_a_finding =
            [Mark::Up, Mark::Down, Mark::Question].map(|mark| mark.says(On::Finding));
        let on_an_answer = [Mark::Up, Mark::Down, Mark::Question].map(|mark| mark.says(On::Answer));

        assert_eq!(
            on_a_finding,
            [
                "the engineer agrees with the finding",
                "the engineer disputes the finding, so don't change the code for it, and reply `--wontfix`",
                "the engineer can't tell what the finding means, so explain it, change nothing for it, and reply `--answered`",
            ]
        );
        assert_eq!(
            on_an_answer,
            [
                "the answer settles it",
                "the engineer doesn't accept your answer",
                "the engineer can't tell what your answer means",
            ]
        );
    }

    /// A space, and a repository whose review has one round that holds `work.txt` with
    /// three lines.
    fn noted() -> (TempDir, TempDir, Space) {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
        review::start(&space, "sp1", repo.path(), None, 1).unwrap();
        (state, repo, space)
    }

    fn a_note(file: &str, line: u32) -> findings::Report {
        findings::Report {
            reviewer: findings::Reviewer::Security,
            file: file.to_string(),
            line,
            end_line: None,
            severity: Severity::Note,
            summary: "nobody checked its version".to_string(),
            failure_scenario: "a version with a known fault ships".to_string(),
            evidence: None,
            instances: Vec::new(),
        }
    }

    fn next_round(space: &Space, repo: &TempDir, file: &str, at: u64) {
        fs::write(repo.path().join(file), format!("round at {at}\n")).unwrap();
        review::start(space, "sp1", repo.path(), None, at).unwrap();
    }

    fn ids_before(space: &Space, repo: &TempDir, n: u32) -> Vec<String> {
        let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
        notes_before(space, &worktree, n)
            .unwrap()
            .into_iter()
            .map(|thread| thread.finding.id)
            .collect()
    }

    #[test]
    fn notes_before_lists_an_earlier_rounds_note_that_no_verifier_judged_and_no_worker_declined() {
        let (_state, repo, space) = noted();
        let should = findings::Report {
            severity: Severity::Should,
            ..a_note("work.txt", 2)
        };
        findings::record(&space, repo.path(), None, a_note("work.txt", 1), 2).unwrap();
        findings::record(&space, repo.path(), None, should, 3).unwrap();
        findings::record(&space, repo.path(), None, a_note("work.txt", 3), 4).unwrap();
        findings::reply(&space, repo.path(), "F3", Proposal::Wontfix, "kept", 5).unwrap();
        next_round(&space, &repo, "more.txt", 6);
        findings::record(&space, repo.path(), None, a_note("more.txt", 1), 7).unwrap();
        findings::vote(&space, repo.path(), "F4", false, "it's checked", false, 8).unwrap();
        next_round(&space, &repo, "last.txt", 9);
        findings::record(&space, repo.path(), None, a_note("last.txt", 1), 10).unwrap();

        let (third, first) = (ids_before(&space, &repo, 3), ids_before(&space, &repo, 1));

        assert_eq!(third, ["F1"]);
        assert_eq!(first, [] as [&str; 0]);
    }

    #[test]
    fn notes_before_leaves_out_a_note_whose_latest_mark_is_a_thumb_up() {
        let (_state, repo, space) = noted();
        for line in 1..=3 {
            findings::record(&space, repo.path(), None, a_note("work.txt", line), 2).unwrap();
        }
        give(&space, repo.path(), "F1", Some(Mark::Up), 3).unwrap();
        give(&space, repo.path(), "F2", Some(Mark::Down), 3).unwrap();
        give(&space, repo.path(), "F3", Some(Mark::Up), 3).unwrap();
        give(&space, repo.path(), "F3", None, 4).unwrap();
        next_round(&space, &repo, "more.txt", 5);

        let listed = ids_before(&space, &repo, 2);

        assert_eq!(listed, ["F2", "F3"]);
    }

    #[test]
    fn give_settles_a_note_with_a_thumb_up_that_goes_to_nobody() {
        let (_state, repo, space) = noted();
        findings::record(&space, repo.path(), None, a_note("work.txt", 1), 2).unwrap();
        let must = findings::Report {
            severity: findings::Severity::Must,
            ..a_note("work.txt", 2)
        };
        findings::record(&space, repo.path(), None, must, 3).unwrap();

        let marked = give(&space, repo.path(), "F1", Some(Mark::Up), 4).unwrap();
        give(&space, repo.path(), "F2", Some(Mark::Up), 4).unwrap();

        let entries = findings::entries(
            &space,
            &review::worktree_name(&git::root(repo.path()).unwrap()),
        )
        .unwrap();
        let sent: Vec<String> = to_send(&entries, &BTreeSet::new())
            .into_iter()
            .map(|latest| latest.on)
            .collect();
        assert!(marked.note);
        assert_eq!(
            marked.to_text(),
            "marked F1 👍: the note is settled, so later rounds don't list it"
        );
        assert_eq!(sent, ["F2"]);
    }
}
