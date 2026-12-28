//! What the tests of a review's steps share: a repository with a round, its reviewers, and
//! its findings.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::{Close, Closed, Ended, Owed, ReviewRole, of_run, turn_ended};
use crate::findings::fixture::reply_as_asked;
use crate::findings::{self, Proposal, Report, Reviewer};
use crate::fixes;
use crate::git::fixture::{repository, run};
use crate::hc::fake::{FakeHc, reported, terminal};
use crate::hc::{
    Detail, REVIEW_LABEL, REVIEWER_LABEL, REVIEWER_TEMPLATE, ROLE_LABEL, ROUND_LABEL, SPACE_LABEL,
    VERIFIER_TEMPLATE,
};
use crate::review::{self, Round};
use crate::reviewer::fixture::{a_finding, name_of, reviewed, shell};
use crate::run::Progress;
use crate::state::{Space, write_whole};

/// The watcher's `hc`, with both of a review's templates installed.
pub(super) fn watcher() -> FakeHc {
    FakeHc {
        templates: vec![REVIEWER_TEMPLATE.to_string(), VERIFIER_TEMPLATE.to_string()],
        ..shell()
    }
}

/// Records what `heelr run deliver` records for `fix-anchors`, delivered in `folder`.
pub(super) fn deliver(space: &Space, folder: Option<&Path>) {
    deliver_at(space, folder, 1);
}

/// [`deliver`], at `at`.
pub(super) fn deliver_at(space: &Space, folder: Option<&Path>, at: u64) {
    let record = Progress {
        folder: folder.map(Path::to_path_buf),
        ..progress_at(Path::new(""), at)
    };
    space.progress().append(&record).unwrap();
}

/// The record of a delivery of `fix-anchors` in `folder` at `at`, with no tree of the work.
pub(crate) fn progress_at(folder: &Path, at: u64) -> Progress {
    Progress {
        run: "fix-anchors".to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(folder.to_path_buf()),
        tree: None,
        began: None,
    }
}

/// [`deliver_at`], with the tree of the work.
pub(crate) fn deliver_tree(space: &Space, repo: &TempDir, at: u64) {
    deliver_as("fix-anchors", space, repo, at);
}

/// Changes the work that round 1 read, and delivers it at `at`.
pub(super) fn deliver_a_fix(space: &Space, repo: &TempDir, at: u64) {
    fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    deliver_tree(space, repo, at);
}

/// [`deliver_tree`], for the run `run`.
pub(super) fn deliver_as(run: &str, space: &Space, repo: &TempDir, at: u64) {
    let delivery = Progress {
        run: run.to_string(),
        tree: crate::run::work_tree(space, repo.path()),
        ..progress_at(repo.path(), at)
    };
    space.progress().append(&delivery).unwrap();
}

/// A space, and a repository with work in it that no round has frozen, which
/// `fix-anchors` delivered.
pub(super) fn delivered() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
    deliver(&space, Some(repo.path()));
    (state, repo, space)
}

pub(super) fn rounds_of(space: &Space, repo: &TempDir) -> Vec<Round> {
    space.review(&name_of(repo)).read().unwrap().records
}

/// What each terminal that was started is: a reviewer by its `heelr.reviewer` label, and any
/// other agent by its `heelr.role`.
pub(super) fn agents_of(launched: &[crate::hc::Launch]) -> Vec<String> {
    launched
        .iter()
        .filter_map(|launch| {
            let label = |name| launch.labels.iter().find(|(key, _)| key == name);
            let (_, agent) = label(REVIEWER_LABEL).or_else(|| label(ROLE_LABEL))?;
            Some(agent.clone())
        })
        .collect()
}

/// Commits a `.heelr.json` that holds `text`, so it's in the base of a review that
/// opens afterwards.
pub(super) fn commit_settings(repo: &TempDir, text: &str) {
    fs::write(repo.path().join(".heelr.json"), text).unwrap();
    run(repo.path(), &["add", ".heelr.json"]);
    run(repo.path(), &["commit", "--quiet", "--message", "settings"]);
}

/// The watcher's `hc`, with the security reviewer of `repo`'s review in terminal `t7`.
pub(super) fn securing(repo: &TempDir) -> FakeHc {
    let mut hc = watcher();
    let mut security = reviewer("t7", "security", Some("working"), 0);
    security
        .labels
        .insert(REVIEW_LABEL.to_string(), name_of(repo));
    hc.terminals.push(security);
    hc
}

pub(super) fn security_of(repo: &TempDir) -> Ended {
    Ended {
        role: ReviewRole::Security,
        address: "t7".to_string(),
        worktree: name_of(repo),
        round: None,
    }
}

/// A delivered run whose round 1 has every reviewer started, and F1 from its reviewer.
/// `standards` and the adversarial reviewer said they're done, so the security reviewer is
/// the one still reading.
pub(super) fn reviewer_done_first() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = delivered();
    of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
    findings::record(&space, repo.path(), None, a_finding(), 6).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 6).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 7).unwrap();
    (state, repo, space)
}

/// The watcher's `hc`, with the reviewer of `repo`'s review in terminal `t5`.
pub(super) fn reading_in(repo: &TempDir) -> FakeHc {
    let name = name_of(repo);
    let reviewer = terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    );
    let mut hc = watcher();
    hc.terminals.push(reviewer);
    hc
}

pub(super) fn reviewer_of(repo: &TempDir) -> Ended {
    Ended {
        role: ReviewRole::Standards,
        address: "t5".to_string(),
        worktree: name_of(repo),
        round: None,
    }
}

pub(crate) fn verifier_of(repo: &TempDir) -> Ended {
    Ended {
        role: ReviewRole::Verifier,
        address: "t6".to_string(),
        worktree: name_of(repo),
        round: None,
    }
}

/// A review of the run `fix-anchors` whose round 1 has F1, which a verifier confirmed.
pub(crate) fn confirmed() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, Some(repo.path()));
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
    (state, repo, space)
}

/// The watcher, with the worker of `fix-anchors` live in terminal `t3`.
pub(super) fn with_worker() -> FakeHc {
    let mut hc = watcher();
    hc.terminals
        .push(fixes::fixture::worker("t3", "fix-anchors"));
    hc
}

/// A review whose round 1 handed F1 back to the worker in `t3`, and whose verifier
/// left F2 with no vote.
pub(super) fn handed_back_with_one_not_judged() -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = confirmed();
    findings::record(&space, repo.path(), None, on_line(1), 5).unwrap();
    let hc = with_worker();
    turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
    (state, repo, space, hc)
}

pub(super) fn closed(close: Close, detail: &str) -> Option<Closed> {
    Some(Closed {
        run: "fix-anchors".to_string(),
        close,
        detail: detail.to_string(),
    })
}

pub(super) fn on_line(line: u32) -> Report {
    Report {
        line,
        ..a_finding()
    }
}

/// The review of `repo`, to try again with no delivery waiting.
pub(super) fn owed_of(repo: &TempDir) -> Owed {
    Owed {
        worktree: name_of(repo),
        delivered: None,
    }
}

/// Opens the next round of the review of `repo`, on a change to a file no finding
/// names.
pub(super) fn next_round(space: &Space, repo: &TempDir, at: u64) {
    fs::write(repo.path().join("more.txt"), format!("round at {at}\n")).unwrap();
    review::start(space, "sp1", repo.path(), None, at).unwrap();
}

/// Adds a held-back file to the review of `repo`, which opens a round, and has the reviewer
/// find nothing in it.
pub(super) fn include_and_find_nothing(space: &Space, repo: &TempDir, at: u64) {
    fs::write(repo.path().join("held.key"), "key\n").unwrap();
    let include = ["held.key".into()];
    let review = review::start_with(space, "sp1", repo.path(), None, &include, at).unwrap();
    assert_eq!(review.outcome, review::Outcome::Opened);
    findings::done(space, repo.path(), None, Reviewer::Standards, None, at).unwrap();
}

/// A review whose round 1 handed F1 back to the worker of `fix-anchors`, which then
/// answered it with `proposes`.
pub(super) fn answered(proposes: Proposal) -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = confirmed();
    let hc = with_worker();
    turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
    reply_as_asked(&space, repo.path(), "F1", proposes, "main reads beta", 10).unwrap();
    (state, repo, space, hc)
}

/// A review of the run `fix-anchors` whose rounds 1 and 2 each had findings written
/// out to fix, and whose round 3 has F2, which a verifier confirmed.
pub(super) fn third_round_confirmed() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = confirmed();
    let name = name_of(&repo);
    write_whole(&space.fixes(&name, 1), "### F1: must\n").unwrap();
    next_round(&space, &repo, 5);
    write_whole(&space.fixes(&name, 2), "fixes").unwrap();
    next_round(&space, &repo, 6);
    findings::record(&space, repo.path(), None, on_line(1), 7).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 7).unwrap();
    write_whole(&space.verifier_brief(&name, 3), "brief").unwrap();
    findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 8).unwrap();
    (state, repo, space)
}

/// A review whose rounds ran out, with F2 of round 3 kept for the engineer.
pub(super) fn stopped_with_one_kept() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = third_round_confirmed();
    turn_ended(&watcher(), &space, "sp1", &verifier_of(&repo), None, 9);
    (state, repo, space)
}

/// A terminal in `address` that works on the review of `work` in the role `role`.
pub(super) fn agent(address: &str, role: &str, state: Option<&str>, turn: u64) -> Detail {
    Detail {
        status: state.map(reported),
        turn,
        ..terminal(
            address,
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, role),
                (REVIEW_LABEL, "work"),
            ],
        )
    }
}

/// A terminal in `address` that reads the review of `work` as the reviewer `name`.
pub(super) fn reviewer(address: &str, name: &str, state: Option<&str>, turn: u64) -> Detail {
    let mut reviewer = agent(address, "reviewer", state, turn);
    reviewer
        .labels
        .insert(REVIEWER_LABEL.to_string(), name.to_string());
    reviewer
}

pub(super) fn told(role: ReviewRole, address: &str) -> Ended {
    Ended {
        role,
        address: address.to_string(),
        worktree: "work".to_string(),
        round: None,
    }
}
