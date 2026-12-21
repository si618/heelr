//! A reviewer or a verifier that `hc` started without sending its task, such as one whose
//! terminal was blocked on a dialog at its start. `hc` types nothing then, and refuses to
//! type into a dialog. The watcher types the task again at each heartbeat, and never with
//! `--force`. Once [`GRACE_MS`] has passed without the agent starting on it, the round needs
//! the engineer, and the news names the terminal, as it does for a reviewer that ends its
//! turn without `heelr review done`. Until `hc` types the task, the watcher still tries
//! after that, so the round goes on once the engineer clears what was in the way. A task
//! `hc` typed and the agent started no turn on might wait in its prompt, so it's never typed
//! again: the engineer submits it there.

use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use super::{Close, Closed, heading};
use crate::error::Error;
use crate::fixes;
use crate::hc::{AgentState, Hc, is_not_found};
use crate::review::Round;
use crate::state::{Space, write_whole};

/// How long after the start the watcher tries to type the task before the round needs the
/// engineer. Heartbeats come every 15 seconds, so the news comes 60 to 75 seconds after the
/// start, after `hc` itself waited up to 60 seconds for the agent to be ready.
pub(super) const GRACE_MS: u64 = 60_000;

/// Why a task that `hc` typed, and that the agent started no turn on, still counts as not
/// sent.
const MIGHT_WAIT: &str = "its task was typed, and it started no turn on it, so the task might wait in its prompt: submit it there";

/// An agent of a round whose task `hc` didn't send, as `reviews/<worktree>.round-<n>.untasked`
/// holds it, one to a line of a JSON array.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Untasked {
    /// What the agent is, as a line names it: `security reviewer` or `verifier`.
    pub agent: String,
    pub address: String,
    /// What to type: the template's instructions and the task. `None` when the template
    /// couldn't be read, so nothing can be typed.
    pub message: Option<String>,
    /// Why the agent hasn't started on its task. It's what `hc` said when it started the agent
    /// without sending it, until the watcher's try after [`GRACE_MS`] puts what held it up
    /// then: a refused send, Heelr's own words for a template it couldn't read, or
    /// [`MIGHT_WAIT`] once `hc` typed the task and the agent started no turn.
    pub reason: Option<String>,
    /// When `hc` started the agent, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The agent's turn before its task could have gone, as `hc` counts it. It's taken when
    /// the task is recorded, and again at the send that types it. A typed task without one
    /// takes it from the first later look `hc` answers, unless the agent works then. A later
    /// turn says the task went, and so does an agent that works, whatever this holds. `None`
    /// while `hc` hasn't said.
    #[serde(default)]
    pub turn: Option<u64>,
    /// Whether the news that the round needs the engineer has been made.
    #[serde(default)]
    pub told: bool,
    /// Whether `hc` typed the message and the agent started no turn on it, so it might wait
    /// in the agent's prompt. It's never typed again: a turn the agent starts says it went.
    #[serde(default)]
    pub typed: bool,
}

/// Records that `hc` started `agent` in the terminal `address` for round `n` of the review
/// of `worktree`, at `at`, without sending its task, with the agent's turn as `hc` says it
/// is now.
#[expect(
    clippy::too_many_arguments,
    reason = "a record's fields, and where it goes"
)]
pub(super) fn note(
    hc: &impl Hc,
    space: &Space,
    worktree: &str,
    n: u32,
    agent: &str,
    address: &str,
    message: Option<String>,
    reason: Option<&str>,
    at: u64,
) -> anyhow::Result<()> {
    let mut waiting = read(space, worktree, n)?;
    waiting.retain(|untasked| untasked.address != address);
    waiting.push(Untasked {
        agent: agent.to_string(),
        address: address.to_string(),
        message,
        reason: reason.map(str::to_string),
        at,
        turn: hc.terminal(address).ok().map(|detail| detail.turn),
        told: false,
        typed: false,
    });
    write(space, worktree, n, &waiting)
}

/// What came of trying again the tasks of `round`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Tried {
    /// A line for each task that went, each agent that's gone, and each the round now needs
    /// the engineer for.
    pub lines: Vec<String>,
    /// Whether an agent still waits for its task: to be typed, or to start on one typed.
    pub waiting: bool,
    /// The news that the round needs the engineer, when the grace passed for a task at this
    /// try.
    pub news: Option<Closed>,
}

/// Types again each task of round `round` of the review of `worktree` that `hc` didn't
/// send, at `at`. A task that goes, and an agent whose terminal is gone, leave the record.
pub(super) fn retry(
    hc: &impl Hc,
    space: &Space,
    worktree: &str,
    round: &Round,
    at: u64,
) -> anyhow::Result<Tried> {
    let mut tried = Tried::default();
    let waiting = read(space, worktree, round.n)?;
    if waiting.is_empty() {
        return Ok(tried);
    }
    let heading = heading(worktree, round.n);
    let mut kept = Vec::new();
    let mut needs_you = Vec::new();
    for mut untasked in waiting {
        // A send the watcher's limit ended after `hc` typed the message is reported as failed,
        // so an agent that has started a turn since the record, or works, got its task.
        let looked = hc.terminal(&untasked.address);
        // A terminal `hc` no longer knows, or one whose program ended, won't take the task.
        // A typed task isn't sent again, so no send would say so.
        if looked.as_ref().is_err_and(is_not_found)
            || looked.as_ref().is_ok_and(|detail| detail.is_finished())
        {
            tried.lines.push(format!(
                "{heading}: the {} in terminal {} is gone, and never started on its task",
                untasked.agent, untasked.address
            ));
            continue;
        }
        let detail = looked.ok();
        let took = |turn: u64| {
            detail.as_ref().is_some_and(|detail| {
                detail.turn > turn
                    || detail
                        .status
                        .as_ref()
                        .is_some_and(|status| status.state == AgentState::Working)
            })
        };
        let works = detail
            .as_ref()
            .and_then(|detail| detail.status.as_ref())
            .is_some_and(|status| status.state == AgentState::Working);
        // A typed record without a turn, because `hc` couldn't say then, takes it from the
        // first look that can, so a later turn lets it go.
        if untasked.typed
            && untasked.turn.is_none()
            && !works
            && let Some(detail) = &detail
        {
            untasked.turn = Some(detail.turn);
        }
        if untasked.turn.is_some_and(took) || works {
            tried.lines.push(format!(
                "{heading}: the {} in terminal {} has its task",
                untasked.agent, untasked.address
            ));
            continue;
        }
        let sent = match untasked.message.as_deref() {
            None => Err("Heelr couldn't read its template, so it has nothing to type".to_string()),
            Some(_) if untasked.typed => Err(MIGHT_WAIT.to_string()),
            Some(message) => match hc.send(&untasked.address, message) {
                Ok(typed) if typed.not_started() => {
                    // The message might wait in the prompt, so it's kept and never typed again,
                    // and the turn the agent had before it says whether it went.
                    untasked.typed = true;
                    untasked.reason = Some(MIGHT_WAIT.to_string());
                    if let Some(detail) = &detail {
                        untasked.turn = Some(detail.turn);
                    }
                    tried.lines.push(format!(
                        "{heading}: typed the task into the {} in terminal {}, which started no turn on it",
                        untasked.agent, untasked.address
                    ));
                    Err(MIGHT_WAIT.to_string())
                }
                Ok(_) => Ok(true),
                Err(error) if is_not_found(&error) => Ok(false),
                Err(error) => Err(send_failed(&untasked.address, &error)),
            },
        };
        match sent {
            Ok(true) => tried.lines.push(format!(
                "{heading}: sent the {} in terminal {} its task",
                untasked.agent, untasked.address
            )),
            Ok(false) => tried.lines.push(format!(
                "{heading}: the {} in terminal {} is gone, and never started on its task",
                untasked.agent, untasked.address
            )),
            Err(why) => {
                if !untasked.told && at >= untasked.at.saturating_add(GRACE_MS) {
                    untasked.told = true;
                    tried.lines.push(format!(
                        "{heading}: the {} in terminal {} still hasn't got its task, so the round needs you: {why:#}",
                        untasked.agent, untasked.address
                    ));
                    // The news gives what held the task up at this try, which can differ from
                    // what held it up at the start.
                    untasked.reason = Some(why);
                    needs_you.push(untasked.clone());
                }
                kept.push(untasked);
            }
        }
    }
    tried.waiting = !kept.is_empty();
    write(space, worktree, round.n, &kept)?;
    tried.news = detail(round.n, &needs_you).and_then(|detail| {
        fixes::last_delivered(space, &round.root)
            .ok()
            .flatten()
            .map(|run| Closed {
                run,
                close: Close::Stopped,
                detail,
            })
    });
    Ok(tried)
}

/// Why a send of the task to `address` failed, without the task: `hc`'s error names each
/// argument of the command, and the task is one of them.
fn send_failed(address: &str, error: &Error) -> String {
    match error {
        Error::HcFailed { stderr, .. } => {
            format!("`hc send {address}` failed: {}", stderr.trim())
        }
        Error::HcOutput { source, .. } => {
            format!("couldn't read the output of `hc send {address}`: {source:#}")
        }
        other => format!("{other:#}"),
    }
}

/// The news's detail for `untasked`, the agents of round `n` that haven't started on their
/// task.
/// `None` when there are none.
fn detail(n: u32, untasked: &[Untasked]) -> Option<String> {
    // Each agent with its own reason, because one can wait behind a dialog while another's
    // task waits typed in its prompt.
    let named: Vec<String> = untasked
        .iter()
        .map(|untasked| {
            let reason = untasked
                .reason
                .as_deref()
                .map_or(String::new(), |reason| format!(": {reason}"));
            format!(
                "the {} in terminal {}{reason}",
                untasked.agent, untasked.address
            )
        })
        .collect();
    match named.as_slice() {
        [] => None,
        [_] => {
            let one = &untasked[0];
            let reason = one
                .reason
                .as_deref()
                .map_or(String::new(), |reason| format!(": {reason}"));
            Some(format!(
                "the {} in terminal {} of round {n} of its review hasn't started on its task{reason}",
                one.agent, one.address
            ))
        }
        several => Some(format!(
            "{} agents of round {n} of its review haven't started on their task: {}",
            several.len(),
            several.join("; ")
        )),
    }
}

/// What waits for round `n` of the review of `worktree`. A record this can't read says
/// nothing the watcher can act on, so it counts as none.
fn read(space: &Space, worktree: &str, n: u32) -> anyhow::Result<Vec<Untasked>> {
    let path = space.untasked(worktree, n);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(source) => Err(Error::State { path, source }.into()),
    }
}

/// Writes what waits for round `n` of the review of `worktree`, and removes the record when
/// nothing does.
fn write(space: &Space, worktree: &str, n: u32, waiting: &[Untasked]) -> anyhow::Result<()> {
    let path = space.untasked(worktree, n);
    if waiting.is_empty() {
        return match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::State {
                path,
                source: error,
            }
            .into()),
            _ => Ok(()),
        };
    }
    let text = serde_json::to_string(waiting).expect("a record should always serialise");
    Ok(write_whole(&path, &text)?)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::*;
    use super::super::{Owed, retry as retry_review, turn_ended};
    use super::*;
    use crate::findings::{self, Reviewer};
    use crate::hc::FirstMessage;
    use crate::hc::REVIEW_LABEL;
    use crate::hc::fake::{FakeHc, SendFailure};
    use crate::reviewer::fixture::name_of;

    /// The terminals `hc` typed a line into, in order.
    fn typed_into(hc: &FakeHc) -> Vec<String> {
        hc.sent
            .borrow()
            .iter()
            .map(|(address, _)| address.clone())
            .collect()
    }

    /// The watcher's `hc`, with the standards reviewer of `repo`'s review idle in `t99`, as
    /// one whose task never came.
    fn waiting_in_t99(repo: &tempfile::TempDir) -> FakeHc {
        let mut hc = watcher();
        let mut standards = reviewer("t99", "standards", Some("idle"), 0);
        standards
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(repo));
        hc.terminals.push(standards);
        hc
    }

    /// The watcher's `hc`, which starts each agent without sending its task.
    fn unsent() -> FakeHc {
        FakeHc {
            first_message: Some(FirstMessage {
                sent: false,
                reason: Some("t99 is blocked (permission)".to_string()),
            }),
            ..watcher()
        }
    }

    /// A delivered run whose playbook names the standards reviewer alone, which round 1
    /// started at 5 without its task, and what the review owes.
    fn started_unsent() -> (tempfile::TempDir, tempfile::TempDir, Space, Owed) {
        let (state, repo, space) = delivered();
        write_whole(
            &space.playbook(),
            "---\nreviewers: standards\n---\n\n# Mine\n",
        )
        .unwrap();
        let said = super::super::of_run(&unsent(), &space, "sp1", "fix-anchors", 5);
        let owed = said.owed.expect("the review should stay owed");
        (state, repo, space, owed)
    }

    #[test]
    fn of_run_records_the_reviewer_whose_task_was_not_sent_with_its_whole_first_message() {
        let (_state, repo, space, owed) = started_unsent();

        let waiting = read(&space, &name_of(&repo), 1).unwrap();

        assert_eq!(owed.delivered, None);
        assert_eq!(waiting.len(), 1, "{waiting:?}");
        assert_eq!(waiting[0].address, "t99");
        assert_eq!(waiting[0].agent, "standards reviewer");
        assert_eq!(waiting[0].at, 5);
        assert!(
            waiting[0]
                .message
                .as_deref()
                .is_some_and(|message| message.starts_with("heelr-reviewer instructions\n\nYou"))
        );
    }

    #[test]
    fn retry_types_the_task_again_once_hc_takes_it() {
        let (_state, repo, space, owed) = started_unsent();
        let hc = waiting_in_t99(&repo);

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        let sent = hc.sent.borrow();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].0, "t99");
        assert!(sent[0].1.starts_with("heelr-reviewer instructions\n\n"));
        assert!(
            said.line.contains(&format!(
                "review of {}, round 1: sent the standards reviewer in terminal t99 its task",
                name_of(&repo)
            )),
            "{}",
            said.line
        );
        assert!(!space.untasked(&name_of(&repo), 1).exists());
        assert_eq!(said.closed, None);
    }

    #[test]
    fn retry_keeps_the_review_owed_while_hc_refuses_the_task() {
        let (_state, repo, space, owed) = started_unsent();
        let hc = waiting_in_t99(&repo);
        hc.refuse_send.set(true);

        let said = retry_review(&hc, &space, "sp1", &owed, 4 + GRACE_MS);

        assert_eq!(said.owed, Some(owed));
        assert_eq!(said.closed, None);
        assert!(space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_says_the_round_needs_you_once_the_grace_passes_and_once_only() {
        let (_state, repo, space, owed) = started_unsent();
        let hc = waiting_in_t99(&repo);
        hc.refuse_send.set(true);

        let first = retry_review(&hc, &space, "sp1", &owed, 5 + GRACE_MS);
        let second = retry_review(&hc, &space, "sp1", &owed, 20 + GRACE_MS);

        let expected = Closed {
            run: "fix-anchors".to_string(),
            close: Close::Stopped,
            detail: "the standards reviewer in terminal t99 of round 1 of its review hasn't started on its task: `hc send t99` failed: blocked".to_string(),
        };
        assert_eq!(first.closed, Some(expected));
        assert!(
            first.line.contains(&format!(
                "review of {}, round 1: the standards reviewer in terminal t99 still hasn't got its task, so the round needs you: `hc send t99` failed: blocked",
                name_of(&repo)
            )),
            "{}",
            first.line
        );
        assert_eq!(second.closed, None);
        assert_eq!(second.owed, Some(owed));
        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn retry_types_a_task_that_waited_past_the_news_once_hc_takes_it() {
        let (_state, repo, space, owed) = started_unsent();
        let refusing = waiting_in_t99(&repo);
        refusing.refuse_send.set(true);
        retry_review(&refusing, &space, "sp1", &owed, 5 + GRACE_MS);
        let hc = waiting_in_t99(&repo);

        retry_review(&hc, &space, "sp1", &owed, 30 + GRACE_MS);

        assert_eq!(hc.sent.borrow().len(), 1);
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_types_nothing_into_an_agent_that_started_a_turn_since_the_record() {
        let (_state, repo, space, owed) = started_unsent();
        let mut waiting = read(&space, &name_of(&repo), 1).unwrap();
        waiting[0].turn = Some(0);
        write(&space, &name_of(&repo), 1, &waiting).unwrap();
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 1;

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(
            said.line
                .contains("the standards reviewer in terminal t99 has its task"),
            "{}",
            said.line
        );
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_types_the_task_into_an_agent_still_idle_at_the_turn_it_was_recorded_at() {
        let (_state, repo, space, owed) = started_unsent();
        let mut waiting = read(&space, &name_of(&repo), 1).unwrap();
        waiting[0].turn = Some(2);
        write(&space, &name_of(&repo), 1, &waiting).unwrap();
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 2;

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        assert_eq!(typed_into(&hc), ["t99"]);
        assert!(
            said.line
                .contains("sent the standards reviewer in terminal t99 its task"),
            "{}",
            said.line
        );
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_keeps_a_task_the_agent_started_no_turn_on_and_never_types_it_again() {
        let (_state, repo, space, owed) = started_unsent();
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 4;
        hc.not_started.set(true);

        let first = retry_review(&hc, &space, "sp1", &owed, 20);
        let second = retry_review(&hc, &space, "sp1", &owed, 5 + GRACE_MS);

        assert_eq!(typed_into(&hc), ["t99"]);
        assert!(
            first.line.contains("which started no turn on it"),
            "{}",
            first.line
        );
        let waiting = read(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(waiting[0].turn, Some(4));
        assert!(waiting[0].typed);
        let detail = second.closed.map(|closed| closed.detail);
        assert!(
            detail.as_deref().is_some_and(
                |detail| detail.ends_with(&format!("hasn't started on its task: {MIGHT_WAIT}"))
            ),
            "{detail:?}"
        );
        assert!(
            second
                .line
                .contains(&format!("so the round needs you: {MIGHT_WAIT}")),
            "{}",
            second.line
        );
    }

    #[test]
    fn retry_lets_go_of_a_typed_task_whose_agent_ended() {
        let (_state, repo, space, owed) = started_unsent();
        let mut hc = waiting_in_t99(&repo);
        hc.not_started.set(true);
        retry_review(&hc, &space, "sp1", &owed, 20);
        hc.terminals.last_mut().unwrap().state = Some("finished".to_string());

        let said = retry_review(&hc, &space, "sp1", &owed, 35);

        assert!(
            said.line.contains(
                "the standards reviewer in terminal t99 is gone, and never started on its task"
            ),
            "{}",
            said.line
        );
        assert_eq!(typed_into(&hc), ["t99"]);
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_lets_go_of_a_typed_task_whose_terminal_hc_no_longer_knows() {
        let (_state, repo, space, owed) = started_unsent();
        let mut hc = waiting_in_t99(&repo);
        hc.not_started.set(true);
        retry_review(&hc, &space, "sp1", &owed, 20);
        hc.removed_after_listing = vec!["t99".to_string()];
        // The review keeps its root as git prints it, as every caller of `rounds` finds it.
        let root = crate::git::root(repo.path()).unwrap();
        let round = crate::review::rounds(&space, &name_of(&repo), &root).unwrap()[0].clone();

        let tried = retry(&hc, &space, &name_of(&repo), &round, 35).unwrap();

        assert!(!tried.waiting);
        assert!(
            tried.lines[0].ends_with("is gone, and never started on its task"),
            "{:?}",
            tried.lines
        );
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    /// Marks the task of `started_unsent` typed, with no turn, as when `hc` couldn't say
    /// the agent's turn at the record or at the send that typed it.
    fn typed_without_a_turn(space: &Space, repo: &tempfile::TempDir) {
        let mut waiting = read(space, &name_of(repo), 1).unwrap();
        waiting[0].typed = true;
        waiting[0].turn = None;
        write(space, &name_of(repo), 1, &waiting).unwrap();
    }

    #[test]
    fn retry_types_nothing_into_a_working_agent_whose_untyped_record_has_no_turn() {
        let (_state, repo, space, owed) = started_unsent();
        let waiting = read(&space, &name_of(&repo), 1).unwrap();
        assert_eq!((waiting[0].typed, waiting[0].turn), (false, None));
        let mut hc = watcher();
        let mut standards = reviewer("t99", "standards", Some("working"), 0);
        standards
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(standards);

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        assert_eq!(typed_into(&hc), Vec::<String>::new());
        assert!(said.line.contains("has its task"), "{}", said.line);
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_lets_go_of_a_typed_task_without_a_turn_once_the_agent_works() {
        let (_state, repo, space, owed) = started_unsent();
        typed_without_a_turn(&space, &repo);
        let mut hc = watcher();
        let mut standards = reviewer("t99", "standards", Some("working"), 0);
        standards
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(standards);

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        assert!(said.line.contains("has its task"), "{}", said.line);
        assert_eq!(typed_into(&hc), Vec::<String>::new());
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_gives_a_typed_task_without_a_turn_the_turn_it_sees_and_lets_go_after_the_next() {
        let (_state, repo, space, owed) = started_unsent();
        typed_without_a_turn(&space, &repo);
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 3;

        retry_review(&hc, &space, "sp1", &owed, 20);
        let kept = read(&space, &name_of(&repo), 1).unwrap();
        hc.terminals.last_mut().unwrap().turn = 4;
        let said = retry_review(&hc, &space, "sp1", &owed, 35);

        assert_eq!(kept[0].turn, Some(3));
        assert!(said.line.contains("has its task"), "{}", said.line);
        assert_eq!(typed_into(&hc), Vec::<String>::new());
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_lets_go_of_a_typed_task_once_the_agent_starts_a_turn() {
        let (_state, repo, space, owed) = started_unsent();
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 4;
        hc.not_started.set(true);
        retry_review(&hc, &space, "sp1", &owed, 20);
        hc.terminals.last_mut().unwrap().turn = 5;

        let said = retry_review(&hc, &space, "sp1", &owed, 35);

        assert_eq!(typed_into(&hc), ["t99"]);
        assert!(said.line.contains("has its task"), "{}", said.line);
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_types_nothing_into_an_agent_that_works() {
        let (_state, repo, space, owed) = started_unsent();
        let mut waiting = read(&space, &name_of(&repo), 1).unwrap();
        waiting[0].turn = Some(0);
        write(&space, &name_of(&repo), 1, &waiting).unwrap();
        let mut hc = watcher();
        let mut standards = reviewer("t99", "standards", Some("working"), 0);
        standards
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(standards);

        retry_review(&hc, &space, "sp1", &owed, 20);

        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn note_records_the_turn_hc_gives_the_agent() {
        let (_state, repo, space, _owed) = started_unsent();
        let mut hc = waiting_in_t99(&repo);
        hc.terminals.last_mut().unwrap().turn = 3;

        note(
            &hc,
            &space,
            &name_of(&repo),
            1,
            "verifier",
            "t99",
            None,
            None,
            9,
        )
        .unwrap();

        let waiting = read(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(waiting[0].turn, Some(3));
    }

    #[test]
    fn retry_drops_an_agent_whose_terminal_is_gone() {
        let (_state, repo, space, owed) = started_unsent();
        let hc = watcher();
        hc.send_gone.set(true);

        let said = retry_review(&hc, &space, "sp1", &owed, 20);

        assert!(
            said.line.contains(
                "the standards reviewer in terminal t99 is gone, and never started on its task"
            ),
            "{}",
            said.line
        );
        assert!(!space.untasked(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_types_nothing_for_a_template_it_could_not_read_and_says_so_after_the_grace() {
        let (_state, repo, space) = delivered();
        let starting = unsent();
        starting.no_template.set(true);
        let owed = super::super::of_run(&starting, &space, "sp1", "fix-anchors", 5)
            .owed
            .unwrap();
        let hc = waiting_in_t99(&repo);

        let said = retry_review(&hc, &space, "sp1", &owed, 5 + GRACE_MS);

        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(
            said.line
                .contains("so the round needs you: Heelr couldn't read its template"),
            "{}",
            said.line
        );
        assert!(space.untasked(&name_of(&repo), 1).exists());
        let detail = said.closed.map(|closed| closed.detail);
        assert!(
            detail.as_deref().is_some_and(|detail| detail.ends_with(
                "hasn't started on its task: Heelr couldn't read its template, so it has nothing to type"
            )),
            "{detail:?}"
        );
    }

    #[test]
    fn turn_ended_records_a_verifier_whose_task_was_not_sent() {
        let (_state, repo, space) = reviewer_done_first();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 8).unwrap();

        let said = turn_ended(&unsent(), &space, "sp1", &reviewer_of(&repo), None, 9);

        let waiting = read(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(waiting.len(), 1, "{waiting:?}");
        assert_eq!(waiting[0].agent, "verifier");
        assert!(
            waiting[0]
                .message
                .as_deref()
                .is_some_and(|message| message.starts_with("heelr-verifier instructions\n\n"))
        );
        assert_eq!(said.owed.map(|owed| owed.worktree), Some(name_of(&repo)));
    }

    #[test]
    fn note_replaces_what_waits_for_the_same_terminal_and_keeps_the_rest() {
        let (_state, repo, space, _owed) = started_unsent();
        let hc = watcher();

        note(
            &hc,
            &space,
            &name_of(&repo),
            1,
            "verifier",
            "t99",
            None,
            None,
            9,
        )
        .unwrap();
        note(
            &hc,
            &space,
            &name_of(&repo),
            1,
            "verifier",
            "t100",
            None,
            None,
            9,
        )
        .unwrap();

        let waiting = read(&space, &name_of(&repo), 1).unwrap();
        let agents: Vec<(&str, &str)> = waiting
            .iter()
            .map(|untasked| (untasked.agent.as_str(), untasked.address.as_str()))
            .collect();
        assert_eq!(agents, [("verifier", "t99"), ("verifier", "t100")]);
    }

    /// Retries the task of `started_unsent` once the grace has passed, with `hc` failing
    /// the send as `failure`, and gives the record's reason, the news's detail, and the
    /// task.
    fn failed_after_the_grace(failure: SendFailure) -> (String, String, String) {
        let (_state, repo, space, owed) = started_unsent();
        let hc = waiting_in_t99(&repo);
        hc.send_fails_as_cli.borrow_mut().push_back(failure);
        let task = read(&space, &name_of(&repo), 1).unwrap()[0]
            .message
            .clone()
            .unwrap();

        let said = retry_review(&hc, &space, "sp1", &owed, 5 + GRACE_MS);

        let reason = read(&space, &name_of(&repo), 1).unwrap()[0]
            .reason
            .clone()
            .unwrap();
        (reason, said.closed.unwrap().detail, task)
    }

    #[test]
    fn retry_leaves_the_task_out_of_the_news_when_hc_refuses_the_send() {
        let (reason, detail, task) = failed_after_the_grace(SendFailure::Refused);

        for line in task.lines().filter(|line| !line.is_empty()) {
            assert!(
                !detail.contains(line) && !reason.contains(line),
                "{detail} holds {line:?}"
            );
        }
        assert_eq!(reason, "`hc send t99` failed: blocked (permission)");
        assert!(detail.ends_with(&format!(": {reason}")), "{detail}");
    }

    #[test]
    fn retry_leaves_the_task_out_of_the_news_when_hc_prints_what_heelr_cannot_read() {
        let (reason, detail, task) = failed_after_the_grace(SendFailure::Unreadable);

        for line in task.lines().filter(|line| !line.is_empty()) {
            assert!(
                !detail.contains(line) && !reason.contains(line),
                "{detail} holds {line:?}"
            );
        }
        assert!(
            reason.starts_with("couldn't read the output of `hc send t99`: "),
            "{reason}"
        );
        assert!(detail.ends_with(&format!(": {reason}")), "{detail}");
    }

    #[test]
    fn send_failed_leaves_the_task_out_of_why_a_send_failed() {
        let failed = Error::HcFailed {
            args: ["send", "--json", "t99", "instructions\n\nthe whole task"]
                .map(str::to_string)
                .to_vec(),
            stderr: "t99 is blocked (permission)\n".to_string(),
        };

        let why = send_failed("t99", &failed);

        assert_eq!(why, "`hc send t99` failed: t99 is blocked (permission)");
    }

    #[test]
    fn send_failed_keeps_why_hc_could_not_start() {
        let not_started = Error::HcNotStarted {
            program: "hc".to_string(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "not found"),
        };

        let why = send_failed("t99", &not_started);

        assert_eq!(why, "couldn't start `hc`: not found");
    }

    #[test]
    fn detail_names_each_agent_that_has_not_started_with_its_own_reason() {
        let agent = |agent: &str, address: &str, reason: &str| Untasked {
            agent: agent.to_string(),
            address: address.to_string(),
            message: None,
            reason: Some(reason.to_string()),
            at: 0,
            turn: None,
            told: false,
            typed: false,
        };

        let one = detail(2, &[agent("security reviewer", "t7", "a dialogue is open")]);
        let three = detail(
            2,
            &[
                agent("security reviewer", "t7", MIGHT_WAIT),
                agent("standards reviewer", "t8", "t8 is blocked (permission)"),
                agent("verifier", "t9", "a dialogue is open"),
            ],
        );

        assert_eq!(
            one.as_deref(),
            Some(
                "the security reviewer in terminal t7 of round 2 of its review hasn't started on its task: a dialogue is open"
            )
        );
        assert_eq!(
            three,
            Some(format!(
                "3 agents of round 2 of its review haven't started on their task: the security reviewer in terminal t7: {MIGHT_WAIT}; the standards reviewer in terminal t8: t8 is blocked (permission); the verifier in terminal t9: a dialogue is open"
            ))
        );
        assert_eq!(detail(2, &[]), None);
    }
}
