//! What tests share of a review: the engineer's shell, a repository with a round, a
//! demo with fake agents, and a finding.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::findings::{Report, Severity};
use crate::git::fixture::{commit_file, repository, run, run_worktree};
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, REVIEWER_TEMPLATE};
use crate::state::Demo;

/// The engineer's shell in space `sp1`, in terminal `t1`, with the reviewer's template
/// installed.
pub(crate) fn shell() -> FakeHc {
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")])],
        templates: vec![REVIEWER_TEMPLATE.to_string()],
        first_message: Some(FirstMessage {
            sent: true,
            reason: None,
        }),
        ..FakeHc::default()
    }
}

/// A space, and a repository whose review has one round that adds `work.txt`.
pub(crate) fn reviewed() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    (state, repo, space)
}

/// Points space `sp1` in `state` at a demo with fake agents that started at 7, as
/// `heelr demo --fake` does, and gives the space as every command then reads it.
pub(crate) fn in_a_fake_demo(state: &TempDir) -> Space {
    let demo = Demo {
        space: "sp1".to_string(),
        folder: state.path().join("demo"),
        at: 7,
        fake: true,
    };
    let pointer = Space::own(state.path(), "sp1").unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    Space::new(state.path(), "sp1").unwrap()
}

/// A space that runs a demo with fake agents, and a repository whose review has one
/// round that adds `work.txt`.
pub(crate) fn reviewed_in_a_fake_demo() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = in_a_fake_demo(&state);
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    (state, repo, space)
}

/// The shell of [`shell`], with the fake reviewer's template installed and no other.
pub(crate) fn fake_shell(template: &str) -> FakeHc {
    FakeHc {
        templates: vec![template.to_string()],
        ..shell()
    }
}

/// The name the review of `repo` goes by. The repository is the temporary folder
/// itself, so its name needs no call to git.
pub(crate) fn name_of(repo: &TempDir) -> String {
    review::worktree_name(repo.path())
}

pub(crate) fn a_finding() -> Report {
    Report {
        reviewer: Reviewer::Standards,
        file: "work.txt".to_string(),
        line: 2,
        end_line: None,
        severity: Severity::Must,
        summary: "beta is never read".to_string(),
        failure_scenario: "a caller that passes beta gets alpha".to_string(),
        evidence: None,
        instances: Vec::new(),
        not_same: Vec::new(),
        marked: crate::replies::marked,
    }
}

/// A space, and a repository with a run's worktree beside it whose review has two rounds.
/// Round 1 holds `own.txt`, which the run committed. Round 2 comes after the run's branch
/// merged `main`, which added `merged.txt`. The folders are the space's state, the
/// repository, and the run's worktree in it.
pub(crate) fn reviewed_after_a_merge() -> (TempDir, TempDir, PathBuf, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    commit_file(repo.path(), "merged.txt", "from main\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();
    (state, repo, fix, space)
}
