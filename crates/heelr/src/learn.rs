//! `heelr learn`: a surprise or a correction an agent or the engineer met, recorded in the
//! space's `learnings.jsonl` with who met it and where.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::{Reviewer, role_title};
use crate::hc::{Hc, REVIEW_LABEL, ROUND_LABEL, RUN_LABEL, Role, SPACE_LABEL, space_id};
use crate::session::Session;
use crate::state::Space;

/// Where the fix for a learning would be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum About {
    /// Heelr's code, or its shipped templates, playbooks, and reviewers.
    Heelr,
    /// The engineer's own playbook or reviewer, or how the drover briefs.
    Prompt,
    /// The repository's own files, such as `AGENTS.md` or a check.
    Repository,
    /// The work itself: a follow-up, a debt, or a risk.
    Work,
}

impl About {
    /// The words `--about` takes.
    pub const NAMES: [&str; 4] = ["heelr", "prompt", "repository", "work"];

    const fn name(self) -> &'static str {
        match self {
            Self::Heelr => "heelr",
            Self::Prompt => "prompt",
            Self::Repository => "repository",
            Self::Work => "work",
        }
    }
}

impl FromStr for About {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "heelr" => Ok(Self::Heelr),
            "prompt" => Ok(Self::Prompt),
            "repository" => Ok(Self::Repository),
            "work" => Ok(Self::Work),
            other => Err(format!("`{other}` isn't one of {}", Self::NAMES.join(", "))),
        }
    }
}

impl fmt::Display for About {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One line of `learnings.jsonl`. The CLI fills in every field but the last three from the
/// terminal the command ran in, and leaves out one the terminal has no value for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Learning {
    /// `L1`, `L2`, and so on, in the order the space's learnings were recorded.
    pub id: String,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The terminal's `heelr.role`. The engineer's terminal has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The run a worker is doing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The worktree whose review a reviewer or a verifier reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
    /// The round of that review it was started for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    /// Which reviewer a reviewer is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<Reviewer>,
    /// The `hc` address of the terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The agent session the terminal last started with or took up again, as
    /// `sessions.jsonl` records it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The folder the command ran in.
    pub folder: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
    /// What happened.
    pub happened: String,
    /// What would have helped.
    pub helped: String,
}

/// What the person or the agent says about a learning.
#[derive(Debug, Clone, Copy)]
pub struct Note<'a> {
    pub happened: &'a str,
    pub helped: &'a str,
    pub about: Option<About>,
}

/// The version of the JSON `heelr learn --json` prints.
pub const SCHEMA: u32 = 1;

/// What `heelr learn` recorded.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Learned {
    pub schema: u32,
    pub space: String,
    pub learning: Learning,
}

impl Learned {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        format!(
            "recorded learning {} in space {}",
            self.learning.id, self.space
        )
    }
}

/// Records `note` in the learnings of the space `named`, else of the space of the terminal
/// this runs in, at `at`. `folder` is the folder the command runs in. Any terminal can
/// record one, so the engineer can too: the record takes its role and the rest from the
/// terminal's labels, and leaves out what the terminal doesn't carry. A space with no
/// state folder is refused, so a mistyped `--space` makes no folder. The session comes
/// from the terminal's own space, whichever space the learning goes to. A learning that
/// repeats one the same terminal's place recorded, and that `read` doesn't name as read by
/// a reflection, is refused.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this terminal is in none, and
/// [`Error::NoSpaceState`] when the space has no state folder. Returns [`Error::DuplicateLearning`]
/// for a repeat, and passes on errors from `hc`, `read`, and the space's logs.
pub fn record(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    folder: &Path,
    note: Note<'_>,
    at: u64,
    read: fn(&Space) -> anyhow::Result<BTreeSet<String>>,
) -> anyhow::Result<Learned> {
    let address = hc.own_address();
    let mut labels = match address {
        Some(address) => hc.terminal(address)?.labels,
        None => BTreeMap::new(),
    };
    let (role, reviewer) = (Role::of(&labels), Reviewer::of(&labels));
    let own = labels.remove(SPACE_LABEL);
    let id = match named {
        Some(named) => space_id(named).to_string(),
        None => own.clone().ok_or(Error::NoSpace)?,
    };
    let space = Space::new(root, &id)?;
    if !space.dir().exists() {
        return Err(Error::NoSpaceState { space: id }.into());
    }
    // `heelr session` recorded the terminal's session in the terminal's own space, which
    // `--space` can name another than.
    let session = match (address, own) {
        (Some(address), Some(own)) => last_session_of(&Space::new(root, &own)?, address)?,
        _ => None,
    };
    // Read before the learnings' lock, because `heelr reflect` reads the learnings while it
    // holds the reflections' lock.
    let read = read(&space)?;
    let learning = space.learnings().append_after(|recorded: Vec<Learning>| {
        let learning = Learning {
            id: format!("L{}", recorded.len() + 1),
            at,
            role,
            run: labels.remove(RUN_LABEL),
            review: labels.remove(REVIEW_LABEL),
            round: labels
                .remove(ROUND_LABEL)
                .and_then(|round| round.parse().ok()),
            reviewer,
            address: address.map(str::to_string),
            session,
            folder: folder.to_path_buf(),
            about: note.about,
            happened: note.happened.to_string(),
            helped: note.helped.to_string(),
        };
        if let Some(same) = recorded
            .iter()
            .filter(|earlier| !read.contains(&earlier.id))
            .find(|earlier| repeats(earlier, &learning))
        {
            return Err(Error::DuplicateLearning {
                space: id.clone(),
                id: same.id.clone(),
                by: by(&learning),
            }
            .into());
        }
        Ok((Some(learning.clone()), learning))
    })?;
    Ok(Learned {
        schema: SCHEMA,
        space: id,
        learning,
    })
}

/// Whether `earlier` already records what `learning` does, from the same terminal's place in
/// the space: the same role, run, review, round, and reviewer. The texts match once the
/// whitespace around them is trimmed, because an agent's shell quoting can add a newline or
/// a space that changes nothing a reader sees.
fn repeats(earlier: &Learning, learning: &Learning) -> bool {
    earlier.role == learning.role
        && earlier.run == learning.run
        && earlier.review == learning.review
        && earlier.round == learning.round
        && earlier.reviewer == learning.reviewer
        && earlier.happened.trim() == learning.happened.trim()
        && earlier.helped.trim() == learning.helped.trim()
}

/// Who a refused learning repeats, as the refusal names them.
fn by(learning: &Learning) -> String {
    if let Some(run) = &learning.run {
        return format!("run {run}");
    }
    let Some(role) = &learning.role else {
        return "the engineer".to_string();
    };
    let title = role_title(role, learning.reviewer);
    match (&learning.review, learning.round) {
        (Some(review), Some(round)) => format!("the {title} of review {review}, round {round}"),
        (Some(review), None) => format!("the {title} of review {review}"),
        (None, _) => format!("the {title}"),
    }
}

/// The session the terminal at `address` last recorded with `heelr session`.
fn last_session_of(space: &Space, address: &str) -> anyhow::Result<Option<String>> {
    let mut found = None;
    space.sessions().back(|session: Session| {
        if session.address.as_deref() == Some(address) {
            found = Some(session.session);
        }
        found.is_none()
    })?;
    Ok(found)
}

#[cfg(test)]
mod tests;
