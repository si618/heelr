//! A thread of a review: a comment of the engineer's or a finding of a reviewer's, what was
//! said in it since, what the engineer decided, and what it waits for. It's worked out from
//! the review's threads log each time it's read. Findings that the verifiers say are one
//! defect are one thread, which any of their ids names.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::Serialize;

use crate::comments::{self, Comment, Side};
use crate::error::{Error, advice};
use crate::findings::{self, Entry, Judged, MUST_FIX, Proposal, Reply, Severity, Verdict};
use crate::record::{Action, Decision, Finish, Mark};
use crate::text::{fence, one_line, under_label};

/// How a thread that the engineer left as it is says so.
pub(crate) const LEFT: &str = "left as it is";

/// How a thread that the worker fixed says so.
pub(crate) const FIXED: &str = "fixed";

/// How a thread says the worker marked it fixed with nobody asking.
const MARKED: &str = "the worker marked it fixed";

/// What a thread waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ThreadGroup"))]
pub enum Group {
    /// The engineer has to decide it.
    Decide,
    /// What the engineer said in it goes when they finish the review.
    Sending,
    /// The worker says it's fixed, and nobody asked for that. It's a claim, so it stays in sight.
    Marked,
    /// The worker has it to fix or to answer.
    Waiting,
    /// Nobody has to act on it.
    Settled,
}

/// Who said something in a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Who {
    Engineer,
    /// The drover, for what it says the engineer told it.
    Drover,
    Worker,
}

/// One thing said in a thread after what it starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ThreadTurn"))]
pub struct Said {
    pub who: Who,
    /// What they did, to go after who they are, such as ``replied `fixed` ``.
    pub did: String,
    /// Their words. A decision with no note has none.
    pub body: String,
    pub at: u64,
    /// Whether it waits to be sent, so the worker hasn't been told it.
    #[serde(skip)]
    pub(crate) waits: bool,
}

/// What the engineer last decided, and the submission that sent it, if one has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Made {
    #[serde(flatten)]
    pub made: Decision,
    pub sent: Option<String>,
}

impl Made {
    /// Whether it goes when the engineer finishes the review.
    pub(crate) fn waits(&self) -> bool {
        self.sent.is_none() && !self.made.is_passed_on()
    }
}

/// A thread, as `heelr review diff` and `heelr review show` give it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Thread {
    /// `C1` or `F1`.
    pub id: String,
    /// Every id that names it: its own, and those of the findings it stands for.
    #[serde(skip)]
    pub ids: Vec<String>,
    /// Who it's from: `you`, or the reviewer.
    pub from: String,
    pub round: u32,
    /// The file it's on. A thread on the overview has none.
    pub file: Option<String>,
    pub side: Side,
    /// The first line it's on. A thread on a whole file has none.
    pub line: Option<u32>,
    pub end_line: Option<u32>,
    /// What it says: a finding's summary, or a comment's body.
    pub claim: String,
    /// The change the worker suggests, until it's made.
    pub suggests: Option<String>,
    pub group: Group,
    /// The group in words that name what happened.
    pub state: String,
    pub decision: Option<Made>,
    /// Whether a question in it has no answer yet.
    pub asking: bool,
    /// Whether the worker answered the engineer, who hasn't opened the answer.
    pub unopened: bool,
    pub said: Vec<Said>,
    /// When the worker last answered.
    #[serde(skip)]
    pub(crate) answered_at: Option<u64>,
    /// When the worker last said it fixed it.
    #[serde(skip)]
    pub(crate) fixed_at: Option<u64>,
    /// When the drover or a submission last gave the worker the fix. None once the worker is
    /// told to leave it.
    #[serde(skip)]
    pub(crate) given_at: Option<u64>,
    /// When a question in it last went to the worker.
    #[serde(skip)]
    pub(crate) asked_at: Option<u64>,
    /// Whether the worker has it to fix, whatever decision waits to be sent.
    #[serde(skip)]
    pub(crate) owed: bool,
    /// Whether the worker's answer to the latest thing it was given is that it's fixed.
    #[serde(skip)]
    pub(crate) fixed: bool,
    /// Whether the engineer's last word in it is a decision, with no question after.
    #[serde(skip)]
    pub(crate) decided_last: bool,
    /// Whether the worker was ever given it to fix, by Heelr or by the engineer.
    #[serde(skip)]
    pub(crate) was_given: bool,
    /// Whether the worker marked it fixed with nobody asking, and nobody has decided it since.
    #[serde(skip)]
    pub(crate) is_marked: bool,
    /// The finding it starts with, with its verifiers' answers.
    pub finding: Option<Judged>,
    /// The comment it starts with.
    pub comment: Option<Comment>,
}

/// Where a thread stands, as the log is read from its start.
#[derive(Default)]
struct Standing {
    decision: Option<Made>,
    /// The worker has it to fix.
    owed: bool,
    asking: bool,
    unopened: bool,
    /// The engineer has said something in it, so an answer is to them.
    engaged: bool,
    fixed: bool,
    /// The worker says it's fixed, and nobody asked for that.
    marked: bool,
    left: bool,
    /// The engineer's last word in it is a decision, made or sent after anything they asked.
    decided_last: bool,
    /// A mark or a follow-up in it was never sent, which only an older log holds.
    unsent: bool,
    /// The engineer's own comment, until a submission sends it.
    pending: bool,
    last: Option<(Proposal, String)>,
    /// When the latest answer was made.
    answered: Option<u64>,
    /// When the latest answer that says it's fixed was made.
    fixed_at: Option<u64>,
    /// When the worker was last given the fix. None once it's told to leave it.
    given_at: Option<u64>,
    /// When a question in it last went to the worker.
    asked_at: Option<u64>,
}

impl Standing {
    /// The engineer decided or asked, having read the answer made at `read`.
    fn engage(&mut self, read: Option<u64>) {
        self.engaged = true;
        self.decided_last = false;
        self.unopened = !is_latest(self.answered, read);
    }

    /// The worker was given what the engineer decided at `at`.
    fn given(&mut self, action: Action, at: u64) {
        let leaves = action == Action::Leave;
        (self.marked, self.decided_last) = (false, true);
        (self.owed, self.left, self.fixed) = (!leaves, leaves, false);
        // A change the engineer turned down is no longer suggested.
        if leaves {
            self.last = None;
        }
        self.given_at = (!leaves).then_some(at);
    }

    fn replied(&mut self, reply: &Reply) {
        let proposes = reply.proposes;
        let marks = reply.unasked && !self.left;
        // A mark on one the engineer left asks nobody to look again, unless they reopened it.
        if reply.unasked && self.left && !self.reopened() {
            return;
        }
        self.marked = marks || (self.marked && proposes == Proposal::Answered);
        // A mark answers nothing the worker was asked for.
        if !reply.unasked {
            self.answered_fix(proposes);
        }
        self.asking = false;
        self.unsent = false;
        self.unopened = self.engaged;
        self.last = Some((proposes, reply.note.clone()));
    }

    /// Whether the engineer has since asked about it, or chosen a `Fix it` that waits to be sent.
    fn reopened(&self) -> bool {
        let mut chosen = self.decision.iter().filter(|made| made.waits());
        self.asking || chosen.any(|made| made.made.action == Action::Fix)
    }

    /// The worker answered what it was given to fix, if anything, with `proposes`.
    fn answered_fix(&mut self, proposes: Proposal) {
        // An answer to a question changes nothing about a fix the worker still has to make.
        let only_answers =
            self.asking && matches!(proposes, Proposal::Answered | Proposal::WillChange);
        self.owed = self.owed && only_answers;
        self.fixed = match proposes {
            Proposal::Fixed => true,
            Proposal::Answered => self.fixed && self.asking,
            Proposal::Wontfix | Proposal::WillChange => false,
        };
    }

    /// What it waits for, and the words that say so.
    fn group(&self, finding: Option<&Judged>, asked: bool) -> (Group, &'static str) {
        let last = self.last.as_ref().map(|(proposes, _)| *proposes);
        if self.decision.as_ref().is_some_and(Made::waits) || self.pending {
            return (Group::Sending, "sent when you finish the review");
        }
        if self.asking {
            return (Group::Waiting, "waiting for an answer");
        }
        if self.owed {
            return (Group::Waiting, "the worker has it to fix");
        }
        if self.unsent {
            return (Group::Decide, "what you said was never sent");
        }
        if self.marked {
            return (Group::Marked, MARKED);
        }
        if last == Some(Proposal::WillChange) {
            return (Group::Decide, "the worker suggests a change");
        }
        if self.fixed {
            return (Group::Settled, FIXED);
        }
        // The engineer asked about it again, and nobody else said whether it's real.
        let reopened = !self.decided_last && finding.is_some_and(must_be_judged);
        if self.left && !reopened {
            return (Group::Settled, LEFT);
        }
        if last == Some(Proposal::Wontfix) {
            return (Group::Decide, "the worker left it as it is");
        }
        let read = !self.unopened;
        match finding.map(|judged| (judged.verdict, judged.finding.severity)) {
            None if asked && read => (Group::Settled, "answered"),
            Some((Verdict::Rejected, _)) if read && self.decision.is_none() => {
                (Group::Settled, "not a real problem")
            }
            _ if last.is_some() => (Group::Decide, "answered"),
            Some((Verdict::PreExisting, _)) => (Group::Decide, "there before this run"),
            Some((Verdict::CantTell, _)) => (Group::Decide, Verdict::CantTell.words()),
            Some((Verdict::Unverified, Severity::Note)) => {
                (Group::Decide, "a note, which nobody can check")
            }
            Some((Verdict::Unverified, _)) => (Group::Decide, "not verified"),
            _ => (Group::Decide, "to decide"),
        }
    }
}

/// Whether no verifier judged it, and it would go to the worker if one confirmed it.
fn must_be_judged(judged: &Judged) -> bool {
    judged.verdict == Verdict::Unverified && judged.finding.severity >= MUST_FIX
}

/// Whether the answer made at `read` is the latest, which was made at `answered`. With none
/// named, it is.
fn is_latest(answered: Option<u64>, read: Option<u64>) -> bool {
    answered.is_none() || read.is_none() || answered == read
}

/// The commit a worker named, to go after what it says it did. It's empty with none.
fn in_commit(commit: Option<&str>) -> String {
    let short = commit.map(|sha| sha.get(..7).unwrap_or(sha));
    short.map_or_else(String::new, |sha| format!(" in {sha}"))
}

/// The thread that starts with `finding` or `comment`, one of which is there. `handed` says
/// whether Heelr gave the finding to the worker to fix.
fn thread(
    entries: &[Entry],
    finding: Option<Judged>,
    comment: Option<&Comment>,
    handed: bool,
) -> Thread {
    let ids: Vec<String> = match (&finding, comment) {
        (Some(judged), _) => judged.ids().cloned().collect(),
        (None, comment) => comment.iter().map(|comment| comment.id.clone()).collect(),
    };
    let asked = comment.is_some_and(|comment| comment.asked);
    let mut now = Standing {
        owed: handed,
        asking: asked,
        asked_at: comment.filter(|_| asked).map(|comment| comment.at),
        engaged: comment.is_some(),
        pending: comment.is_some() && !asked,
        ..Standing::default()
    };
    let is_note = finding
        .as_ref()
        .is_some_and(|judged| judged.finding.severity == Severity::Note);
    let mut said = Vec::new();
    let say = |said: &mut Vec<Said>, who, did: String, body: &str, at, waits| {
        said.push(Said {
            who,
            did,
            body: body.to_string(),
            at,
            waits,
        });
    };
    let mut marked_up = false;
    let mut marked_in = String::new();
    for entry in entries {
        match entry {
            Entry::Reply(reply) if ids.contains(&reply.on) => {
                now.replied(reply);
                now.answered = Some(reply.at);
                if reply.proposes == Proposal::Fixed {
                    now.fixed_at = Some(reply.at);
                }
                let commit = in_commit(reply.commit.as_deref());
                let did = if reply.unasked {
                    marked_in.clone_from(&commit);
                    format!("marked it fixed{commit}")
                } else {
                    format!("replied `{}`{commit}", reply.proposes.name())
                };
                say(&mut said, Who::Worker, did, &reply.note, reply.at, false);
            }
            Entry::Question(question) if ids.contains(&question.on) => {
                let did = if question.asked {
                    (now.asking, now.asked_at) = (true, Some(question.at));
                    "asked"
                } else {
                    now.unsent = true;
                    "followed up"
                };
                now.engage(question.read);
                let (did, at) = (did.to_string(), question.at);
                say(
                    &mut said,
                    Who::Engineer,
                    did,
                    &question.body,
                    at,
                    !question.asked,
                );
            }
            Entry::Decision(made) if ids.contains(&made.on) => {
                // The drover can't say which answer the engineer read, so one stays unopened.
                if made.relayed.is_some() {
                    now.engaged = true;
                } else {
                    now.engage(made.read);
                }
                (now.unsent, now.decided_last) = (false, true);
                let mut body = made.note.clone().unwrap_or_default();
                if let Some(kind) = &made.kind {
                    let gap = if body.is_empty() { "" } else { "\n\n" };
                    let _ = write!(body, "{gap}Don't raise this kind again: {kind}");
                }
                let name = made.action.name();
                let (who, did) = match made.relayed {
                    None => (Who::Engineer, format!("chose `{name}`")),
                    Some(relayed) if relayed.passed_on => {
                        (Who::Drover, format!("recorded `{name}` and passed it on"))
                    }
                    Some(_) => (Who::Drover, format!("recorded `{name}`")),
                };
                let passed_on = made.is_passed_on();
                say(&mut said, who, did, &body, made.at, !passed_on);
                if passed_on {
                    now.given(made.action, made.at);
                }
                now.decision = Some(Made {
                    made: made.clone(),
                    sent: None,
                });
            }
            Entry::Opened(opened) if ids.contains(&opened.on) => now.unopened = false,
            Entry::Mark(marking) if ids.contains(&marking.on) => {
                (now.engaged, now.unopened, now.decided_last) = (true, false, false);
                marked_up = marking.mark == Some(Mark::Up);
                now.unsent = marking.mark.is_some() && !marked_up;
                if is_note {
                    now.left = marked_up;
                }
                if let Some(mark) = marking.mark {
                    let did = format!("marked it {}", mark.emoji());
                    say(&mut said, Who::Engineer, did, "", marking.at, false);
                }
            }
            Entry::Submission(sent) => {
                let names = |listed: &[String]| listed.iter().any(|on| ids.contains(on));
                if names(&sent.comments) {
                    now.pending = false;
                    let action = comment.map_or(Action::Fix, |comment| comment.action);
                    now.given(action, sent.at);
                }
                if names(&sent.decisions)
                    && let Some(made) = &mut now.decision
                {
                    made.sent = Some(sent.id.clone());
                    let action = made.made.action;
                    now.given(action, sent.at);
                    said.iter_mut().for_each(|it| it.waits = false);
                }
                // A thumb up that went asked for the fix. Anything else asked for an answer.
                if names(&sent.marks) || names(&sent.follow_ups) {
                    now.unsent = false;
                    said.iter_mut().for_each(|it| it.waits = false);
                    if marked_up && !names(&sent.follow_ups) {
                        (now.owed, now.given_at) = (true, Some(sent.at));
                    } else {
                        (now.asking, now.asked_at) = (true, Some(sent.at));
                    }
                }
                if names(&sent.agreed) && sent.finish == Finish::Send {
                    (now.owed, now.last, now.given_at) = (true, None, Some(sent.at));
                }
            }
            _ => {}
        }
    }
    // What the verifiers rejected has nothing to fix.
    now.marked &= finding
        .as_ref()
        .is_some_and(|judged| judged.verdict != Verdict::Rejected);
    let (group, state) = now.group(finding.as_ref(), asked);
    let state = match group {
        Group::Marked => format!("{state}{marked_in}"),
        _ => state.to_string(),
    };
    let suggests = now
        .last
        .filter(|(proposes, _)| *proposes == Proposal::WillChange)
        .map(|(_, note)| note);
    let place = finding.as_ref().map(|judged| &judged.finding);
    Thread {
        id: ids.first().cloned().unwrap_or_default(),
        from: place.map_or_else(|| "you".to_string(), |found| found.reviewer.title()),
        round: place.map_or_else(|| comment.map_or(0, |it| it.round), |found| found.round),
        file: place.map_or_else(
            || comment.and_then(|it| it.file.clone()),
            |found| Some(found.file.clone()),
        ),
        side: comment.map_or(Side::New, |it| it.side),
        line: place.map_or_else(|| comment.and_then(|it| it.line), |found| Some(found.line)),
        end_line: place.map_or_else(
            || comment.and_then(|it| it.end_line),
            |found| Some(found.end_line),
        ),
        claim: place.map_or_else(
            || comment.map(|it| it.body.clone()).unwrap_or_default(),
            |found| found.summary.clone(),
        ),
        ids,
        suggests,
        group,
        state,
        decision: now.decision,
        asking: now.asking,
        unopened: now.unopened,
        said,
        answered_at: now.answered,
        fixed_at: now.fixed_at,
        given_at: now.given_at,
        asked_at: now.asked_at,
        owed: now.owed,
        fixed: now.fixed,
        decided_last: now.decided_last,
        was_given: handed || now.given_at.is_some(),
        is_marked: now.marked,
        finding,
        comment: comment.cloned(),
    }
}

/// Every thread in `entries`, in the order the log holds them. `handed` are the findings
/// Heelr gave the worker to fix.
pub(crate) fn all(entries: &[Entry], handed: &BTreeSet<String>) -> Vec<Thread> {
    let judged: Vec<Judged> = findings::every_thread(entries).collect();
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Comment(comment) => Some(thread(entries, None, Some(comment), false)),
            Entry::Finding(finding) => {
                let judged = judged.iter().find(|it| it.finding.id == finding.id)?;
                let given = judged.ids().any(|id| handed.contains(id));
                Some(thread(entries, Some(judged.clone()), None, given))
            }
            _ => None,
        })
        .collect()
}

/// The heading over the earlier threads that wait for someone.
const OPEN_EARLIER: &str = "still open from an earlier round";

/// The heading over the earlier threads that [`Thread::left_by_drover`] accepts.
const LEFT_EARLIER: &str = "left by the drover in an earlier round, and not decided in the review";

/// The heading over the earlier threads that the worker marked fixed with nobody asking.
const MARKED_EARLIER: &str = "marked fixed by the worker, from an earlier round";

/// The heading over the earlier threads that nobody has to act on, which show until they're read.
const SETTLED_EARLIER: &str = "settled, from an earlier round";

/// Those of `threads` from a round other than `n`, under a heading each. A heading with none is
/// left out.
pub(crate) fn of_earlier(threads: &[Thread], n: u32) -> Vec<(&'static str, Vec<&Thread>)> {
    let heading = |thread: &Thread| match thread.group {
        _ if thread.left_by_drover() => LEFT_EARLIER,
        Group::Marked => MARKED_EARLIER,
        Group::Settled => SETTLED_EARLIER,
        Group::Decide | Group::Sending | Group::Waiting => OPEN_EARLIER,
    };
    [OPEN_EARLIER, MARKED_EARLIER, LEFT_EARLIER, SETTLED_EARLIER]
        .into_iter()
        .map(|name| {
            let under = threads
                .iter()
                .filter(|it| it.round != n && heading(it) == name);
            (name, under.collect::<Vec<_>>())
        })
        .filter(|(_, under)| !under.is_empty())
        .collect()
}

/// Whether a view of round `n` shows `thread`: it's the round's own, or it's an earlier one
/// that isn't over, or that the engineer hasn't decided.
pub(crate) fn shown_in(thread: &Thread, n: u32) -> bool {
    let over = thread.group == Group::Settled && !thread.unopened && !thread.left_by_drover();
    thread.round == n || (thread.round < n && !over)
}

/// The ids of each thread that `entries` hold a latest decision in for which `is` is true.
pub(crate) fn decided(entries: &[Entry], is: fn(&Decision) -> bool) -> BTreeSet<String> {
    all(entries, &BTreeSet::new())
        .into_iter()
        .filter(|thread| thread.decision.as_ref().is_some_and(|made| is(&made.made)))
        .flat_map(|thread| thread.ids)
        .collect()
}

/// The ids of each thread the worker marked fixed with nobody asking.
pub(crate) fn marked(entries: &[Entry]) -> BTreeSet<String> {
    all(entries, &BTreeSet::new())
        .into_iter()
        .filter(|thread| thread.is_marked)
        .flat_map(|thread| thread.ids)
        .collect()
}

/// The thread that `id` names.
pub(crate) fn find(entries: &[Entry], id: &str, worktree: &str) -> anyhow::Result<Thread> {
    find_among(all(entries, &BTreeSet::new()), id, worktree)
}

/// The one of `threads` that `id` names.
pub(crate) fn find_among(threads: Vec<Thread>, id: &str, worktree: &str) -> anyhow::Result<Thread> {
    threads
        .into_iter()
        .find(|thread| thread.ids.iter().any(|name| name == id))
        .ok_or_else(|| {
            let (id, worktree) = (id.to_string(), worktree.to_string());
            if id.starts_with('C') {
                Error::NoComment { id, worktree }.advise(advice::NO_COMMENT)
            } else {
                Error::NoFinding { id, worktree }.advise(advice::NO_FINDING)
            }
        })
}

impl Thread {
    /// Whether the engineer who read the answer made at `read` has read the latest one.
    pub(crate) fn has_read(&self, read: Option<u64>) -> bool {
        let latest = self.said.iter().rfind(|said| said.who == Who::Worker);
        is_latest(latest.map(|said| said.at), read)
    }

    /// Whether it's left as it is on the drover's word alone. Heelr can't check that the
    /// engineer said it.
    pub(crate) fn left_by_drover(&self) -> bool {
        let decided = self.decision.as_ref();
        self.state == LEFT && decided.is_some_and(|made| made.made.is_passed_on())
    }

    /// Whether it's a finding with `verdict` that would go to the worker if one had confirmed it.
    fn is_open_as(&self, verdict: Verdict) -> bool {
        let judged = self.finding.as_ref();
        judged.is_some_and(|it| it.verdict == verdict && it.finding.severity >= MUST_FIX)
    }

    /// Whether it waits for the engineer because a verifier couldn't tell.
    pub(crate) fn is_unsettled(&self) -> bool {
        self.group == Group::Decide && self.is_open_as(Verdict::CantTell)
    }

    /// Whether no verifier judged it, and neither the engineer's last word nor a fix the worker has
    /// or made covers it. docs/review.md: "The watcher's part as built".
    pub(crate) fn lacks_verdict(&self) -> bool {
        // The worker declining or answering a `Fix it` puts the thread back in `decide`.
        let stands = !matches!(self.group, Group::Decide | Group::Marked);
        let is_covered = self.owed || self.fixed || (self.decided_last && stands);
        !is_covered && self.finding.as_ref().is_some_and(must_be_judged)
    }

    /// Whether the engineer decided what a verifier couldn't tell on, and hasn't sent it.
    pub(crate) fn settles_when_sent(&self) -> bool {
        self.group == Group::Sending && self.is_open_as(Verdict::CantTell)
    }

    /// Whether the engineer's words in it that wait to be sent ask for a change. None when
    /// nothing in it waits.
    pub(crate) fn sends_fix(&self) -> Option<bool> {
        if self.group != Group::Sending {
            return None;
        }
        Some(match (&self.decision, &self.comment) {
            (Some(made), _) => made.made.action.is_fix(),
            (None, Some(comment)) => comment.action.is_fix(),
            (None, None) => false,
        })
    }

    /// What the engineer asked not to be raised again, once the worker was told.
    pub(crate) fn kind_left(&self) -> Option<&str> {
        if self.group == Group::Sending {
            return None;
        }
        match (&self.decision, &self.comment) {
            (Some(made), _) => made.made.kind.as_deref(),
            (None, Some(comment)) => comment.kind.as_deref(),
            (None, None) => None,
        }
    }

    /// Where it is, as a person reads it.
    pub(crate) fn place(&self) -> String {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => format!("{file}:{line}"),
            (Some(file), None) => file.clone(),
            (None, _) => "the round".to_string(),
        }
    }

    /// The lines a person reads in a terminal: the thread, and what was said in it.
    pub fn to_lines(&self) -> String {
        let judged = self.finding.as_ref().map_or_else(String::new, |judged| {
            format!(
                " {} ({})",
                judged.finding.severity.name(),
                judged.verdict.words()
            )
        });
        let mut text = format!(
            "{}{judged} at {}: {}\n    {}",
            self.id,
            self.place(),
            one_line(&self.claim),
            self.state
        );
        let unsettled = self.finding.iter().flat_map(Judged::unsettled_by);
        for reason in unsettled {
            let _ = write!(text, "\n    a verifier couldn't tell: {}", one_line(reason));
        }
        for said in &self.said {
            let who = match said.who {
                Who::Engineer => "you",
                Who::Drover => "the drover",
                Who::Worker => "the worker",
            };
            let _ = write!(text, "\n    {who} {}", said.did);
            if said.who == Who::Drover {
                text.push_str(", quoting you");
            }
            if !said.body.is_empty() {
                let _ = write!(text, ": {}", one_line(&said.body));
            }
        }
        text
    }

    /// The thread as its worker reads it, under a heading at `level`: where it is, what it
    /// says, its code, and what was said since, in order. `n` is the round the worker is told
    /// of, so a thread from another says which. Each turn that `tells` refuses is left out.
    pub(crate) fn exchange(&self, n: u32, level: &str, tells: fn(&Said) -> bool) -> String {
        let mut text = String::new();
        let mut code = None;
        if let Some(comment) = &self.comment {
            let _ = write!(
                text,
                "{level} {}: {}\n\nThe engineer said:\n\n{}\n",
                comment.id,
                comments::place(comment, n),
                comment.body
            );
            code.clone_from(&comment.code);
        } else if let Some(Judged { finding, .. }) = &self.finding {
            let mut place = if finding.end_line > finding.line {
                format!("`{}:{}-{}`", finding.file, finding.line, finding.end_line)
            } else {
                format!("`{}:{}`", finding.file, finding.line)
            };
            if finding.round != n {
                let _ = write!(place, ", as round {} froze it", finding.round);
            }
            let _ = write!(
                text,
                "{level} {}: {place}\n\nThe {} found, as `{}`:\n\n{}\n\nFailure scenario:{}\n",
                finding.id,
                finding.reviewer.title(),
                finding.severity.name(),
                one_line(&finding.summary),
                under_label(&finding.failure_scenario)
            );
            code = Some(finding.code.clone());
        }
        if let Some(code) = code {
            let fence = fence(&code);
            let _ = write!(text, "\n{fence}\n{code}\n{fence}\n");
        }
        for said in self.said.iter().filter(|it| tells(it)) {
            let who = match said.who {
                Who::Engineer => "The engineer",
                Who::Drover => "Quoting the engineer, the drover",
                Who::Worker => "You",
            };
            if said.body.is_empty() {
                let _ = write!(text, "\n{who} {}.\n", said.did);
            } else {
                let _ = write!(text, "\n{who} {}:\n\n{}\n", said.did, said.body);
            }
        }
        text
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
