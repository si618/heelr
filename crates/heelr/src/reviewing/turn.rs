//! A reviewer or a verifier whose turn ended: what its record says, and what the review
//! does then.

use std::path::Path;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::advance::{Found, advance, lacks_reviewer, said};
use super::agents::named;
use super::stuck::{self, Stopped, Stuck};
use super::{Close, Closed, Ended, Owed, ReviewRole, Said, heading};
use crate::clock::Clock;
use crate::error::Error;
use crate::findings::{self, Judged, Verdict};
use crate::fixes;
use crate::hc::{Hc, live_terminals};
use crate::review::Round;
use crate::state::Space;

/// [`turn_ended_among`] for a watcher that has seen no other agent's turn end.
#[cfg(test)]
pub fn turn_ended(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    ended: &Ended,
    delivered: Option<&Path>,
    clock: impl Clock,
) -> Said {
    let none = BTreeSet::new();
    turn_ended_among(hc, space, space_id, ended, &none, delivered, clock)
}

/// Acts on a review's agent whose turn ended, and says what came of it. A reviewer that
/// said it's done has its terminal ended, and so does a verifier. Then whatever the review
/// owes starts: the verifier for the reviewer's findings, and a round for `delivered`, a
/// delivery that came while the reviewer read. `stopped` holds the terminals of the other
/// agents whose turn the watcher has seen end, which [`Agents::stopped`] gives.
///
/// [`Agents::stopped`]: super::Agents::stopped
pub fn turn_ended_among(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    ended: &Ended,
    stopped: &BTreeSet<String>,
    delivered: Option<&Path>,
    clock: impl Clock,
) -> Said {
    let worktree = &ended.worktree;
    let owed_still = || Owed {
        worktree: worktree.clone(),
        delivered: delivered.map(Path::to_path_buf),
    };
    let rounds: Vec<Round> = match space.review(worktree).read() {
        Ok(log) => log.records,
        Err(error) => {
            return Said {
                line: format!("review of {worktree}: {error:#}"),
                owed: Some(owed_still()),
                ..Said::default()
            };
        }
    };
    let round = match ended.round {
        Some(n) => rounds.iter().find(|round| round.n == n),
        None => rounds.last(),
    };
    let Some(round) = round else {
        let error = Error::NoReview {
            worktree: worktree.clone(),
        };
        return Said {
            line: format!("review of {worktree}: {error:#}"),
            owed: delivered.map(|_| owed_still()),
            ..Said::default()
        };
    };
    let heading = heading(worktree, round.n);
    let (threads, reviewers) = match findings::threads(space, worktree, round.n) {
        Ok(read) => read,
        Err(error) => {
            return Said {
                line: format!("{heading}: {error:#}"),
                owed: Some(owed_still()),
                ..Said::default()
            };
        }
    };
    let mut lines = Vec::new();
    match ended.role.reviewer() {
        // A round's verdicts are counted once, when the last of its verifiers ends.
        None => lines.push(
            match still_judging(hc, space_id, worktree, &ended.address) {
                0 => format!("{heading}: {}", verdicts(&threads)),
                1 => format!("{heading}: a verifier finished, and 1 still judges"),
                more => format!("{heading}: a verifier finished, and {more} still judge"),
            },
        ),
        Some(reviewer) => {
            let title = reviewer.title();
            let said: Vec<_> = reviewers
                .iter()
                .filter(|done| done.reviewer == reviewer)
                .collect();
            let Some(last) = said.last() else {
                // A reviewer that hasn't said it's done hasn't finished, so it keeps its
                // terminal, and what the review owes waits for it. Nobody carries the
                // review on meanwhile, so its run waits on the engineer, once none of the
                // round's reviewers still reads.
                let mut line = format!(
                    "{heading}: the {title} ended its turn in terminal {} without `heelr review done`",
                    ended.address
                );
                let terminals = live_terminals(hc, space_id).unwrap_or_default();
                let news = match stuck::of_round(
                    &terminals,
                    worktree,
                    round.n,
                    &reviewers,
                    stopped,
                    Some((reviewer, &ended.address)),
                ) {
                    Stuck::Reading(reading) => {
                        let _ = write!(
                            line,
                            ", and the news waits while {} still {}",
                            stuck::reading(&reading),
                            if reading.len() == 1 { "reads" } else { "read" }
                        );
                        None
                    }
                    Stuck::Stopped(stopped) => stopped_news(space, round, &stopped),
                };
                lines.push(line);
                // A reviewer Heelr couldn't start is tried again once this terminal ends. A
                // check that fails keeps the review owed too, so the next try says why.
                let lacks = rounds.last().is_some_and(|last| last.n == round.n)
                    && lacks_reviewer(space, worktree, round).unwrap_or(true);
                return Said {
                    line: lines.join("\n"),
                    owed: (lacks || delivered.is_some()).then(owed_still),
                    closed: news,
                    ..Said::default()
                };
            };
            if said.iter().any(|done| done.not_reviewed.is_none()) {
                if threads.is_empty() {
                    lines.push(format!("{heading}: the {title} found nothing"));
                } else if threads.iter().all(|thread| !thread.awaits_verdict()) {
                    lines.push(format!("{heading}: {}", verdicts(&threads)));
                }
            } else {
                let why = last.not_reviewed.as_deref().unwrap_or_default();
                lines.push(format!("{heading}: the {title} couldn't read it: {why:#}"));
            }
        }
    }
    // The reviewer's record is written, so its terminal ends before anything else starts,
    // and a reviewer that fails to start doesn't keep it open.
    if let Err(error) = hc.kill(&ended.address) {
        lines.push(format!(
            "couldn't end terminal {}: {error:#}",
            ended.address
        ));
    }
    let mut found = Found::default();
    let advanced = advance(
        hc, space, space_id, worktree, delivered, &clock, &mut lines, &mut found,
    );
    // The last of a round's reviewers to read has finished, and others of the round
    // stopped while it read, so the news of them that waited goes now.
    if found.news.is_none() && ended.role.reviewer().is_some() {
        let terminals = live_terminals(hc, space_id).unwrap_or_default();
        if let Stuck::Stopped(stopped) =
            stuck::of_round(&terminals, worktree, round.n, &reviewers, stopped, None)
        {
            found.news = stopped_news(space, round, &stopped);
        }
    }
    said(space, lines, found, advanced, worktree.clone())
}

/// The news that `stopped`, reviewers of `round`, ended their turns without `heelr review
/// done`, for the run last delivered in the round's worktree. `None` when there are none,
/// or no run was delivered there.
fn stopped_news(space: &Space, round: &Round, stopped: &[Stopped]) -> Option<Closed> {
    let detail = stuck::detail(round.n, stopped)?;
    fixes::last_delivered(space, &round.root)
        .ok()
        .flatten()
        .map(|run| Closed {
            run,
            close: Close::Stopped,
            detail,
        })
}

/// How many verifiers of the review of `worktree` are live, apart from the one at
/// `ended`. When `hc` can't say, it's none, and the verdicts are counted.
fn still_judging(hc: &impl Hc, space_id: &str, worktree: &str, ended: &str) -> usize {
    let Ok(terminals) = live_terminals(hc, space_id) else {
        return 0;
    };
    terminals
        .iter()
        .filter(|terminal| terminal.address != ended)
        .filter_map(|terminal| named(&terminal.labels))
        .filter(|(role, of, _)| *role == ReviewRole::Verifier && *of == worktree)
        .count()
}

/// How many of a round's threads have each verdict, such as `2 confirmed, 1 rejected`. A note
/// no verifier judges counts as `note`.
fn verdicts(threads: &[Judged]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for thread in threads {
        // No verifier judges a note, so it's counted as one, and not as waiting.
        let words = if thread.verdict == Verdict::Unverified && !thread.awaits_verdict() {
            "note"
        } else {
            thread.verdict.words()
        };
        match counts.iter_mut().find(|(known, _)| *known == words) {
            Some((_, count)) => *count += 1,
            None => counts.push((words, 1)),
        }
    }
    if counts.is_empty() {
        return "no findings".to_string();
    }
    let counted: Vec<String> = counts
        .iter()
        .map(|(words, count)| format!("{count} {words}"))
        .collect();
    counted.join(", ")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::{Close, Closed, ReviewRole, of_run, retry};
    use super::*;
    use crate::decisions::Action;
    use crate::findings::fixture::reply_as_asked;
    use crate::findings::{Proposal, Report, Reviewer};
    use crate::git;
    use crate::git::fixture::repository;
    use crate::hc::fake::FakeHc;
    use crate::hc::{REVIEW_LABEL, REVIEWER_TEMPLATE, ROUND_LABEL, WORKER_TEMPLATE, task_not_sent};
    use crate::review;
    use crate::reviewer::fixture::{a_finding, name_of, reviewed, shell};
    use crate::state::write_whole;
    use crate::threads::fixture::{decide, log};
    use std::collections::BTreeSet;

    #[test]
    fn turn_ended_without_done_still_owes_a_reviewer_whose_model_heelr_refuses() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let user = state.path().join("user.json");
        let space = Space::own(state.path(), "sp1")
            .unwrap()
            .with_settings(Some(user));
        let refused = r#"{"models": {"reviewers": {"security": "contoso/large"}}}"#;
        commit_settings(&repo, refused);
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(repo.path()));
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        let own = r#"{"models": {"reviewers": {"security": "opus"}}}"#;

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 6);
        write_whole(&space.dir().join("settings.json"), own).unwrap();
        let owed = said.owed.unwrap();
        let mut open = watcher();
        let mut stopped = reviewer("t5", "standards", Some("idle"), 1);
        stopped
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        open.terminals.push(stopped);
        let while_open = retry(&open, &space, "sp1", &owed, 7);
        let hc = watcher();
        retry(&hc, &space, "sp1", &owed, 8);

        assert_eq!(owed, owed_of(&repo));
        assert_eq!(while_open.owed, Some(owed_of(&repo)));
        assert!(open.launched.borrow().is_empty());
        assert_eq!(agents_of(&hc.launched.borrow()), ["security"]);
    }

    #[test]
    fn turn_ended_without_done_owes_nothing_when_every_reviewer_started() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 6);

        assert_eq!(said.owed, None);
    }

    #[test]
    fn turn_ended_starts_no_verifier_while_the_security_reviewer_still_reads() {
        let (_state, repo, space) = reviewer_done_first();
        let hc = securing(&repo);

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 8);

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(said.closed, None);
        assert_eq!(said.owed, Some(owed_of(&repo)));
    }

    #[test]
    fn turn_ended_starts_no_verifier_while_the_adversary_still_reads() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::record(&space, repo.path(), None, a_finding(), 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 7).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 7).unwrap();
        let mut hc = watcher();
        let mut adversary = reviewer("t8", "adversary", Some("working"), 0);
        adversary
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(adversary);

        let said = turn_ended(&hc, &space, "sp1", &security_of(&repo), None, 8);

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(*hc.killed.borrow(), ["t7"]);
        assert_eq!(said.closed, None);
        assert_eq!(said.owed, Some(owed_of(&repo)));
    }

    #[test]
    fn turn_ended_starts_the_verifier_once_every_reviewer_of_the_round_is_done() {
        let (_state, repo, space) = reviewer_done_first();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 8).unwrap();
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &security_of(&repo), None, 9);

        let launched = hc.launched.borrow();
        assert_eq!(agents_of(&launched), ["verifier"]);
        assert_eq!(*hc.killed.borrow(), ["t7"]);
        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: started the verifier in terminal t99 for F1",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_says_the_run_is_ready_when_no_reviewer_found_anything() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 7).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &security_of(&repo), None, 8);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: the security reviewer found nothing",
                name_of(&repo)
            )
        );
        assert_eq!(
            said.closed,
            closed(Close::Ready, "round 1 found nothing to fix")
        );
    }

    #[test]
    fn turn_ended_stops_the_review_of_a_run_whose_security_reviewer_never_said_it_is_done() {
        let (_state, repo, space) = reviewer_done_first();

        let said = turn_ended(&watcher(), &space, "sp1", &security_of(&repo), None, 8);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer of round 1 ended its turn in terminal t7 without `heelr review done`"
            )
        );
    }

    /// The watcher's `hc`, with each of `reviewers` reading `repo`'s review: its terminal,
    /// its name, what its agent last reported, and how many turns it has ended.
    fn reviewing_in(repo: &TempDir, reviewers: &[(&str, &str, &str, u64)]) -> FakeHc {
        let mut hc = watcher();
        for (address, name, state, turn) in reviewers {
            let mut terminal = reviewer(address, name, Some(state), *turn);
            terminal
                .labels
                .insert(crate::hc::REVIEW_LABEL.to_string(), name_of(repo));
            hc.terminals.push(terminal);
        }
        hc
    }

    fn adversary_of(repo: &TempDir) -> Ended {
        Ended {
            role: ReviewRole::Adversary,
            address: "t8".to_string(),
            worktree: name_of(repo),
            round: None,
        }
    }

    #[test]
    fn turn_ended_holds_a_stuck_reviewers_news_while_another_reviewer_of_the_round_reads() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        let hc = reviewing_in(
            &repo,
            &[
                ("t7", "security", "idle", 1),
                ("t8", "adversary", "working", 0),
            ],
        );

        let said = turn_ended(&hc, &space, "sp1", &security_of(&repo), None, 8);

        assert_eq!(said.closed, None);
        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: the security reviewer ended its turn in terminal t7 without `heelr review done`, and the news waits while the adversarial reviewer still reads",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_names_every_stuck_reviewer_of_the_round_in_one_line_when_the_last_stops() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        let hc = reviewing_in(
            &repo,
            &[
                ("t7", "security", "idle", 1),
                ("t8", "adversary", "idle", 1),
            ],
        );

        let stopped = BTreeSet::from(["t7".to_string()]);

        let said = turn_ended_among(&hc, &space, "sp1", &adversary_of(&repo), &stopped, None, 9);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer in terminal t7 and the adversarial reviewer in terminal t8 of round 1 ended their turns without `heelr review done`"
            )
        );
    }

    #[test]
    fn turn_ended_sends_the_news_of_a_stuck_reviewer_once_the_last_reader_says_it_is_done() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();
        let hc = reviewing_in(
            &repo,
            &[
                ("t7", "security", "idle", 1),
                ("t8", "adversary", "idle", 1),
            ],
        );

        let stopped = BTreeSet::from(["t7".to_string()]);

        let said = turn_ended_among(&hc, &space, "sp1", &adversary_of(&repo), &stopped, None, 9);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer of round 1 ended its turn in terminal t7 without `heelr review done`"
            )
        );
    }

    #[test]
    fn turn_ended_sends_no_stuck_news_of_a_reviewer_whose_turn_the_watcher_did_not_see_end() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();
        // `hc` counts a turn the security reviewer ended before its task arrived.
        let hc = reviewing_in(
            &repo,
            &[
                ("t7", "security", "idle", 1),
                ("t8", "adversary", "idle", 1),
            ],
        );

        let said = turn_ended(&hc, &space, "sp1", &adversary_of(&repo), None, 9);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn turn_ended_stops_a_review_whose_security_reviewer_could_not_read_the_round() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        let why = Some("the diff is empty");
        findings::done(&space, repo.path(), None, Reviewer::Security, why, 7).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &security_of(&repo), None, 8);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer couldn't read round 1: the diff is empty"
            )
        );
    }

    #[test]
    fn turn_ended_verifies_the_reviewers_round_then_opens_the_owed_one_and_reads_it() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        findings::record(&space, repo.path(), None, a_finding(), 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 7).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 7).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
        let hc = watcher();
        let ended = Ended {
            round: Some(1),
            ..reviewer_of(&repo)
        };

        let said = turn_ended(&hc, &space, "sp1", &ended, Some(repo.path()), 8);

        let launched = hc.launched.borrow();
        assert_eq!(
            agents_of(&launched),
            ["verifier", "security", "adversary", "standards"]
        );
        assert_eq!(rounds_of(&space, &repo).len(), 2);
        let round_of = |launch: &crate::hc::Launch| {
            launch
                .labels
                .iter()
                .find(|(key, _)| key == ROUND_LABEL)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(round_of(&launched[0]).as_deref(), Some("1"));
        assert_eq!(round_of(&launched[1]).as_deref(), Some("2"));
        assert_eq!(round_of(&launched[2]).as_deref(), Some("2"));
        assert_eq!(round_of(&launched[3]).as_deref(), Some("2"));
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(said.owed, None);
    }

    #[test]
    fn turn_ended_judges_the_round_the_reviewer_was_started_for() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
        review::start(&space, "sp1", repo.path(), None, 4).unwrap();
        let hc = watcher();
        let ended = Ended {
            round: Some(1),
            ..reviewer_of(&repo)
        };

        let said = turn_ended(&hc, &space, "sp1", &ended, None, 5);

        assert!(
            said.line.starts_with(&format!(
                "review of {}, round 1: started the verifier in terminal t99 for F1",
                name_of(&repo)
            )),
            "{}",
            said.line
        );
        assert_eq!(*hc.killed.borrow(), ["t5"]);
    }

    #[test]
    fn turn_ended_ends_the_reviewer_and_owes_the_verifier_that_did_not_start() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let hc = FakeHc {
            templates: vec![REVIEWER_TEMPLATE.to_string()],
            ..shell()
        };

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 4);
        let retried = retry(&watcher(), &space, "sp1", &said.owed.clone().unwrap(), 5);

        let expected = Error::NoTemplate {
            template: "heelr-verifier".to_string(),
        };
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(
            said.line,
            format!("review of {name}: {expected}", name = name_of(&repo))
        );
        assert!(
            retried
                .line
                .ends_with("round 1: started the verifier in terminal t99 for F1"),
            "{}",
            retried.line
        );
        assert_eq!(retried.owed, None);
    }

    #[test]
    fn turn_ended_starts_the_verifier_and_ends_a_reviewer_that_said_it_is_done() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        let launched = hc.launched.borrow();
        assert_eq!(launched.len(), 1);
        assert_eq!(launched[0].template, "heelr-verifier");
        assert_eq!(launched[0].cwd, Some(git::root(repo.path()).unwrap()));
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(
            line,
            format!(
                "review of {}, round 1: started the verifier in terminal t99 for F1",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_says_when_the_verifiers_task_was_not_sent() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let hc = FakeHc {
            first_message: Some(crate::hc::FirstMessage {
                sent: false,
                reason: Some("a trust dialogue is open".to_string()),
            }),
            ..watcher()
        };

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        assert!(
            line.ends_with(
                "started the verifier in terminal t99 for F1\n\
                 the task wasn't sent: a trust dialogue is open\n\
                 check its screen with `hc read t99`"
            ),
            "{line}"
        );
    }

    #[test]
    fn turn_ended_leaves_a_reviewer_that_never_said_it_is_done() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 3).unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(hc.killed.borrow().len(), 0);
        assert_eq!(
            line,
            format!(
                "review of {}, round 1: the standards reviewer ended its turn in terminal t5 without `heelr review done`",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_stops_the_review_of_a_run_whose_reviewer_never_said_it_is_done() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 9);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the standards reviewer of round 1 ended its turn in terminal t5 without `heelr review done`"
            )
        );
    }

    #[test]
    fn turn_ended_closes_nothing_when_a_reviewer_stops_in_a_review_no_run_was_delivered_in() {
        let (_state, repo, space) = reviewed();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 9);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn turn_ended_says_a_reviewer_that_is_done_found_nothing() {
        let (_state, repo, space) = reviewed();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(
            line,
            format!(
                "review of {}, round 1: the standards reviewer found nothing",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_starts_no_verifier_for_a_round_the_reviewer_could_not_read() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(
            &space,
            repo.path(),
            None,
            Reviewer::Standards,
            Some("no git"),
            3,
        )
        .unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(*hc.killed.borrow(), ["t5"]);
        assert_eq!(
            line,
            format!(
                "review of {}, round 1: the standards reviewer couldn't read it: no git",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_counts_the_verdicts_when_every_finding_already_has_one() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 3).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 4).unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 9).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(
            line,
            format!("review of {}, round 1: 1 confirmed", name_of(&repo))
        );
    }

    #[test]
    fn turn_ended_ends_a_verifier_and_counts_the_verdicts_in_the_order_they_appear() {
        let (_state, repo, space) = reviewed();
        let on_line = |line| Report {
            line,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::record(&space, repo.path(), None, on_line(2), 3).unwrap();
        fs::write(repo.path().join("more.txt"), "gamma\ndelta\n").unwrap();
        review::start(&space, "sp1", repo.path(), None, 4).unwrap();
        let later = |line| Report {
            file: "more.txt".to_string(),
            ..on_line(line)
        };
        findings::record(&space, repo.path(), None, later(1), 5).unwrap();
        findings::record(&space, repo.path(), None, later(2), 6).unwrap();
        findings::fixture::vote(&space, repo.path(), "F3", false, "it's read", false, 7).unwrap();
        let hc = watcher();

        let line = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9).line;

        // Round 2 was opened without its reviewers, so the ones it's owed start.
        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
        assert_eq!(*hc.killed.borrow(), ["t6"]);
        assert_eq!(
            line,
            format!(
                "review of {name}, round 2: 1 rejected, 1 not verified\n\
                 review of {name}, round 2: started the security reviewer in terminal t99\n\
                 review of {name}, round 2: started the adversarial reviewer in terminal t99\n\
                 review of {name}, round 2: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    #[test]
    fn turn_ended_refuses_an_agent_whose_review_has_no_round() {
        let state = TempDir::new().unwrap();
        let space = Space::own(state.path(), "sp1").unwrap();
        let ended = told(ReviewRole::Verifier, "t6");
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &ended, None, 9);

        let error = Error::NoReview {
            worktree: "work".to_string(),
        };
        assert_eq!(said.line, format!("review of work: {error:#}"));
        assert_eq!(said.owed, None);
        assert_eq!(hc.killed.borrow().len(), 0);
    }

    #[test]
    fn verdicts_counts_several_threads_with_one_verdict_together() {
        let (_state, repo, space) = reviewed();
        let on_line = |line| Report {
            line,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::record(&space, repo.path(), None, on_line(2), 3).unwrap();
        let (threads, _) = findings::threads(&space, &name_of(&repo), 1).unwrap();

        let counted = verdicts(&threads);

        assert_eq!(counted, "2 not verified");
        assert_eq!(verdicts(&[]), "no findings");
    }

    #[test]
    fn turn_ended_hands_the_confirmed_findings_back_to_the_runs_worker() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 1: 1 confirmed\n\
                 review of {name}, round 1: handed F1 back to run `fix-anchors` in terminal t3",
                name = name_of(&repo)
            )
        );
        assert_eq!(said.owed, None);
        let sent = hc.sent.borrow();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "t3");
        assert!(space.fixes(&name_of(&repo), 1).exists());
    }

    #[test]
    fn turn_ended_starts_the_verifiers_that_review_verifiers_asks_for() {
        let (state, repo, space) = reviewer_done_first();
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 8).unwrap();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"verifiers": 3}}"#);
        let space = space.with_settings(Some(file));
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &security_of(&repo), None, 9);

        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["verifier", "verifier", "verifier"]
        );
        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: started 3 verifiers in terminals t99, t99, t99 for F1",
                name_of(&repo)
            )
        );
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 10).unwrap();
        let (threads, _) = findings::threads(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(threads[0].verdict, Verdict::Unverified);
    }

    #[test]
    fn turn_ended_hands_nothing_back_while_another_verifier_of_the_review_judges() {
        let (_state, repo, space) = confirmed();
        let mut hc = with_worker();
        for address in ["t6", "t9"] {
            let mut verifier = agent(address, "verifier", Some("working"), 0);
            verifier
                .labels
                .insert(REVIEW_LABEL.to_string(), name_of(&repo));
            hc.terminals.push(verifier);
        }
        let mut elsewhere = agent("t10", "verifier", Some("working"), 0);
        elsewhere
            .labels
            .insert(REVIEW_LABEL.to_string(), "another".to_string());
        hc.terminals.push(elsewhere);

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: a verifier finished, and 1 still judges",
                name_of(&repo)
            )
        );
        assert_eq!(*hc.killed.borrow(), ["t6"]);
        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(!space.fixes(&name_of(&repo), 1).exists());
        assert_eq!(said.closed, None);
    }

    #[test]
    fn turn_ended_says_a_stopped_worker_was_started_again_and_that_its_line_was_not_sent() {
        let (_state, repo, space) = confirmed();
        let mut hc = watcher();
        hc.templates.push(WORKER_TEMPLATE.to_string());
        hc.first_message = Some(crate::hc::FirstMessage {
            sent: false,
            reason: Some("a dialogue is open".to_string()),
        });

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 1: 1 confirmed\n\
                 review of {name}, round 1: handed F1 back to run `fix-anchors` in terminal t99, which Heelr started again with a new session\n\
                 {}",
                task_not_sent("t99", Some("a dialogue is open")),
                name = name_of(&repo)
            )
        );
        assert_eq!(said.owed, None);
        let expected = Closed {
            run: "fix-anchors".to_string(),
            close: Close::Stopped,
            detail: "its worker didn't take F1 from round 1: a dialogue is open".to_string(),
        };
        assert_eq!(said.closed, Some(expected));
    }

    #[test]
    fn turn_ended_waits_for_a_live_worker_that_starts_no_turn_on_its_line() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        hc.not_started.set(true);

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 1: 1 confirmed\n\
                 review of {name}, round 1: handed F1 back to run `fix-anchors` in terminal t3\n\
                 its agent hasn't started a turn on the line yet, so the watcher looks again at each heartbeat",
                name = name_of(&repo)
            )
        );
        assert_eq!(said.closed, None);
        assert_eq!(said.owed, Some(owed_of(&repo)));
        assert!(space.unstarted(&name_of(&repo), 1).exists());
        assert_eq!(hc.sent.borrow().len(), 1, "the line was typed once");
    }

    #[test]
    fn turn_ended_owes_findings_whose_worker_does_not_start_again() {
        let (_state, repo, space) = confirmed();
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let error = Error::NoTemplate {
            template: WORKER_TEMPLATE.to_string(),
        };
        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 1: 1 confirmed\n\
                 review of {name}, round 1: {error:#}",
                name = name_of(&repo)
            )
        );
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };
        assert_eq!(said.owed, Some(owed));
    }

    #[test]
    fn turn_ended_says_the_run_is_ready_when_its_reviewer_found_nothing() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(
            said.closed,
            closed(Close::Ready, "round 1 found nothing to fix")
        );
    }

    /// A run delivered in a space whose engineer wants two clean rounds in a row, with
    /// round 1 open and its reviewer done, having found nothing.
    fn clean_once_of_two() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"clean_rounds": 2}}"#);
        (state, repo, space.with_settings(Some(file)))
    }

    /// Has every reviewer of the latest round say it's done, at `at`.
    fn all_done(space: &Space, repo: &TempDir, at: u64) {
        for reviewer in [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards] {
            findings::done(space, repo.path(), None, reviewer, None, at).unwrap();
        }
    }

    #[test]
    fn turn_ended_has_fresh_reviewers_read_a_clean_round_again_when_two_are_wanted() {
        let (_state, repo, space) = clean_once_of_two();
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 4);

        let rounds = rounds_of(&space, &repo);
        assert_eq!(said.closed, None);
        assert_eq!(rounds.len(), 2);
        assert_eq!(
            git::changes(repo.path(), &rounds[0].snapshot, &rounds[1].snapshot).unwrap(),
            []
        );
        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
        let change = format!("`git diff {} {}`", rounds[0].base, rounds[1].snapshot);
        for reviewer in [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards] {
            let brief = space.reviewer_brief(&name_of(&repo), 2, reviewer);
            let brief = fs::read_to_string(brief).unwrap();
            assert!(brief.contains(&change), "{brief}");
            assert!(brief.contains("\n- work.txt +2 -0\n"), "{brief}");
        }
        assert!(
            said.line.contains(&format!(
                "review of {}, round 2: opened to read the same work again, because round 1 found nothing to fix and a review ends after 2 clean rounds in a row",
                name_of(&repo)
            )),
            "{}",
            said.line
        );
    }

    #[test]
    fn turn_ended_says_the_run_is_ready_after_the_second_clean_round_in_a_row() {
        let (_state, repo, space) = clean_once_of_two();
        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);
        all_done(&space, &repo, 5);
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 6);

        assert_eq!(rounds_of(&space, &repo).len(), 2);
        assert_eq!(agents_of(&hc.launched.borrow()), Vec::<String>::new());
        assert_eq!(
            said.closed,
            closed(Close::Ready, "round 2 found nothing to fix")
        );
    }

    #[test]
    fn turn_ended_counts_a_clean_round_only_with_the_rounds_that_froze_the_same_work() {
        let (_state, repo, space) = clean_once_of_two();
        next_round(&space, &repo, 4);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 5).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 6);

        assert_eq!(said.closed, None);
        assert_eq!(rounds_of(&space, &repo).len(), 3);
    }

    #[test]
    fn turn_ended_reads_no_round_again_that_has_a_finding_to_fix() {
        let (state, repo, space) = confirmed();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"clean_rounds": 2}}"#);
        let space = space.with_settings(Some(file));

        turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);
        turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 10);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
    }

    #[test]
    fn turn_ended_reads_no_round_again_whose_security_reviewer_never_said_it_is_done() {
        let (_state, repo, space) = clean_once_of_two();
        write_whole(
            &space.reviewer_brief(&name_of(&repo), 1, Reviewer::Security),
            "brief",
        )
        .unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(said.closed.map(|closed| closed.close), Some(Close::Stopped));
    }

    #[test]
    fn turn_ended_reads_no_round_again_that_a_reviewer_could_not_read() {
        let (_state, repo, space) = clean_once_of_two();
        let why = Some("the diff is too long");
        findings::done(&space, repo.path(), None, Reviewer::Security, why, 4).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 5);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(said.closed.map(|closed| closed.close), Some(Close::Stopped));
    }

    #[test]
    fn turn_ended_reads_no_round_again_that_no_run_was_delivered_for() {
        let (state, repo, space) = reviewed();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"clean_rounds": 2}}"#);
        let space = space.with_settings(Some(file));

        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
    }

    /// A finding on `line` that a run is ready with, whatever a verifier says of it.
    fn minor(line: u32) -> Report {
        Report {
            severity: findings::Severity::Consider,
            ..on_line(line)
        }
    }

    #[test]
    fn turn_ended_counts_the_findings_that_stand_when_none_is_to_fix() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, minor(1), 2).unwrap();
        findings::record(&space, repo.path(), None, minor(2), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &verifier_of(&repo), None, 5);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 2 findings still open"
            )
        );
    }

    #[test]
    fn turn_ended_starts_no_verifier_for_a_round_with_notes_alone_and_keeps_them_for_the_engineer()
    {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let note = Report {
            severity: findings::Severity::Note,
            ..on_line(2)
        };
        findings::record(&space, repo.path(), None, note, 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let hc = watcher();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(hc.launched.borrow().len(), 0);
        assert!(!space.verifier_brief(&name_of(&repo), 1).exists());
        assert_eq!(
            said.line,
            format!("review of {}, round 1: 1 note", name_of(&repo))
        );
        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_leaves_out_of_the_count_a_finding_the_verifier_rejected() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::record(&space, repo.path(), None, minor(2), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", false, "it's read", false, 4).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &verifier_of(&repo), None, 5);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_counts_an_earlier_rounds_note_as_open_when_the_run_is_ready() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let note = Report {
            severity: findings::Severity::Note,
            ..on_line(2)
        };
        findings::record(&space, repo.path(), None, note, 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);
        next_round(&space, &repo, 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 7);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_leaves_out_of_the_count_an_earlier_note_the_engineer_settled() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let note = Report {
            severity: findings::Severity::Note,
            ..on_line(2)
        };
        findings::record(&space, repo.path(), None, note, 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);
        next_round(&space, &repo, 5);
        leave_alone(&space, &repo);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 7).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 8);

        assert_eq!(
            said.closed,
            closed(Close::Ready, "round 2 found nothing to fix")
        );
    }

    #[test]
    fn turn_ended_leaves_out_of_the_count_a_note_of_its_own_round_the_engineer_settled() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        for line in [1, 2] {
            let note = Report {
                severity: findings::Severity::Note,
                ..on_line(line)
            };
            findings::record(&space, repo.path(), None, note, 2).unwrap();
        }
        leave_alone(&space, &repo);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 4).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 5);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 found nothing to fix, 1 finding still open"
            )
        );
    }

    /// Has the engineer leave F1 as it is, and approve the round.
    fn leave_alone(space: &Space, repo: &TempDir) {
        let leave = Some((crate::decisions::Action::Leave, None, None));
        crate::decisions::decide(space, repo.path(), "F1", leave, 6).unwrap();
        crate::submit::fixture::approve(&with_worker(), space, repo.path(), 6).unwrap();
    }

    #[test]
    fn turn_ended_keeps_a_review_open_in_the_step_that_hands_findings_back() {
        let (_state, repo, space) = confirmed();

        let said = turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);

        assert!(space.fixes(&name_of(&repo), 1).exists());
        assert_eq!(said.closed, None);
    }

    #[test]
    fn turn_ended_counts_a_finding_declined_in_an_earlier_round_as_open_when_the_run_is_ready() {
        let (_state, repo, space, hc) = answered(Proposal::Wontfix);
        deliver_at(&space, Some(repo.path()), 11);
        next_round(&space, &repo, 11);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 12).unwrap();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 13);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_counts_a_finding_the_worker_never_answered_as_open_when_the_run_is_ready() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        deliver_at(&space, Some(repo.path()), 11);
        next_round(&space, &repo, 11);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 12).unwrap();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 13);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_counts_a_finding_whose_decision_was_not_sent_as_open_when_the_run_is_ready() {
        let (_state, repo, space, hc) = answered(Proposal::Wontfix);
        let leave = Some((crate::decisions::Action::Leave, None, None));
        crate::decisions::decide(&space, repo.path(), "F1", leave, 11).unwrap();
        deliver_at(&space, Some(repo.path()), 12);
        next_round(&space, &repo, 12);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 13).unwrap();

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 14);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn turn_ended_keeps_a_review_open_when_an_include_opened_its_round_before_the_fixes_came() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        include_and_find_nothing(&space, &repo, 11);

        let waits = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
        deliver_at(&space, Some(repo.path()), 13);
        let delivered = of_run(&hc, &space, "sp1", "fix-anchors", 14);

        assert_eq!(waits.closed, None);
        assert_eq!(
            delivered.closed,
            closed(
                Close::Ready,
                "round 2 found nothing to fix, 1 finding still open"
            )
        );
    }

    /// How the review ends once the reviewer of round 2 found nothing, and then once the worker
    /// delivers again. `opens` opens round 2, before or after F1 of round 1 goes to the worker.
    fn ends_with_a_delivery_from_before_the_findings_went(
        opens: impl Fn(&FakeHc, &Space, &TempDir),
    ) -> [Option<Close>; 2] {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        deliver_at(&space, Some(repo.path()), 5);
        opens(&hc, &space, &repo);
        assert_eq!(rounds_of(&space, &repo).len(), 2);
        assert!(space.fixes(&name_of(&repo), 1).exists());

        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
        deliver_at(&space, Some(repo.path()), 13);
        let delivered = of_run(&hc, &space, "sp1", "fix-anchors", 14);

        [clean, delivered].map(|said| said.closed.map(|closed| closed.close))
    }

    #[test]
    fn turn_ended_counts_no_delivery_from_before_the_findings_went_as_their_fix() {
        let hands_back = |hc: &FakeHc, space: &Space, repo: &TempDir| {
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        };

        let included = ends_with_a_delivery_from_before_the_findings_went(|hc, space, repo| {
            hands_back(hc, space, repo);
            include_and_find_nothing(space, repo, 11);
        });
        let held = ends_with_a_delivery_from_before_the_findings_went(|hc, space, repo| {
            next_round(space, repo, 6);
            hands_back(hc, space, repo);
            for reviewer in [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards] {
                findings::done(space, repo.path(), None, reviewer, None, 11).unwrap();
            }
        });

        assert_eq!(included, [None, Some(Close::Ready)]);
        assert_eq!(held, [None, Some(Close::Ready)]);
    }

    /// How the review of a round that nobody verified ends, once an included file's round found
    /// nothing. Round 1 found F1, of `severity`, and the engineer made `decision` on it.
    fn ends_unverified(severity: findings::Severity, decision: Option<Action>) -> Option<Closed> {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let found = Report {
            severity,
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, found, 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        if let Some(action) = decision {
            decide(&space, &repo, "F1", action);
        }
        include_and_find_nothing(&space, &repo, 5);
        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 6).closed
    }

    #[test]
    fn turn_ended_stops_for_what_an_earlier_round_found_and_nobody_verified() {
        use findings::Severity::{Consider, Must, Should};

        let stopped = closed(
            Close::Stopped,
            "round 2 found nothing to fix, 1 finding still open, and no verifier judged F1",
        );
        assert_eq!(ends_unverified(Must, None), stopped);
        assert_eq!(ends_unverified(Should, None), stopped);
        let close = |ended: Option<Closed>| ended.map(|it| it.close);
        assert_eq!(close(ends_unverified(Consider, None)), Some(Close::Ready));
        let left = ends_unverified(Must, Some(Action::Leave));
        assert_eq!(close(left), Some(Close::Ready));
    }

    #[test]
    fn turn_ended_stops_for_what_nobody_verified_and_the_engineer_only_asked_about() {
        let asked = r#"{"record":"follow-up","on":"F1","at":4,"body":"Is it real?","asked":true}"#;
        let ends = |handled: &dyn Fn(&Space, &TempDir)| {
            let (_state, repo, space) = reviewed();
            deliver(&space, Some(repo.path()));
            findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
            findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
            log(&space, &repo, &[asked]);
            handled(&space, &repo);
            include_and_find_nothing(&space, &repo, 9);
            let ended = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 10);
            let shown = review::show(&space, "sp1", repo.path()).unwrap();
            (ended.closed, shown.standing.unwrap().line)
        };
        let answers = |space: &Space, repo: &TempDir| {
            let says = Proposal::Answered;
            reply_as_asked(space, repo.path(), "F1", says, "it is", 5).unwrap();
        };

        let stopped = closed(
            Close::Stopped,
            "round 2 found nothing to fix, 1 finding still open, and no verifier judged F1",
        );
        let decides = "1 for you to decide, because no verifier judged it";
        let waits = format!("your question has no answer yet · {decides}");
        assert_eq!(ends(&|_, _| ()), (stopped.clone(), waits.clone()));
        assert_eq!(ends(&answers), (stopped, decides.to_string()));
        let leaves = |space: &Space, repo: &TempDir| {
            let told = r#"{"record":"decision","on":"F1","at":8,"action":"leave","relayed":{"round":1,"passed_on":true}}"#;
            log(space, repo, &[told]);
        };
        let asks_again = |space: &Space, repo: &TempDir| {
            leaves(space, repo);
            log(space, repo, &[&asked.replace("\"at\":4", "\"at\":9")]);
        };
        let (left, line) = ends(&leaves);
        assert_eq!(left.unwrap().close, Close::Ready);
        assert_eq!(
            line,
            "your question has no answer yet · nothing for you to decide"
        );
        let (asked_again, line) = ends(&asks_again);
        assert_eq!(asked_again.unwrap().close, Close::Stopped);
        assert_eq!(line, waits);
    }

    /// How the review ends, and its line, when the worker marks F1 fixed with nobody asking. F1 is of
    /// `severity`, nobody verified it, and `decides` runs after the mark.
    fn ends_marked(
        severity: findings::Severity,
        decides: impl Fn(&Space, &TempDir),
    ) -> (Closed, String) {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let found = Report {
            severity,
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, found, 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let fixed = Proposal::Fixed;
        crate::replies::reply(&space, repo.path(), "F1", fixed, "covered", None, 5).unwrap();
        decides(&space, &repo);
        include_and_find_nothing(&space, &repo, 9);
        let ended = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 10);
        let shown = review::show(&space, "sp1", repo.path()).unwrap();
        (ended.closed.unwrap(), shown.standing.unwrap().line)
    }

    #[test]
    fn turn_ended_stops_for_what_nobody_verified_and_the_worker_only_marked_fixed() {
        use findings::Severity::{Consider, Must, Should};

        for severity in [Must, Should] {
            let (closed, line) = ends_marked(severity, |_, _| ());

            assert_eq!(closed.close, Close::Stopped);
            assert_eq!(
                closed.detail,
                "round 2 found nothing to fix, 1 finding marked fixed by its worker, and no verifier judged F1"
            );
            assert_eq!(
                line,
                "1 marked fixed by the worker, for you to decide because no verifier judged it"
            );
        }
        let (closed, line) = ends_marked(Consider, |_, _| ());
        assert_eq!(closed.close, Close::Ready);
        assert_eq!(
            line,
            "1 marked fixed by the worker · nothing for you to decide"
        );
    }

    #[test]
    fn turn_ended_is_ready_once_the_engineer_decides_what_the_worker_marked_fixed() {
        let must = findings::Severity::Must;
        let left = r#"{"record":"decision","on":"F1","at":8,"action":"leave","relayed":{"round":1,"passed_on":true}}"#;

        let (waits, _) = ends_marked(must, |space, repo| {
            decide(space, repo, "F1", Action::Leave);
        });
        let (sent, line) = ends_marked(must, |space, repo| log(space, repo, &[left]));

        assert_eq!(waits.close, Close::Ready);
        assert_eq!(sent.close, Close::Ready);
        assert_eq!(line, "nothing for you to decide");
    }

    #[test]
    fn turn_ended_counts_once_what_a_verifier_could_not_tell_beside_what_nobody_verified() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::record(&space, repo.path(), None, on_line(2), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        findings::fixture::cant_tell(&space, repo.path(), "F2", "run it", 4);
        include_and_find_nothing(&space, &repo, 5);

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 6);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "round 2 found nothing to fix, 2 findings still open, 1 of them for the engineer to decide because a verifier couldn't tell, and no verifier judged F1"
            )
        );
    }

    #[test]
    fn turn_ended_says_what_the_worker_declined_beside_what_nobody_verified() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        next_round(&space, &repo, 4);
        findings::record(&space, repo.path(), None, on_line(2), 5).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 5).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 2), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 6).unwrap();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let declines = Proposal::Wontfix;
        reply_as_asked(&space, repo.path(), "F2", declines, "it's read", 10).unwrap();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "round 2 has nothing left for its worker to fix, 2 findings still open, and no verifier judged F1"
            )
        );
    }

    #[test]
    fn turn_ended_ends_a_review_whose_included_round_follows_one_kept_for_the_engineer() {
        let (_state, repo, space) = third_round_confirmed();
        let hc = with_worker();
        let stopped = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        include_and_find_nothing(&space, &repo, 11);

        let said = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);

        assert_eq!(stopped.closed.map(|it| it.close), Some(Close::Stopped));
        assert_eq!(said.closed.map(|it| it.close), Some(Close::Ready));
    }

    #[test]
    fn turn_ended_reads_no_round_again_while_the_worker_still_has_findings_to_fix() {
        let (state, repo, space) = confirmed();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"clean_rounds": 2}}"#);
        let space = space.with_settings(Some(file));
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        include_and_find_nothing(&space, &repo, 11);

        turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);

        assert_eq!(rounds_of(&space, &repo).len(), 2);
    }

    #[test]
    fn turn_ended_stops_a_review_whose_third_round_in_a_row_has_findings_to_fix() {
        let (_state, repo, space) = third_round_confirmed();
        let hc = with_worker();

        let said = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "round 3 still has 1 finding to fix, and a review stops after 3 rounds: `Fix it` gives up to 3 more"
            )
        );
        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 3: 1 confirmed\n\
                 review of {name}, round 3: kept F2 for the engineer, because run `fix-anchors` has had 3 rounds",
                name = name_of(&repo)
            )
        );
        assert_eq!(said.owed, None);
    }

    #[test]
    fn turn_ended_without_done_in_a_later_round_names_that_round_alone() {
        let (_state, repo, space, _) = answered(Proposal::Fixed);
        next_round(&space, &repo, 11);

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 12);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the standards reviewer of round 2 ended its turn in terminal t5 without `heelr review done`"
            )
        );
    }

    #[test]
    fn turn_ended_sends_the_worker_nothing_when_the_rounds_ran_out_and_keeps_the_findings() {
        let (_state, repo, space) = third_round_confirmed();
        let hc = with_worker();

        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let kept = fs::read_to_string(space.fixes(&name_of(&repo), 3)).unwrap();
        assert_eq!(hc.sent.borrow().len(), 0);
        assert_eq!(hc.launched.borrow().len(), 0);
        assert!(kept.contains("### F2: must"), "{kept}");
    }

    #[test]
    fn turn_ended_stops_a_review_whose_reviewer_could_not_read_the_round() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let why = Some("git refused the diff");
        findings::done(&space, repo.path(), None, Reviewer::Standards, why, 3).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the standards reviewer couldn't read round 1: git refused the diff"
            )
        );
    }

    #[test]
    fn turn_ended_closes_nothing_for_a_review_no_run_was_delivered_in() {
        let (_state, repo, space) = reviewed();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();

        let said = turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn turn_ended_keeps_a_review_open_when_an_earlier_rounds_findings_go_back_in_the_step() {
        let (_state, repo, space) = confirmed();
        next_round(&space, &repo, 5);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
        let hc = with_worker();
        let round_one = Ended {
            round: Some(1),
            ..verifier_of(&repo)
        };

        let said = turn_ended(&hc, &space, "sp1", &round_one, None, 9);

        // Round 2 has nothing to fix, and the worker has only now got round 1's F1.
        assert_eq!(hc.sent.borrow().len(), 1);
        assert_eq!(said.closed, None);
    }
}
