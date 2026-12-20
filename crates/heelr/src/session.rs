//! `heelr session`: the agent session each terminal Heelr starts begins with, and the
//! record of it in the space's `sessions.jsonl`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::{Hc, REVIEW_LABEL, ROUND_LABEL, RUN_LABEL, Role, SESSION_LABEL, SPACE_LABEL};
use crate::profile::{self, Field, Placeholder, is_title_char};
use crate::state::Space;

pub(crate) use crate::profile::is_session_id;

/// The agent session a terminal started with or took up again, and the folder it started
/// in. An agent finds a session again only from that folder. A line written before
/// `heelr session` named only the run, the time, the session, and the folder, and it was
/// always a worker's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The terminal's `heelr.role`.
    #[serde(default = "worker")]
    pub role: Role,
    /// Which reviewer a reviewer is. A line written before 2026-12-15 has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<Reviewer>,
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
    word.starts_with(|c: char| c.is_ascii_alphanumeric()) && word.chars().all(is_title_char)
}

/// The title of a terminal: what its tab reads in the Herdr app. `role` is the terminal's
/// role, `reviewer` says which reviewer it is when that role is `reviewer`, and `labels`
/// holds the rest of its labels. A worker's title is its run, a reviewer's and a verifier's
/// are [`round_title`], the drover's is [`DROVER_TITLE`], and a reflector's is
/// [`REFLECTOR_TITLE`]. A round's title names
/// `delivered`, the run whose work the round reads. A review goes by its worktree's folder,
/// which isn't the run's name when the run has no worktree of its own, so the review's name
/// stands in only when no run is known. `None` for any other role, and for a run or a
/// review whose name [`is_title_word`] refuses.
fn title(
    role: &Role,
    reviewer: Option<Reviewer>,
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
        Role::Reviewer => Some(round_title(reviewed()?, reviewer?.name())),
        Role::Verifier => reviewed().map(|run| round_title(run, VERIFIER_TITLE)),
        Role::Reflector => Some(REFLECTOR_TITLE.to_string()),
        Role::Watch | Role::Other(_) => None,
    }
}

/// The arguments that give the agent in this terminal its session, for a template's
/// command, and the line that records it. The agent is the one [`profile::DEFAULT`] names,
/// and its profile gives the arguments. The terminal must carry `heelr.role`. A terminal
/// that Heelr started again carries the session to resume in its `heelr.session` label, and
/// gets the profile's `session.resume`. Any other gets the session `new_id` makes, and
/// `session.new`. Both get the profile's `title` with the terminal's [`title`], when it
/// has one, which the agent sets as the terminal's title. `delivered` gives the run last
/// delivered in the worktree a folder is in, which is the run a reviewer or a verifier that
/// starts there reads, and only they ask it. Either way, Heelr records the session with the
/// terminal and `folder`, the folder the agent starts in, so a worker can be started again
/// once it has stopped.
pub fn start(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    new_id: impl FnOnce() -> String,
    at: u64,
    delivered: impl FnOnce(&Space, &Path) -> Option<String>,
) -> Result<String, Error> {
    let profile = profile::named(profile::DEFAULT).ok_or_else(|| Error::UnknownAgent {
        name: profile::DEFAULT.to_string(),
    })?;
    let address = hc.own_address().ok_or(Error::NoRole)?;
    let mut labels = hc.terminal(address)?.labels;
    let role = Role::of(&labels).ok_or(Error::NoRole)?;
    let reviewer = Reviewer::of(&labels);
    let space = labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)?;
    let resumes = labels
        .remove(SESSION_LABEL)
        .filter(|session| is_session_id(session));
    let space = Space::new(root, &space)?;
    let delivered = match role {
        Role::Reviewer | Role::Verifier => delivered(&space, folder),
        Role::Drover | Role::Worker | Role::Reflector | Role::Watch | Role::Other(_) => None,
    };
    let title = title(&role, reviewer, &labels, delivered.as_ref());
    let (session, field) = match resumes {
        Some(session) => (session, Field::SessionResume),
        None => (new_id(), Field::SessionNew),
    };
    let unfilled = |field: Field| {
        move |problem| Error::ProfileArgument {
            agent: profile.name,
            field: field.name(),
            problem,
        }
    };
    let mut arguments = profile
        .fill(field, &[(Placeholder::Id, &session)])
        .map_err(unfilled(field))?;
    if let Some(title) = title {
        let titled = profile
            .fill(Field::Title, &[(Placeholder::Title, &title)])
            .map_err(unfilled(Field::Title))?;
        arguments.extend(titled);
    }
    space.sessions().append(&Session {
        role,
        reviewer,
        run: labels.remove(RUN_LABEL),
        review: labels.remove(REVIEW_LABEL),
        round: labels
            .remove(ROUND_LABEL)
            .and_then(|round| round.parse().ok()),
        address: Some(address.to_string()),
        agent: Some(profile.name.to_string()),
        session,
        folder: folder.to_path_buf(),
        at,
    })?;
    Ok(arguments.join(" "))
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
