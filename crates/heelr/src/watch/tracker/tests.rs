//! The tracker's tests. Each applies events to a tracker and reads the news it makes, and
//! the modules sort them by what happens to a worker.

use super::*;
use crate::hc::ROLE_LABEL;
use crate::hc::fake::{reported, status};
use crate::watch::fixture::*;

mod cleared;
mod done;
mod drover;
mod ending;
mod labels;
mod review;
mod snapshot;
mod stopped;
mod turns;
mod verdicts;
mod work_sent;

/// The runs of a space, as a test sets them.
struct Space {
    /// When `heelr run deliver` ran for every run, if it did.
    ready_at: Option<u64>,
    /// What a comparison of each delivered run's work with what it is now says.
    unchanged: Option<bool>,
    /// When `heelr run done` recorded that every run is over, if it did.
    done_at: Option<u64>,
    /// Which turn of every agent `heelr pause` stopped, counted from 1, while the space is
    /// paused.
    stopped: Option<u64>,
}

impl Runs for Space {
    fn delivery(&mut self, run: &str) -> Option<Delivery> {
        self.ready_at.map(|at| Delivery {
            progress: Progress {
                run: run.to_string(),
                at,
                text: "ready".to_string(),
                done: Some(100),
                ready: true,
                starts: false,
                folder: None,
                tree: None,
                began: None,
            },
            unchanged: false,
        })
    }

    fn unchanged(&mut self, _: &Progress) -> Option<bool> {
        self.unchanged
    }

    fn done(&mut self, _: &str) -> Option<u64> {
        self.done_at
    }

    fn claimed(&mut self, _: &str) -> Option<String> {
        None
    }

    fn owes(&mut self, _: &str) -> Option<String> {
        None
    }

    fn stopped(&mut self, _: &str, turns: u64) -> bool {
        self.stopped.is_some_and(|stopped| turns <= stopped)
    }
}

impl Tracker {
    /// Takes an event in a space whose runs have reported no progress.
    fn hear(&mut self, event: Event, at: u64) -> Vec<News> {
        let mut space = Space {
            ready_at: None,
            unchanged: None,
            done_at: None,
            stopped: None,
        };
        self.apply(event, at, &mut space)
    }

    /// Takes an event in a space where `heelr run deliver` ran for every run at
    /// `ready_at`, and nothing can say whether the work changed since.
    fn hear_after_ready(&mut self, event: Event, at: u64, ready_at: u64) -> Vec<News> {
        let mut space = Space {
            ready_at: Some(ready_at),
            unchanged: None,
            done_at: None,
            stopped: None,
        };
        self.apply(event, at, &mut space)
    }

    /// Takes an event in a space where `heelr run deliver` ran for every run at
    /// `ready_at`, and a comparison of the work since says `unchanged`.
    fn hear_after_delivery(
        &mut self,
        event: Event,
        at: u64,
        ready_at: u64,
        unchanged: bool,
    ) -> Vec<News> {
        let mut space = Space {
            ready_at: Some(ready_at),
            unchanged: Some(unchanged),
            done_at: None,
            stopped: None,
        };
        self.apply(event, at, &mut space)
    }

    /// Takes an event in a space where `heelr run done` recorded at `done_at` that every
    /// run is over.
    fn hear_after_done(&mut self, event: Event, at: u64, done_at: u64) -> Vec<News> {
        let mut space = Space {
            ready_at: None,
            unchanged: None,
            done_at: Some(done_at),
            stopped: None,
        };
        self.apply(event, at, &mut space)
    }
}

/// A space where `heelr run done` has ended no run.
fn nothing_done() -> Space {
    Space {
        ready_at: None,
        unchanged: None,
        done_at: None,
        stopped: None,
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
