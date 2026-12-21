//! The tests of a submission. Each submits a round or reads one back, and the modules sort
//! them by what they cover.

use tempfile::TempDir;

use super::*;
use crate::comments::{self, Side};
use crate::fixes::fixture::{deliver, stopped, with_worker, without_worker};
use crate::follow_ups;
use crate::hc::Detail;
use crate::hc::fake::FakeHc;
use crate::marks;
use crate::reviewer::fixture::{name_of, reviewed};

mod drover;
mod reading;
mod records;
mod sending;
mod written;

fn comment_on(space: &Space, repo: &TempDir, line: u32, body: &str) {
    let said = comments::Said {
        file: Some("work.txt".to_string()),
        line: Some(line),
        body: body.to_string(),
        ..comments::Said::default()
    };
    comments::add(space, repo.path(), said, 5).unwrap();
}

/// A review whose round 1 holds C1 on line 2 of `work.txt`, from the run
/// `fix-anchors`.
fn commented() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    comment_on(&space, &repo, 2, "name this");
    (state, repo, space)
}

fn saying(verdict: Verdict) -> Said {
    Said {
        round: None,
        verdict,
        body: None,
    }
}

fn submit_as(
    hc: &FakeHc,
    space: &Space,
    repo: &TempDir,
    verdict: Verdict,
) -> anyhow::Result<Submitted> {
    submit(hc, space, "sp1", repo.path(), saying(verdict), 9)
}

fn logged(space: &Space, repo: &TempDir) -> Vec<Submission> {
    of_round(space, &name_of(repo), 1).unwrap()
}
