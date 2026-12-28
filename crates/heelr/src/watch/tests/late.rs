//! A finding confirmed after an approval, from the watcher's news to the inbox. It stays until
//! a delivery, a verdict, or the run's end settles it, and the end of its own round doesn't.

use tempfile::TempDir;

use super::*;
use crate::findings::{self, Reviewer, Severity};
use crate::fixes::fixture::{deliver, with_worker, worker};
use crate::hc::{REVIEW_LABEL, ROUND_LABEL};
use crate::inbox::{Why, inbox};
use crate::reviewer::fixture::name_of;
use crate::submit::fixture::approve;
use crate::threads::fixture::found;

/// What happens in the space just before the watcher handles an event.
type Step<'a> = (Event, &'a dyn Fn());

/// What the verifiers say in a space of the review of a repository.
type Verdicts<'a> = &'a dyn Fn(&Space, &TempDir);

/// A space where the engineer approved round 1 of the run `fix-anchors` at 4, while nobody
/// had judged its one finding, which is for the engineer and not its worker.
fn approved_not_judged() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = found(Severity::Consider);
    crate::state::write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
    let ready = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&ready).unwrap();
    approve(&with_worker(), &space, repo.path(), 4).unwrap();
    (state, repo, space)
}

/// A verifier of round 1 of the review of `repo`, which works in `address`.
fn verifier(repo: &TempDir, address: &str) -> Detail {
    let labels = [
        (SPACE_LABEL, "sp1"),
        (ROLE_LABEL, "verifier"),
        (REVIEW_LABEL, &name_of(repo)),
        (ROUND_LABEL, "1"),
    ];
    terminal(address, &labels, Some("working"), 0)
}

/// Runs a watcher over `steps`, one event at each time from `from`, while `live` lives.
fn follow(state: &TempDir, live: Vec<Detail>, from: u64, steps: &[Step<'_>]) {
    let hc = FakeHc {
        events: steps.iter().map(|(event, _)| event.clone()).collect(),
        terminals: live,
        forgets_killed: true,
        templates: vec![
            crate::hc::REVIEWER_TEMPLATE.to_string(),
            crate::hc::VERIFIER_TEMPLATE.to_string(),
        ],
        ..FakeHc::default()
    };
    // The clock is read once at the start, and then as each event is handled.
    let asked = std::cell::Cell::new(0);
    let now = || {
        let n: usize = asked.replace(asked.get() + 1);
        if let Some((_, before)) = n.checked_sub(1).and_then(|n| steps.get(n)) {
            before();
        }
        from + n as u64
    };

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        now,
        &mut Vec::new(),
        false,
        |_| false,
    );
}

fn vote(space: &Space, repo: &TempDir, at: u64) {
    findings::fixture::vote(space, repo.path(), "F1", true, "traced it", false, at).unwrap();
}

fn kinds(space: &Space) -> Vec<Kind> {
    let read = space.news().read::<News>().unwrap();
    read.records.iter().map(|news| news.kind).collect()
}

/// Why the inbox lists `fix-anchors` while its worker sits idle, and what it says.
fn listed(state: &TempDir) -> Vec<(Why, String)> {
    let hc = FakeHc {
        terminals: vec![drover("t1"), worker("t3", "fix-anchors")],
        ..FakeHc::default()
    };
    let items = inbox(&hc, state.path(), Some("sp1"), 90).unwrap().items;
    items
        .into_iter()
        .filter(|item| item.run.is_some())
        .map(|item| (item.why, item.detail.unwrap_or_default()))
        .collect()
}

fn says_late(listed: &[(Why, String)]) -> bool {
    matches!(listed, [(Why::NeedsYou, detail)] if detail.starts_with("F1 was confirmed after"))
}

const NOTHING: &dyn Fn() = &|| {};

#[test]
fn a_late_finding_stays_when_the_one_verifier_that_confirmed_it_ends_its_round() {
    let (state, repo, space) = approved_not_judged();
    let live = || {
        vec![
            drover("t1"),
            worker("t3", "fix-anchors"),
            verifier(&repo, "t6"),
        ]
    };
    let voted = || vote(&space, &repo, 11);

    // A watcher that starts while the verifier still works finds what it confirmed.
    follow(
        &state,
        live(),
        10,
        &[
            (Event::Snapshot(live()), NOTHING),
            (Event::Heartbeat, &voted),
        ],
    );
    follow(
        &state,
        live(),
        20,
        &[
            (Event::Snapshot(live()), NOTHING),
            (status("t6", "done"), NOTHING),
            (Event::Heartbeat, NOTHING),
        ],
    );

    assert_eq!(
        kinds(&space),
        [Kind::Ready, Kind::Approved, Kind::ConfirmedLate]
    );
    let listed = listed(&state);
    assert!(says_late(&listed), "{listed:?}");
}

#[test]
fn a_late_finding_stays_when_the_last_of_several_verifiers_ends_its_round() {
    let (state, repo, space) = approved_not_judged();
    let live = vec![
        drover("t1"),
        worker("t3", "fix-anchors"),
        verifier(&repo, "t6"),
        verifier(&repo, "t7"),
        verifier(&repo, "t8"),
    ];
    let voted = || vote(&space, &repo, 11);

    follow(
        &state,
        live.clone(),
        10,
        &[
            (Event::Snapshot(live), NOTHING),
            (status("t6", "done"), &voted),
            (status("t7", "done"), NOTHING),
            (status("t8", "done"), NOTHING),
        ],
    );

    assert_eq!(
        kinds(&space),
        [Kind::Ready, Kind::Approved, Kind::ConfirmedLate]
    );
    let listed = listed(&state);
    assert!(says_late(&listed), "{listed:?}");
}

/// [`approved_not_judged`] at 10, once F1 was confirmed and the news said so.
fn confirmed_late() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = approved_not_judged();
    vote(&space, &repo, 5);
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];
    follow(
        &state,
        live.clone(),
        10,
        &[(Event::Snapshot(live), NOTHING)],
    );
    (state, repo, space)
}

/// The worker fixes F1 and delivers at `at`, and round 2 reads the fix and finds nothing.
fn fix_and_deliver(space: &Space, repo: &TempDir, at: u64) {
    std::fs::write(repo.path().join("more.txt"), "the fix\n").unwrap();
    deliver(space, "fix-anchors", repo.path(), at);
    crate::review::start(space, "sp1", repo.path(), None, at).unwrap();
    findings::done(space, repo.path(), None, Reviewer::Standards, None, at).unwrap();
}

fn says_ready(listed: &[(Why, String)]) -> bool {
    matches!(listed, [(Why::Ready, detail)] if detail.starts_with("round 2 found nothing to fix"))
}

#[test]
fn a_late_finding_is_settled_when_its_fix_is_delivered_and_the_next_round_ends() {
    let (state, repo, space) = confirmed_late();
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];
    let fixed = || fix_and_deliver(&space, &repo, 23);

    follow(
        &state,
        live.clone(),
        20,
        &[
            (Event::Snapshot(live), NOTHING),
            (status("t3", "working"), NOTHING),
            (
                relabelled("t3", "fix-anchors", &[(PROGRESS_LABEL, "23")]),
                &fixed,
            ),
            (status("t3", "done"), NOTHING),
        ],
    );

    assert_eq!(
        kinds(&space)[3..],
        [Kind::WorkingAgain, Kind::Reviewing, Kind::Ready]
    );
    let listed = listed(&state);
    assert!(says_ready(&listed), "{listed:?}");
}

#[test]
fn a_late_finding_is_settled_when_its_fix_was_delivered_while_no_watcher_ran() {
    let ended = [true, false].map(|live| {
        let (state, repo, space) = confirmed_late();
        fix_and_deliver(&space, &repo, 15);
        let mut terminals = vec![drover("t1")];
        terminals.extend(live.then(|| worker("t3", "fix-anchors")));

        follow(
            &state,
            terminals.clone(),
            20,
            &[
                (Event::Snapshot(terminals), NOTHING),
                (Event::Heartbeat, NOTHING),
            ],
        );

        (kinds(&space)[3..].to_vec(), listed(&state))
    });

    for (kinds, listed) in ended {
        assert_eq!(kinds, [Kind::Reviewing, Kind::Ready]);
        assert!(says_ready(&listed), "{listed:?}");
    }
}

#[test]
fn a_late_finding_is_settled_when_the_watcher_restarts_between_its_fix_and_the_rounds_end() {
    let (state, repo, space) = confirmed_late();
    fix_and_deliver(&space, &repo, 15);
    let starts = News {
        at: 16,
        address: "t3".to_string(),
        ..news(Kind::Reviewing, None)
    };
    space.news().append(&starts).unwrap();
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];

    follow(
        &state,
        live.clone(),
        20,
        &[
            (Event::Snapshot(live), NOTHING),
            (Event::Heartbeat, NOTHING),
        ],
    );

    assert_eq!(kinds(&space)[4..], [Kind::Ready]);
    let listed = listed(&state);
    assert!(says_ready(&listed), "{listed:?}");
}

#[test]
fn a_late_finding_is_settled_when_the_fix_the_engineer_sent_was_delivered_while_no_watcher_ran() {
    let (state, repo, space) = confirmed_late();
    let sent = News {
        at: 13,
        address: "t3".to_string(),
        ..news(Kind::WorkSent, Some("the engineer sent F1"))
    };
    space.news().append(&sent).unwrap();
    crate::reach::reached(
        &space,
        "fix-anchors",
        &crate::reach::Reach {
            address: "t3".to_string(),
            turn: 0,
        },
    )
    .unwrap();
    fix_and_deliver(&space, &repo, 15);
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];

    follow(
        &state,
        live.clone(),
        20,
        &[
            (Event::Snapshot(live), NOTHING),
            (Event::Heartbeat, NOTHING),
        ],
    );

    assert_eq!(kinds(&space)[4..], [Kind::Reviewing, Kind::Ready]);
    let listed = listed(&state);
    assert!(says_ready(&listed), "{listed:?}");
}

/// A review of `fix-anchors` whose verifier has F1 and F2 of round 1 to judge.
fn two_to_judge() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = found(Severity::Must);
    let mut other = crate::reviewer::fixture::a_finding();
    other.line = 1;
    findings::record(&space, repo.path(), None, other, 3).unwrap();
    crate::state::write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
    space.news().append(&news(Kind::Reviewing, None)).unwrap();
    (state, repo, space)
}

/// Runs a watcher from 10 in which the verifier of round 1 ends, once `judged` happens.
fn end_verifier(state: &TempDir, repo: &TempDir, judged: &dyn Fn()) {
    let worker = worker("t3", "fix-anchors");
    let live = vec![drover("t1"), worker, verifier(repo, "t6")];
    let starts = (Event::Snapshot(live.clone()), NOTHING);
    follow(state, live, 10, &[starts, (status("t6", "done"), judged)]);
}

#[test]
fn what_a_verifier_cant_tell_beside_findings_that_go_back_is_news_once_across_a_restart() {
    let (state, repo, space) = two_to_judge();
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];
    let judged = || {
        vote(&space, &repo, 11);
        findings::fixture::cant_tell(&space, repo.path(), "F2", "ask", 11);
    };

    end_verifier(&state, &repo, &judged);
    let told = space.news().read::<News>().unwrap().records;
    let beats = [Event::Snapshot(live.clone()), Event::Heartbeat].map(|it| (it, NOTHING));
    follow(&state, live, 40, &beats);

    let name = name_of(&repo);
    let went = std::fs::read_to_string(space.fixes(&name, 1)).unwrap();
    assert!(went.contains("### F1: ") && !went.contains("### F2: "));
    let says = format!(
        "1 finding waits for the engineer in the review of {name}, because a verifier couldn't tell: F2"
    );
    assert_eq!(told.last().unwrap().detail, Some(says));
    assert_eq!(kinds(&space), [Kind::Reviewing, Kind::Unsettled]);
    let tracker = Tracker::new(&told);
    assert_eq!(tracker.reviewing_runs(), ["fix-anchors"]);
    assert_eq!(listed(&state), []);
    let again = [(&*name, 3), ("other", 3), (&*name, 50)].map(|(review, since)| {
        let waiting = crate::reviewing::Unsettled {
            run: "fix-anchors".to_string(),
            worktree: review.to_string(),
            findings: vec![("F2".to_string(), since)],
        };
        tracker.unsettled(waiting, &told, 60).is_some()
    });
    assert_eq!(again, [false, true, true], "each review has its own F2");
}

#[test]
fn what_a_verifier_cant_tell_is_news_once_when_the_worker_delivered_again_before_it_ended() {
    let (state, repo, space) = two_to_judge();
    let live = vec![drover("t1"), worker("t3", "fix-anchors")];
    let judged = || {
        fix_and_deliver(&space, &repo, 11);
        vote(&space, &repo, 12);
        findings::fixture::cant_tell(&space, repo.path(), "F2", "ask", 12);
    };

    end_verifier(&state, &repo, &judged);
    let beats = [Event::Snapshot(live.clone()), Event::Heartbeat].map(|it| (it, NOTHING));
    follow(&state, live, 40, &beats);

    let went = std::fs::read_to_string(space.fixes(&name_of(&repo), 1)).unwrap();
    assert!(went.contains("### F1: ") && !went.contains("### F2: "));
    let told = space.news().read::<News>().unwrap().records;
    let of_f2 = |told: &&News| told.kind == Kind::Unsettled;
    let details: Vec<_> = told.iter().filter(of_f2).map(|it| &it.detail).collect();
    assert!(
        matches!(details[..], [Some(detail)] if detail.ends_with("couldn't tell: F2")),
        "{told:?}"
    );
}

#[test]
fn what_a_verifier_cant_tell_is_no_news_of_its_own_in_a_round_that_sends_nothing_back() {
    let unsure = |space: &Space, repo: &TempDir, id| {
        findings::fixture::cant_tell(space, repo.path(), id, "ask", 11);
    };
    let nothing_to_fix = |space: &Space, repo: &TempDir| {
        unsure(space, repo, "F1");
        unsure(space, repo, "F2");
    };
    let one_too_many = |space: &Space, repo: &TempDir| {
        let one = r#"{"review": {"rounds": 1}}"#;
        std::fs::write(space.dir().join("settings.json"), one).unwrap();
        vote(space, repo, 11);
        unsure(space, repo, "F2");
    };
    let only_a_later_one_does = |space: &Space, repo: &TempDir| {
        nothing_to_fix(space, repo);
        fix_and_deliver(space, repo, 11);
        let mut later = crate::reviewer::fixture::a_finding();
        (later.file, later.line) = ("more.txt".to_string(), 1);
        findings::record(space, repo.path(), None, later, 11).unwrap();
        findings::fixture::vote(space, repo.path(), "F3", true, "ran it", false, 11).unwrap();
    };
    let stopped = vec![Kind::Reviewing, Kind::Setting, Kind::ReviewStopped];
    let cases: [(Verdicts<'_>, _); 3] = [
        (&nothing_to_fix, (vec![Kind::Reviewing, Kind::Ready], None)),
        (&one_too_many, (stopped, Some(1))),
        (&only_a_later_one_does, (vec![Kind::Reviewing], Some(2))),
    ];

    for (judged, ends) in cases {
        let (state, repo, space) = two_to_judge();

        end_verifier(&state, &repo, &|| judged(&space, &repo));

        let written = (1..3).find(|n| space.fixes(&name_of(&repo), *n).exists());
        assert_eq!((kinds(&space), written), ends);
    }
}
