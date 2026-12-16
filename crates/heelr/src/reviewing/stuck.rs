//! A round's reviewers that ended their turns without `heelr review done`. The review stops
//! for them with one line of news for the round, which waits until none of the round's
//! reviewers still reads, so the drover hears it once and not once for each reviewer.

use std::collections::BTreeSet;

use super::agents::named;
use crate::findings::{Done, Reviewer};
use crate::hc::{AgentState, Detail};

/// A reviewer that ended its turn without saying it's done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stopped {
    pub reviewer: Reviewer,
    pub address: String,
}

/// What a round's reviewers that haven't said they're done are doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stuck {
    /// These reviewers still read, so the news waits for them.
    Reading(Vec<Reviewer>),
    /// None still reads, and these ended their turns. It's empty when none did.
    Stopped(Vec<Stopped>),
}

/// What the reviewers of round `n` of the review of `worktree`, among the live `terminals`,
/// are doing, leaving out those in `done`. A reviewer has stopped when the watcher saw its
/// turn end, which `turns_over` holds by terminal, and reads otherwise. `ended` is a
/// reviewer whose turn just ended, with its terminal, which counts as stopped whether or
/// not `terminals` lists it. A reviewer whose agent is blocked or reports an error does
/// neither, and the news of it is the engineer's. `hc`'s own count of an agent's turns
/// doesn't say: an agent can end a turn before its task arrives.
pub(super) fn of_round(
    terminals: &[Detail],
    worktree: &str,
    n: u32,
    done: &[Done],
    turns_over: &BTreeSet<String>,
    ended: Option<(Reviewer, &str)>,
) -> Stuck {
    let mut reading = Vec::new();
    let mut stopped = Vec::new();
    let mut ended = ended.map(|(reviewer, address)| Stopped {
        reviewer,
        address: address.to_string(),
    });
    for terminal in terminals {
        // In the order `hc` lists the terminals, so the line names them the same way each time.
        if let Some(this) = ended.take_if(|ended| ended.address == terminal.address) {
            stopped.push(this);
            continue;
        }
        let Some((role, of, round)) = named(&terminal.labels) else {
            continue;
        };
        let Some(reviewer) = role.reviewer() else {
            continue;
        };
        if of != worktree
            || round.is_some_and(|round| round != n)
            || done.iter().any(|done| done.reviewer == reviewer)
        {
            continue;
        }
        let state = terminal.status.as_ref().map(|status| &status.state);
        if matches!(state, Some(AgentState::Blocked | AgentState::Error)) {
            continue;
        }
        if turns_over.contains(&terminal.address) {
            stopped.push(Stopped {
                reviewer,
                address: terminal.address.clone(),
            });
        } else {
            reading.push(reviewer);
        }
    }
    stopped.extend(ended);
    if reading.is_empty() {
        Stuck::Stopped(stopped)
    } else {
        Stuck::Reading(reading)
    }
}

/// The news's detail for `stopped`, the reviewers of round `n` that ended their turns
/// without `heelr review done`. One reviewer's reads as it did before a round had one line
/// for them all. `None` when there are none.
pub(super) fn detail(n: u32, stopped: &[Stopped]) -> Option<String> {
    match stopped {
        [] => None,
        [one] => Some(format!(
            "the {} of round {n} of its review ended its turn in terminal {} without `heelr review done`",
            one.reviewer.title(),
            one.address
        )),
        several => {
            let named: Vec<String> = several
                .iter()
                .map(|stopped| {
                    format!(
                        "the {} in terminal {}",
                        stopped.reviewer.title(),
                        stopped.address
                    )
                })
                .collect();
            Some(format!(
                "{} of round {n} of its review ended their turns without `heelr review done`",
                listed(&named)
            ))
        }
    }
}

/// The reviewers that still read, as a line names them: `the security reviewer and the
/// adversarial reviewer`.
pub(super) fn reading(reviewers: &[Reviewer]) -> String {
    let titles: Vec<String> = reviewers
        .iter()
        .map(|reviewer| format!("the {}", reviewer.title()))
        .collect();
    listed(&titles)
}

/// `items` joined with commas and `and`, with the serial comma.
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviewing::fixture::reviewer;

    fn done(reviewer: Reviewer) -> Done {
        Done {
            round: 1,
            at: 5,
            reviewer,
            not_reviewed: None,
        }
    }

    fn stopped(reviewer: Reviewer, address: &str) -> Stopped {
        Stopped {
            reviewer,
            address: address.to_string(),
        }
    }

    /// The terminals whose turn the watcher saw end.
    fn over(addresses: &[&str]) -> BTreeSet<String> {
        addresses
            .iter()
            .map(|address| (*address).to_string())
            .collect()
    }

    #[test]
    fn of_round_waits_while_another_reviewer_still_reads() {
        let terminals = [
            reviewer("t7", "security", Some("idle"), 1),
            reviewer("t8", "adversary", Some("working"), 0),
        ];

        let stuck = of_round(
            &terminals,
            "work",
            1,
            &[],
            &over(&[]),
            Some((Reviewer::Security, "t7")),
        );

        assert_eq!(stuck, Stuck::Reading(vec![Reviewer::Adversary]));
    }

    #[test]
    fn of_round_takes_no_turn_as_ended_that_the_watcher_did_not_see_end() {
        // An agent can end a turn before its task arrives, so `hc`'s count says nothing.
        let terminals = [
            reviewer("t7", "security", Some("idle"), 1),
            reviewer("t8", "adversary", Some("idle"), 1),
        ];

        let stuck = of_round(
            &terminals,
            "work",
            1,
            &[],
            &over(&[]),
            Some((Reviewer::Security, "t7")),
        );

        assert_eq!(stuck, Stuck::Reading(vec![Reviewer::Adversary]));
    }

    #[test]
    fn of_round_names_each_reviewer_whose_turn_ended_once_none_reads() {
        let terminals = [
            reviewer("t6", "standards", Some("working"), 0),
            reviewer("t7", "security", Some("idle"), 1),
            reviewer("t8", "adversary", Some("done"), 2),
        ];

        let stuck = of_round(
            &terminals,
            "work",
            1,
            &[done(Reviewer::Standards)],
            &over(&["t7"]),
            Some((Reviewer::Adversary, "t8")),
        );

        assert_eq!(
            stuck,
            Stuck::Stopped(vec![
                stopped(Reviewer::Security, "t7"),
                stopped(Reviewer::Adversary, "t8"),
            ])
        );
    }

    #[test]
    fn of_round_counts_the_reviewer_whose_turn_just_ended_whatever_hc_last_said() {
        let terminals = [reviewer("t7", "security", Some("working"), 0)];

        let stuck = of_round(
            &terminals,
            "work",
            1,
            &[],
            &over(&[]),
            Some((Reviewer::Security, "t7")),
        );

        assert_eq!(
            stuck,
            Stuck::Stopped(vec![stopped(Reviewer::Security, "t7")])
        );
    }

    #[test]
    fn of_round_counts_the_reviewer_whose_turn_just_ended_when_hc_no_longer_lists_it() {
        let stuck = of_round(
            &[],
            "work",
            1,
            &[],
            &over(&[]),
            Some((Reviewer::Security, "t7")),
        );

        assert_eq!(
            stuck,
            Stuck::Stopped(vec![stopped(Reviewer::Security, "t7")])
        );
    }

    #[test]
    fn of_round_leaves_out_a_blocked_reviewer_another_review_and_another_round() {
        let mut other_round = reviewer("t9", "standards", Some("idle"), 1);
        other_round
            .labels
            .insert(crate::hc::ROUND_LABEL.to_string(), "2".to_string());
        let mut other_review = reviewer("t10", "standards", Some("idle"), 1);
        other_review
            .labels
            .insert(crate::hc::REVIEW_LABEL.to_string(), "other".to_string());
        let terminals = [
            reviewer("t7", "security", Some("idle"), 1),
            reviewer("t8", "adversary", Some("blocked"), 1),
            other_round,
            other_review,
        ];

        let stuck = of_round(
            &terminals,
            "work",
            1,
            &[],
            &over(&["t7", "t9", "t10"]),
            None,
        );

        assert_eq!(
            stuck,
            Stuck::Stopped(vec![stopped(Reviewer::Security, "t7")])
        );
    }

    #[test]
    fn detail_of_one_reviewer_reads_as_a_single_reviewers_news() {
        let detail = detail(1, &[stopped(Reviewer::Security, "t7")]);

        assert_eq!(
            detail.as_deref(),
            Some(
                "the security reviewer of round 1 of its review ended its turn in terminal t7 without `heelr review done`"
            )
        );
    }

    #[test]
    fn detail_of_several_reviewers_names_each_with_its_terminal() {
        let stopped = [
            stopped(Reviewer::Standards, "t6"),
            stopped(Reviewer::Security, "t7"),
            stopped(Reviewer::Adversary, "t8"),
        ];

        let detail = detail(2, &stopped);

        assert_eq!(
            detail.as_deref(),
            Some(
                "the standards reviewer in terminal t6, the security reviewer in terminal t7, and the adversarial reviewer in terminal t8 of round 2 of its review ended their turns without `heelr review done`"
            )
        );
    }

    #[test]
    fn detail_of_no_reviewer_is_none() {
        assert_eq!(detail(1, &[]), None);
    }

    #[test]
    fn reading_names_two_reviewers_with_and() {
        let named = reading(&[Reviewer::Security, Reviewer::Adversary]);

        assert_eq!(named, "the security reviewer and the adversarial reviewer");
    }
}
