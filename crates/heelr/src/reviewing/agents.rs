//! Following a review's agents: which reviewer or verifier each terminal is, and when its
//! turn ends.

use std::collections::{BTreeMap, BTreeSet};

use crate::findings::Reviewer;
use crate::hc::{AgentState, Detail, Event, Hc, REVIEW_LABEL, ROUND_LABEL, Role};

/// What a review's agent is there to do: one of the reviewers Heelr builds in, a reviewer a
/// playbook named, or the verifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewRole {
    Standards,
    Security,
    Adversary,
    /// A reviewer a playbook named, by its name.
    Named(&'static str),
    Verifier,
}

impl ReviewRole {
    /// The reviewer it is. A verifier reads no round: it judges what the reviewers found.
    pub(crate) const fn reviewer(self) -> Option<Reviewer> {
        match self {
            Self::Standards => Some(Reviewer::Standards),
            Self::Security => Some(Reviewer::Security),
            Self::Adversary => Some(Reviewer::Adversary),
            Self::Named(name) => Some(Reviewer::Named(name)),
            Self::Verifier => None,
        }
    }
}

/// A review's agent whose turn ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub role: ReviewRole,
    pub address: String,
    /// The review it works on, by its worktree's name.
    pub worktree: String,
    /// The round it was started for. A terminal started before Heelr labelled rounds has
    /// none, and is taken to work on the latest.
    pub round: Option<u32>,
}

/// How far an agent's turn has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// It has started, and hasn't said that it works.
    Waiting,
    Working,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Followed {
    role: ReviewRole,
    worktree: String,
    round: Option<u32>,
    turn: Turn,
}

/// The role, the review, and the round that a terminal's labels name. It needs the first
/// two.
pub(super) fn named(labels: &BTreeMap<String, String>) -> Option<(ReviewRole, &str, Option<u32>)> {
    let role = match (Role::of(labels)?, Reviewer::of(labels)) {
        (_, Some(Reviewer::Standards)) => ReviewRole::Standards,
        (_, Some(Reviewer::Security)) => ReviewRole::Security,
        (_, Some(Reviewer::Adversary)) => ReviewRole::Adversary,
        (_, Some(Reviewer::Named(name))) => ReviewRole::Named(name),
        (Role::Verifier, None) => ReviewRole::Verifier,
        // The drover, a worker, and the watcher read no review.
        (_, None) => return None,
    };
    let round = labels.get(ROUND_LABEL).and_then(|n| n.parse().ok());
    Some((role, labels.get(REVIEW_LABEL)?, round))
}

/// The space's reviewers and verifiers, kept from the events the watcher follows. It says
/// when one's turn ends, once for each turn.
#[derive(Debug, Default)]
pub struct Agents {
    /// By terminal address.
    followed: BTreeMap<String, Followed>,
}

impl Agents {
    /// The terminals of the agents whose turn has ended and that haven't started another.
    pub fn stopped(&self) -> BTreeSet<String> {
        self.followed
            .iter()
            .filter(|(_, followed)| followed.turn == Turn::Ended)
            .map(|(address, _)| address.clone())
            .collect()
    }

    /// Takes one event, and returns the agents whose turn it ended. `hc` says how many
    /// turns an agent has ended when a status event doesn't.
    pub fn apply(&mut self, event: &Event, hc: &impl Hc) -> Vec<Ended> {
        match event {
            Event::Snapshot(terminals) => {
                let mut before = std::mem::take(&mut self.followed);
                terminals
                    .iter()
                    .filter(|detail| !detail.is_finished())
                    .filter_map(|detail| self.see(detail, before.remove(&detail.address)))
                    .collect()
            }
            Event::Created(detail) if !detail.is_finished() => {
                let known = self.followed.remove(&detail.address);
                self.see(detail, known).into_iter().collect()
            }
            Event::Status { address, status } => {
                let (Some(followed), Some(status)) = (self.followed.get_mut(address), status)
                else {
                    return Vec::new();
                };
                // An agent that goes from waiting straight to idle might have ended a turn
                // the watcher never saw it start, and only `hc` can say.
                let turns = if followed.turn == Turn::Waiting && status.state == AgentState::Idle {
                    hc.terminal(address).map_or(0, |detail| detail.turn)
                } else {
                    0
                };
                if !step(followed, &status.state, turns) {
                    return Vec::new();
                }
                vec![ended(address, followed)]
            }
            Event::Finished { address, .. }
            | Event::Removed { address }
            | Event::Left { address } => {
                self.followed.remove(address);
                Vec::new()
            }
            Event::Labels { address, labels } => {
                match named(labels) {
                    Some((role, worktree, round)) => {
                        let same = self.followed.get(address).is_some_and(|known| {
                            known.role == role && known.worktree == worktree && known.round == round
                        });
                        if !same {
                            let new = Followed {
                                role,
                                worktree: worktree.to_string(),
                                round,
                                turn: Turn::Waiting,
                            };
                            self.followed.insert(address.clone(), new);
                        }
                    }
                    None => {
                        self.followed.remove(address);
                    }
                }
                Vec::new()
            }
            Event::Created(_)
            | Event::Heartbeat
            | Event::Other
            | Event::Unreadable
            | Event::Silent => Vec::new(),
        }
    }

    /// Takes a live terminal with its labels and its status. `known` is what this already
    /// held for it. An agent that had ended its turn before this followed it is told once,
    /// so a watcher that starts again acts on a turn that ended while none ran.
    fn see(&mut self, detail: &Detail, known: Option<Followed>) -> Option<Ended> {
        let (role, worktree, round) = named(&detail.labels)?;
        let mut followed = known
            .filter(|known| {
                known.role == role && known.worktree == worktree && known.round == round
            })
            .unwrap_or_else(|| Followed {
                role,
                worktree: worktree.to_string(),
                round,
                turn: Turn::Waiting,
            });
        let state = detail.status.as_ref().map(|status| &status.state);
        let turn_ended = state.is_some_and(|state| step(&mut followed, state, detail.turn));
        let told = turn_ended.then(|| ended(&detail.address, &followed));
        self.followed.insert(detail.address.clone(), followed);
        told
    }
}

fn ended(address: &str, followed: &Followed) -> Ended {
    Ended {
        role: followed.role,
        address: address.to_string(),
        worktree: followed.worktree.clone(),
        round: followed.round,
    }
}

/// Moves an agent to what its status says, and returns whether its turn has just ended.
/// `turns` is how many turns it has ended, when the caller knows.
fn step(followed: &mut Followed, state: &AgentState, turns: u64) -> bool {
    match state {
        AgentState::Working => {
            followed.turn = Turn::Working;
            false
        }
        // An agent is idle before its task arrives, which isn't the end of a turn.
        AgentState::Idle if followed.turn == Turn::Waiting && turns == 0 => false,
        AgentState::Done | AgentState::Idle => {
            std::mem::replace(&mut followed.turn, Turn::Ended) != Turn::Ended
        }
        AgentState::Blocked | AgentState::Error | AgentState::Other(_) => false,
    }
}

#[cfg(test)]
mod tests {

    use super::super::fixture::*;
    use super::*;
    use crate::hc::fake::{FakeHc, status, terminal};
    use crate::hc::{ROLE_LABEL, SPACE_LABEL};

    /// Agents that saw the reviewer `t5` start, wait for its task, and begin to work.
    fn reading() -> Agents {
        let mut agents = Agents::default();
        agents.apply(
            &Event::Created(agent("t5", "reviewer", None, 0)),
            &FakeHc::default(),
        );
        agents.apply(&status("t5", "idle"), &FakeHc::default());
        agents.apply(&status("t5", "working"), &FakeHc::default());
        agents
    }

    #[test]
    fn stopped_holds_an_agent_whose_turn_ended_until_it_works_again() {
        let mut agents = reading();
        agents.apply(&status("t5", "done"), &FakeHc::default());
        let ended = agents.stopped();

        agents.apply(&status("t5", "working"), &FakeHc::default());

        assert_eq!(ended, BTreeSet::from(["t5".to_string()]));
        assert_eq!(agents.stopped(), BTreeSet::new());
    }

    #[test]
    fn stopped_leaves_out_an_agent_idle_before_its_task() {
        let mut agents = Agents::default();
        agents.apply(
            &Event::Created(agent("t5", "reviewer", Some("idle"), 0)),
            &FakeHc::default(),
        );

        assert_eq!(agents.stopped(), BTreeSet::new());
    }

    #[test]
    fn apply_tells_a_reviewer_whose_turn_ends() {
        let mut agents = reading();

        let ended = agents.apply(&status("t5", "done"), &FakeHc::default());

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_tells_an_adversary_whose_turn_ends() {
        let (mut agents, hc) = (Agents::default(), watcher());
        agents.apply(&Event::Created(reviewer("t8", "adversary", None, 0)), &hc);
        agents.apply(&status("t8", "working"), &hc);

        let ended = agents.apply(&status("t8", "done"), &hc);

        assert_eq!(ended, [told(ReviewRole::Adversary, "t8")]);
    }

    #[test]
    fn apply_tells_a_security_reviewer_whose_turn_ends() {
        let mut agents = Agents::default();
        let hc = FakeHc::default();
        agents.apply(&Event::Created(reviewer("t7", "security", None, 0)), &hc);
        agents.apply(&status("t7", "working"), &hc);

        let ended = agents.apply(&status("t7", "done"), &hc);

        assert_eq!(ended, [told(ReviewRole::Security, "t7")]);
    }

    #[test]
    fn apply_tells_a_reviewer_a_playbook_named_whose_turn_ends() {
        let mut agents = Agents::default();
        let hc = FakeHc::default();
        let mut spec = agent("t9", "reviewer", None, 0);
        spec.labels
            .insert("heelr.reviewer".to_string(), "spec".to_string());
        agents.apply(&Event::Created(spec), &hc);
        agents.apply(&status("t9", "working"), &hc);

        let ended = agents.apply(&status("t9", "done"), &hc);

        assert_eq!(ended, [told(ReviewRole::Named("spec"), "t9")]);
        assert_eq!(ended[0].role.reviewer(), Some(Reviewer::Named("spec")));
    }

    #[test]
    fn apply_tells_a_verifier_whose_turn_ends() {
        let mut agents = Agents::default();
        agents.apply(
            &Event::Created(agent("t6", "verifier", Some("working"), 0)),
            &FakeHc::default(),
        );

        let ended = agents.apply(&status("t6", "idle"), &FakeHc::default());

        assert_eq!(ended, [told(ReviewRole::Verifier, "t6")]);
    }

    #[test]
    fn apply_tells_a_turn_that_ended_once_however_often_the_agent_says_so() {
        let mut agents = reading();
        agents.apply(&status("t5", "done"), &FakeHc::default());

        let again = agents.apply(&status("t5", "idle"), &FakeHc::default());

        assert_eq!(again, []);
    }

    #[test]
    fn apply_tells_each_turn_of_an_agent_that_went_back_to_work() {
        let mut agents = reading();
        agents.apply(&status("t5", "done"), &FakeHc::default());
        agents.apply(&status("t5", "working"), &FakeHc::default());

        let ended = agents.apply(&status("t5", "done"), &FakeHc::default());

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_takes_an_agent_that_waits_for_its_task_as_not_ended() {
        let mut agents = Agents::default();
        let created = agents.apply(
            &Event::Created(agent("t5", "reviewer", Some("idle"), 0)),
            &FakeHc::default(),
        );

        let idle = agents.apply(&status("t5", "idle"), &FakeHc::default());

        assert_eq!(created, []);
        assert_eq!(idle, []);
    }

    #[test]
    fn apply_asks_hc_whether_an_agent_that_goes_from_waiting_to_idle_ended_a_turn() {
        let mut agents = Agents::default();
        agents.apply(
            &Event::Created(agent("t5", "reviewer", None, 0)),
            &FakeHc::default(),
        );
        let hc = FakeHc {
            terminals: vec![agent("t5", "reviewer", Some("idle"), 1)],
            ..FakeHc::default()
        };

        let ended = agents.apply(&status("t5", "idle"), &hc);

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_keeps_what_it_knows_of_an_agent_that_is_created_again() {
        let mut agents = reading();

        let ended = agents.apply(
            &Event::Created(agent("t5", "reviewer", Some("idle"), 0)),
            &FakeHc::default(),
        );

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_tells_the_round_a_reviewer_was_started_for() {
        let mut agents = Agents::default();
        let mut verifier = agent("t6", "verifier", Some("working"), 0);
        verifier
            .labels
            .insert(ROUND_LABEL.to_string(), "3".to_string());
        agents.apply(&Event::Created(verifier), &FakeHc::default());

        let ended = agents.apply(&status("t6", "idle"), &FakeHc::default());

        let expected = Ended {
            round: Some(3),
            ..told(ReviewRole::Verifier, "t6")
        };
        assert_eq!(ended, [expected]);
    }

    #[test]
    fn apply_ignores_a_terminal_that_is_no_reviews_agent() {
        let mut agents = Agents::default();
        let worker = terminal("t2", &[(ROLE_LABEL, "worker"), (REVIEW_LABEL, "work")]);
        let unnamed = terminal("t3", &[(ROLE_LABEL, "reviewer")]);
        agents.apply(&Event::Snapshot(vec![worker, unnamed]), &FakeHc::default());
        agents.apply(&status("t2", "working"), &FakeHc::default());
        agents.apply(&status("t3", "working"), &FakeHc::default());

        let ended = [
            agents.apply(&status("t2", "done"), &FakeHc::default()),
            agents.apply(&status("t3", "done"), &FakeHc::default()),
        ];

        assert_eq!(ended, [vec![], vec![]]);
    }

    #[test]
    fn apply_tells_once_an_agent_whose_turn_ended_before_it_was_followed() {
        let mut agents = Agents::default();
        let snapshot = Event::Snapshot(vec![
            agent("t5", "reviewer", Some("done"), 1),
            agent("t6", "verifier", Some("working"), 0),
        ]);

        let first = agents.apply(&snapshot, &FakeHc::default());
        let second = agents.apply(&snapshot, &FakeHc::default());

        assert_eq!(first, [told(ReviewRole::Standards, "t5")]);
        assert_eq!(second, []);
    }

    #[test]
    fn apply_takes_an_idle_agent_that_has_ended_a_turn_as_ended_and_one_that_has_not_as_waiting() {
        let mut agents = Agents::default();

        let ended = agents.apply(
            &Event::Snapshot(vec![
                agent("t5", "reviewer", Some("idle"), 1),
                agent("t6", "verifier", Some("idle"), 0),
            ]),
            &FakeHc::default(),
        );

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_leaves_out_an_agent_whose_terminal_finished_before_it_was_followed() {
        let mut agents = Agents::default();
        let finished = Detail {
            state: Some("finished".to_string()),
            ..agent("t5", "reviewer", Some("done"), 1)
        };

        let from_snapshot =
            agents.apply(&Event::Snapshot(vec![finished.clone()]), &FakeHc::default());
        let from_created = agents.apply(&Event::Created(finished), &FakeHc::default());

        assert_eq!(from_snapshot, []);
        assert_eq!(from_created, []);
    }

    #[test]
    fn apply_forgets_an_agent_whose_terminal_ends() {
        let mut agents = reading();
        agents.apply(
            &Event::Finished {
                address: "t5".to_string(),
                exit_code: Some(0),
                reason: None,
            },
            &FakeHc::default(),
        );

        let ended = agents.apply(&status("t5", "done"), &FakeHc::default());

        assert_eq!(ended, []);
    }

    #[test]
    fn apply_follows_a_terminal_that_new_labels_make_a_reviews_agent() {
        let mut agents = Agents::default();
        agents.apply(
            &Event::Created(terminal("t5", &[(SPACE_LABEL, "sp1")])),
            &FakeHc::default(),
        );
        agents.apply(
            &Event::Labels {
                address: "t5".to_string(),
                labels: agent("t5", "verifier", None, 0).labels,
            },
            &FakeHc::default(),
        );
        agents.apply(&status("t5", "working"), &FakeHc::default());

        let ended = agents.apply(&status("t5", "done"), &FakeHc::default());

        assert_eq!(ended, [told(ReviewRole::Verifier, "t5")]);
    }

    #[test]
    fn apply_keeps_what_it_knows_of_an_agent_when_other_labels_change() {
        let mut agents = reading();
        let mut labels = agent("t5", "reviewer", None, 0).labels;
        labels.insert("herdr.seen".to_string(), "1".to_string());
        agents.apply(
            &Event::Labels {
                address: "t5".to_string(),
                labels,
            },
            &FakeHc::default(),
        );

        let ended = agents.apply(&status("t5", "idle"), &FakeHc::default());

        assert_eq!(ended, [told(ReviewRole::Standards, "t5")]);
    }

    #[test]
    fn apply_stops_following_a_terminal_whose_labels_no_longer_name_a_review() {
        let mut agents = reading();
        agents.apply(
            &Event::Labels {
                address: "t5".to_string(),
                labels: terminal("t5", &[(SPACE_LABEL, "sp1")]).labels,
            },
            &FakeHc::default(),
        );

        let ended = agents.apply(&status("t5", "done"), &FakeHc::default());

        assert_eq!(ended, []);
    }
}
