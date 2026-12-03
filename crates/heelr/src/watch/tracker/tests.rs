//! The tracker's tests. Each applies events to a tracker and reads the news it makes, and
//! the modules sort them by what happens to a worker.

use super::*;
use crate::hc::ROLE_LABEL;
use crate::hc::fake::{reported, status};
use crate::watch::fixture::*;

mod cleared;
mod drover;
mod ending;
mod labels;
mod review;
mod snapshot;
mod turns;

impl Tracker {
    /// Takes an event in a space whose runs have reported no progress.
    fn hear(&mut self, event: Event, at: u64) -> Vec<News> {
        self.apply(event, at, &mut |_| None)
    }

    /// Takes an event in a space where `heelr run deliver` ran for every run at
    /// `ready_at`.
    fn hear_after_ready(&mut self, event: Event, at: u64, ready_at: u64) -> Vec<News> {
        self.apply(event, at, &mut |run| {
            Some(Progress {
                run: run.to_string(),
                at: ready_at,
                text: "ready".to_string(),
                done: Some(100),
                ready: true,
                folder: None,
            })
        })
    }
}

/// A tracker that has seen the worker `t2` start on `fix-anchors` and begin to work.
fn working() -> Tracker {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Created(worker("t2", "fix-anchors", None, 0)), 1);
    tracker.hear(status("t2", "idle"), 2);
    tracker.hear(status("t2", "working"), 3);
    tracker
}

/// A tracker whose worker `t2` ran `heelr run deliver` and then ended its turn.
fn ready() -> Tracker {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]), 4);
    tracker.hear_after_ready(status("t2", "done"), 4, 4);
    tracker
}

/// The kinds of news the tracker makes from the states `t2` reports, in order.
fn kinds(tracker: &mut Tracker, states: &[&str]) -> Vec<Kind> {
    states
        .iter()
        .flat_map(|state| tracker.hear(status("t2", state), 5))
        .map(|news| news.kind)
        .collect()
}

fn failed(at: u64, detail: &str) -> News {
    News {
        at,
        ..news(Kind::Failed, Some(detail))
    }
}
