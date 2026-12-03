//! What tests share of a submission that waits: a blocked worker, the round kept for it,
//! and the line it's sent.

use tempfile::TempDir;

use super::*;
use crate::comments;
use crate::fixes::fixture::{deliver as deliver_run, worker};
use crate::hc::fake::{FakeHc, reported};
use crate::reviewer::fixture::{reviewed, shell};
use crate::submit::{self, Said, Verdict};

/// The engineer's shell, and the worker of `fix-anchors` in terminal `t3`, which
/// reports `blocked`.
pub(crate) fn with_blocked_worker() -> FakeHc {
    let mut hc = shell();
    hc.terminals.push(Detail {
        status: Some(reported("blocked")),
        ..worker("t3", "fix-anchors")
    });
    hc
}

/// A review whose round 1 the engineer submitted as S1, with C1, while the worker of
/// the run `fix-anchors` was blocked.
pub(crate) fn kept() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver_run(&space, "fix-anchors", repo.path(), 0);
    let said = comments::Said {
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: "name this".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 5).unwrap();
    let said = Said {
        round: None,
        verdict: Verdict::RequestChanges,
        body: None,
    };
    submit::submit(&with_blocked_worker(), &space, "sp1", repo.path(), said, 9).unwrap();
    (state, repo, space)
}

/// The line S1 of [`kept`] sends its worker.
pub(crate) fn pointer(repo: &TempDir) -> String {
    format!(
        "The engineer reviewed round 1 of your work and asks for changes. Run `heelr review read --submission S1` in {}, and follow it.",
        crate::git::root(repo.path()).unwrap().display()
    )
}
