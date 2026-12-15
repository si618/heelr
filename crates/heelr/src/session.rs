//! `heelr session`: the agent session each terminal Heelr starts begins with, and the
//! record of it in the space's `sessions.jsonl`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::{
    Hc, REVIEW_LABEL, REVIEWER_LABEL, ROLE_LABEL, ROUND_LABEL, RUN_LABEL, Role, SESSION_LABEL,
    SPACE_LABEL,
};
use crate::state::Space;

/// The agent whose arguments [`start`] prints, by the name `hc` and `heelr status` give it.
/// Claude Code is the one agent with templates.
pub const AGENT: &str = "claude-code";

/// The agent session a terminal started with or took up again, and the folder it started
/// in. An agent finds a session again only from that folder. A line written before
/// `heelr session` named only the run, the time, the session, and the folder, and it was
/// always a worker's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The terminal's `heelr.role`.
    #[serde(default = "worker")]
    pub role: Role,
    /// The run a worker is doing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The worktree whose review a reviewer or a verifier reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
    /// The round of that review it was started for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    /// The `hc` address of the terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The agent the terminal runs, such as `claude-code`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub session: String,
    pub folder: PathBuf,
    /// When the session started or was taken up again, in milliseconds since the Unix
    /// epoch.
    pub at: u64,
}

fn worker() -> Role {
    Role::Worker
}

/// Whether `session` has the form of a UUID's text. A session goes into a template's
/// command line, so nothing else is let through.
pub(crate) fn is_session_id(session: &str) -> bool {
    session.len() == 36
        && session.char_indices().all(|(at, c)| match at {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// The title of the drover's terminal, which leads the space. A no-break space joins the
/// words, as in [`round_title`], because the shell splits what `heelr session` prints at
/// each space.
pub(crate) const DROVER_TITLE: &str = "space\u{a0}drover";

/// The title of a reflector's terminal, joined as [`DROVER_TITLE`] is.
pub(crate) const REFLECTOR_TITLE: &str = "space\u{a0}reflector";

/// The word a verifier's title ends with, where a reviewer's has its name.
pub(crate) const VERIFIER_TITLE: &str = "verifier";

/// The title of a terminal of a round that reads the work of `run`: the run, then `part`, which is the
/// reviewer's name or [`VERIFIER_TITLE`], so the tabs of one run read together. A no-break
/// space joins them, because a template's command is `claude $(heelr session)` and the
/// shell splits what `heelr session` prints at each space.
pub(crate) fn round_title(run: &str, part: &str) -> String {
    format!("{run}\u{a0}{part}")
}

/// Whether `word` can go into a template's command line as part of a title. The shell
/// splits what `heelr session` prints into words and expands a `*` or a `?` in it, and an
/// agent reads a word that starts with `-` as an option.
fn is_title_word(word: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/');
    word.starts_with(|c: char| c.is_ascii_alphanumeric()) && word.chars().all(allowed)
}

/// The title of the terminal with `role` and the rest of its `labels`: what its tab reads
/// in the Herdr app. A worker's is its run, a reviewer's and a verifier's are
/// [`round_title`], and the drover's is [`DROVER_TITLE`], and a reflector's is
/// [`REFLECTOR_TITLE`]. A round's title names
/// `delivered`, the run whose work the round reads. A review goes by its worktree's
/// folder, which isn't the run's name when the run has no worktree of its own, so the
/// review's name stands in only when no run is known. `None` for any other role, and for a
/// run or a review whose name [`is_title_word`] refuses.
fn title(
    role: &Role,
    labels: &BTreeMap<String, String>,
    delivered: Option<&String>,
) -> Option<String> {
    let word = |label: &str| labels.get(label).filter(|word| is_title_word(word));
    let reviewed = || {
        delivered
            .filter(|run| is_title_word(run))
            .or_else(|| word(REVIEW_LABEL))
    };
    match role {
        Role::Drover => Some(DROVER_TITLE.to_string()),
        Role::Worker => word(RUN_LABEL).cloned(),
        Role::Reviewer | Role::Security | Role::Adversary => {
            let reviewer = match role {
                Role::Security => Reviewer::Security,
                Role::Adversary => Reviewer::Adversary,
                _ => labels
                    .get(REVIEWER_LABEL)
                    .and_then(|name| Reviewer::named(name).ok())
                    .unwrap_or(Reviewer::Standards),
            };
            reviewed().map(|run| round_title(run, reviewer.name()))
        }
        Role::Verifier => reviewed().map(|run| round_title(run, VERIFIER_TITLE)),
        Role::Reflector => Some(REFLECTOR_TITLE.to_string()),
        Role::Watch | Role::Other(_) => None,
    }
}

/// The arguments that give the Claude Code in this terminal its session, for a template's
/// command, and the line that records it. The terminal must carry `heelr.role`. A terminal
/// that Heelr started again carries the session to resume in its `heelr.session` label, and
/// gets `--resume`. Any other gets the session `new_id` makes, and `--session-id`. Both
/// get `-n` with the terminal's [`title`], when it has one, which Claude Code sets as the
/// terminal's title. `delivered` gives the run last delivered in the worktree a folder is
/// in, which is the run a reviewer or a verifier that starts there reads, and only they
/// ask it. Either way, Heelr records the session with the terminal and `folder`, the folder the agent
/// starts in, so a worker can be started again once it has stopped.
pub fn start(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    new_id: impl FnOnce() -> String,
    at: u64,
    delivered: impl FnOnce(&Space, &Path) -> Option<String>,
) -> Result<String, Error> {
    let address = hc.own_address().ok_or(Error::NoRole)?;
    let mut labels = hc.terminal(address)?.labels;
    let role = Role::from(labels.remove(ROLE_LABEL).ok_or(Error::NoRole)?);
    let space = labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)?;
    let resumes = labels
        .remove(SESSION_LABEL)
        .filter(|session| is_session_id(session));
    let space = Space::new(root, &space)?;
    let delivered = match role {
        Role::Reviewer | Role::Security | Role::Adversary | Role::Verifier => {
            delivered(&space, folder)
        }
        Role::Drover | Role::Worker | Role::Reflector | Role::Watch | Role::Other(_) => None,
    };
    let title = title(&role, &labels, delivered.as_ref());
    let (session, mut arguments) = match resumes {
        Some(session) => {
            let arguments = format!("--resume {session}");
            (session, arguments)
        }
        None => {
            let session = new_id();
            let arguments = format!("--session-id {session}");
            (session, arguments)
        }
    };
    if let Some(title) = title {
        arguments.push_str(" -n ");
        arguments.push_str(&title);
    }
    space.sessions().append(&Session {
        role,
        run: labels.remove(RUN_LABEL),
        review: labels.remove(REVIEW_LABEL),
        round: labels
            .remove(ROUND_LABEL)
            .and_then(|round| round.parse().ok()),
        address: Some(address.to_string()),
        agent: Some(AGENT.to_string()),
        session,
        folder: folder.to_path_buf(),
        at,
    })?;
    Ok(arguments)
}

/// The session the last worker of `run` started with, when it recorded one.
pub(crate) fn last_session(space: &Space, run: &str) -> Result<Option<Session>, Error> {
    let records = space.sessions().read::<Session>()?.records;
    Ok(records
        .into_iter()
        .rev()
        .find(|session| session.run.as_deref() == Some(run) && is_session_id(&session.session)))
}

#[cfg(test)]
mod tests;
