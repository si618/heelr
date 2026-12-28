//! What a run's worker still owes its review: each change it was given, in a round's findings, a
//! submission, or through the drover, until a delivery that began after it can hold it. The end of
//! a round, a watcher that starts, and the end of the worker's turn all ask here.

use std::cell::LazyCell;
use std::collections::BTreeMap;

use crate::findings::{self, Entry};
use crate::fixes;
use crate::git;
use crate::review::{self, Round};
use crate::run::{self, Progress};
use crate::state::Space;
use crate::threads::{self, Thread, Who};
use crate::waiting;

/// What the worker of a review was given and hasn't delivered.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Debt {
    /// The threads the worker has a change to make for, or one it made to deliver, by id.
    waits: Vec<String>,
    /// The threads the worker says it fixed, by id, with nothing changed that could be the fix.
    claimed: Vec<String>,
    /// Whether the watcher has to look again at each heartbeat, because the change isn't one of
    /// the latest round's findings.
    pub is_watched: bool,
    /// The threads owed by id, that the worker had before it began its last delivery.
    pub left: Vec<String>,
    /// Whether the engineer sent any of it, themselves or through the drover.
    pub is_given: bool,
    /// When the worker last got any of it.
    pub went_at: u64,
}

impl Debt {
    /// Whether the review can't end as ready.
    pub(super) const fn is_owed(&self) -> bool {
        !self.waits.is_empty() || !self.claimed.is_empty()
    }

    /// Whether the worker owes the change of the thread `id`.
    pub(super) fn holds(&self, id: &String) -> bool {
        self.waits.contains(id) || self.claimed.contains(id)
    }
}

/// Where the change of one thread stands.
enum Change {
    /// The worker has it to make or to deliver.
    Waits,
    /// The worker says it's made, and the work is as it was when the change was asked for.
    Claimed,
    /// The worker owes nothing: it turned the change down, or had delivered it already.
    Settled,
}

/// What the worker owes the review of `worktree`, whose rounds are `rounds`.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when a log or a file of the review can't be read, and
/// the error `git` reports when it can't compare the work.
pub(super) fn of(space: &Space, worktree: &str, rounds: &[Round]) -> anyhow::Result<Debt> {
    let entries = findings::entries(space, worktree)?;
    read(space, worktree, rounds, entries, true)
}

/// [`of`], for a pane that refreshes and has read `entries`, the review's threads log. It reads no
/// file of the work to tell a fix that was only claimed, so that one waits here.
pub(super) fn at_a_glance(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    entries: Vec<Entry>,
) -> anyhow::Result<Debt> {
    read(space, worktree, rounds, entries, false)
}

fn read(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    entries: Vec<Entry>,
    tells_claimed: bool,
) -> anyhow::Result<Debt> {
    let Some(last) = rounds.last() else {
        return Ok(Debt::default());
    };
    let mut delivered = fixes::delivered_in(space, &last.root)?;
    // A delivery of the work the one before it had, the next in the list, holds no change.
    let all = delivered.clone();
    let mut before = all.iter().skip(1);
    let again = |then: &Progress, it: &Progress| run::delivers_again(space, &last.root, then, it);
    delivered.retain(|it| before.next().is_none_or(|before| !again(before, it)));
    // Nor does one of the work the latest round read, for what that round found.
    let since = |tree: &str| git::changes(&last.root, &last.snapshot, tree);
    let is_the_round =
        |it: &Progress| matches!(it.tree.as_deref().map(since), Some(Ok(it)) if it.is_empty());
    let mut handed = BTreeMap::new();
    for round in rounds {
        handed.extend(fixes::handed_at(space, worktree, round.n)?);
    }
    let entries = waiting::as_sent(space, worktree, entries)?;
    let ids = handed.keys().cloned().collect();
    // Freezes the work, so it's asked at most once, and only for a thread marked fixed.
    let last_as_is = LazyCell::new(|| {
        let last = delivered.first();
        last.filter(|last| run::unchanged(space, last) == Some(true))
    });
    let mut debt = Debt::default();
    for thread in threads::all(&entries, &ids) {
        let is_open = |went: &u64| {
            let mut later = delivered.iter().filter(|it| it.began_at() > *went);
            later.all(|it| thread.round == last.n && is_the_round(it))
        };
        let handed = thread.ids.iter().filter_map(|id| handed.get(id).copied());
        let handed = handed.filter(is_open).max();
        let given = thread.given_at.filter(is_open);
        let Some(went) = handed.max(given) else {
            continue;
        };
        // Only a fix the drover passed on can be delivered before Heelr hears of it.
        let mut said = thread.said.iter();
        let is_passed_on = handed.is_none()
            && said.any(|it| it.who == Who::Drover && Some(it.at) == thread.given_at);
        let change = if !tells_claimed && !is_passed_on {
            asked(&thread).unwrap_or(Change::Waits)
        } else {
            change(rounds, &last_as_is, &thread, is_passed_on)?
        };
        let owed = match change {
            Change::Waits => {
                debt.is_watched |= given.is_some() || thread.round < last.n;
                &mut debt.waits
            }
            Change::Claimed => &mut debt.claimed,
            Change::Settled => continue,
        };
        owed.push(thread.id.clone());
        debt.is_given |= given.is_some();
        debt.went_at = debt.went_at.max(went);
        if all.first().is_some_and(|it| it.began_at() > went) {
            debt.left.push(thread.id);
        }
    }
    Ok(debt)
}

/// Where the change that `thread` gave the worker stands by its answer alone. `None` when the
/// worker says it made it.
fn asked(thread: &Thread) -> Option<Change> {
    // An answer made before a held submission went doesn't answer what it asks for.
    if thread.owed || thread.given_at > thread.answered_at {
        return Some(Change::Waits);
    }
    (!thread.fixed).then_some(Change::Settled)
}

/// Where the change that `thread` gave the worker stands. `last` is the last
/// delivery, when the work is still as it was then.
fn change<'a>(
    rounds: &[Round],
    last: &LazyCell<Option<&'a Progress>, impl FnOnce() -> Option<&'a Progress>>,
    thread: &Thread,
    is_passed_on: bool,
) -> anyhow::Result<Change> {
    if let Some(change) = asked(thread) {
        return Ok(change);
    }
    let Some(last) = **last else {
        return Ok(Change::Waits);
    };
    let read = rounds.iter().find(|round| round.n == thread.round);
    if let (Some(round), Some(tree)) = (read, &last.tree)
        && is_passed_on
        && last.at > round.at
        && !git::changes(&round.root, &round.snapshot, tree)?.is_empty()
    {
        return Ok(Change::Settled);
    }
    Ok(Change::Claimed)
}

/// Why the review of `run` stops when its worker's turn ends as the work stands: the worker says
/// it fixed something, and changed and delivered nothing. `None` when it doesn't.
pub(crate) fn claimed(space: &Space, run: &str) -> anyhow::Result<Option<String>> {
    let Some(root) = fixes::delivered_at(space, run)? else {
        return Ok(None);
    };
    let worktree = review::worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    let claimed = of(space, &worktree, &rounds)?.claimed;
    Ok((!claimed.is_empty()).then(|| {
        format!(
            "its worker says it fixed {}, and ended its turn with nothing changed or delivered",
            findings::joined(&claimed)
        )
    }))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::unstarted::GRACE_MS;
    use super::super::{Close, Said, of_run, owed_at_start, retry, turn_ended};
    use super::*;
    use crate::ask::ask;
    use crate::comments::{self, Said as Words};
    use crate::decisions::{On, Relay, decide, relay as relay_to};
    use crate::findings::fixture::reply_as_asked;
    use crate::findings::{Proposal, Report, Reviewer, Severity};
    use crate::hc::fake::{FakeHc, reported};
    use crate::record::Action;
    use crate::reviewer::fixture::{name_of, reviewed};
    use crate::submit;
    use crate::threads::fixture::log;

    fn ended(said: &Said) -> Option<Close> {
        said.closed.as_ref().map(|closed| closed.close)
    }

    /// Has each reviewer of the latest round find nothing, and gives how the round ended.
    fn find_nothing(hc: &FakeHc, space: &Space, repo: &TempDir, at: u64) -> Option<Close> {
        for reviewer in [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards] {
            findings::done(space, repo.path(), None, reviewer, None, at).unwrap();
        }
        ended(&turn_ended(hc, space, "sp1", &reviewer_of(repo), None, at))
    }

    /// How the review ends once `heelr run deliver`, begun at 8, gets a clean round of its own,
    /// when `during` ran as the checks did, and how it ends after the next delivery.
    fn ends_after_checks(
        during: impl Fn(&FakeHc, &Space, &TempDir),
    ) -> (usize, [Option<Close>; 2]) {
        let (state, repo, space) = confirmed();
        let checks = r#"{"checks": [["just", "verify"]]}"#;
        fs::write(repo.path().join(".heelr.json"), checks).unwrap();
        let mut hc = with_worker();
        hc.own_address = Some("t3".to_string());
        let clock = Cell::new(8);

        run::deliver(
            &hc,
            state.path(),
            repo.path(),
            None,
            || clock.get(),
            |_, _| {
                during(&hc, &space, &repo);
                clock.set(10);
                Ok(Some(0))
            },
        )
        .unwrap();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 11);
        of_run(&hc, &space, "sp1", "fix-anchors", 11);
        let rounds = rounds_of(&space, &repo).len();
        let first = find_nothing(&hc, &space, &repo, 12);
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver_at(&space, Some(repo.path()), 13);
        of_run(&hc, &space, "sp1", "fix-anchors", 14);

        (rounds, [first, find_nothing(&hc, &space, &repo, 15)])
    }

    #[test]
    fn a_delivery_that_began_before_the_findings_went_gets_a_round_and_is_not_their_fix() {
        let ends = ends_after_checks(|hc, space, repo| {
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        });

        assert_eq!(ends, (2, [None, Some(Close::Ready)]));
    }

    /// Hands F1 back with a watcher that ends at `moment`.
    fn hand_back_ending(hc: &FakeHc, space: &Space, repo: &TempDir, moment: &'static str) {
        hc.ends_at.set(moment);
        let step = || turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        let ended = catch_unwind(AssertUnwindSafe(step));
        hc.ends_at.set("");
        assert!(ended.is_err());
    }

    /// What a watcher that starts does at its first heartbeat, at `at`.
    fn starts_again(hc: &FakeHc, space: &Space, at: u64) -> Said {
        let owed = owed_at_start(space, "fix-anchors").unwrap().unwrap();
        retry(hc, space, "sp1", &owed, at)
    }

    #[test]
    fn findings_sent_as_the_watcher_ended_are_owed_and_go_once() {
        let (_state, repo, space) = confirmed();
        let mut hc = with_worker();
        hand_back_ending(&hc, &space, &repo, "after send");
        hc.terminals.last_mut().unwrap().turn = 2;

        let started = starts_again(&hc, &space, 60_000);
        include_and_find_nothing(&space, &repo, 60_001);
        let clean = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 60_002);

        assert_eq!((ended(&started), ended(&clean)), (None, None));
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn findings_the_watcher_ended_before_typing_stop_the_review_as_not_taken() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        hand_back_ending(&hc, &space, &repo, "before send");

        let waits = starts_again(&hc, &space, 10);
        let stops = starts_again(&hc, &space, 9 + GRACE_MS);

        assert_eq!(waits.closed, None);
        assert_eq!(
            stops.closed,
            closed(
                Close::Stopped,
                "its worker didn't take F1 from round 1: its agent didn't start a turn on the line, which might wait in its prompt"
            )
        );
    }

    #[test]
    fn findings_typed_and_not_taken_stop_the_review_when_the_watcher_ends_before_it_says_so() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        hc.not_started.set(true);
        // The watcher ends the first time it asks the time once its line is typed.
        let clock = || {
            assert!(hc.sent.borrow().is_empty(), "the program ended");
            9
        };
        let step = || turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, clock);
        assert!(catch_unwind(AssertUnwindSafe(step)).is_err());

        let stops = starts_again(&hc, &space, 9 + GRACE_MS);

        assert_eq!(ended(&stops), Some(Close::Stopped));
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    /// What a watcher that starts says, when the last ended as it started the worker again and
    /// `lives` says whether that worker lives.
    fn restarted_as_the_watcher_ended(lives: bool) -> Said {
        let (_state, repo, space) = confirmed();
        let mut hc = watcher();
        hc.templates.push(crate::hc::WORKER_TEMPLATE.to_string());
        hand_back_ending(&hc, &space, &repo, "after start");
        if lives {
            hc.terminals
                .push(crate::fixes::fixture::worker("t99", "fix-anchors"));
        }
        let said = starts_again(&hc, &space, 60_000);
        assert_eq!(hc.launched.borrow().len(), 1);
        said
    }

    #[test]
    fn a_worker_started_again_as_the_watcher_ended_has_the_findings_while_it_lives() {
        let lives = restarted_as_the_watcher_ended(true);
        let gone = restarted_as_the_watcher_ended(false);

        assert_eq!(lives.closed, None);
        assert_eq!(
            gone.closed,
            closed(
                Close::Stopped,
                "its worker didn't take F1 from round 1: the watcher ended as it started the worker again"
            )
        );
    }

    #[test]
    fn findings_whose_record_cannot_be_written_do_not_go_until_it_can() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        let handed = space.handed(&name_of(&repo), 1);
        fs::create_dir(&handed).unwrap();

        let refused = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let sent = hc.sent.borrow().len();
        fs::remove_dir(&handed).unwrap();
        retry(&hc, &space, "sp1", &refused.owed.unwrap(), 10);

        assert_eq!((sent, hc.sent.borrow().len()), (0, 1));
    }

    #[test]
    fn findings_whose_line_failed_leave_no_record_and_go_at_the_next_heartbeat() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        hc.refuse_sends.set(1);

        let failed = turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let name = name_of(&repo);
        let kept = [
            space.handed(&name, 1),
            space.unstarted(&name, 1),
            space.fixes(&name, 1),
        ]
        .map(|path| path.exists());
        retry(&hc, &space, "sp1", &failed.owed.unwrap(), 10);

        assert_eq!(kept, [false; 3]);
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn findings_handed_back_before_heelr_was_updated_are_owed_until_the_next_delivery() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        // One time with no id is when the last delivery before all of them was made.
        fs::write(space.handed(&name_of(&repo), 1), "1").unwrap();

        let ends = ends_by_hand(&hc, &space, &repo);

        assert_eq!(ends, [None, Some(Close::Ready)]);
    }

    fn debt_of(space: &Space, repo: &TempDir) -> Debt {
        of(space, &name_of(repo), &rounds_of(space, repo)).unwrap()
    }

    /// What the worker owes once F1 went at 9 and was marked fixed, `then` ran, F2 of the same
    /// round went at 13, and the worker turned F2 down.
    fn owes_after_a_later_finding(then: impl Fn(&Space, &TempDir)) -> (Debt, Debt) {
        let (_state, repo, space, hc) = handed_back_with_one_not_judged();
        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 10).unwrap();
        then(&space, &repo);
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 12).unwrap();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 13);
        let has_the_second = debt_of(&space, &repo);
        reply_as_asked(&space, repo.path(), "F2", Proposal::Wontfix, "no", 14).unwrap();
        (has_the_second, debt_of(&space, &repo))
    }

    #[test]
    fn a_finding_delivered_before_a_later_one_of_its_round_went_is_not_owed_again() {
        let (has_the_second, after) =
            owes_after_a_later_finding(|space, repo| deliver_a_fix(space, repo, 11));

        assert_eq!(has_the_second.waits, ["F2"]);
        assert_eq!(after, Debt::default());
    }

    #[test]
    fn a_finding_never_delivered_is_still_owed_once_a_later_one_of_its_round_went() {
        let (_, after) = owes_after_a_later_finding(|space, repo| {
            deliver_tree(space, repo, 8);
        });

        assert_eq!(after.claimed, ["F1"]);
    }

    #[test]
    fn a_later_finding_goes_beside_a_record_from_before_heelr_was_updated() {
        let (has_the_second, after) = owes_after_a_later_finding(|space, repo| {
            fs::write(space.handed(&name_of(repo), 1), "1").unwrap();
            deliver_a_fix(space, repo, 11);
        });

        assert_eq!(has_the_second.waits, ["F2"]);
        assert_eq!(after, Debt::default());
    }

    #[test]
    fn a_finding_that_went_is_owed_once_a_later_one_is_shown_in_its_place() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        findings::fixture::record_graver(&space, &repo, 5);
        findings::record(&space, repo.path(), None, on_line(1), 5).unwrap();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        findings::fixture::vote_same(&space, &repo, "F2", "F1", true);
        findings::fixture::vote(&space, repo.path(), "F3", true, "traced it", false, 12).unwrap();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 13);
        reply_as_asked(&space, repo.path(), "F3", Proposal::Wontfix, "no", 14).unwrap();

        // The file names the finding that's shown, and the record names the one that went.
        let shown = fixes::written(&space, &name_of(&repo), 1).unwrap();
        assert_eq!(shown, ["F2", "F3"].map(str::to_string).into());
        assert_eq!(debt_of(&space, &repo).waits, ["F2"]);
        deliver_a_fix(&space, &repo, 15);
        assert_eq!(debt_of(&space, &repo), Debt::default());
    }

    #[test]
    fn a_delivery_that_began_while_the_step_ran_is_not_the_fix_of_what_it_then_sent() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        deliver_at(&space, Some(repo.path()), 10);
        // The step starts at 9, and it's 11 once it's about to type its line.
        let going = space.unstarted(&name_of(&repo), 1);
        let clock = || if going.exists() { 11 } else { 9 };

        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, clock);

        assert_eq!(hc.sent.borrow().len(), 1);
        assert!(debt_of(&space, &repo).is_owed());
    }

    fn passed_on(action: Action) -> Relay {
        Relay {
            action,
            words: "y".to_string(),
            passed_on: true,
        }
    }

    /// What the worker owes once `gives` gave it F1, after a delivery of other work at 5, when it
    /// then marks F1 fixed and changes nothing.
    fn claimed_after_other_work(gives: impl Fn(&FakeHc, &Space, &TempDir)) -> Debt {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        fs::write(repo.path().join("other.txt"), "other\n").unwrap();
        deliver_tree(&space, &repo, 5);
        gives(&hc, &space, &repo);
        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 12).unwrap();
        debt_of(&space, &repo)
    }

    #[test]
    fn a_delivery_from_before_heelr_sent_a_change_is_not_its_fix_whatever_it_changed() {
        let handed = claimed_after_other_work(|hc, space, repo| {
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
        });
        let sent = claimed_after_other_work(|hc, space, repo| {
            relay_to(space, repo.path(), "F1", &passed_on(Action::Fix), 9).unwrap();
            decide(
                space,
                repo.path(),
                "F1",
                Some((Action::Fix, None, None)),
                11,
            )
            .unwrap();
            submit::fixture::send(hc, space, repo.path(), 11).unwrap();
        });

        let both = claimed_after_other_work(|hc, space, repo| {
            turn_ended(hc, space, "sp1", &verifier_of(repo), None, 9);
            relay_to(space, repo.path(), "F1", &passed_on(Action::Fix), 11).unwrap();
        });

        assert_eq!([handed, sent, both].map(|debt| debt.claimed), [["F1"]; 3]);
    }

    #[test]
    fn a_passed_on_fix_is_claimed_in_a_round_no_delivery_came_after() {
        let (_state, repo, space) = reviewed();
        deliver_tree(&space, &repo, 1);
        // The round differs from the delivery by the file the engineer included.
        include_and_find_nothing(&space, &repo, 2);
        findings::record(&space, repo.path(), None, on_line(1), 3).unwrap();
        relay_to(&space, repo.path(), "F1", &passed_on(Action::Fix), 5).unwrap();
        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 6).unwrap();

        assert_eq!(debt_of(&space, &repo).claimed, ["F1"]);
    }

    #[test]
    fn a_heartbeat_ends_the_review_once_the_worker_turns_its_change_down() {
        let ends = [true, false].map(|handed| {
            let (_state, repo, space) = confirmed();
            let hc = with_worker();
            if handed {
                turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
                include_and_find_nothing(&space, &repo, 11);
            } else {
                relay_to(&space, repo.path(), "F1", &passed_on(Action::Fix), 9).unwrap();
            }
            let waits = turn_ended(&hc, &space, "sp1", &reviewer_of(&repo), None, 12);
            reply_as_asked(&space, repo.path(), "F1", Proposal::Wontfix, "no", 13).unwrap();
            let said = waits.owed.map(|owed| retry(&hc, &space, "sp1", &owed, 14));
            said.and_then(|said| ended(&said))
        });

        assert_eq!(ends, [Some(Close::Ready); 2]);
    }

    #[test]
    fn claimed_is_nothing_for_a_run_whose_worktree_another_run_was_delivered_in_since() {
        let (_state, repo, space) = confirmed();
        deliver_tree(&space, &repo, 1);
        deliver_as("other-work", &space, &repo, 1);
        let mut hc = with_worker();
        hc.terminals
            .push(crate::fixes::fixture::worker("t4", "other-work"));
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 10).unwrap();

        let claims = ["other-work", "fix-anchors"].map(|run| claimed(&space, run).unwrap());

        assert_eq!(claims.map(|why| why.is_some()), [true, false]);
    }

    /// How each of two deliveries that change nothing ends the review of F1, which the worker
    /// answered with `proposes`, when a clean round that included a file opened before them.
    fn ends_unchanged(proposes: Proposal, run: &str) -> [Option<Close>; 2] {
        let (_state, repo, space, hc) = answered(proposes);
        deliver_tree(&space, &repo, 1);
        include_and_find_nothing(&space, &repo, 11);
        [13, 14].map(|at| {
            deliver_as(run, &space, &repo, at);
            ended(&of_run(&hc, &space, "sp1", run, at))
        })
    }

    #[test]
    fn a_delivery_that_changes_nothing_stops_the_review_while_a_change_is_owed() {
        let owed = ends_unchanged(Proposal::Fixed, "fix-anchors");
        let turned_down = ends_unchanged(Proposal::Wontfix, "fix-anchors");
        let of_another_run = ends_unchanged(Proposal::Fixed, "other-work");

        assert_eq!(owed, [Some(Close::Stopped); 2]);
        assert_eq!(turned_down, [Some(Close::Ready); 2]);
        assert_eq!(of_another_run, [Some(Close::Ready); 2]);
    }

    #[test]
    fn a_delivery_that_changes_nothing_is_ready_once_the_worker_was_told_to_leave_its_findings() {
        let (_state, repo, space, hc) = answered(Proposal::Fixed);
        relay_to(&space, repo.path(), "F1", &passed_on(Action::Leave), 10).unwrap();
        deliver_tree(&space, &repo, 11);

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 12);

        let why = "round 1 has nothing left for its worker to fix";
        assert_eq!(said.closed, closed(Close::Ready, why));
    }

    #[test]
    fn a_delivery_that_changes_nothing_waits_for_a_change_given_after_it_began() {
        let (_state, repo, space) = confirmed();
        deliver_tree(&space, &repo, 6);
        relay_to(&space, repo.path(), "F1", &passed_on(Action::Fix), 8).unwrap();

        let said = of_run(&with_worker(), &space, "sp1", "fix-anchors", 12);

        assert_eq!(said.closed, None);
    }

    /// Comments on the work of `fix-anchors`, whose round 1 found nothing.
    fn commented() -> (TempDir, TempDir, Space, FakeHc) {
        let (state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 2).unwrap();
        comments::add(&space, repo.path(), words(), 5).unwrap();
        (state, repo, space, with_worker())
    }

    fn words() -> Words {
        Words {
            file: Some("work.txt".to_string()),
            line: Some(2),
            body: "name this".to_string(),
            ..Words::default()
        }
    }

    /// How a clean round opened by hand ends the review, and how the next delivery then does.
    fn ends_by_hand(hc: &FakeHc, space: &Space, repo: &TempDir) -> [Option<Close>; 2] {
        include_and_find_nothing(space, repo, 11);
        let clean = turn_ended(hc, space, "sp1", &reviewer_of(repo), None, 12);
        deliver_at(space, Some(repo.path()), 13);
        [clean, of_run(hc, space, "sp1", "fix-anchors", 14)].map(|said| ended(&said))
    }

    #[test]
    fn a_clean_round_waits_for_a_change_a_sent_comment_asks_for() {
        let (_state, repo, space, hc) = commented();
        submit::fixture::send(&hc, &space, repo.path(), 6).unwrap();

        let ends = ends_by_hand(&hc, &space, &repo);

        assert_eq!(ends, [None, Some(Close::Ready)]);
    }

    #[test]
    fn a_clean_round_waits_for_a_change_an_older_submission_asks_for() {
        let up = r#"{"record":"mark","on":"F1","at":8,"mark":"up"}"#;
        let ends = [r#""marks":["F1"]"#, r#""agreed":["F1"]"#].map(|asks| {
            let (_state, repo, space) = reviewed();
            deliver(&space, Some(repo.path()));
            let note = Report {
                severity: Severity::Note,
                ..on_line(1)
            };
            findings::record(&space, repo.path(), None, note, 2).unwrap();
            findings::done(&space, repo.path(), None, Reviewer::Standards, None, 2).unwrap();
            reply_as_asked(&space, repo.path(), "F1", Proposal::WillChange, "x", 7).unwrap();
            let sent = format!(
                r#"{{"record":"submission","id":"S1","round":1,"at":9,"verdict":"request-changes","comments":[],{asks}}}"#
            );
            log(&space, &repo, &[up, &sent]);
            ends_by_hand(&with_worker(), &space, &repo)
        });

        assert_eq!(ends, [const { [None, Some(Close::Ready)] }; 2]);
    }

    #[test]
    fn a_clean_round_waits_for_no_question() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let hc = with_worker();
        ask(&hc, &space, "sp1", repo.path(), None::<On>, words(), 5).unwrap();

        let ends = ends_by_hand(&hc, &space, &repo);

        assert_eq!(ends[0], Some(Close::Ready));
    }

    /// The review of a comment whose submission, made at 6, went to a blocked worker at 9, after
    /// the worker did what `meanwhile` does.
    fn held(meanwhile: impl Fn(&Space, &TempDir)) -> Debt {
        let (_state, repo, space, mut hc) = commented();
        deliver_tree(&space, &repo, 5);
        hc.terminals.last_mut().unwrap().status = Some(reported("blocked"));
        submit::fixture::send(&hc, &space, repo.path(), 6).unwrap();
        meanwhile(&space, &repo);
        hc.terminals.last_mut().unwrap().status = Some(reported("working"));
        crate::waiting::deliver(&hc, &space, "sp1", 9).unwrap();
        debt_of(&space, &repo)
    }

    #[test]
    fn a_submission_held_for_a_blocked_worker_is_owed_from_when_it_went() {
        let debt = held(|space, repo| deliver_tree(space, repo, 7));

        assert_eq!(debt.waits, ["C1"]);
    }

    #[test]
    fn an_answer_made_while_a_submission_waited_does_not_answer_it() {
        let owes = [Proposal::Fixed, Proposal::Wontfix].map(|proposes| {
            held(|space, repo| {
                reply_as_asked(space, repo.path(), "C1", proposes, "x", 7).unwrap();
            })
            .waits
        });

        assert_eq!(owes, [["C1"]; 2]);
    }
}
