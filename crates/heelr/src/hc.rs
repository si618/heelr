//! Every call Heelr makes to herdr-core goes through this module, so a change in `hc`
//! is a change in one place.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::error::Error;

mod cli;
mod draft;
mod event;
#[cfg(test)]
pub(crate) mod fake;
mod install;
mod launch;
mod names;
mod terminal;

pub use cli::{CLI_LIMIT, HcCli, START_LIMIT};
pub use draft::{
    DRAFT_WAIT_ADVISED, DRAFT_WAIT_DEFAULT, core_config_from_env, core_folder, draft_wait,
};
pub use event::{Event, Events, Line, SILENCE, parse_event};
pub use install::{
    APP_HOME, Core, Found, Install, Location, Machine, TESTED_VERSIONS, mod_logic_path, parse_core,
    parse_machines, parse_version,
};
pub use launch::{
    FirstMessage, Launch, Parent, Program, Started, Typed, first_message, is_name_taken,
    parse_started, parse_templates, parse_typed, terminal_name,
};
pub use names::{
    AGENT_LABEL, BUILD_LABEL, DEMO_LABEL, DEMO_SPACE, DEMO_SPACES, DONE_LABEL, DROVER_TEMPLATE,
    FAKE_DEMO_SPACE, FAKE_DROVER_TEMPLATE, FAKE_REFLECTOR_TEMPLATE, FAKE_REVIEWER_TEMPLATE,
    FAKE_VERIFIER_TEMPLATE, FAKE_WORKER_TEMPLATE, KEPT_DEMO_LABEL, MODEL_LABEL, PROGRESS_LABEL,
    REFLECTION_LABEL, REFLECTOR_TEMPLATE, REVIEW_LABEL, REVIEWER_LABEL, REVIEWER_TEMPLATE,
    ROLE_LABEL, ROUND_LABEL, RUN_LABEL, SESSION_LABEL, SPACE_LABEL, TEMPLATES, VERDICT_LABEL,
    VERIFIER_TEMPLATE, WATCHED_LABEL, WHERE_LABEL, WORKER_TEMPLATE, demo_space, drover_template,
    reflector_template, reviewer_template, verifier_template, worker_template,
};
pub use terminal::{
    AgentState, Detail, Listed, OLDER_REVIEWER_ROLES, Reported, Role, parse_detail, parse_listing,
};

/// What Heelr needs from herdr-core. Tests replace it with a fake.
pub trait Hc {
    /// The terminals Heelr counts as the space's: those that carry `herdr.space=<space>`,
    /// and the space's watcher, which carries `heelr.space=<space>` in its place.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its listing can't be read.
    fn terminals_in_space(&self, space: &str) -> Result<Vec<Listed>, Error>;
    /// The terminals the Herdr app shows in the space: those that carry
    /// `herdr.space=<space>`. A space with none has closed, whatever watches it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its listing can't be read.
    fn app_terminals(&self, space: &str) -> Result<Vec<Listed>, Error>;
    /// One terminal, with its labels and what its agent reports.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure, such as for an address no terminal has. Returns [`Error::HcOutput`] when
    /// its answer can't be read.
    fn terminal(&self, address: &str) -> Result<Detail, Error>;
    /// Every terminal that carries `heelr.run=<run>`, in any space, finished ones included,
    /// as `hc ls --all` lists them. `hc` keeps a finished terminal for a day.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its listing can't be read.
    fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<Listed>>;
    /// Every live terminal that carries `heelr.role=<role>`, in any space.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its listing can't be read.
    fn role_terminals(&self, role: &Role) -> anyhow::Result<Vec<Listed>>;
    /// Every live terminal that carries `heelr.review=<worktree>`, in any space. Two spaces can
    /// each review a worktree of the same name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its listing can't be read.
    fn review_terminals(&self, worktree: &str) -> Result<Vec<Listed>, Error>;
    /// Every live terminal, in any space or in none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, [`Error::HcFailed`] when it reports a
    /// failure, and [`Error::HcOutput`] when its listing can't be read.
    fn live_terminals(&self) -> Result<Vec<Listed>, Error>;
    /// The address of the terminal this process runs in, if it runs in one.
    fn own_address(&self) -> Option<&str>;
    /// The names of the templates `hc run` can start.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its list can't be read.
    fn templates(&self) -> Result<Vec<String>, Error>;
    /// Starts a template in a new terminal, a child of this one that outlives it, and
    /// comes back once the task is sent or `hc` gives up waiting to send it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it fails
    /// or gives no answer in time. Returns [`Error::HcOutput`] when its answer can't be read.
    fn start(&self, launch: &Launch) -> Result<Started, Error>;
    /// The message [`Hc::start`] types first for the template `template` and the task
    /// `task`, the template's instructions with the task, to type again when `hc` didn't.
    /// `None` when the template's file can't be read.
    fn first_message(&self, template: &str, task: &str) -> Option<String>;
    /// Starts a program in a new terminal with no parent, and comes back at once.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure. Returns [`Error::HcOutput`] when its answer can't be read.
    fn run_program(&self, program: &Program) -> Result<Started, Error>;
    /// Types `text` into a terminal and submits it, and says whether the agent started a
    /// turn on it. `hc` refuses a blocked program.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// refuses or fails to type the text. Returns [`Error::HcOutput`] when its answer can't be
    /// read.
    fn send(&self, address: &str, text: &str) -> Result<Typed, Error>;
    /// Starts to send `text` as [`Hc::send`] does, and comes back without waiting for it to
    /// be typed. `hc` holds a send while a person has an unfinished draft in the terminal,
    /// for as long as herdr-core's `draft_wait`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start. What came of the send itself comes
    /// later, from [`Sending::ended`].
    fn start_send(&self, address: &str, text: &str) -> anyhow::Result<Box<dyn Sending + '_>>;
    /// Sets one label on a terminal, or removes it when `value` is empty. Everything that
    /// follows `hc events` hears of it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// refuses the label or finds no terminal at the address.
    fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()>;
    /// Ends the program in a terminal, and comes back once it has ended.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure, such as for an address no terminal has.
    fn kill(&self, address: &str) -> Result<(), Error>;
    /// Presses the agent's stop key in a terminal, as `hc interrupt` does. The agent ends
    /// its turn and keeps its session.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc` can't start, and [`Error::HcFailed`] when it
    /// reports a failure, such as for an address no terminal has.
    fn interrupt(&self, address: &str) -> anyhow::Result<()>;
    /// The space's terminals as they are now, then each change as it happens. The stream
    /// ends when `hc events` does.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] when `hc events` can't start. A failure after it starts ends
    /// the stream instead.
    fn events(&self, space: &str) -> anyhow::Result<Events>;
}

/// A line that `hc` was asked to type, and might still hold. Dropping it cancels the send
/// when `hc` hasn't typed the line yet.
pub trait Sending {
    /// What came of the send, waiting up to `wait` for it. `None` while `hc` holds the line.
    /// Once this has given an answer, it isn't asked again.
    fn ended(&mut self, wait: Duration) -> Option<anyhow::Result<Typed>>;
}

/// Whether `error` is `hc` saying that no terminal has the address asked for, as after
/// `hc rm` removed it. Any other failure says nothing about the terminal.
pub fn is_not_found(error: &Error) -> bool {
    matches!(error, Error::HcFailed { stderr, .. } if stderr.contains(r#""kind":"not_found""#))
}

/// The lines that tell a person a task wasn't sent, and how to look at the terminal.
pub fn task_not_sent(address: &str, reason: Option<&str>) -> String {
    let reason = reason.unwrap_or("hc gave no reason");
    format!("the task wasn't sent: {reason}\ncheck its screen with `hc read {address}`")
}

/// Fails unless `hc run` can start the template `name`. `hc` runs an unknown template
/// name as a program, which would fail with a less useful message.
///
/// # Errors
///
/// Returns [`Error::NoTemplate`] when `hc` lists no template named `name`. Passes on the error `hc`
/// reports when it can't list its templates.
pub fn require_template(hc: &impl Hc, name: &str) -> Result<(), Error> {
    if hc.templates()?.iter().any(|template| template == name) {
        return Ok(());
    }
    Err(Error::NoTemplate {
        template: name.to_string(),
    })
}

/// A terminal of a space, as `hc ls` lists it and `hc get` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub listed: Listed,
    pub detail: Detail,
}

/// Each terminal in the space with the id `space`, from one listing and one `hc get` for
/// each terminal. A command that asks several questions of the space passes this to each.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the space's terminals or describe one of them.
pub fn seen_in_space(hc: &impl Hc, space: &str) -> Result<Vec<Seen>, Error> {
    seen_with(hc, space, &BTreeMap::new())
}

/// [`seen_in_space`], with no `hc get` for a terminal that `known` holds under its address.
pub(crate) fn seen_with(
    hc: &impl Hc,
    space: &str,
    known: &BTreeMap<String, Detail>,
) -> Result<Vec<Seen>, Error> {
    hc.terminals_in_space(space)?
        .into_iter()
        .map(|listed| {
            // `hc ls` leaves the labels out, so each terminal takes one more call.
            let detail = match known.get(&listed.address) {
                Some(detail) => detail.clone(),
                None => hc.terminal(&listed.address)?,
            };
            Ok(Seen { listed, detail })
        })
        .collect()
}

/// Each terminal on the machine, from one listing and one `hc get` for each terminal. A
/// terminal that `hc rm` removed after the listing is left out.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the terminals or describe one of them.
pub fn seen_everywhere(hc: &impl Hc) -> Result<Vec<Seen>, Error> {
    let mut seen = Vec::new();
    for listed in hc.live_terminals()? {
        match hc.terminal(&listed.address) {
            Ok(detail) => seen.push(Seen { listed, detail }),
            Err(error) if is_not_found(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(seen)
}

/// The terminals of `seen` whose program hasn't ended, each with its labels.
pub fn live_of(seen: &[Seen]) -> Vec<Detail> {
    seen.iter()
        .filter(|seen| !seen.detail.is_finished())
        .map(|seen| seen.detail.clone())
        .collect()
}

/// The terminals in the space with the id `space` whose program hasn't ended, each with
/// its labels. One listing answers every question a command asks of the space.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the space's terminals or describe one of them.
pub fn live_terminals(hc: &impl Hc, space: &str) -> Result<Vec<Detail>, Error> {
    Ok(live_of(&seen_in_space(hc, space)?))
}

/// The address of the first live terminal in the space that carries `key=value`.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the space's terminals or describe one of them.
pub fn find_labelled(
    hc: &impl Hc,
    space: &str,
    key: &str,
    value: &str,
) -> anyhow::Result<Option<String>> {
    for listed in hc.terminals_in_space(space)? {
        let detail = hc.terminal(&listed.address)?;
        // `hc ls` leaves a finished terminal out, and one can end before this call.
        if !detail.is_finished() && detail.has_label(key, value) {
            return Ok(Some(listed.address));
        }
    }
    Ok(None)
}

/// The name the Herdr app shows for the space that `terminals` are in, from the first that
/// the app shows in a tab. Every terminal of a space carries the same name, so one is enough.
pub fn space_name(terminals: &[Detail]) -> Option<String> {
    terminals.iter().find_map(Detail::space_name)
}

/// The space with the id `id` as a person reads it: its name with the id beside it, which a
/// command's `--space` takes, or the id alone when the space's name isn't known.
pub fn space_shown(id: &str, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{name} ({id})"),
        None => id.to_string(),
    }
}

/// The id in `named`, a space as a command's `--space` takes it. The Herdr app names a
/// space on another machine `<machine>/<id>`, and the label on that machine holds the id
/// alone, so the machine is dropped.
pub fn space_id(named: &str) -> &str {
    named.rsplit_once('/').map_or(named, |(_machine, id)| id)
}

/// The space to act on: the one named, as [`space_id`] reads it, else the space of the
/// terminal this runs in.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this terminal carries no space label, or
/// this runs in no terminal. Passes on the error `hc` reports when it can't describe this terminal.
pub fn space_of(hc: &impl Hc, named: Option<&str>) -> Result<String, Error> {
    if let Some(space) = named {
        return Ok(space_id(space).to_string());
    }
    let address = hc.own_address().ok_or(Error::NoSpace)?;
    let mut labels = hc.terminal(address)?.labels;
    labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)
}

/// The space `command` acts on, as [`space_of`] finds it, refused when this runs in a
/// terminal of another space, so a drover acts on its own space alone.
///
/// # Errors
///
/// Returns [`Error::OtherSpace`] when this runs in a terminal of a space other than the one named.
/// Also returns the errors [`space_of`] returns, and the error `hc` reports when it can't describe
/// this terminal.
pub fn own_space_of(
    hc: &impl Hc,
    named: Option<&str>,
    command: &'static str,
) -> anyhow::Result<String> {
    let space = space_of(hc, named)?;
    let own = match hc.own_address() {
        Some(address) => hc.terminal(address)?.labels.remove(SPACE_LABEL),
        None => None,
    };
    match own {
        Some(own) if own != space => Err(Error::OtherSpace {
            command,
            own,
            space,
        }
        .into()),
        _ => Ok(space),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_terminals_leaves_out_a_terminal_whose_program_has_ended() {
        let finished = Detail {
            state: Some("finished".to_string()),
            ..fake::terminal("t3", &[(SPACE_LABEL, "sp1")])
        };
        let hc = fake::FakeHc {
            terminals: vec![fake::terminal("t2", &[(SPACE_LABEL, "sp1")]), finished],
            ..fake::FakeHc::default()
        };

        let live = live_terminals(&hc, "sp1").unwrap();

        let addresses: Vec<&str> = live.iter().map(|detail| detail.address.as_str()).collect();
        assert_eq!(addresses, ["t2"]);
    }

    #[test]
    fn space_name_reads_the_first_terminal_the_app_shows_in_a_tab() {
        let terminals = [
            fake::terminal("t1", &[(SPACE_LABEL, "sp1")]),
            fake::terminal("t2", &[(WHERE_LABEL, "Heelr / fix / anchors")]),
            fake::terminal("t3", &[(WHERE_LABEL, "Other / 1")]),
        ];

        assert_eq!(space_name(&terminals).as_deref(), Some("Heelr"));
    }

    #[test]
    fn space_name_is_none_when_no_terminal_is_in_a_tab() {
        let terminals = [fake::terminal("t1", &[(WHERE_LABEL, "no tab")])];

        assert_eq!(space_name(&terminals), None);
    }

    #[test]
    fn space_shown_puts_the_id_beside_the_name() {
        assert_eq!(space_shown("sp1", Some("Heelr")), "Heelr (sp1)");
        assert_eq!(space_shown("sp1", None), "sp1");
    }

    #[test]
    fn find_labelled_passes_over_a_terminal_whose_program_has_ended() {
        let labels = [(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")];
        let finished = Detail {
            state: Some("finished".to_string()),
            ..fake::terminal("t2", &labels)
        };
        let hc = fake::FakeHc {
            terminals: vec![finished, fake::terminal("t3", &labels)],
            ..fake::FakeHc::default()
        };

        let found = find_labelled(&hc, "sp1", RUN_LABEL, "fix-anchors").unwrap();

        assert_eq!(found.as_deref(), Some("t3"));
    }

    #[test]
    fn find_labelled_finds_none_when_the_only_terminal_with_the_label_has_ended() {
        let finished = Detail {
            state: Some("finished".to_string()),
            ..fake::terminal("t2", &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")])
        };
        let hc = fake::FakeHc {
            terminals: vec![finished],
            ..fake::FakeHc::default()
        };

        let found = find_labelled(&hc, "sp1", RUN_LABEL, "fix-anchors").unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn is_not_found_reads_the_kind_of_the_error_hc_prints() {
        let failed = |stderr: &str| Error::HcFailed {
            args: vec![],
            stderr: stderr.to_string(),
        };
        let gone = r#"{"error":{"hint":"see `hc ls --all`","kind":"not_found","message":"no terminal \"t9\""}}"#;
        let other = r#"{"error":{"kind":"invalid_params","message":"not_found"}}"#;

        assert!(is_not_found(&failed(gone)));
        assert!(!is_not_found(&failed(other)));
        assert!(!is_not_found(&Error::NoSpace));
    }
}
