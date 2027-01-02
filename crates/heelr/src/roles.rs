//! The commands that run only in a terminal of one kind, and the check each makes of the
//! `heelr.role` of the terminal it runs in. An agent's command refuses a terminal of any
//! other role, and the engineer's own, which carries none. The engineer's command refuses a
//! terminal that carries any role. The check catches a mistake and proves nothing, because
//! whoever runs a command sets `HC_TERMINAL_ID`.

use crate::error::Error;
use crate::hc::{DEMO_LABEL, Hc, Role, SPACE_LABEL};
use crate::state::Demo;

/// A command that runs only in a terminal of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `heelr route set`, which makes the drover route, or changes its head.
    RouteSet,
    /// `heelr route add`, which adds a step to it.
    RouteAdd,
    /// `heelr route edit`, which changes a step's texts.
    RouteEdit,
    /// `heelr route move`, which reorders a step.
    RouteMove,
    /// `heelr route remove`, which removes one.
    RouteRemove,
    /// `heelr route next`, which says which step is next.
    RouteNext,
    /// `heelr route done`, which marks one done.
    RouteDone,
    /// `heelr route note`, which records a reason in its journal.
    RouteNote,
    /// `heelr run status`, which a worker runs after each step.
    RunStatus,
    /// `heelr run deliver`, which a worker runs when its run is done.
    RunDeliver,
    /// `heelr run done`, which the drover runs when the engineer says a run is finished.
    RunDone,
    /// `heelr start`, which the command of a real agent's template runs.
    Start,
    /// `heelr news read`, which the drover runs when the watcher nudges it.
    NewsRead,
    /// `heelr news wait`, which the drover keeps running to catch the news it hasn't read.
    NewsWait,
    /// `heelr review start --include`, which puts a file held back in a round.
    ReviewInclude,
    /// `heelr review finding`, which a round's reviewer runs for each defect.
    ReviewFinding,
    /// `heelr review vote`, which a verifier runs for each finding it judges.
    ReviewVote,
    /// `heelr review done`, which a round's reviewer runs when it has read the round.
    ReviewDone,
    /// `heelr review reply`, which a worker runs to answer a finding or a comment.
    ReviewReply,
    /// `heelr review comment`, the engineer's comment on a round.
    ReviewComment,
    /// `heelr review ask`, the engineer's question to a run's worker.
    ReviewAsk,
    /// `heelr review decide`, what the engineer decides in a thread, or what the drover says
    /// they decided.
    ReviewDecide,
    /// `heelr review open`, which says the engineer read a thread's latest answer.
    ReviewOpen,
    /// `heelr review send`, which sends a round back to be fixed.
    ReviewSend,
    /// `heelr review approve`, the engineer's approval of a round.
    ReviewApprove,
    /// `heelr pr review`, which opens a pull request for the engineer to read.
    PrReview,
    /// `heelr pr remove`, which deletes one with the comments the engineer wrote on it.
    PrRemove,
    /// `heelr pr pushed`, which the review pane runs to ask whether a pull request was pushed to.
    PrPushed,
    /// `heelr reflect`, which gathers what a reflection reads, for the drover or the
    /// engineer.
    Reflect,
    /// `heelr reflect show`, which prints what the reflectors suggested, for the drover or
    /// the engineer.
    ReflectShow,
    /// `heelr reflect suggest`, which a reflector runs for each change it suggests.
    ReflectSuggest,
    /// `heelr reflect done`, which a reflector runs when it has read its reflection.
    ReflectDone,
    /// `heelr settings set`, which changes a setting at the user or the session level.
    SettingsSet,
    /// `heelr settings unset`, which removes one.
    SettingsUnset,
    /// `heelr up --set`, which sets the session level as the space starts.
    UpSet,
    /// `heelr demo --set`, which sets the demo's own level as it starts.
    DemoSet,
    /// `heelr pause`, which pauses a space's agents.
    Pause,
    /// `heelr resume`, which resumes them.
    Resume,
    /// `heelr watch`, which `heelr up` starts as the space's watcher.
    Watch,
}

/// Whose terminal a command runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// An agent's: one whose `heelr.role` is one of these.
    In(&'static [Role]),
    /// The engineer's: one with no `heelr.role`.
    Engineer,
    /// The engineer's, or an agent's whose `heelr.role` is one of these.
    EngineerOr(&'static [Role]),
}

const WORKER: &[Role] = &[Role::Worker];
const DROVER: &[Role] = &[Role::Drover];
const REVIEWER: &[Role] = &[Role::Reviewer];
const VERIFIER: &[Role] = &[Role::Verifier];
const REFLECTOR: &[Role] = &[Role::Reflector];
const WATCH: &[Role] = &[Role::Watch];
const AGENTS: &[Role] = &[
    Role::Drover,
    Role::Worker,
    Role::Reviewer,
    Role::Verifier,
    Role::Reflector,
];

impl Command {
    /// Every command, in the order `heelr --help` lists them.
    pub const ALL: [Self; 39] = [
        Self::UpSet,
        Self::Pause,
        Self::Resume,
        Self::RouteSet,
        Self::RouteAdd,
        Self::RouteEdit,
        Self::RouteMove,
        Self::RouteRemove,
        Self::RouteNext,
        Self::RouteDone,
        Self::RouteNote,
        Self::RunStatus,
        Self::RunDeliver,
        Self::RunDone,
        Self::NewsRead,
        Self::NewsWait,
        Self::Start,
        Self::ReviewInclude,
        Self::ReviewFinding,
        Self::ReviewVote,
        Self::ReviewDone,
        Self::ReviewReply,
        Self::ReviewComment,
        Self::ReviewAsk,
        Self::ReviewDecide,
        Self::ReviewOpen,
        Self::ReviewSend,
        Self::ReviewApprove,
        Self::PrReview,
        Self::PrRemove,
        Self::PrPushed,
        Self::Reflect,
        Self::ReflectShow,
        Self::ReflectSuggest,
        Self::ReflectDone,
        Self::SettingsSet,
        Self::SettingsUnset,
        Self::DemoSet,
        Self::Watch,
    ];

    /// The command as a person types it.
    pub fn name(self) -> &'static str {
        match self {
            Self::RouteSet => "heelr route set",
            Self::RouteAdd => "heelr route add",
            Self::RouteEdit => "heelr route edit",
            Self::RouteMove => "heelr route move",
            Self::RouteRemove => "heelr route remove",
            Self::RouteNext => "heelr route next",
            Self::RouteDone => "heelr route done",
            Self::RouteNote => "heelr route note",
            Self::RunStatus => "heelr run status",
            Self::RunDeliver => "heelr run deliver",
            Self::RunDone => "heelr run done",
            Self::NewsRead => "heelr news read",
            Self::NewsWait => "heelr news wait",
            Self::Start => "heelr start",
            Self::ReviewInclude => "heelr review start --include",
            Self::ReviewFinding => "heelr review finding",
            Self::ReviewVote => "heelr review vote",
            Self::ReviewDone => "heelr review done",
            Self::ReviewReply => "heelr review reply",
            Self::ReviewComment => "heelr review comment",
            Self::ReviewAsk => "heelr review ask",
            Self::ReviewDecide => "heelr review decide",
            Self::ReviewOpen => "heelr review open",
            Self::ReviewSend => "heelr review send",
            Self::ReviewApprove => "heelr review approve",
            Self::PrReview => "heelr pr review",
            Self::PrRemove => "heelr pr remove",
            Self::PrPushed => "heelr pr pushed",
            Self::Reflect => "heelr reflect",
            Self::ReflectShow => "heelr reflect show",
            Self::ReflectSuggest => "heelr reflect suggest",
            Self::ReflectDone => "heelr reflect done",
            Self::SettingsSet => "heelr settings set",
            Self::SettingsUnset => "heelr settings unset",
            Self::UpSet => "heelr up --set",
            Self::DemoSet => "heelr demo --set",
            Self::Pause => "heelr pause",
            Self::Resume => "heelr resume",
            Self::Watch => "heelr watch",
        }
    }

    /// Whose terminal it runs in.
    pub fn runs(self) -> Runs {
        match self {
            Self::RunStatus | Self::RunDeliver | Self::ReviewReply => Runs::In(WORKER),
            Self::RunDone | Self::NewsRead | Self::NewsWait => Runs::In(DROVER),
            Self::ReviewFinding | Self::ReviewDone => Runs::In(REVIEWER),
            Self::ReviewVote => Runs::In(VERIFIER),
            Self::ReflectSuggest | Self::ReflectDone => Runs::In(REFLECTOR),
            Self::Start => Runs::In(AGENTS),
            Self::Watch => Runs::In(WATCH),
            Self::Reflect
            | Self::ReflectShow
            | Self::RouteSet
            | Self::RouteAdd
            | Self::RouteEdit
            | Self::RouteMove
            | Self::RouteRemove
            | Self::RouteNext
            | Self::RouteDone
            | Self::RouteNote
            | Self::ReviewDecide => Runs::EngineerOr(DROVER),
            Self::ReviewInclude
            | Self::ReviewComment
            | Self::ReviewAsk
            | Self::ReviewOpen
            | Self::ReviewSend
            | Self::ReviewApprove
            | Self::PrReview
            | Self::PrRemove
            | Self::PrPushed
            | Self::SettingsSet
            | Self::SettingsUnset
            | Self::UpSet
            | Self::DemoSet
            | Self::Pause
            | Self::Resume => Runs::Engineer,
        }
    }
}

/// The role of the terminal this runs in, when `command` runs there, and `None` for the
/// engineer's, which has none. An agent's command refuses a terminal with no role or
/// another role, and the engineer's command refuses one with any role. A command for the
/// engineer or an agent refuses only a terminal with another role. Each error names the
/// role it found.
///
/// `demo` is the demo the space this acts on runs, if any. With fake agents, its fake drover
/// stands in for the engineer, from a terminal in the demo's own space with its `heelr.demo`
/// label. A command for the engineer or the drover then gives `None`. One for the engineer
/// alone gives `Some(Role::Drover)`.
///
/// # Errors
///
/// Returns [`Error::WrongRole`], [`Error::OlderRole`], [`Error::EngineerOrRole`], or
/// [`Error::EngineersCommand`] when the terminal's role doesn't fit `command`. Returns the error
/// `hc` reports when it can't describe this terminal.
pub fn check(hc: &impl Hc, command: Command, demo: Option<&Demo>) -> Result<Option<Role>, Error> {
    let labels = match hc.own_address() {
        Some(address) => hc.terminal(address)?.labels,
        None => Default::default(),
    };
    let found = Role::of(&labels);
    let stands_in = found == Some(Role::Drover)
        && demo.is_some_and(|demo| {
            demo.fake
                && labels.get(SPACE_LABEL) == Some(&demo.space)
                && labels.get(DEMO_LABEL) == Some(&demo.label())
        });
    match (command.runs(), found) {
        (Runs::In(needs), Some(role)) if needs.contains(&role) => Ok(Some(role)),
        (Runs::In(needs), Some(role)) if role.is_older_reviewer() => Err(Error::OlderRole {
            command: command.name(),
            needs,
            found: role,
        }),
        (Runs::In(needs), found) => Err(Error::WrongRole {
            command: command.name(),
            needs,
            found,
        }),
        (Runs::Engineer | Runs::EngineerOr(_), None) => Ok(None),
        (Runs::EngineerOr(_), Some(_)) if stands_in => Ok(None),
        (Runs::EngineerOr(needs), Some(role)) if needs.contains(&role) => Ok(Some(role)),
        (Runs::EngineerOr(needs), Some(role)) => Err(Error::EngineerOrRole {
            command: command.name(),
            needs,
            found: role,
        }),
        (Runs::Engineer, Some(role)) if stands_in => Ok(Some(role)),
        (Runs::Engineer, Some(role)) => Err(Error::EngineersCommand {
            command: command.name(),
            found: role,
        }),
    }
}

#[cfg(test)]
mod tests;
