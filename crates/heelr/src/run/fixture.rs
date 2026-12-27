//! What other modules' tests use to start and deliver a run as `heelr run start` and
//! `heelr run deliver` record it.

use std::path::Path;

use super::worktree::{self, Worktree};
use super::{Progress, STARTED};
use crate::state::Space;

/// Makes `run` a worktree from the drover's `folder` at `at`, and records that the run
/// started then, as `heelr run start --worktree` does.
pub(crate) fn started_with_worktree(space: &Space, folder: &Path, run: &str, at: u64) -> Worktree {
    let made = worktree::make(space, folder, run, at).unwrap();
    started(space, run, at);
    made
}

/// Records that `run` started at `at`, as `heelr run start` does.
pub(crate) fn started(space: &Space, run: &str, at: u64) {
    space
        .progress()
        .append(&Progress {
            run: run.to_string(),
            at,
            text: STARTED.to_string(),
            done: None,
            ready: false,
            starts: true,
            folder: None,
            tree: None,
            began: None,
        })
        .unwrap();
}

/// Records that `run` delivered in `folder` at `at`, as `heelr run deliver` does.
pub(crate) fn delivered(space: &Space, run: &str, folder: &Path, at: u64) {
    space
        .progress()
        .append(&Progress {
            run: run.to_string(),
            at,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(folder.to_path_buf()),
            tree: None,
            began: None,
        })
        .unwrap();
}
