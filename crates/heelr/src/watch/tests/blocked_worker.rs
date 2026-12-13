//! A submission that waited for a blocked worker, which the watcher sends later.

use super::*;

/// What a watcher writes and sends when it follows `events` in a space where S1 waits
/// for the worker of `fix-anchors`, and `hc` lists the terminals of `hc`.
fn after_waiting(mut hc: FakeHc, events: Vec<Event>) -> (String, Vec<(String, String)>) {
    let (state, _repo, space) = crate::waiting::fixture::kept();
    // S1 asks for changes, which is news of its own that `verdicts` tests.
    for decided in verdicts::untold(&space).unwrap() {
        verdicts::told(&space, &decided, 4, false).unwrap();
    }
    hc.events = events;
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    (String::from_utf8(out).unwrap(), hc.sent.take())
}

const SENT_WAITING: &str =
    "sent submission S1, which waited while run `fix-anchors` was blocked, to terminal t3\n";

#[test]
fn watch_sends_a_submission_that_waited_when_its_worker_reports_again() {
    let hc = crate::fixes::fixture::with_worker();

    let (out, sent) = after_waiting(hc, vec![status("t3", "working")]);

    assert!(out.ends_with(SENT_WAITING), "{out}");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, "t3");
    assert!(sent[0].1.contains("--submission S1"), "{sent:?}");
}

#[test]
fn watch_sends_a_submission_that_waited_at_a_heartbeat_and_only_once() {
    let hc = crate::fixes::fixture::with_worker();

    let (out, sent) = after_waiting(hc, vec![Event::Heartbeat, Event::Heartbeat]);

    assert_eq!(out, format!("watching space sp1\n{SENT_WAITING}"));
    assert_eq!(sent.len(), 1, "{sent:?}");
}

#[test]
fn watch_keeps_a_submission_while_its_worker_is_blocked_and_says_nothing() {
    let hc = crate::waiting::fixture::with_blocked_worker();

    let (out, sent) = after_waiting(hc, vec![Event::Heartbeat, status("t3", "blocked")]);

    assert!(!out.contains("S1"), "{out}");
    assert_eq!(sent, []);
}

#[test]
fn watch_says_once_why_a_submission_that_waited_did_not_go() {
    let hc = crate::fixes::fixture::with_worker();
    hc.refuse_send.set(true);

    let (out, sent) = after_waiting(hc, vec![Event::Heartbeat, Event::Heartbeat]);

    assert_eq!(
        out,
        "watching space sp1\ncouldn't send submission S1 to run `fix-anchors` yet: `hc send t3` failed: blocked\n"
    );
    assert_eq!(sent, []);
}

#[test]
fn watch_sends_nothing_that_waits_on_an_event_that_changes_no_status() {
    let hc = crate::fixes::fixture::with_worker();

    let (_, sent) = after_waiting(hc, vec![Event::Other, relabelled("t3", "fix-anchors", &[])]);

    assert_eq!(sent, []);
}
