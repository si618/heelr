//! What the engineer says in a review, as the lines of its threads log hold it: a decision,
//! a question, that an answer was read, and how a round was finished.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::text::one_line;

/// What the engineer wants done about a thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Action {
    /// Make the change, as the latest suggestion in the thread has it.
    #[default]
    Fix,
    /// Leave the code as it is.
    Leave,
}

impl Action {
    /// Whether it asks for a change, as a comment does unless it says otherwise.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a field by reference"
    )]
    pub(crate) const fn is_fix(&self) -> bool {
        matches!(self, Self::Fix)
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Fix => "Fix it",
            Self::Leave => "Leave it",
        }
    }
}

/// One line of the threads log: what the engineer decided in a thread. It stands until they
/// change it, whatever is said in the thread after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Decision {
    /// The thread, by id: `C1` or `F1`.
    pub on: String,
    pub at: u64,
    pub action: Action,
    /// What the engineer adds.
    pub note: Option<String>,
    /// What to stop raising in this run, in the engineer's words.
    pub kind: Option<String>,
    /// When the latest answer the engineer had read was made. A newer one is unopened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(skip))]
    pub read: Option<u64>,
    /// How the drover recorded it, quoting the engineer in `note`. None for one the engineer
    /// made in the review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub relayed: Option<Relayed>,
}

impl Decision {
    /// Whether the drover gave it to the worker, so no submission has to.
    pub(crate) fn is_passed_on(&self) -> bool {
        self.relayed.is_some_and(|relayed| relayed.passed_on)
    }
}

/// What the drover said of a decision it recorded for the engineer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Relayed {
    /// The review's latest round when it was recorded.
    pub round: u32,
    /// Whether the drover gives it to the worker itself.
    pub passed_on: bool,
}

/// One line of the threads log: a question the engineer asked in a thread. Its record is
/// named `follow-up`, which older logs hold too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub on: String,
    pub at: u64,
    pub body: String,
    /// Whether it went to the worker as it was recorded. An older log can hold one that
    /// waited for a submission, and names no `asked`.
    #[serde(default)]
    pub asked: bool,
    /// As a decision's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<u64>,
}

/// One line of the threads log: the engineer read the latest answer in a thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub on: String,
    pub at: u64,
}

/// The engineer's mark on what was said last in a thread. Only an older log holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    Up,
    Down,
    Question,
}

impl Mark {
    pub(crate) const fn emoji(self) -> &'static str {
        match self {
            Self::Up => "👍",
            Self::Down => "👎",
            Self::Question => "❓",
        }
    }
}

/// One line of an older threads log: a mark, or none where it was taken off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marking {
    pub on: String,
    pub at: u64,
    pub mark: Option<Mark>,
}

/// How the engineer finished a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Finish {
    /// The worker has fixes to make. A log can also name it `request-changes`.
    #[serde(alias = "request-changes")]
    Send,
    /// The round passes as it is.
    Approve,
    /// A comment on the round, which decides nothing. Only an older log holds one.
    Comment,
}

impl Finish {
    /// What the engineer did to the round, to go before `round <n>`.
    const fn did(self) -> &'static str {
        match self {
            Self::Send => "asked for fixes on",
            Self::Comment => "commented on",
            Self::Approve => "approved",
        }
    }
}

/// A round as the engineer finished it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Submission {
    /// `S1`, `S2`, and so on, counted across the review's rounds.
    pub id: String,
    pub round: u32,
    pub at: u64,
    /// An older log names it `verdict`.
    #[serde(alias = "verdict")]
    pub finish: Finish,
    /// The comments that went with it, by id.
    pub comments: Vec<String>,
    /// The threads whose decision went with it, by id.
    #[serde(default)]
    pub decisions: Vec<String>,
    /// What the engineer said about the round as a whole. This and the three lists below
    /// come only from an older log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(skip))]
    pub body: Option<String>,
    /// The threads whose mark went with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(skip))]
    pub marks: Vec<String>,
    /// The threads whose follow-up went with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(skip))]
    pub follow_ups: Vec<String>,
    /// The threads with a change the worker held for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(skip))]
    pub agreed: Vec<String>,
}

impl Submission {
    /// One line for a person: the id, what it did, and what went with it.
    pub fn to_line(&self) -> String {
        let mut line = format!("{} {} round {}", self.id, self.finish.did(), self.round);
        let parts: Vec<String> = [
            ("", &self.comments),
            ("your decisions on ", &self.decisions),
            ("your marks on ", &self.marks),
            ("your follow-ups on ", &self.follow_ups),
            ("the changes its worker agreed to on ", &self.agreed),
        ]
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(what, ids)| format!("{what}{}", ids.join(", ")))
        .collect();
        if !parts.is_empty() {
            let _ = write!(line, ", with {}", parts.join(", and "));
        }
        if let Some(body) = &self.body {
            let _ = write!(line, ": {}", one_line(body));
        }
        line
    }
}
