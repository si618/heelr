//! `heelr review`: the rounds of a review. A round freezes a worktree's work as a commit,
//! so what was read stays as it was while the worker carries on, and the next round can
//! say what changed since.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::comments::{self, Comment};
use crate::error::{Error, advice};
use crate::findings::{self, Done, Reply, Reviewer, Thread};
use crate::fixes;
use crate::follow_ups::{self, Listed};
use crate::git::{self, Change};
use crate::marks::{self, LatestMark, Mark};
use crate::reviewers;
use crate::reviewing;
use crate::run::{self, worktree};
use crate::state::{Space, names};
use crate::submit::{self, Submission};
use crate::waiting::{self, Waiting};

pub use merged::Merged;

/// The version of the JSON that `heelr review` prints.
pub const SCHEMA: u32 = 1;

/// One round of a review, as a line of the worktree's review log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    /// Counted from 1.
    pub n: u32,
    /// When it was opened, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The top folder of the worktree it froze.
    pub root: PathBuf,
    /// The commit the review compares with. Every round of a review has the same one.
    pub base: String,
    /// How the base was chosen.
    pub base_from: BaseFrom,
    /// The commit that holds the worktree as the round froze it.
    pub snapshot: String,
    /// The ref that keeps the snapshot.
    pub reference: String,
    /// The commit `HEAD` was at. A repository with no commit has none.
    pub head: Option<String>,
    /// What the round holds from each base branch the branch has merged since the base. A
    /// round written before Heelr recorded it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<Merged>,
}

impl Round {
    /// The base branch the round holds the file at `path` as, when it holds it as one had it.
    pub fn from_base(&self, path: &str) -> Option<&Merged> {
        self.merges.iter().find(|merged| merged.holds(path))
    }

    /// The commit the round's rules come from: `REVIEW.md`, the `review` section of
    /// `.heelr.json`, and the instruction files the standards reviewer falls back to. It's
    /// [`rules_commit`] for the round's worktree, else the review's base.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the space's record of the worktree, its fixes, or its progress
    /// can't be read.
    pub fn rules_from(&self, space: &Space) -> anyhow::Result<String> {
        Ok(rules_commit(space, &self.root)?.unwrap_or_else(|| self.base.clone()))
    }
}

/// How a review's base was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaseFrom {
    /// `--base` named it.
    Given,
    /// It's where the branch left the others.
    BranchPoint,
    /// The branch has no commit of its own, so only uncommitted work is compared.
    Head,
    /// The repository has no commit.
    Empty,
}

/// What `heelr review start` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// A round was opened.
    Opened,
    /// Nothing differs from the base, so there's nothing to review and no round.
    NoChanges,
    /// Nothing changed since the last round, which is still the latest.
    Unchanged,
}

/// A round with the files it covers, as `heelr review start` and `heelr review show`
/// print it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Review {
    pub schema: u32,
    pub space: String,
    /// The name the review goes by: the worktree's folder name.
    pub worktree: String,
    pub outcome: Outcome,
    /// The latest round. `None` when no round was ever opened.
    pub round: Option<Round>,
    /// The files that differ between the base and the round's snapshot.
    pub files: Vec<Change>,
    /// The files that differ between the round before and this one. `None` in round 1.
    pub since_last: Option<Vec<Change>>,
    /// What the round's reviewers found, each with its verifiers' verdict.
    pub findings: Vec<Thread>,
    /// The reviewers that said they finished the round.
    pub reviewers: Vec<Done>,
    /// The reviewers that read the round, in the order it started them.
    pub read_by: Vec<Reviewer>,
    /// The comments and the findings with a change the worker agreed to make and holds
    /// until the engineer submits and asks for changes, by id.
    pub agreed: Vec<String>,
    /// The findings of earlier rounds that the worker declined to fix, which stay open for the
    /// engineer.
    pub declined: Vec<Thread>,
    /// The notes of earlier rounds that no verifier judged. A later round doesn't record
    /// a note again, so they're listed here for the engineer.
    pub notes_before: Vec<Thread>,
    /// What the engineer said about the round: each comment made on it.
    pub comments: Vec<Comment>,
    /// What the worker answered to those comments, the earliest first.
    pub replies: Vec<Reply>,
    /// What the engineer makes of the latest thing said in a thread, for each of the
    /// round's comments and findings with a mark.
    pub marks: Vec<LatestMark>,
    /// What the engineer said next on those comments and findings, each thread's earliest
    /// first.
    pub follow_ups: Vec<Listed>,
    /// Each submission that gave a verdict on the round or sent one of its comments. A
    /// comment that none names is still pending.
    pub submissions: Vec<Submission>,
    /// The comments still pending on an earlier round, which the next submission of this
    /// round sends with its own.
    pub pending_before: Vec<Comment>,
    /// The submissions that wait for a blocked worker, which the space's watcher sends
    /// once the worker isn't.
    pub waiting: Vec<Waiting>,
}

impl Review {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let Some(round) = &self.round else {
            return format!(
                "nothing to review in {}: no file differs from the base",
                self.worktree
            );
        };
        let mut text = match self.outcome {
            Outcome::Unchanged => format!(
                "round {} of the review of {} is still the latest: nothing changed since",
                round.n, self.worktree
            ),
            _ => format!("round {} of the review of {}", round.n, self.worktree),
        };
        let _ = write!(
            text,
            "\n{} since {} ({})",
            counted(self.files.len()),
            short(&round.base),
            round.base_from.words()
        );
        if let Some(since_last) = &self.since_last {
            let _ = write!(
                text,
                ", {} since round {}",
                counted(since_last.len()),
                round.n - 1
            );
        }
        for change in &self.files {
            let _ = write!(text, "\n  {}", line(change));
        }
        if !self.read_by.is_empty() {
            let _ = write!(text, "\nread by {}", findings::named(&self.read_by));
        }
        if !self.findings.is_empty() {
            let _ = write!(text, "\n{}", found(self.findings.len()));
        }
        for thread in &self.findings {
            let _ = write!(text, "\n  {}", thread.to_line());
            let replies: Vec<&Reply> = thread.replies.iter().collect();
            self.exchange(&mut text, &thread.finding.id, &replies);
        }
        if !self.declined.is_empty() {
            let _ = write!(
                text,
                "\n{} declined by the worker in an earlier round",
                found(self.declined.len())
            );
        }
        for thread in &self.declined {
            let _ = write!(text, "\n  {}", thread.to_line());
            if let Some(reply) = thread.reply_line() {
                let _ = write!(text, "\n    {reply}");
            }
        }
        if !self.notes_before.is_empty() {
            let _ = write!(
                text,
                "\n{} from an earlier round, which no verifier judges",
                match self.notes_before.len() {
                    1 => "1 note".to_string(),
                    notes => format!("{notes} notes"),
                }
            );
        }
        for thread in &self.notes_before {
            let _ = write!(
                text,
                "\n  {}, as round {} froze it",
                thread.to_line(),
                thread.finding.round
            );
            if let Some(reply) = thread.reply_line() {
                let _ = write!(text, "\n    {reply}");
            }
        }
        let sent = |comment: &&Comment| {
            self.submissions
                .iter()
                .any(|submission| submission.comments.contains(&comment.id))
        };
        let pending: Vec<&Comment> = self
            .comments
            .iter()
            .filter(|c| !c.asked && !sent(c))
            .collect();
        if !pending.is_empty() {
            let _ = write!(
                text,
                "\n{} pending on the round",
                match pending.len() {
                    1 => "1 comment".to_string(),
                    comments => format!("{comments} comments"),
                }
            );
        }
        // A comment's line, and under it what was said next in its thread.
        let list = |text: &mut String, comment: &Comment| {
            let _ = write!(text, "\n  {}", comment.to_line());
            let replies: Vec<&Reply> = self
                .replies
                .iter()
                .filter(|reply| reply.on == comment.id)
                .collect();
            self.exchange(text, &comment.id, &replies);
        };
        for comment in pending {
            list(&mut text, comment);
        }
        if !self.pending_before.is_empty() {
            let _ = write!(
                text,
                "\n{} pending from an earlier round, to go with the next submission",
                match self.pending_before.len() {
                    1 => "1 comment".to_string(),
                    comments => format!("{comments} comments"),
                }
            );
        }
        for comment in &self.pending_before {
            let _ = write!(
                text,
                "\n  {}, as round {} froze it",
                comment.to_line(),
                comment.round
            );
        }
        let asked: Vec<&Comment> = self.comments.iter().filter(|c| c.asked).collect();
        if !asked.is_empty() {
            let _ = write!(
                text,
                "\n{} asked",
                match asked.len() {
                    1 => "1 question".to_string(),
                    questions => format!("{questions} questions"),
                }
            );
        }
        for question in asked {
            list(&mut text, question);
        }
        for submission in &self.submissions {
            let _ = write!(text, "\nsubmission {}", submission.to_line());
            if let Some(kept) = self
                .waiting
                .iter()
                .find(|kept| kept.submission == submission.id)
            {
                let _ = write!(
                    text,
                    "\n  not sent yet: run `{}` was blocked, and the space's watcher sends it once the worker isn't",
                    kept.run
                );
            }
            let with = self
                .comments
                .iter()
                .filter(|comment| submission.comments.contains(&comment.id));
            for comment in with {
                list(&mut text, comment);
            }
        }
        if !self.agreed.is_empty() {
            let _ = write!(
                text,
                "\nthe worker agreed to change the code for {}, and holds it: `heelr review submit --verdict request-changes` has it make {}",
                self.agreed.join(", "),
                if self.agreed.len() == 1 {
                    "the change"
                } else {
                    "the changes"
                }
            );
        }
        for done in &self.reviewers {
            if let Some(reason) = &done.not_reviewed {
                let _ = write!(text, "\nnot reviewed by one reviewer: {reason}");
            }
        }
        text
    }
}

impl Review {
    /// What was said in the thread of the comment or the finding `id` after it, a line
    /// each: the worker's latest of `replies`, and your mark on it. A thread you followed
    /// up on has every answer and each follow-up, in order. A mark on a finding the worker
    /// hasn't answered comes first, and says what a thumb down does there.
    fn exchange(&self, text: &mut String, id: &str, replies: &[&Reply]) {
        let said: Vec<&Listed> = self
            .follow_ups
            .iter()
            .filter(|said| said.on == id)
            .collect();
        let first = if said.is_empty() {
            replies.len().saturating_sub(1)
        } else {
            0
        };
        let follow_ups_after = |answers: usize| {
            said.iter()
                .filter(move |said| said.after as usize == answers)
        };
        let marked = self.marks.iter().find(|made| made.on == id);
        let went = |made: &LatestMark| match &made.sent {
            Some(sent) => format!(", sent in submission {sent}"),
            None if made.asked => ", sent with your follow-up".to_string(),
            None => String::new(),
        };
        if let Some(made) = marked.filter(|_| replies.is_empty()) {
            let does = match made.mark {
                Mark::Up if made.goes => ": the worker is told to fix it",
                Mark::Up => "",
                Mark::Down => ": you dispute it, so the worker is told not to fix it",
                Mark::Question => ": the worker is asked to explain it",
            };
            let _ = write!(
                text,
                "\n    you marked the finding {}{does}{}",
                made.mark.emoji(),
                went(made)
            );
        }
        for said in follow_ups_after(0) {
            let _ = write!(text, "\n    {}", said.to_line());
        }
        for (at, reply) in replies.iter().enumerate().skip(first) {
            let _ = write!(
                text,
                "\n    the worker proposes {}: {}",
                reply.proposes.name(),
                reply.note
            );
            if let Some(made) = marked.filter(|_| at + 1 == replies.len()) {
                let _ = write!(
                    text,
                    "\n    you marked it {}{}",
                    made.mark.emoji(),
                    went(made)
                );
            }
            for said in follow_ups_after(at + 1) {
                let _ = write!(text, "\n    {}", said.to_line());
            }
        }
    }
}

/// The ids of a round's threads, for the marks and the follow-ups on them: its comments'
/// first, then the finding each of `threads` shows, then each of the earlier rounds'
/// `notes` the round lists.
pub(crate) fn thread_ids<'a>(
    comments: &'a [Comment],
    threads: &'a [Thread],
    notes: &'a [Thread],
) -> Vec<&'a str> {
    comments
        .iter()
        .map(|comment| comment.id.as_str())
        .chain(
            threads
                .iter()
                .chain(notes)
                .map(|thread| thread.finding.id.as_str()),
        )
        .collect()
}

impl BaseFrom {
    const fn words(self) -> &'static str {
        match self {
            Self::Given => "the base you gave",
            Self::BranchPoint => "where the branch started",
            Self::Head => "the last commit, so uncommitted work only",
            Self::Empty => "an empty repository",
        }
    }
}

fn counted(files: usize) -> String {
    match files {
        1 => "1 file changed".to_string(),
        files => format!("{files} files changed"),
    }
}

fn found(findings: usize) -> String {
    match findings {
        1 => "1 finding".to_string(),
        findings => format!("{findings} findings"),
    }
}

fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

pub(crate) fn line(change: &Change) -> String {
    let counts = match (change.added, change.deleted) {
        (Some(added), Some(deleted)) => format!("+{added} -{deleted}"),
        _ => "binary".to_string(),
    };
    match &change.old_path {
        Some(old) => format!("{} (was {old}) {counts}", change.path),
        None => format!("{} {counts}", change.path),
    }
}

/// The name a worktree's review goes by, which is also part of a ref and a file name: the
/// folder's name, with anything but letters, digits, `.`, `-`, and `_` as `-`. A name git
/// refuses in a ref, such as one that starts with a dot, gets `worktree-` in front.
pub fn worktree_name(root: &Path) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    let name: String = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| if plain(c) { c } else { '-' })
        .collect();
    let refused = name.is_empty()
        || name.starts_with('.')
        || name.ends_with('.')
        || name.ends_with(".lock")
        || name.contains("..");
    if refused {
        format!("worktree-{}", name.trim_matches('.').replace('.', "-"))
    } else {
        name
    }
}

/// The ref that keeps round `n` of the review of `worktree` in `space`. Refs belong to the
/// repository and not the worktree, so the name carries both.
pub fn reference(space: &str, worktree: &str, n: u32) -> String {
    format!("refs/heelr/{space}/{worktree}/round-{n}")
}

/// The rounds of the review of `worktree` in `space`, the oldest first, once the log's
/// first round is checked to be of the worktree at `root`. Two worktrees with one folder
/// name can't share a review.
pub(crate) fn rounds(space: &Space, worktree: &str, root: &Path) -> Result<Vec<Round>, Error> {
    let rounds: Vec<Round> = space.review(worktree).read()?.records;
    if let Some(first) = rounds.first()
        && first.root != root
    {
        return Err(Error::ReviewElsewhere {
            worktree: worktree.to_string(),
            root: first.root.clone(),
        });
    }
    Ok(rounds)
}

/// Every review in `space`, by its worktree's name, each with its rounds, the oldest first.
pub(crate) fn all(space: &Space) -> Result<Vec<(String, Vec<Round>)>, Error> {
    let mut reviews = Vec::new();
    for name in names(&space.reviews())? {
        let Some(worktree) = name.strip_suffix(".jsonl") else {
            continue;
        };
        // A review's other logs hold no rounds, so only its own log gets past here.
        let rounds: Vec<Round> = space.review(worktree).read()?.records;
        if !rounds.is_empty() {
            reviews.push((worktree.to_string(), rounds));
        }
    }
    Ok(reviews)
}

/// Opens the next round of the review of the worktree `folder` is in. `base` names the
/// commit to compare with, and only the first round takes one: without it the base is
/// where the branch started. A worktree that hasn't changed since its last round opens
/// none, and neither does one that doesn't differ from the base.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] or [`Error::NoWorkTree`] when `folder` isn't in a working
/// tree. Returns [`Error::ReviewHasBase`] when `base` is given after the first round, and
/// [`Error::NoCommit`] when it names no commit. Returns [`Error::State`] when the review's state
/// can't be read or written, and [`Error::Git`] when git fails to freeze or compare the worktree.
pub fn start(
    space: &Space,
    space_id: &str,
    folder: &Path,
    base: Option<&str>,
    at: u64,
) -> anyhow::Result<Review> {
    let root = git::root(folder)?;
    let worktree = worktree_name(&root);
    let rounds = rounds(space, &worktree, &root)?;
    let last = rounds.last();
    // Each git call costs a process, which is slow on Windows, so `HEAD` is read once.
    let head = git::head(&root)?;

    let (base, base_from) = match (last, base) {
        (Some(_), Some(_)) => {
            return Err(Error::ReviewHasBase {
                worktree: worktree.clone(),
            }
            .advise("leave out `--base`, which only a review's first round takes"));
        }
        (Some(last), None) => (last.base.clone(), last.base_from),
        (None, Some(given)) => {
            let commit = git::commit(&root, given)?.ok_or_else(|| Error::NoCommit {
                revision: given.to_string(),
                folder: root.clone(),
            })?;
            (commit, BaseFrom::Given)
        }
        (None, None) => guessed_base(&root, head.as_deref())?,
    };

    let n = last.map_or(1, |last| last.n + 1);
    let index = space
        .reviews()
        .join(format!("{worktree}.index.{}", std::process::id()));
    std::fs::create_dir_all(space.reviews()).map_err(|source| Error::State {
        path: space.reviews(),
        source,
    })?;
    let message = format!("heelr review of {worktree} in {space_id}, round {n}");
    let snapshot = git::freeze(&root, head.as_deref(), &index, &message)?;

    let report = |outcome, round: Option<Round>, files, since_last| Review {
        schema: SCHEMA,
        space: space_id.to_string(),
        worktree: worktree.clone(),
        outcome,
        round,
        files,
        since_last,
        findings: Vec::new(),
        reviewers: Vec::new(),
        read_by: Vec::new(),
        agreed: Vec::new(),
        declined: Vec::new(),
        notes_before: Vec::new(),
        comments: Vec::new(),
        replies: Vec::new(),
        marks: Vec::new(),
        follow_ups: Vec::new(),
        submissions: Vec::new(),
        pending_before: Vec::new(),
        waiting: Vec::new(),
    };
    let files = git::changes(&root, &base, &snapshot)?;
    if let Some(last) = last {
        let since_last = git::changes(&root, &last.snapshot, &snapshot)?;
        if since_last.is_empty() {
            let before = rounds.iter().rev().nth(1);
            let since_before = before
                .map(|before| git::changes(&root, &before.snapshot, &last.snapshot))
                .transpose()?;
            let mut unchanged = report(Outcome::Unchanged, Some(last.clone()), files, since_before);
            (unchanged.findings, unchanged.reviewers) =
                findings::threads(space, &worktree, last.n)?;
            unchanged.agreed = findings::agreed(&space.threads(&worktree).read()?.records);
            unchanged.read_by = findings::read_by(
                &unchanged.reviewers,
                &reviewers::of_round(space, &worktree, last.n)?,
            );
            unchanged.declined = declined_before(space, &worktree, last.n)?;
            unchanged.notes_before = marks::notes_before(space, &worktree, last.n)?;
            unchanged.comments = comments::of_round(space, &worktree, last.n)?;
            unchanged.replies = comments::replies(space, &worktree, &unchanged.comments)?;
            let ids = thread_ids(
                &unchanged.comments,
                &unchanged.findings,
                &unchanged.notes_before,
            );
            let handed = reviewing::handed_back(space, &worktree, &rounds)?;
            let (marks, follow_ups) = (
                marks::of(space, &worktree, &ids, &handed)?,
                follow_ups::of(space, &worktree, &ids)?,
            );
            (unchanged.marks, unchanged.follow_ups) = (marks, follow_ups);
            unchanged.submissions = submit::of_round(space, &worktree, last.n)?;
            unchanged.pending_before = submit::pending_before(space, &worktree, last.n)?;
            unchanged.waiting = waiting::of_worktree(space, &worktree)?;
            return Ok(unchanged);
        }
        let round = open(
            space,
            space_id,
            &worktree,
            &root,
            n,
            at,
            (base, base_from),
            (snapshot, head),
        )?;
        return Ok(report(
            Outcome::Opened,
            Some(round),
            files,
            Some(since_last),
        ));
    }
    if files.is_empty() {
        return Ok(report(Outcome::NoChanges, None, files, None));
    }
    let round = open(
        space,
        space_id,
        &worktree,
        &root,
        n,
        at,
        (base, base_from),
        (snapshot, head),
    )?;
    Ok(report(Outcome::Opened, Some(round), files, None))
}

/// Opens the next round of the review of the worktree at `root` over the work as it is
/// now, even when nothing changed since the last round, so fresh reviewers read it again.
/// `None` for a worktree with no round yet.
pub(crate) fn again(
    space: &Space,
    space_id: &str,
    root: &Path,
    at: u64,
) -> anyhow::Result<Option<Round>> {
    let worktree = worktree_name(root);
    let rounds = rounds(space, &worktree, root)?;
    let Some(last) = rounds.last() else {
        return Ok(None);
    };
    let n = last.n + 1;
    let head = git::head(root)?;
    let index = space
        .reviews()
        .join(format!("{worktree}.index.{}", std::process::id()));
    let message = format!("heelr review of {worktree} in {space_id}, round {n}");
    let snapshot = git::freeze(root, head.as_deref(), &index, &message)?;
    open(
        space,
        space_id,
        &worktree,
        root,
        n,
        at,
        (last.base.clone(), last.base_from),
        (snapshot, head),
    )
    .map(Some)
}

/// Names the snapshot, then records the round. The ref comes first, so a round in the log
/// always has its commit. Both happen under the log's lock, once the log is seen to hold
/// no round `n` yet: the watcher and a `heelr review start` can each count the same next
/// round, and the second ref would replace the first, whose snapshot `git gc` could then
/// drop. The one that comes second is refused, and names nothing.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a field of the round it records"
)]
fn open(
    space: &Space,
    space_id: &str,
    worktree: &str,
    root: &Path,
    n: u32,
    at: u64,
    (base, base_from): (String, BaseFrom),
    (snapshot, head): (String, Option<String>),
) -> anyhow::Result<Round> {
    let merges = merged::of(space, root, &base, head.as_deref(), &snapshot)?;
    let round = Round {
        n,
        at,
        root: root.to_path_buf(),
        base,
        base_from,
        snapshot,
        reference: reference(space_id, worktree, n),
        head,
        merges,
    };
    space.review(worktree).append_after(|rounds: Vec<Round>| {
        if rounds.iter().any(|held| held.n >= n) {
            return Err(Error::RoundOpened {
                worktree: worktree.to_string(),
                round: n,
            }
            .advise(advice::NO_ROUND));
        }
        git::name(root, &round.reference, &round.snapshot)?;
        Ok((Some(round.clone()), round))
    })
}

/// The commit Heelr recorded when `heelr run start --worktree` made the worktree at `root`,
/// before its worker could act, which a review of it reads its rules from. That's the
/// drover's `HEAD` when the run started, so an earlier worker that moved `main` reaches a
/// later run's rules, and the record is a file a worker can append to: PLAN.md's "What an
/// agent can get past" accepts both. Once the run starts, no ref names the commit,
/// because the worker can move any of them, a base branch's local ref and its
/// remote-tracking ref alike, to a commit of its own. So a rules change that lands on a
/// base branch mid-run applies from the next run.
///
/// The record counts only while it's still the worktree's: the run last delivered at `root`
/// is the run the record names, and that run hasn't started again since Heelr made the
/// worktree, which `heelr run start` records at the same time. A worktree made by hand
/// where an earlier run's worktree was, or a run started there again without
/// `--worktree`, has no such record. `None` for those and for a worktree Heelr didn't make,
/// whose review falls back to its base.
pub(crate) fn rules_commit(space: &Space, root: &Path) -> anyhow::Result<Option<String>> {
    let Some(made) = worktree::made_at(space, root)? else {
        return Ok(None);
    };
    let Some(delivered) = fixes::last_delivered(space, root)? else {
        return Ok(None);
    };
    let started = space
        .progress()
        .read::<run::Progress>()?
        .records
        .into_iter()
        .filter(|progress| progress.run == delivered && progress.text == run::STARTED)
        .map(|progress| progress.at)
        .max();
    let current = made.run == delivered && started.is_none_or(|at| at <= made.at);
    Ok(current.then_some(made.commit))
}

/// The commit the next round of the review of the worktree at `root` compares with: the
/// base its `rounds` share, or where the branch started when it has none.
pub(crate) fn next_base(root: &Path, rounds: &[Round]) -> anyhow::Result<String> {
    match rounds.last() {
        Some(last) => Ok(last.base.clone()),
        None => Ok(guessed_base(root, git::head(root)?.as_deref())?.0),
    }
}

fn guessed_base(root: &Path, head: Option<&str>) -> anyhow::Result<(String, BaseFrom)> {
    let point = git::branch_point(root, head)?;
    let from = match head {
        None => BaseFrom::Empty,
        Some(head) if head == point => BaseFrom::Head,
        Some(_) => BaseFrom::BranchPoint,
    };
    Ok((point, from))
}

/// The findings the worker declined in the rounds before round `n`. Round `n` lists its own.
fn declined_before(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Thread>> {
    let mut declined = findings::declined(space, worktree)?;
    declined.retain(|thread| thread.finding.round < n);
    Ok(declined)
}

/// The latest round of the review of the worktree `folder` is in, with its files. It
/// reads the round as it was frozen, whatever the worktree holds now.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] or [`Error::NoWorkTree`] when `folder` isn't in a working
/// tree, and [`Error::NoReview`] when its worktree has no round. Returns [`Error::State`] when the
/// review's state can't be read, and [`Error::Git`] when git can't compare the round with its base.
pub fn show(space: &Space, space_id: &str, folder: &Path) -> anyhow::Result<Review> {
    let root = git::root(folder)?;
    let worktree = worktree_name(&root);
    let rounds = rounds(space, &worktree, &root)?;
    let Some(last) = rounds.last() else {
        return Err(Error::NoReview { worktree }.advise(advice::NO_REVIEW));
    };
    let before = rounds.iter().rev().nth(1);
    let (findings, reviewers) = findings::threads(space, &worktree, last.n)?;
    let comments = comments::of_round(space, &worktree, last.n)?;
    let notes_before = marks::notes_before(space, &worktree, last.n)?;
    let ids = thread_ids(&comments, &findings, &notes_before);
    let handed = reviewing::handed_back(space, &worktree, &rounds)?;
    let (marks, follow_ups) = (
        marks::of(space, &worktree, &ids, &handed)?,
        follow_ups::of(space, &worktree, &ids)?,
    );
    Ok(Review {
        findings,
        read_by: findings::read_by(&reviewers, &reviewers::of_round(space, &worktree, last.n)?),
        agreed: findings::agreed(&space.threads(&worktree).read()?.records),
        reviewers,
        declined: declined_before(space, &worktree, last.n)?,
        notes_before,
        replies: comments::replies(space, &worktree, &comments)?,
        marks,
        follow_ups,
        comments,
        submissions: submit::of_round(space, &worktree, last.n)?,
        pending_before: submit::pending_before(space, &worktree, last.n)?,
        waiting: waiting::of_worktree(space, &worktree)?,
        schema: SCHEMA,
        space: space_id.to_string(),
        worktree,
        outcome: Outcome::Opened,
        files: git::changes(&root, &last.base, &last.snapshot)?,
        since_last: before
            .map(|before| git::changes(&root, &before.snapshot, &last.snapshot))
            .transpose()?,
        round: Some(last.clone()),
    })
}

pub mod merged;
#[cfg(test)]
mod tests;
