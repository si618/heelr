//! The tests of the progress report, sorted by what they cover.

use std::fs;

use super::*;
use crate::hc::fake::{FakeHc, reporting};
use crate::hc::{Detail, ROLE_LABEL, RUN_LABEL, SPACE_LABEL};

mod html;
mod page;
mod render;

fn worker(address: &str, run: &str, state: &str) -> Detail {
    reporting(
        address,
        state,
        Some("Editing src/secret.rs"),
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "worker"),
            (RUN_LABEL, run),
        ],
    )
}

/// A space with a drover and two workers, and a worker in another space.
fn herd() -> FakeHc {
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals: vec![
            reporting(
                "t1",
                "idle",
                None,
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())],
            ),
            worker("t2", "fix-anchors", "working"),
            worker("t3", "add-tests", "blocked"),
            reporting(
                "t4",
                "working",
                None,
                &[(SPACE_LABEL, "sp2"), (RUN_LABEL, "elsewhere")],
            ),
        ],
        ..FakeHc::default()
    }
}

fn progress(run: &str, at: u64, text: &str, done: Option<u8>) -> Progress {
    Progress {
        run: run.to_string(),
        at,
        text: text.to_string(),
        done,
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    }
}

fn news(at: u64, kind: Kind, run: &str, detail: Option<&str>) -> News {
    News {
        at,
        kind,
        run: run.to_string(),
        address: "t2".to_string(),
        detail: detail.map(str::to_string),
    }
}

fn seat(status: &str) -> Option<Seat> {
    Some(Seat {
        status: Some(AgentState::from(status)),
    })
}

fn empty_page() -> Page {
    Page {
        space: "sp1".to_string(),
        at: 0,
        drover: None,
        runs: Vec::new(),
        news: Vec::new(),
        demo: false,
    }
}
