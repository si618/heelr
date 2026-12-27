//! The end of a turn in which a worker says it fixed what its review handed back, or leaves a fix
//! the drover gave it undone.

use tempfile::TempDir;

use super::*;
use crate::decisions::{Relay, relay};
use crate::findings::fixture::reply_as_asked;
use crate::findings::{Proposal, Severity};
use crate::fixes::fixture::with_worker;
use crate::inbox::Why;
use crate::record::Action;
use crate::reviewer::fixture::name_of;
use crate::reviewing::fixture::{confirmed, deliver_tree, progress_at, verifier_of};
use crate::reviewing::turn_ended;
use crate::threads::fixture::found;

const STOPPED: &str =
    "its worker says it fixed F1, and ended its turn with nothing changed or delivered";

/// A run whose delivery at 1 got round 1, which handed F1 back to its worker at 5.
fn handed_back() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = confirmed();
    deliver_tree(&space, &repo, 1);
    let reviewing = News {
        at: 4,
        ..news(Kind::Reviewing, None)
    };
    space.news().append(&reviewing).unwrap();
    turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 5);
    assert!(space.fixes(&name_of(&repo), 1).exists());
    (state, repo, space)
}

/// What a watcher makes of `events`, after the news that the review started.
fn makes(state: &TempDir, space: &Space, events: Vec<Event>) -> Vec<(Kind, Option<String>)> {
    let hc = FakeHc {
        events,
        ..FakeHc::default()
    };
    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || 9,
        &mut Vec::new(),
        false,
        |_| false,
    );
    let records = space.news().read::<News>().unwrap().records;
    let since = records.into_iter().skip(1);
    since.map(|news| (news.kind, news.detail)).collect()
}

fn listed(state: &str, turn: u64) -> Event {
    Event::Snapshot(vec![worker("t2", "fix-anchors", Some(state), turn)])
}

fn answer(space: &Space, repo: &TempDir, proposes: Proposal) {
    reply_as_asked(space, repo.path(), "F1", proposes, "done", 6).unwrap();
}

fn stopped() -> Vec<(Kind, Option<String>)> {
    vec![(Kind::ReviewStopped, Some(STOPPED.to_string()))]
}

#[test]
fn a_turn_that_only_marks_a_finding_fixed_stops_the_review_once_and_says_why() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);

    let events = vec![
        listed("working", 1),
        status("t2", "done"),
        status("t2", "idle"),
        status("t2", "working"),
        status("t2", "done"),
    ];
    let made = makes(&state, &space, events);
    let shown = crate::review::show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(made, stopped());
    let after = "since round 1: no change, and the worker says it fixed F1";
    assert!(shown.to_text().contains(after), "{}", shown.to_text());
}

#[test]
fn a_status_in_the_turn_changes_nothing_about_why_the_review_stops() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);
    let status_at_7 = Progress {
        ready: false,
        ..progress_at(repo.path(), 7)
    };
    space.progress().append(&status_at_7).unwrap();

    let events = vec![
        listed("working", 1),
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "7")]),
        status("t2", "done"),
    ];

    assert_eq!(makes(&state, &space, events), stopped());
}

#[test]
fn a_watcher_that_starts_after_the_turn_stops_the_review() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);

    let made = makes(&state, &space, vec![listed("done", 2)]);

    assert_eq!(made, stopped());
}

#[test]
fn a_turn_that_changed_the_work_and_did_not_deliver_says_so() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);
    std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();

    let events = vec![listed("working", 1), status("t2", "done")];
    let made = makes(&state, &space, events);

    let changed = Some("its work changed since it was delivered".to_string());
    assert_eq!(made.last(), Some(&(Kind::TurnEnded, changed)));
}

#[test]
fn a_turn_that_marks_nothing_fixed_makes_no_news() {
    let quiet = [None, Some(Proposal::Wontfix)].map(|proposes| {
        let (state, repo, space) = handed_back();
        if let Some(proposes) = proposes {
            answer(&space, &repo, proposes);
        }
        let events = vec![listed("working", 1), status("t2", "done")];
        makes(&state, &space, events)
    });

    assert_eq!(quiet, [const { Vec::new() }; 2]);
}

#[test]
fn a_turn_after_an_approval_does_not_stop_the_review() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);
    space.news().append(&news(Kind::Approved, None)).unwrap();

    let events = vec![listed("working", 1), status("t2", "done")];
    let made = makes(&state, &space, events);

    assert_eq!(made, [(Kind::Approved, None)]);
}

#[test]
fn a_delivery_that_began_before_the_findings_went_starts_its_review_first() {
    let (state, repo, space) = handed_back();
    answer(&space, &repo, Proposal::Fixed);
    deliver_tree(&space, &repo, 7);

    let events = vec![
        listed("working", 1),
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "7")]),
        status("t2", "done"),
    ];
    let made = makes(&state, &space, events);

    assert!(made.contains(&(Kind::Reviewing, None)), "{made:?}");
}

const CHANGED: &str = "its work changed since it was delivered";
const LEFT: &str = "the worker ended its turn with F1 not fixed";

/// A run that round 1 left ready, with F1 the engineer's to decide. When it's `relayed`, the
/// drover then passed `Fix it` on to the worker, at 5.
fn ready(relayed: bool) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = found(Severity::Consider);
    deliver_tree(&space, &repo, 1);
    for kind in [Kind::Reviewing, Kind::Ready] {
        space.news().append(&news(kind, None)).unwrap();
    }
    if relayed {
        let fix = Relay {
            action: Action::Fix,
            words: "fix it".to_string(),
            passed_on: true,
        };
        relay(&space, repo.path(), "F1", &fix, 5).unwrap();
    }
    (state, repo, space)
}

/// A turn a watcher starts in when the worker `starts` as working, or else one it missed.
fn turn(starts: &str) -> Vec<Event> {
    vec![
        listed(starts, 2),
        status("t2", "done"),
        status("t2", "idle"),
    ]
}

/// What the inbox in `heelr status` says of the run at `at`, and the news it has for the run,
/// while its worker reports `status`, or has no terminal.
fn stands(state: &TempDir, status: Option<&str>, at: u64) -> (Option<(Why, String)>, Option<Kind>) {
    let worker = status.map(|status| worker("t2", "fix-anchors", Some(status), 1));
    let hc = FakeHc {
        terminals: std::iter::once(drover("t1")).chain(worker).collect(),
        ..FakeHc::default()
    };
    let report = crate::status::report(&hc, state.path(), Some("sp1"), 1, at).unwrap();
    let item = report.inbox.into_iter().find(|item| item.run.is_some());
    let news = report.terminals.into_iter().find_map(|it| it.review_news);
    (
        item.map(|item| (item.why, item.detail.unwrap_or_default())),
        news.map(|told| told.news.kind),
    )
}

#[test]
fn a_relayed_fix_left_undone_is_news_once_across_a_restart_and_then_the_run_is_ready_again() {
    let left = (Kind::TurnEnded, Some(LEFT.to_string()));
    // The second watcher starts after the turn that settles the fix.
    for settles in ["working", "idle"] {
        let (state, repo, space) = ready(true);
        makes(&state, &space, vec![listed("working", 1)]);
        let missed = makes(&state, &space, turn("done"));
        assert_eq!(makes(&state, &space, turn("done")), missed);
        let again = makes(&state, &space, turn("working"));
        answer(&space, &repo, Proposal::Wontfix);
        let settled = makes(&state, &space, turn(settles));

        assert_eq!(missed, [(Kind::Ready, None), left.clone()]);
        // The turn before might have ended before the worker took the fix up.
        assert_eq!(again[2..], [(Kind::WorkingAgain, None), left.clone()]);
        assert_eq!((settled[4].0, settled.len()), (Kind::Ready, 5));
    }
}

#[test]
fn a_turn_on_a_ready_run_is_news_only_when_it_leaves_a_fix_undone_or_changes_the_work() {
    let [none, sent] = [Kind::Ready, Kind::WorkSent].map(|kind| news(kind, None));
    let other = news(Kind::TurnEnded, Some(&LEFT.replace("F1", "F2")));
    let cases = [
        (&none, "", "working", (Kind::TurnEnded, Some(LEFT))),
        (&sent, "", "working", (Kind::TurnEnded, Some(LEFT))),
        (&none, "asked", "working", (Kind::Ready, None)),
        (&none, "declined", "working", (Kind::Ready, None)),
        (&other, "", "done", (Kind::TurnEnded, Some(LEFT))),
        (&other, "changed", "done", (Kind::TurnEnded, Some(CHANGED))),
    ];
    for (last, then, starts, (kind, says)) in cases {
        let (state, repo, space) = ready(!["asked", "changed"].contains(&then));
        space.news().append(last).unwrap();
        match then {
            "declined" => answer(&space, &repo, Proposal::Wontfix),
            "changed" => std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap(),
            _ => {}
        }

        let made = makes(&state, &space, turn(starts));

        assert_eq!(made.last(), Some(&(kind, says.map(str::to_string))));
        assert_eq!(made.len() > 2, kind == Kind::TurnEnded);
    }
}

#[test]
fn a_run_is_not_called_ready_from_when_its_worker_is_given_a_fix() {
    let (state, _repo, _space) = ready(true);
    let says = |why, line: &str| (Some((why, line.to_string())), None);

    for status in ["working", "done"] {
        assert_eq!(stands(&state, Some(status), 9), (None, None));
    }
    let ended = stands(&state, Some("done"), 90_000);
    assert_eq!(ended, says(Why::TurnEnded, LEFT));
    let stopped = "the worker stopped with F1 not fixed";
    assert_eq!(stands(&state, None, 90_000), says(Why::NeedsYou, stopped));
}
