//! What a review's reviewers record against a round: findings, a verifier's votes on them,
//! and each reviewer's word that it's done. A reviewer calls `heelr review finding`, so
//! nothing reads its screen, and the verdict on a finding is worked out from the votes
//! each time it's read. The worker that's given a finding to fix records its reply here
//! too.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::comments::Comment;
use crate::error::{Error, advice};
use crate::git;
use crate::hc::{Hc, REVIEW_LABEL, REVIEWER_LABEL, ROUND_LABEL, Role};
use crate::playbook;
use crate::record::{Decision, Marking, Opened, Question, Submission};
use crate::review::{self, Round};
use crate::reviewers;
use crate::reviewing;
use crate::state::Space;
use crate::threads::{self, Thread};

/// How many verifiers vote on a finding of a round that no verifiers were asked for.
pub const VERIFIERS: usize = 1;

/// How much a finding matters, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Severity {
    Note,
    Consider,
    Should,
    Must,
}

impl Severity {
    /// The words a reviewer gives for each, the most serious first.
    pub const NAMES: [&str; 4] = ["must", "should", "consider", "note"];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Must => "must",
            Self::Should => "should",
            Self::Consider => "consider",
            Self::Note => "note",
        }
    }
}

impl FromStr for Severity {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "must" => Ok(Self::Must),
            "should" => Ok(Self::Should),
            "consider" => Ok(Self::Consider),
            "note" => Ok(Self::Note),
            other => Err(format!("`{other}` isn't one of {}", Self::NAMES.join(", "))),
        }
    }
}

/// Which of a round's reviewers recorded something. Heelr builds three in. Any other is one
/// a playbook names, by the name of its file in `reviewers/`.
///
/// A name is kept for the life of the process, so a reviewer stays as cheap to copy as when
/// there were only three. The names a process meets are the few its playbooks use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(type = "string"))]
pub enum Reviewer {
    /// The one that judges by the standards of the repository under review.
    Standards,
    Security,
    Adversary,
    Named(&'static str),
}

impl Reviewer {
    /// The reviewers Heelr builds in, by the names they record under.
    pub const NAMES: [&str; 3] = ["standards", "security", "adversary"];

    /// The names the standards reviewer had: `reviewer` while it was the only one, and then
    /// `rules`. State and playbooks written under either still read.
    pub const WAS: [&str; 2] = ["reviewer", "rules"];

    /// What a playbook calls the reviewer that judges by the repository's own standards.
    pub const STANDARDS: &str = "standards";

    /// The names no file's reviewer can have, because a round keeps a file of its own
    /// under each, beside the reviewers' briefs.
    pub const KEPT: [&'static str; 2] = ["verifier", "fixes"];

    /// The reviewer a playbook calls `name`, which is one of the three or a file's name.
    ///
    /// # Errors
    ///
    /// Returns a message that says why when `name` is one a round keeps a file under, such as
    /// `verifier`, or isn't a name a playbook's file can have.
    pub fn named(name: &str) -> Result<Self, String> {
        match name {
            kept if Self::KEPT.contains(&kept) => Err(format!(
                "`{kept}` can't name a reviewer: a round keeps a file of its own under that name"
            )),
            was if Self::WAS.contains(&was) => Ok(Self::Standards),
            Self::STANDARDS => Ok(Self::Standards),
            "security" => Ok(Self::Security),
            "adversary" => Ok(Self::Adversary),
            other => {
                playbook::check_name(other)
                    .map_err(|_| format!("`{other}` can't name a reviewer"))?;
                Ok(Self::Named(kept(other)))
            }
        }
    }

    /// The word a reviewer gives for itself, which also names its brief's file.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Standards => Self::STANDARDS,
            Self::Security => "security",
            Self::Adversary => "adversary",
            Self::Named(name) => name,
        }
    }

    /// What a line for a person calls it.
    pub fn title(self) -> String {
        match self {
            Self::Standards => "standards reviewer".to_string(),
            Self::Security => "security reviewer".to_string(),
            Self::Adversary => "adversarial reviewer".to_string(),
            Self::Named(name) => format!("`{name}` reviewer"),
        }
    }

    /// The reviewer that a terminal with `labels` is, when it's one: the one its
    /// `heelr.reviewer` label names, and `standards` without a label it can read.
    pub(crate) fn of(labels: &BTreeMap<String, String>) -> Option<Self> {
        if Role::of(labels)? != Role::Reviewer {
            return None;
        }
        let named = labels
            .get(REVIEWER_LABEL)
            .and_then(|name| Self::named(name).ok());
        Some(named.unwrap_or(Self::Standards))
    }

    /// Whether the live terminal with `labels` is this reviewer.
    pub(crate) fn is(self, labels: &BTreeMap<String, String>) -> bool {
        Self::of(labels) == Some(self)
    }
}

/// What a line for a person calls the agent with `role`: a reviewer by which one it is, when
/// that's known, and any other by its role.
pub(crate) fn role_title(role: &Role, reviewer: Option<Reviewer>) -> String {
    reviewer.map_or_else(|| role.as_str().to_string(), Reviewer::title)
}

/// `name` as text that lasts as long as the process. Each name is kept once.
pub(crate) fn kept(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES
        .lock()
        .expect("no thread should panic while it holds the names");
    if let Some(known) = names.get(name) {
        return known;
    }
    let new: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(new);
    new
}

impl FromStr for Reviewer {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::named(name)
    }
}

impl Serialize for Reviewer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Reviewer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::named(&name).map_err(serde::de::Error::custom)
    }
}

/// A defect a reviewer says the author must act on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Finding {
    /// `F1`, `F2`, and so on, counted across the review's rounds.
    pub id: String,
    /// The round whose snapshot it was read in.
    pub round: u32,
    pub at: u64,
    /// Written as `reader` before a reviewer had a name of its own.
    #[serde(alias = "reader")]
    pub reviewer: Reviewer,
    pub file: String,
    /// The first line it's about, counted from 1 in the round's snapshot.
    pub line: u32,
    /// The last line it's about.
    pub end_line: u32,
    pub severity: Severity,
    pub summary: String,
    /// What goes wrong, for whom, from the code as written.
    pub failure_scenario: String,
    /// What the reviewer read to try to disprove it.
    pub evidence: Option<String>,
    /// Other places with the same defect, as `file:line`.
    pub instances: Vec<String>,
    /// The lines it's about, as the snapshot holds them. Heelr reads them, so a reviewer
    /// can't quote code that isn't there.
    pub code: String,
    /// What makes it the same finding in a later round: the file, and the code with its
    /// white space collapsed.
    pub key: String,
    /// Whether it's a thread of its own until a verifier says it's the same defect as another.
    /// False means findings on one line belong to one thread.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(skip))]
    pub apart: bool,
}

/// A verifier's answer on one finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Vote {
    pub finding: String,
    pub at: u64,
    /// Whether the failure can happen from the code as written.
    pub real: bool,
    /// Whether the code can't say, so `real` says nothing. `reason` is then what would settle it.
    #[serde(default)]
    pub unsure: bool,
    pub reason: String,
    /// Whether the defect was there before the review's base.
    pub pre_existing: bool,
    /// The earlier finding on its line that it's the same defect as, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(skip))]
    pub same_as: Option<String>,
}

/// What a worker proposes for a finding it was given. Only the engineer closes a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Proposal {
    /// The worker changed the code.
    Fixed,
    /// The worker left the code as it is, and says why.
    Wontfix,
    /// The finding asked something, and the note answers it.
    Answered,
    /// The worker suggests a change, and makes none until the engineer decides `Fix it`.
    WillChange,
}

impl Proposal {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Wontfix => "wontfix",
            Self::Answered => "answered",
            Self::WillChange => "will-change",
        }
    }
}

/// A worker's reply on one finding, or on one of the engineer's comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Reply {
    /// The finding or the comment it answers, by id: `F1` or `C1`. A log written before
    /// a comment could be answered calls it `finding`.
    #[serde(alias = "finding")]
    pub on: String,
    pub at: u64,
    pub proposes: Proposal,
    /// What the worker changed, or why it changed nothing.
    pub note: String,
    /// The commit that holds the fix, in full, when the worker named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(skip))]
    pub commit: Option<String>,
    /// Whether it says a finding is fixed that nobody had asked the worker to fix. A log written
    /// before Heelr told the two apart never says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(skip))]
    pub unasked: bool,
}

/// A reviewer's word that it has finished a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    pub round: u32,
    pub at: u64,
    /// Written as `reader` before a reviewer had a name of its own.
    #[serde(alias = "reader")]
    pub reviewer: Reviewer,
    /// Why it couldn't read what it was given. A round with one of these isn't clean.
    pub not_reviewed: Option<String>,
}

/// The reviewers that read a round, from each one's word that it's done: each once. They
/// come in the order of `started`, the order the round started them in, so the same round
/// reads the same whichever finished first. One that only ever said it couldn't read the
/// round isn't one.
pub fn read_by(done: &[Done], started: &[Reviewer]) -> Vec<Reviewer> {
    let mut read: Vec<Reviewer> = Vec::new();
    for done in done {
        if done.not_reviewed.is_none() && !read.contains(&done.reviewer) {
            read.push(done.reviewer);
        }
    }
    let place = |reviewer: &Reviewer| {
        started
            .iter()
            .position(|it| it == reviewer)
            .unwrap_or(started.len())
    };
    read.sort_by_key(place);
    read
}

/// `items` as a sentence lists them: `a`, `a and b`, or `a, b, and c`.
pub(crate) fn joined(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `reviewers` as a person reads them in a sentence, such as "`security`, `adversary`, and
/// `standards`".
pub fn named(reviewers: &[Reviewer]) -> String {
    let names: Vec<String> = reviewers
        .iter()
        .map(|reviewer| format!("`{}`", reviewer.name()))
        .collect();
    joined(&names)
}

/// How many verifiers Heelr asked to judge a round's findings, recorded when it starts
/// them. A verdict counts its votes against this, so a setting that changes later doesn't
/// judge the round again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub round: u32,
    pub verifiers: u32,
}

/// One line of a worktree's threads log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "kebab-case")]
pub enum Entry {
    Finding(Finding),
    Vote(Vote),
    Done(Done),
    Reply(Reply),
    /// What the engineer says about a round.
    Comment(Comment),
    /// How the engineer finished a round, with what went with it.
    Submission(Submission),
    /// How many verifiers were asked to judge a round's findings.
    Verifiers(Asked),
    /// What the engineer decides in a thread.
    Decision(Decision),
    /// What the engineer asks in a thread.
    #[serde(rename = "follow-up")]
    Question(Question),
    /// The engineer read the latest answer in a thread.
    Opened(Opened),
    /// The engineer's mark on an answer, which only an older log holds.
    #[serde(alias = "reaction")]
    Mark(Marking),
}

/// What the votes on a finding come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FindingVerdict"))]
pub enum Verdict {
    /// Most verifiers say the failure can happen, and the run brought it in.
    Confirmed,
    /// Most verifiers say it can happen, and that it was there before the base.
    PreExisting,
    /// Most verifiers say it can't happen.
    Rejected,
    /// No majority says either, and a verifier said the code can't tell. The engineer decides.
    CantTell,
    /// Too few verifiers have voted either way. It isn't judged, and it isn't cleared.
    Unverified,
}

impl Verdict {
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::PreExisting => "pre-existing",
            Self::Rejected => "rejected",
            Self::CantTell => "can't tell",
            Self::Unverified => "not verified",
        }
    }

    /// Whether a later round leaves a finding with this verdict alone. An unverified one
    /// is raised again, so it gets judged.
    pub(crate) const fn settles(self) -> bool {
        !matches!(self, Self::Unverified)
    }
}

/// A finding with what its verifiers said. It holds another on its line only when the
/// verifiers say the two are one defect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Judged {
    /// The finding the thread shows: the most serious of its own.
    pub finding: Finding,
    pub verdict: Verdict,
    pub votes: Vec<Vote>,
    /// The thread's other findings, which this one stands for.
    pub merged: Vec<String>,
    /// What the worker said of the thread's findings, the earliest first.
    pub replies: Vec<Reply>,
}

impl Judged {
    fn on_line(&self, file: &str, line: u32) -> bool {
        self.finding.file == file && self.finding.line == line
    }

    /// The id of each finding in the thread, the shown one first.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.finding.id).chain(&self.merged)
    }

    /// Whether `known`, ids kept from earlier, names this defect under any of its findings. In an
    /// older log a thread can hold two defects, so there only the shown finding counts.
    pub(crate) fn is_in(&self, known: &BTreeSet<String>) -> bool {
        known.contains(&self.finding.id)
            || (self.finding.apart && self.merged.iter().any(|id| known.contains(id)))
    }

    /// Whether the thread waits for verifiers: no verdict yet, and more than a note. A note
    /// says what nobody on the run can settle, such as a package version no one checked, so
    /// it goes to no verifier and stays in the review for the engineer.
    pub fn awaits_verdict(&self) -> bool {
        self.verdict == Verdict::Unverified && self.finding.severity != Severity::Note
    }

    /// What would settle the finding, from each verifier that couldn't tell.
    pub(crate) fn unsettled_by(&self) -> impl Iterator<Item = &str> {
        let votes = self.votes.iter().filter(|vote| vote.unsure);
        votes.map(|vote| vote.reason.as_str())
    }

    /// Whether the worker left the code as it is: its latest reply proposes `wontfix`.
    pub fn declined(&self) -> bool {
        self.replies
            .last()
            .is_some_and(|reply| reply.proposes == Proposal::Wontfix)
    }

    /// One line for a person: the id, the severity, the verdict, the place, and the summary.
    pub fn to_line(&self) -> String {
        let finding = &self.finding;
        format!(
            "{} {} ({}) {}:{} {}",
            finding.id,
            finding.severity.name(),
            self.verdict.words(),
            finding.file,
            finding.line,
            finding.summary
        )
    }
}

/// What a reviewer says about one place in the round's snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub reviewer: Reviewer,
    pub file: String,
    pub line: u32,
    /// The last line, when the finding covers more than one.
    pub end_line: Option<u32>,
    pub severity: Severity,
    pub summary: String,
    pub failure_scenario: String,
    pub evidence: Option<String>,
    pub instances: Vec<String>,
    /// The earlier findings with the same key that this one isn't, by id.
    pub not_same: Vec<String>,
}

/// What `heelr review finding` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Recorded {
    pub schema: u32,
    /// The finding it recorded. `None` when an earlier round already settled it, or
    /// noted it and this is a note too.
    pub finding: Option<Finding>,
    /// The earlier finding with the same key, and its verdict, when one settled it or
    /// noted it. A note's verdict is `Unverified`, because no verifier judges one.
    pub known: Option<(String, Verdict)>,
    /// Every earlier finding that keeps this one out until its reviewer says it isn't that one.
    pub matched: Vec<String>,
}

impl Recorded {
    /// The result as a reviewer sees it in its terminal.
    pub fn to_text(&self) -> String {
        match (&self.finding, &self.known) {
            (Some(finding), _) => format!(
                "recorded {} against round {}: {}:{}",
                finding.id, finding.round, finding.file, finding.line
            ),
            (None, Some((id, verdict))) => {
                let why = match verdict {
                    Verdict::Unverified => {
                        "note from an earlier round, and it's kept for the engineer".to_string()
                    }
                    Verdict::CantTell => {
                        "finding from an earlier round, and it waits for the engineer because no verifier could tell".to_string()
                    }
                    verdict => format!(
                        "finding from an earlier round, and it was {}",
                        verdict.words()
                    ),
                };
                format!(
                    "not recorded: {id} is the same {why}. If yours is a different defect in the same code, record it again with `--not-same {}`, and say in the evidence how the two differ",
                    self.matched.join(" --not-same ")
                )
            }
            (None, None) => "not recorded".to_string(),
        }
    }
}

/// The review and round a reviewer's terminal was started for, read from its labels. A
/// reviewer records against that round, even when a later one has opened since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    /// The review, by its worktree's name.
    pub review: String,
    pub round: u32,
    /// Which reviewer the terminal's labels make it. A terminal that's no reviewer counts as
    /// `standards`, as a command run by hand does.
    pub reviewer: Reviewer,
}

impl Assigned {
    /// What the labels of the terminal this process runs in say it was started for. A
    /// terminal with no round label, or none at all, gives `None`.
    pub fn own(hc: &impl Hc) -> Option<Self> {
        let address = hc.own_address()?;
        let labels = hc.terminal(address).ok()?.labels;
        Some(Self {
            review: labels.get(REVIEW_LABEL)?.clone(),
            round: labels.get(ROUND_LABEL)?.parse().ok()?,
            reviewer: Reviewer::of(&labels).unwrap_or(Reviewer::Standards),
        })
    }
}

/// What `heelr review done` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Finished {
    pub schema: u32,
    #[serde(flatten)]
    pub done: Done,
}

impl Finished {
    /// The result as a reviewer sees it in its terminal.
    pub fn to_text(&self) -> String {
        format!("recorded that you finished round {}", self.done.round)
    }
}

/// What `heelr review vote` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Voted {
    pub schema: u32,
    pub finding: String,
    pub verdict: Verdict,
    pub votes: usize,
}

impl Voted {
    pub fn to_text(&self) -> String {
        format!(
            "recorded a vote on {}: it's {} after {}",
            self.finding,
            self.verdict.words(),
            match self.votes {
                1 => "1 vote".to_string(),
                votes => format!("{votes} votes"),
            }
        )
    }
}

/// What `heelr review reply` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Replied {
    pub schema: u32,
    #[serde(flatten)]
    pub reply: Reply,
}

impl Replied {
    /// The result as a worker sees it in its terminal.
    pub fn to_text(&self) -> String {
        let reply = &self.reply;
        match reply.proposes {
            Proposal::Fixed if reply.unasked => format!(
                "marked {} fixed, though nobody asked you to fix it: the next round checks it and the engineer still sees it, unless they left it as it is",
                reply.on
            ),
            Proposal::Wontfix => format!(
                "recorded your reply on {}: you propose wontfix, and the engineer decides",
                reply.on
            ),
            proposes => format!(
                "recorded your reply on {}: you propose {}",
                reply.on,
                proposes.name()
            ),
        }
    }
}

/// The verdict `votes` come to, when `verifiers` were asked. More votes than that count
/// as they are. One that can't tell counts for neither side, so it never outvotes one that can.
pub fn verdict(votes: &[Vote], verifiers: usize) -> Verdict {
    let (unsure, told): (Vec<&Vote>, Vec<&Vote>) = votes.iter().partition(|vote| vote.unsure);
    let asked = verifiers.max(told.len());
    let real: Vec<&Vote> = told.iter().copied().filter(|vote| vote.real).collect();
    let not_real = told.len() - real.len();
    if real.len() * 2 > asked {
        let before = real.iter().filter(|vote| vote.pre_existing).count();
        if before * 2 > real.len() {
            Verdict::PreExisting
        } else {
            Verdict::Confirmed
        }
    } else if not_real * 2 > asked {
        Verdict::Rejected
    } else if !unsure.is_empty() {
        Verdict::CantTell
    } else {
        Verdict::Unverified
    }
}

/// The finding that most of the verifiers `asked` say the one they voted on is the same
/// defect as.
fn same_as(votes: &[Vote], asked: usize) -> Option<&str> {
    let named = || votes.iter().filter_map(|vote| vote.same_as.as_deref());
    named().find(|id| named().filter(|it| it == id).count() * 2 > asked.max(votes.len()))
}

/// The findings of its round recorded before `finding` that start on the same line. A note
/// isn't one, because no verifier judges it.
pub(crate) fn before_on_line<'a>(
    entries: &'a [Entry],
    finding: &'a Finding,
) -> impl Iterator<Item = &'a Finding> {
    findings_of(entries)
        .into_iter()
        .take_while(|it| it.id != finding.id)
        .filter(|it| it.round == finding.round && it.severity != Severity::Note)
        .filter(|it| it.file == finding.file && it.line == finding.line)
}

/// What makes two findings the same one: the file, and the code with each run of white
/// space as one space.
pub fn key(file: &str, code: &str) -> String {
    let collapsed: Vec<&str> = code.split_whitespace().collect();
    format!("{file}\n{}", collapsed.join(" "))
}

/// The submissions in `entries`, the earliest first.
pub(crate) fn submissions_in(entries: &[Entry]) -> Vec<&Submission> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Submission(submission) => Some(submission),
            _ => None,
        })
        .collect()
}

pub(crate) fn entries(space: &Space, worktree: &str) -> Result<Vec<Entry>, Error> {
    Ok(space.threads(worktree).read()?.records)
}

fn findings_of(entries: &[Entry]) -> Vec<&Finding> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Finding(finding) => Some(finding),
            _ => None,
        })
        .collect()
}

fn votes_on(entries: &[Entry], id: &str) -> Vec<Vote> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Vote(vote) if vote.finding == id => Some(vote.clone()),
            _ => None,
        })
        .collect()
}

/// How many verifiers were asked to judge the findings of round `n`: what the round's
/// latest record says, and [`VERIFIERS`] for a round with none.
fn asked_in(entries: &[Entry], n: u32) -> usize {
    entries
        .iter()
        .rev()
        .find_map(|entry| match entry {
            Entry::Verifiers(asked) if asked.round == n => Some(asked.verifiers as usize),
            _ => None,
        })
        .unwrap_or(VERIFIERS)
}

/// Records that `verifiers` were asked to judge the findings of round `n` of the review of
/// `worktree`, unless the round's latest record already says so.
pub(crate) fn ask(space: &Space, worktree: &str, n: u32, verifiers: u32) -> anyhow::Result<()> {
    space.threads(worktree).append_after(|entries: Vec<Entry>| {
        let asked = Asked {
            round: n,
            verifiers,
        };
        let known = asked_in(&entries, n) == verifiers as usize;
        Ok(((!known).then_some(Entry::Verifiers(asked)), ()))
    })
}

fn replies_on(entries: &[Entry], id: &str) -> Vec<Reply> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Reply(reply) if reply.on == id => Some(reply.clone()),
            _ => None,
        })
        .collect()
}

/// The worktree `folder` is in, its review's name, and its rounds. A worktree with no
/// round has nothing to record against.
pub(crate) fn review_of(space: &Space, folder: &Path) -> anyhow::Result<(String, Vec<Round>)> {
    let root = git::root(folder)?;
    let worktree = review::worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    if rounds.is_empty() {
        return Err(Error::NoReview { worktree }.advise(advice::NO_REVIEW));
    }
    Ok((worktree, rounds))
}

/// The round a reviewer records against: the one its terminal was started for, when its
/// labels name this review and that round, and the latest otherwise.
fn round_for<'a>(rounds: &'a [Round], worktree: &str, assigned: Option<&Assigned>) -> &'a Round {
    let named = assigned
        .filter(|assigned| assigned.review == worktree)
        .and_then(|assigned| rounds.iter().find(|round| round.n == assigned.round));
    named
        .or_else(|| rounds.last())
        .expect("`review_of` should refuse a review with no round")
}

/// The review of the worktree `folder` is in, and the round of it that a reviewer records
/// against: the one `assigned` names, or the latest.
///
/// # Errors
///
/// Returns [`Error::NotARepository`] or [`Error::NoWorkTree`] when `folder` isn't in a working
/// tree, and [`Error::NoReview`] when its worktree has no review. Passes on [`Error::State`] when
/// the review's rounds can't be read, and [`Error::Git`] when git fails.
pub fn round_of(
    space: &Space,
    folder: &Path,
    assigned: Option<&Assigned>,
) -> anyhow::Result<(String, u32)> {
    let (worktree, rounds) = review_of(space, folder)?;
    let n = round_for(&rounds, &worktree, assigned).n;
    Ok((worktree, n))
}

/// Which reviewer a command records as: the one `--reviewer` names, or the one its
/// terminal was started as, or `standards`. A name, and `standards` in a terminal that was
/// started as no reviewer, must be one of the round's it records against. A worktree with
/// no review has no round, and the command says so itself.
///
/// # Errors
///
/// Returns [`Error::NotAReviewer`] when `named`, or `standards` in a terminal that was started
/// as no reviewer, isn't one of the reviewers of the round, or of the space when `folder` has
/// no round. Passes on the error from reading those reviewers: [`Error::State`] when they can't
/// be read, and [`Error::ReviewerName`] when they name something that can't be a reviewer.
pub fn reviewer_of(
    space: &Space,
    folder: &Path,
    named: Option<&str>,
    assigned: Option<&Assigned>,
) -> anyhow::Result<Reviewer> {
    let in_round = |name: &str| {
        let round = round_of(space, folder, assigned).ok();
        let round = round.as_ref().map(|(worktree, n)| (worktree.as_str(), *n));
        reviewers::named_in(space, round, name)
    };
    match (named, assigned) {
        (Some(name), _) => in_round(name),
        (None, Some(assigned)) => Ok(assigned.reviewer),
        (None, None) => in_round(Reviewer::STANDARDS),
    }
}

/// A path in a commit as git names it: folders split by `/`, with no `.` and no empty
/// part, so `./src\lib.rs` and `src/lib.rs` name one file.
pub fn tree_path(path: &str) -> String {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// Records a finding against a round of the review of the worktree `folder` is in: the
/// round `assigned` names, or the latest. The place must be in the round's snapshot, and
/// Heelr reads the code there itself. A finding that an earlier round settled isn't
/// recorded again, unless `report` says it isn't that one.
///
/// # Errors
///
/// Returns the errors [`round_of`] does when there's no review to record against. Returns
/// [`Error::FindingIncomplete`] for an empty summary or failure scenario, or for no evidence
/// with `not_same`, and [`Error::NotMatched`] when `not_same` names a finding this one didn't
/// match. Returns [`Error::NoteFromBase`] for a note on a file the base branch changed, and
/// [`Error::FindingPlace`] when the round's snapshot doesn't hold those lines, and [`Error::State`]
/// when the threads can't be read or written.
pub fn record(
    space: &Space,
    folder: &Path,
    assigned: Option<&Assigned>,
    report: Report,
    at: u64,
) -> anyhow::Result<Recorded> {
    let (worktree, rounds) = review_of(space, folder)?;
    let round = round_for(&rounds, &worktree, assigned);
    let report = Report {
        file: tree_path(&report.file),
        ..report
    };
    for (what, text) in [
        ("summary", &report.summary),
        ("failure scenario", &report.failure_scenario),
    ] {
        if text.trim().is_empty() {
            return Err(
                Error::FindingIncomplete { what }.advise("say what goes wrong, and for whom")
            );
        }
    }
    let evidence = report.evidence.filter(|text| !text.trim().is_empty());
    if evidence.is_none() && !report.not_same.is_empty() {
        return Err(Error::FindingIncomplete { what: "evidence" }
            .advise("say how it differs from the finding `--not-same` names"));
    }
    // A note says what nobody on the run can settle, and the run didn't make a file's
    // change when the round holds it as the base branch had it.
    if report.severity == Severity::Note
        && let Some(merged) = round.from_base(&report.file)
    {
        return Err(Error::NoteFromBase {
            file: report.file.clone(),
            branch: merged.branch.clone(),
        }
        .advise("record a note only on a file the run changed"));
    }
    let end_line = report.end_line.unwrap_or(report.line);
    let place = |reason: String| {
        Error::FindingPlace {
            file: report.file.clone(),
            line: report.line,
            reason,
        }
        .advise(advice::PLACE)
    };
    let lines = git::lines(&round.root, &round.snapshot, &report.file)?
        .ok_or_else(|| place(format!("round {} holds no such file", round.n)))?;
    let (first, last) = (report.line as usize, end_line as usize);
    if first == 0 || last < first || last > lines.len() {
        return Err(place(format!(
            "the file has {} lines in round {}",
            lines.len(),
            round.n
        )));
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "the check above keeps `first` and `last` within `lines`"
    )]
    let code = lines[first - 1..last].join("\n");
    let key = key(&report.file, &code);

    // The id counts the findings already in the log, so the count and the new line are
    // read and written under one lock, or two reviewers at once could take one id.
    space
        .threads(&worktree)
        .append_after(|entries: Vec<Entry>| {
            // The worker's word that it fixed one is a claim, so a reviewer can say the code has it.
            let marked = threads::marked(&entries);
            let earlier: Vec<(String, Verdict)> = findings_of(&entries)
                .into_iter()
                .filter(|finding| finding.round < round.n && finding.key == key)
                .filter(|finding| !marked.contains(&finding.id))
                .map(|finding| {
                    let verdict = verdict(
                        &votes_on(&entries, &finding.id),
                        asked_in(&entries, finding.round),
                    );
                    // No verifier judges a note, so a note recorded again over one adds
                    // nothing for the engineer.
                    let noted =
                        finding.severity == Severity::Note && report.severity == Severity::Note;
                    (finding.id.clone(), verdict, noted)
                })
                .filter(|(_, verdict, noted)| verdict.settles() || *noted)
                .map(|(id, verdict, _)| (id, verdict))
                .collect();
            let matched: Vec<String> = earlier.iter().map(|(id, _)| id.clone()).collect();
            if let Some(id) = report.not_same.iter().find(|id| !matched.contains(id)) {
                let id = id.clone();
                return Err(Error::NotMatched { id, matched }.advise(advice::NOT_SAME));
            }
            let known = earlier
                .into_iter()
                .find(|(id, _)| !report.not_same.contains(id));
            if known.is_some() {
                let recorded = Recorded {
                    schema: review::SCHEMA,
                    finding: None,
                    known,
                    matched,
                };
                return Ok((None, recorded));
            }
            let finding = Finding {
                id: format!("F{}", findings_of(&entries).len() + 1),
                round: round.n,
                at,
                reviewer: report.reviewer,
                file: report.file,
                line: report.line,
                end_line,
                severity: report.severity,
                summary: report.summary,
                failure_scenario: report.failure_scenario,
                evidence,
                instances: report.instances,
                code,
                key,
                apart: true,
            };
            let recorded = Recorded {
                schema: review::SCHEMA,
                finding: Some(finding.clone()),
                known: None,
                matched: Vec::new(),
            };
            Ok((Some(Entry::Finding(finding)), recorded))
        })
}

/// Records `vote`, and gives the verdict the votes on its finding now come to.
///
/// # Errors
///
/// Returns the errors [`round_of`] does when there's no review to record against. Returns
/// [`Error::NoFinding`] when the review doesn't hold the finding, [`Error::NotOnLine`] when
/// `same_as` names none before it on its line, [`Error::FindingIncomplete`] for an empty
/// reason, and [`Error::State`] when the threads can't be read or written.
pub fn cast(space: &Space, folder: &Path, vote: Vote) -> anyhow::Result<Voted> {
    let (worktree, _) = review_of(space, folder)?;
    let entries = entries(space, &worktree)?;
    let id = vote.finding.clone();
    let findings = findings_of(&entries);
    let Some(finding) = findings.iter().find(|finding| finding.id == id) else {
        return Err(Error::NoFinding { id, worktree }.advise(advice::NO_FINDING));
    };
    if let Some(other) = &vote.same_as
        && !before_on_line(&entries, finding).any(|it| it.id == *other)
    {
        let other = other.clone();
        return Err(Error::NotOnLine { id, other }.advise(advice::SAME_AS));
    }
    if vote.reason.trim().is_empty() {
        return Err(Error::FindingIncomplete { what: "reason" }
            .advise("say why the finding is real, why it isn't, or what would settle it"));
    }
    space
        .threads(&worktree)
        .append(&Entry::Vote(vote.clone()))?;
    let mut votes = votes_on(&entries, &id);
    votes.push(vote);
    Ok(Voted {
        schema: review::SCHEMA,
        verdict: verdict(&votes, asked_in(&entries, finding.round)),
        finding: id,
        votes: votes.len(),
    })
}

/// Records a worker's reply on the finding or the comment with the id `id`: what it
/// proposes, and a note that says what it changed or why it changed nothing. A reply
/// closes nothing.
///
/// # Errors
///
/// Returns the errors [`round_of`] does when there's no review to record against. Returns
/// [`Error::NoComment`] or [`Error::NoFinding`] when nothing has the id `id`,
/// [`Error::FindingIncomplete`] for an empty note, and [`Error::State`] when the threads can't be
/// read or written.
pub fn reply(
    space: &Space,
    folder: &Path,
    id: &str,
    proposes: Proposal,
    note: &str,
    at: u64,
) -> anyhow::Result<Replied> {
    reply_with(space, folder, id, proposes, note, None, at)
}

/// [`reply`], where `commit` names the commit that holds the fix. A reply that says a finding is
/// fixed that nobody asked the worker to fix is recorded as unasked, so it stays in sight.
///
/// # Errors
///
/// Returns the errors [`reply`] does, and [`Error::NoCommit`] when the worktree has no `commit`.
pub fn reply_with(
    space: &Space,
    folder: &Path,
    id: &str,
    proposes: Proposal,
    note: &str,
    commit: Option<&str>,
    at: u64,
) -> anyhow::Result<Replied> {
    let (worktree, rounds) = review_of(space, folder)?;
    let entries = entries(space, &worktree)?;
    let known = entries.iter().any(|entry| match entry {
        Entry::Finding(finding) => finding.id == id,
        Entry::Comment(comment) => comment.id == id,
        _ => false,
    });
    if !known {
        let id = id.to_string();
        // A comment's id starts with C, so the error names what the worker meant.
        return Err(if id.starts_with('C') {
            Error::NoComment { id, worktree }.advise(advice::NO_COMMENT)
        } else {
            Error::NoFinding { id, worktree }.advise(advice::NO_FINDING)
        });
    }
    if note.trim().is_empty() {
        return Err(Error::FindingIncomplete { what: "note" }
            .advise("say what you changed, or why you changed nothing"));
    }
    let commit = match commit {
        Some(named) => Some(git::commit(folder, named)?.ok_or_else(|| {
            let (revision, folder) = (named.to_string(), folder.to_path_buf());
            Error::NoCommit { revision, folder }
                .advise("name a commit `git log` lists, or leave it out")
        })?),
        None => None,
    };
    let is_unasked = |thread: &Thread| thread.finding.is_some() && !thread.was_given;
    let unasked = proposes == Proposal::Fixed && {
        let threads = reviewing::threads_of(space, &worktree, &rounds)?;
        is_unasked(&threads::find_among(threads, id, &worktree)?)
    };
    let reply = Reply {
        on: id.to_string(),
        at,
        proposes,
        note: note.trim().to_string(),
        commit,
        unasked,
    };
    space
        .threads(&worktree)
        .append(&Entry::Reply(reply.clone()))?;
    Ok(Replied {
        schema: review::SCHEMA,
        reply,
    })
}

/// Records that `reviewer` has finished a round: the one `assigned` names, or the latest.
/// `not_reviewed` says why it couldn't read what it was given.
///
/// # Errors
///
/// Returns the errors [`round_of`] does when there's no review to record against, and
/// [`Error::State`] when the threads can't be written.
pub fn done(
    space: &Space,
    folder: &Path,
    assigned: Option<&Assigned>,
    reviewer: Reviewer,
    not_reviewed: Option<&str>,
    at: u64,
) -> anyhow::Result<Finished> {
    let (worktree, rounds) = review_of(space, folder)?;
    let round = round_for(&rounds, &worktree, assigned);
    let done = Done {
        round: round.n,
        at,
        reviewer,
        not_reviewed: not_reviewed
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
            .map(String::from),
    };
    space
        .threads(&worktree)
        .append(&Entry::Done(done.clone()))?;
    Ok(Finished {
        schema: review::SCHEMA,
        done,
    })
}

/// The threads of round `n` of the review of `worktree`, and the reviewers that finished
/// it. Each finding is a thread, unless the verifiers say it's the same defect as one before
/// it on its line and judged the two alike. A thread shows the most serious, and among
/// equals the one that says the most, and it holds the votes on all of them.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads can't be read.
pub fn threads(space: &Space, worktree: &str, n: u32) -> anyhow::Result<(Vec<Judged>, Vec<Done>)> {
    let entries = entries(space, worktree)?;
    let threads = threads_in(&entries, n);
    let done = entries
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Done(done) if done.round == n => Some(done),
            _ => None,
        })
        .collect();
    Ok((threads, done))
}

/// Every thread in `entries`, round by round, the earliest round first.
pub(crate) fn every_thread(entries: &[Entry]) -> impl Iterator<Item = Judged> + '_ {
    let mut rounds: Vec<u32> = findings_of(entries)
        .iter()
        .map(|finding| finding.round)
        .collect();
    rounds.sort_unstable();
    rounds.dedup();
    rounds.into_iter().flat_map(|n| threads_in(entries, n))
}

pub(crate) fn threads_in(entries: &[Entry], n: u32) -> Vec<Judged> {
    let asked = asked_in(entries, n);
    let mut threads: Vec<Judged> = Vec::new();
    for finding in findings_of(entries) {
        if finding.round != n {
            continue;
        }
        let votes = votes_on(entries, &finding.id);
        let replies = replies_on(entries, &finding.id);
        let said_of = verdict(&votes, asked);
        // One with no verdict yet stays apart, so its next verifier is given it.
        let same = same_as(&votes, asked).filter(|other| {
            said_of.settles() && verdict(&votes_on(entries, other), asked) == said_of
        });
        let joined = threads.iter_mut().rfind(|thread| match same {
            _ if !finding.apart => thread.on_line(&finding.file, finding.line),
            Some(other) => thread.finding.id == other || thread.merged.iter().any(|id| id == other),
            None => false,
        });
        let Some(thread) = joined else {
            threads.push(Judged {
                finding: finding.clone(),
                verdict: Verdict::Unverified,
                votes,
                merged: Vec::new(),
                replies,
            });
            continue;
        };
        thread.votes.extend(votes);
        thread.replies.extend(replies);
        if (finding.severity, said(finding)) > (thread.finding.severity, said(&thread.finding)) {
            let shown = std::mem::replace(&mut thread.finding, finding.clone());
            thread.merged.push(shown.id);
        } else {
            thread.merged.push(finding.id.clone());
        }
    }
    for thread in &mut threads {
        thread.votes.sort_by_key(|vote| vote.at);
        thread.replies.sort_by_key(|reply| reply.at);
        let shown: Vec<Vote> = thread
            .votes
            .iter()
            .filter(|vote| vote.finding == thread.finding.id)
            .cloned()
            .collect();
        thread.verdict = verdict(&shown, asked);
    }
    threads
}

/// Every finding in `entries`, each with the verdict its own votes come to, the oldest
/// first. A finding that a thread joins to another is still listed here, so each reviewer's
/// findings count as that reviewer's.
pub(crate) fn judged(entries: &[Entry]) -> Vec<(&Finding, Verdict)> {
    findings_of(entries)
        .into_iter()
        .map(|finding| {
            let votes = votes_on(entries, &finding.id);
            (finding, verdict(&votes, asked_in(entries, finding.round)))
        })
        .collect()
}

/// How much a finding says: the length of its scenario and its evidence.
fn said(finding: &Finding) -> usize {
    finding.failure_scenario.len() + finding.evidence.as_ref().map_or(0, String::len)
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests;
