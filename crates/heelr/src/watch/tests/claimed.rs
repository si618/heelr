//! The end of a turn in which a worker says it fixed what its review handed back.

use tempfile::TempDir;

use super::*;
use crate::findings::{self, Proposal, Reviewer};
use crate::fixes::fixture::with_worker;
use crate::reviewer::fixture::{a_finding, name_of, reviewed};
use crate::reviewing::{Ended, ReviewRole, turn_ended};

const STOPPED: &str =
    "its worker says it fixed F1, and ended its turn with nothing changed or delivered";

/// A run whose delivery at 1 got round 1, which handed F1 back to its worker at 5.
fn handed_back() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    let delivery = Progress {
        run: "fix-anchors".to_string(),
        at: 1,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(repo.path().to_path_buf()),
        tree: crate::run::work_tree(&space, repo.path()),
        began: Some(1),
    };
    space.progress().append(&delivery).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    let brief = space.verifier_brief(&name_of(&repo), 1);
    crate::state::write_whole(&brief, "brief").unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
    space
        .news()
        .append(&News {
            at: 4,
            ..news(Kind::Reviewing, None)
        })
        .unwrap();
    let verifier = Ended {
        role: ReviewRole::Verifier,
        address: "t6".to_string(),
        worktree: name_of(&repo),
        round: None,
    };
    turn_ended(&with_worker(), &space, "sp1", &verifier, None, 5);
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
    findings::reply(space, repo.path(), "F1", proposes, "done", 6).unwrap();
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
        run: "fix-anchors".to_string(),
        at: 7,
        text: "Fixed F1".to_string(),
        done: Some(90),
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        began: None,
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
    let mut delivery = space
        .progress()
        .read::<Progress>()
        .unwrap()
        .records
        .remove(0);
    delivery.at = 7;
    space.progress().append(&delivery).unwrap();

    let events = vec![
        listed("working", 1),
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "7")]),
        status("t2", "done"),
    ];
    let made = makes(&state, &space, events);

    assert!(made.contains(&(Kind::Reviewing, None)), "{made:?}");
}
