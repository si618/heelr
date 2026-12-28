//! What tests share of a review's threads: one finding or comment, and what was said in it.

use tempfile::TempDir;

use super::*;
use crate::comments::Said as Words;
use crate::decisions;
use crate::findings::Reviewer;
use crate::fixes::fixture::{deliver, with_worker};
use crate::reviewer::fixture::{a_finding, reviewed};
use crate::state::Space;
use crate::{git, replies, submit};

/// A review whose round 1 reads the work of the run `fix-anchors`.
pub(crate) fn delivered() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    (state, repo, space)
}

/// [`delivered`], with F1 of `severity` on line 2, which nobody judged.
pub(crate) fn found(severity: Severity) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = delivered();
    let report = findings::Report {
        severity,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, report, 2).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    (state, repo, space)
}

/// [`delivered`], with C1 sent to the worker, which answered it with `proposes`.
pub(crate) fn answered(proposes: Proposal) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = delivered();
    comment(&space, &repo, "name this");
    submit::fixture::send(&with_worker(), &space, repo.path(), 6).unwrap();
    reply(&space, &repo, "C1", proposes);
    (state, repo, space)
}

pub(crate) fn comment(space: &Space, repo: &TempDir, body: &str) {
    let words = Words {
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: body.to_string(),
        ..Words::default()
    };
    comments::add(space, repo.path(), words, 5).unwrap();
}

pub(crate) fn reply(space: &Space, repo: &TempDir, id: &str, proposes: Proposal) {
    replies::reply(space, repo.path(), id, proposes, "call it `total`", None, 7).unwrap();
}

/// Decides `id` with no note.
pub(crate) fn decide(space: &Space, repo: &TempDir, id: &str, action: Action) {
    let choice = Some((action, None, None));
    decisions::decide(space, repo.path(), id, choice, 8).unwrap();
}

/// Adds lines to the review's threads log, as an older Heelr wrote them.
pub(crate) fn log(space: &Space, repo: &TempDir, lines: &[&str]) {
    let worktree = crate::reviewer::fixture::name_of(repo);
    for line in lines {
        let entry: Entry = serde_json::from_str(line).unwrap();
        space.threads(&worktree).append(&entry).unwrap();
    }
}

/// Every thread of the review of `repo`.
pub(crate) fn listed(space: &Space, repo: &TempDir) -> Vec<Thread> {
    let root = git::root(repo.path()).unwrap();
    let worktree = crate::review::worktree_name(&root);
    let rounds = crate::review::rounds(space, &worktree, &root).unwrap();
    crate::reviewing::threads_of(space, &worktree, &rounds).unwrap()
}

/// The group and the state of the review's first thread.
pub(crate) fn stands(space: &Space, repo: &TempDir) -> (Group, String) {
    let first = listed(space, repo).remove(0);
    (first.group, first.state)
}
