//! The agent session each terminal Heelr starts begins with, and the record of it in the
//! space's `sessions.jsonl`. `heelr start` begins one, and so does `heelr session`, for a
//! template whose command is `claude $(heelr session)`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::{
    AGENT_LABEL, Hc, MODEL_LABEL, REVIEW_LABEL, ROUND_LABEL, RUN_LABEL, Role, SESSION_LABEL,
    SPACE_LABEL,
};
use crate::profile::{self, Field, Placeholder, Profile, Runs, is_title_char};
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
    /// The model Heelr started the agent on. `None` is the agent's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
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
/// words, as in [`round_title`].
pub(crate) const DROVER_TITLE: &str = "space\u{a0}drover";

/// The title of a reflector's terminal, joined as [`DROVER_TITLE`] is.
pub(crate) const REFLECTOR_TITLE: &str = "space\u{a0}reflector";

/// The word a verifier's title ends with, where a reviewer's has its name.
pub(crate) const VERIFIER_TITLE: &str = "verifier";

/// The title of a terminal of a round that reads the work of `run`: the run, then `part`, which is the
/// reviewer's name or [`VERIFIER_TITLE`], so the tabs of one run read together. A no-break
/// space joins them, because the shell that runs `claude $(heelr session)` splits what
/// `heelr session` prints at each space.
pub(crate) fn round_title(run: &str, part: &str) -> String {
    format!("{run}\u{a0}{part}")
}

/// Whether `word` can go into an agent's arguments as part of a title. An agent reads a word
/// that starts with `-` as an option, and [`is_title_char`] says which characters can't.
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

/// [`Error::NoRole`], with the terminals that begin a session.
fn no_role() -> anyhow::Error {
    Error::NoRole.advise(
        "`heelr start` and `heelr session` run only from the command of a template that Heelr starts",
    )
}

/// The profile of the agent that `labels` name, or [`profile::DEFAULT`]'s when they hold no
/// `heelr.agent`.
fn profile_of(labels: &BTreeMap<String, String>) -> anyhow::Result<&'static Profile> {
    let name = labels
        .get(AGENT_LABEL)
        .map_or(profile::DEFAULT, String::as_str);
    profile::named(name).ok_or_else(|| {
        Error::UnknownAgent {
            name: name.to_string(),
        }
        .advise(format!(
            "this terminal's `heelr.agent` label names an agent this `heelr` has no profile for: it has `{}`",
            profile::names().join("`, `")
        ))
    })
}

/// A session that [`start`] recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The space the session is recorded in.
    pub space: Space,
    /// The profile of the agent the session is for.
    pub profile: &'static Profile,
    /// The arguments that give the agent the session, its title, and its model.
    pub arguments: Vec<String>,
}

impl Session {
    /// What the session's agent ran, which a worker that's started again runs too.
    pub(crate) fn runs(&self) -> Runs {
        Runs {
            agent: self.agent.clone().unwrap_or(profile::DEFAULT.to_string()),
            model: self.model.clone(),
        }
    }
}

impl Started {
    /// The arguments as `heelr session` prints them, for a shell to split at each space.
    pub fn to_line(&self) -> String {
        self.arguments.join(" ")
    }
}

/// Records the session of the agent in this terminal, which starts in `folder`, and gives
/// its arguments from the profile that the terminal's `heelr.agent` label names. It resumes a
/// `heelr.session` label's session, or else starts `new_id`'s. `delivered` names the run a
/// reviewer or verifier reads.
///
/// # Errors
///
/// Returns [`Error::NoRole`] when this terminal has no role, and [`Error::NoSpace`] when it names
/// no space. Returns [`Error::UnknownAgent`] when no profile has the name in its `heelr.agent`
/// label. Returns [`Error::ProfileArgument`] when the profile can't fill its arguments,
/// [`Error::State`] when the session can't be recorded, and the error `hc` reports when it can't
/// describe this terminal.
pub fn start(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    new_id: impl FnOnce() -> String,
    at: u64,
    delivered: impl FnOnce(&Space, &Path) -> Option<String>,
) -> anyhow::Result<Started> {
    let address = hc.own_address().ok_or_else(no_role)?;
    let mut labels = hc.terminal(address)?.labels;
    let role = Role::of(&labels).ok_or_else(no_role)?;
    let profile = profile_of(&labels)?;
    let reviewer = Reviewer::of(&labels);
    let space = labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)?;
    let resumes = labels
        .remove(SESSION_LABEL)
        .filter(|session| is_session_id(session));
    let space = Space::of_terminal(root, &space, &labels)?;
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
    let model = labels.remove(MODEL_LABEL);
    if let Some(model) = &model {
        let on_model = profile
            .fill(Field::Model, &[(Placeholder::Model, model)])
            .map_err(unfilled(Field::Model))?;
        arguments.extend(on_model);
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
        model,
        session,
        folder: folder.to_path_buf(),
        at,
    })?;
    Ok(Started {
        space,
        profile,
        arguments,
    })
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
