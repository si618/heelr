//! What tests share of a run's worker: its delivery, its terminal, and the engineer's
//! shell with and without it.

use super::*;
use crate::hc::fake::{FakeHc, reported, terminal};
use crate::hc::{Detail, ROLE_LABEL, SPACE_LABEL, WORKER_TEMPLATE};
use crate::reviewer::fixture::shell;

/// Records that `run` was delivered in `folder` at `at`.
pub(crate) fn deliver(space: &Space, run: &str, folder: &Path, at: u64) {
    let record = Progress {
        run: run.to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(folder.to_path_buf()),
        tree: None,
        began: None,
    };
    space.progress().append(&record).unwrap();
}

/// The terminal of the worker of `run`, whose agent ended a turn and reports `done`.
pub(crate) fn worker(address: &str, run: &str) -> Detail {
    Detail {
        status: Some(reported("done")),
        turn: 1,
        ..stopped(address, run)
    }
}

/// The terminal of the worker of `run`, whose agent ended after a turn and left a
/// shell.
pub(crate) fn stopped(address: &str, run: &str) -> Detail {
    Detail {
        turn: 1,
        ..terminal(
            address,
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, Role::Worker.as_str()),
                (RUN_LABEL, run),
            ],
        )
    }
}

/// The engineer's shell, with the worker's template installed and no worker.
pub(crate) fn without_worker() -> FakeHc {
    let mut hc = shell();
    hc.templates.push(WORKER_TEMPLATE.to_string());
    hc
}

/// The engineer's shell, and the worker of `fix-anchors` in terminal `t3`.
pub(crate) fn with_worker() -> FakeHc {
    let mut hc = shell();
    hc.terminals.push(worker("t3", "fix-anchors"));
    hc
}
