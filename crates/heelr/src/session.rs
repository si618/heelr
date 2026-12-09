//! `heelr session`: the agent session each terminal Heelr starts begins with, and the
//! record of it in the space's `sessions.jsonl`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{
    Hc, REVIEW_LABEL, ROLE_LABEL, ROUND_LABEL, RUN_LABEL, Role, SESSION_LABEL, SPACE_LABEL,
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

/// The arguments that give the Claude Code in this terminal its session, for a template's
/// command, and the line that records it. The terminal must carry `heelr.role`. A terminal
/// that Heelr started again carries the session to resume in its `heelr.session` label, and
/// gets `--resume`. Any other gets the session `new_id` makes, and `--session-id`. Either
/// way, Heelr records the session with the terminal and `folder`, the folder the agent
/// starts in, so a worker can be started again once it has stopped.
pub fn start(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    new_id: impl FnOnce() -> String,
    at: u64,
) -> Result<String, Error> {
    let address = hc.own_address().ok_or(Error::NoRole)?;
    let mut labels = hc.terminal(address)?.labels;
    let role = Role::from(labels.remove(ROLE_LABEL).ok_or(Error::NoRole)?);
    let space = labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)?;
    let resumes = labels
        .remove(SESSION_LABEL)
        .filter(|session| is_session_id(session));
    let (session, arguments) = match resumes {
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
    Space::new(root, &space)?.sessions().append(&Session {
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
