//! The tests of a submission. Each submits a round or reads one back, and the modules sort
//! them by what they cover.

use tempfile::TempDir;

use super::*;
use crate::comments;
use crate::decisions;
use crate::fixes::fixture::{deliver, stopped, with_worker, without_worker};
use crate::hc::Detail;
use crate::hc::fake::FakeHc;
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

fn submit_as(
    hc: &FakeHc,
    space: &Space,
    repo: &TempDir,
    as_what: Finish,
) -> anyhow::Result<Submitted> {
    fixture::finish(hc, space, repo.path(), as_what == Finish::Approve, 9)
}

fn logged(space: &Space, repo: &TempDir) -> Vec<Submission> {
    let entries: Vec<Entry> = space.threads(&name_of(repo)).read().unwrap().records;
    findings::submissions_in(&entries)
        .into_iter()
        .cloned()
        .collect()
}
