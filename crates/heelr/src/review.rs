//! `heelr review`: the rounds of a review. A round freezes a worktree's work as a commit,
//! so what was read stays as it was while the worker carries on, and the next round can
//! say what changed since.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::change::Change as Kind;
use crate::error::{Error, advice};
use crate::findings::{self, Done, Reviewer};
use crate::finish;
use crate::fixes;
use crate::git::{self, Change, Frozen, HeldBack};
use crate::reviewers;
use crate::reviewing::{self, Standing};
use crate::run::{self, included, worktree};
use crate::state::{Space, names};
use crate::submit::{self, Submission};
use crate::text::for_terminal;
use crate::threads::{self, Thread};
use crate::waiting::{self, Waiting};

pub use crate::state::worktree_name;
pub use after::After;
pub use commits::{Brought, Commit, Commits};
pub use merged::Merged;
pub use summary::{Size, Summary};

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
    /// The commit the round compares with. A run's rounds share one, and each round of a pull
    /// request has its own.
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
    /// The commit the run's own change is the diff from: the newest one merged in, when it holds
    /// the base and every other one. Older rounds have none, and compare with the base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_from: Option<String>,
    /// Without `own_from`, the files the engineer's side leaves out, because their change is a
    /// base branch's work alone. Older rounds leave none out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    /// How large the run's own change is. A round written before Heelr recorded it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Size>,
    /// The commits the round brought. Older rounds have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commits: Option<Brought>,
    /// The new files the round holds back, so no reviewer reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<HeldBack>,
    /// The files `--include` named in this round or an earlier one, which no round after it
    /// holds back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included: Vec<String>,
}

/// What the review whose rounds are `rounds` reads.
pub(crate) fn change_of(rounds: &[Round]) -> Kind {
    rounds.last().map_or(Kind::Run, Round::change)
}

impl Round {
    /// The files the review includes while this is its latest round: `included`, and each that
    /// an `--include` has named since and that was in the round already.
    fn includes(&self, space: &Space, worktree: &str) -> anyhow::Result<Vec<String>> {
        let kept = included::kept(space, worktree, self.n)?;
        Ok(kept.unwrap_or_else(|| self.included.clone()))
    }

    /// What the round froze.
    pub(crate) fn change(&self) -> Kind {
        Kind::of(self.base_from)
    }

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
    /// It's where a pull request left its base branch.
    PullRequest,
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
    /// The files the run changed, up to the round's snapshot. What its merges of a base branch
    /// brought in is left out.
    pub files: Vec<Change>,
    /// The files the run changed between the round before and this one. `None` in round 1.
    pub since_last: Option<Vec<Change>>,
    /// The new files held back: from the latest round, or by the last start that opened none
    /// after it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<HeldBack>,
    /// The round's own threads, and each earlier one that isn't over, or that the drover left and
    /// the engineer hasn't decided.
    pub threads: Vec<Thread>,
    /// The reviewers that said they finished the round.
    pub reviewers: Vec<Done>,
    /// The reviewers that read the round, in the order it started them.
    pub read_by: Vec<Reviewer>,
    /// Each submission on the round, or that sent something in one of its threads.
    pub submissions: Vec<Submission>,
    /// The submissions that wait for a blocked worker, which the space's watcher sends
    /// once the worker isn't.
    pub waiting: Vec<Waiting>,
    /// What each earlier round came to, as `heelr review show` prints it. The JSON of
    /// `heelr review diff` has the counts.
    #[serde(skip)]
    pub earlier: Option<String>,
    /// What came after the latest round. None when nothing did.
    pub after: Option<After>,
    /// Where the review stands. None from a start, whose round nobody has read yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standing: Option<Standing>,
}

impl Review {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let held_back = held_back::note(&self.held_back);
        let Some(round) = &self.round else {
            let mut text = format!(
                "nothing to review in {}: no file differs from the base",
                self.worktree
            );
            if let Some(note) = held_back {
                let _ = write!(text, "\n{note}");
            }
            return for_terminal(&text);
        };
        let mut text = match self.outcome {
            Outcome::Unchanged => format!(
                "round {} of the review of {} is still the latest: nothing changed since",
                round.n, self.worktree
            ),
            _ => format!("round {} of the review of {}", round.n, self.worktree),
        };
        if let Some(standing) = &self.standing {
            let _ = write!(text, "\n{}", standing.line);
        }
        let _ = write!(
            text,
            "\n{} since {} ({})",
            counted(self.files.len()),
            short(round.compared_with()),
            match (&round.own_from, round.merges.first()) {
                (Some(_), Some(merged)) =>
                    format!("the commit of `{}` the branch last merged", merged.branch),
                _ => round.base_from.words().to_string(),
            }
        );
        if let Some(since_last) = &self.since_last {
            let _ = write!(
                text,
                ", {} since round {}",
                counted(since_last.len()),
                round.n - 1
            );
        }
        match round.commits.as_ref().map_or(0, |commits| commits.count) {
            0 => {}
            1 => text.push_str(", 1 commit"),
            count => {
                let _ = write!(text, ", {count} commits");
            }
        }
        if let Some(note) = round.merged_note() {
            let _ = write!(text, "\n{note}");
        }
        if let Some(note) = held_back {
            let _ = write!(text, "\n{note}");
        }
        for change in &self.files {
            let _ = write!(text, "\n  {}", line(change));
        }
        if !self.read_by.is_empty() {
            let _ = write!(text, "\nread by {}", findings::named(&self.read_by));
        }
        if let Some(earlier) = &self.earlier {
            let _ = write!(text, "\nearlier rounds: {earlier}");
        }
        if let Some(after) = &self.after {
            let _ = write!(text, "\n{}", after.to_line());
        }
        let own: Vec<&Thread> = self
            .threads
            .iter()
            .filter(|thread| thread.round == round.n)
            .collect();
        let own = (!own.is_empty()).then_some(("", own));
        for (which, threads) in own
            .into_iter()
            .chain(threads::of_earlier(&self.threads, round.n))
        {
            let count = counted_threads(threads.len());
            let _ = write!(text, "\n{}", format!("{count} {which}").trim_end());
            for thread in threads {
                let _ = write!(text, "\n  {}", thread.to_lines());
            }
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
        }
        for done in &self.reviewers {
            if let Some(reason) = &done.not_reviewed {
                let _ = write!(text, "\nnot reviewed by one reviewer: {reason}");
            }
        }
        for_terminal(&text)
    }
}

impl BaseFrom {
    const fn words(self) -> &'static str {
        match self {
            Self::Given => "the base you gave",
            Self::BranchPoint => "where the branch started",
            Self::Head => "the last commit, so uncommitted work only",
            Self::Empty => "an empty repository",
            Self::PullRequest => "where the pull request left its base branch",
        }
    }
}

fn counted(files: usize) -> String {
    match files {
        1 => "1 file changed".to_string(),
        files => format!("{files} files changed"),
    }
}

fn counted_threads(threads: usize) -> String {
    match threads {
        1 => "1 thread".to_string(),
        threads => format!("{threads} threads"),
    }
}

pub(crate) fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

pub(crate) fn line(change: &Change) -> String {
    let counts = match (change.added, change.deleted) {
        (Some(added), Some(deleted)) => format!("+{added} -{deleted}"),
        _ => "binary".to_string(),
    };
    // Git allows a line break in a path, which would start a line of its own.
    let shown = |path: &str| path.replace(char::is_control, "\u{fffd}");
    let path = shown(&change.path);
    match &change.old_path {
        Some(old) => format!("{path} (was {}) {counts}", shown(old)),
        None => format!("{path} {counts}"),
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
/// tree. Returns [`Error::PullRound`] when it's a pull request's, [`Error::ReviewHasBase`] when `base` is given after the first round, and
/// [`Error::NoCommit`] when it names no commit. Returns [`Error::State`] when the review's state
/// can't be read or written, and [`Error::Git`] when git fails to freeze or compare the worktree.
pub fn start(
    space: &Space,
    space_id: &str,
    folder: &Path,
    base: Option<&str>,
    at: u64,
) -> anyhow::Result<Review> {
    start_with(space, space_id, folder, base, &[], at)
}

/// [`start`], with the files at `include`, each a path from `folder`, in the round even when
/// it would hold them back. Every later round of the review has them too.
///
/// # Errors
///
/// Returns [`Error::NotAddable`] when git would add no file at a path in `include`, and what
/// [`start`] returns.
pub fn start_with(
    space: &Space,
    space_id: &str,
    folder: &Path,
    base: Option<&str>,
    include: &[PathBuf],
    at: u64,
) -> anyhow::Result<Review> {
    let root = git::root(folder)?;
    let worktree = worktree_name(&root);
    let rounds = rounds(space, &worktree, &root)?;
    let last = rounds.last();
    check_freezes(&root)?;
    let before = last.map_or(Ok(Vec::new()), |last| last.includes(space, &worktree))?;
    let mut included = before.clone();
    for path in include {
        let file = git::addable(folder, path)?.ok_or_else(|| Error::NotAddable {
            path: path.clone(),
            folder: folder.to_path_buf(),
        })?;
        if !included.contains(&file) {
            included.push(file);
        }
    }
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
    let frozen = git::freeze(&root, head.as_deref(), &index, &message, &included)?;
    let held_back = frozen.held_back.clone();

    let report = |outcome, round: Option<Round>, files, since_last| Review {
        schema: SCHEMA,
        space: space_id.to_string(),
        worktree: worktree.clone(),
        outcome,
        round,
        files,
        since_last,
        held_back: held_back.clone(),
        threads: Vec::new(),
        reviewers: Vec::new(),
        read_by: Vec::new(),
        submissions: Vec::new(),
        waiting: Vec::new(),
        earlier: None,
        after: None,
        standing: None,
    };
    // Merged work counts here, so a round opens after a merge that changed nothing else.
    let from = last.map_or(&base, |last| &last.snapshot);
    let changed = git::changes(&root, from, &frozen.id)?;
    if changed.is_empty() {
        if last.is_none() {
            return Ok(report(Outcome::NoChanges, None, Vec::new(), None));
        }
        if let Some(last) = last {
            held_back::keep(space, &worktree, last, &frozen.held_back)?;
            if included != before {
                included::keep(space, &worktree, last.n, &included)?;
            }
        }
        let mut unchanged = show_at(space, space_id, &root)?;
        unchanged.outcome = Outcome::Unchanged;
        return Ok(unchanged);
    }
    // A first round reads what changed as it opens, and a later one once it's open.
    let (first, later) = match last {
        None => (Some(changed), None),
        Some(last) => (None, Some((last, changed))),
    };
    let (round, files) = open(
        space,
        space_id,
        &worktree,
        &root,
        n,
        at,
        (base, base_from),
        (frozen, head),
        included,
        first,
    )?;
    let since_last = later
        .map(|(last, changed)| round.changed_since_among(last, changed))
        .transpose()?;
    Ok(report(Outcome::Opened, Some(round), files, since_last))
}

/// Refuses the checkout of a pull request at `root`, whose rounds `heelr pr review` opens.
pub(crate) fn check_freezes(root: &Path) -> anyhow::Result<()> {
    if Kind::checked_out_at(root)?.freezes_files() {
        return Ok(());
    }
    let worktree = worktree_name(root);
    Err(Error::PullRound { worktree }
        .advise("after a push to it, run `heelr pr review <url>` again, which opens the round"))
}

/// The latest round of the review of the pull request checked out at `root`, whose commit is
/// `head` and which left its base branch at `base`, and whether this opened it. A push opens a
/// round, and so does a new base.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's log can't be read or written, and [`Error::Git`] when
/// git can't compare the two commits.
pub(crate) fn start_pull(
    space: &Space,
    space_id: &str,
    root: &Path,
    base: String,
    head: String,
    at: u64,
) -> anyhow::Result<(u32, bool)> {
    let key = worktree_name(root);
    let rounds = rounds(space, &key, root)?;
    let n = match rounds.last() {
        Some(last) if (&last.base, &last.snapshot) == (&base, &head) => return Ok((last.n, false)),
        last => last.map_or(1, |last| last.n + 1),
    };
    let base = (base, BaseFrom::PullRequest);
    let frozen = Frozen {
        id: head.clone(),
        held_back: Vec::new(),
    };
    let frozen = (frozen, Some(head));
    let included = Vec::new();
    open(
        space, space_id, &key, root, n, at, base, frozen, included, None,
    )?;
    Ok((n, true))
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
    let included = last.includes(space, &worktree)?;
    let frozen = git::freeze(root, head.as_deref(), &index, &message, &included)?;
    open(
        space,
        space_id,
        &worktree,
        root,
        n,
        at,
        (last.base.clone(), last.base_from),
        (frozen, head),
        included,
        None,
    )
    .map(|(round, _)| Some(round))
}

/// Names the snapshot, then records the round, and gives it with the files the run changed.
/// Both happen under the log's lock: `docs/review.md`, "A round is opened once", says why.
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
    (frozen, head): (Frozen, Option<String>),
    included: Vec<String>,
    changed: Option<Vec<Change>>,
) -> anyhow::Result<(Round, Vec<Change>)> {
    let Frozen {
        id: snapshot,
        held_back,
    } = frozen;
    let merges = if Kind::of(base_from).sorts_merges() {
        merged::of(space, root, &base, head.as_deref(), &snapshot)?
    } else {
        Vec::new()
    };
    let own_from = merged::own_from(root, &base, &merges)?;
    let left_out = match own_from {
        Some(_) => Vec::new(),
        None => merged::left_out(root, &base, &snapshot, &merges)?,
    };
    let last = rounds(space, worktree, root)?.pop();
    let brought = commits::brought(
        space,
        root,
        (&base, base_from),
        head.as_deref(),
        &snapshot,
        last.as_ref(),
    )?;
    let mut round = Round {
        n,
        at,
        root: root.to_path_buf(),
        base,
        base_from,
        snapshot,
        reference: reference(space_id, worktree, n),
        head,
        merges,
        own_from,
        left_out,
        size: None,
        commits: Some(brought),
        held_back,
        included,
    };
    // `changed` is what git gave from the base to the snapshot, when the caller asked it.
    let files = match changed {
        Some(changed) if round.own_from.is_none() => round.own_among(changed),
        _ => round.own_changes()?,
    };
    round.size = Some(Size::of(&files));
    let round = space.review(worktree).append_after(|rounds: Vec<Round>| {
        if rounds.iter().any(|held| held.n >= n) {
            return Err(Error::RoundOpened {
                worktree: worktree.to_string(),
                round: n,
            }
            .advise(advice::NO_ROUND));
        }
        git::name(root, &round.reference, &round.snapshot)?;
        Ok((Some(round.clone()), round))
    })?;
    Ok((round, files))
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
        .filter(|progress| progress.run == delivered && progress.starts)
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

/// The latest round of the review of the worktree `folder` is in, with its files. It
/// reads the round as it was frozen, whatever the worktree holds now.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] or [`Error::NoWorkTree`] when `folder` isn't in a working
/// tree, and [`Error::NoReview`] when its worktree has no round. Returns [`Error::State`] when the
/// review's state can't be read, and [`Error::Git`] when git can't compare the round with its base.
pub fn show(space: &Space, space_id: &str, folder: &Path) -> anyhow::Result<Review> {
    show_at(space, space_id, &git::root(folder)?)
}

/// [`show`], for the worktree whose top folder is `root`.
fn show_at(space: &Space, space_id: &str, root: &Path) -> anyhow::Result<Review> {
    let worktree = worktree_name(root);
    let rounds = rounds(space, &worktree, root)?;
    let Some(last) = rounds.last() else {
        return Err(Error::NoReview { worktree }.advise(advice::NO_REVIEW));
    };
    let before = rounds.iter().rev().nth(1);
    let (_, reviewers) = findings::threads(space, &worktree, last.n)?;
    let mut threads = reviewing::threads_of(space, &worktree, &rounds)?;
    let entries = findings::entries(space, &worktree)?;
    let (_, standing) = finish::read(space, &worktree, &rounds)?;
    let submissions = submit::of_round(&entries, &threads, last.n);
    let earlier = reviewing::earlier(space, &worktree, &rounds, &threads)?;
    let after = after::of(space, last, &threads)?;
    threads.retain(|thread| threads::shown_in(thread, last.n));
    Ok(Review {
        after,
        standing: Some(standing),
        earlier,
        threads,
        read_by: findings::read_by(&reviewers, &reviewers::of_round(space, &worktree, last.n)?),
        reviewers,
        submissions,
        waiting: waiting::of_worktree(space, &worktree)?,
        schema: SCHEMA,
        space: space_id.to_string(),
        outcome: Outcome::Opened,
        files: last.own_changes()?,
        since_last: before
            .map(|before| last.changed_since(before))
            .transpose()?,
        held_back: held_back::latest(space, &worktree, last)?,
        round: Some(last.clone()),
        worktree,
    })
}

pub(crate) mod after;
pub(crate) mod commits;
pub(crate) mod held_back;
pub mod merged;
pub(crate) mod summary;
#[cfg(test)]
mod tests;
