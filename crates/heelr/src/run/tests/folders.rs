//! `work_folders`: where the work of each run in a space is.

use super::*;
use crate::profile::CLAUDE_CODE;
use crate::session::Session;

const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";
const OTHER_SESSION: &str = "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52";

/// The line a worker of `run` records when it starts `session` in `folder` at `at`.
fn worker_session(run: &str, session: &str, folder: &str, at: u64) -> Session {
    Session {
        role: Role::Worker,
        reviewer: None,
        run: Some(run.to_string()),
        review: None,
        round: None,
        address: Some("t2".to_string()),
        agent: Some(CLAUDE_CODE.name.to_string()),
        model: None,
        session: session.to_string(),
        folder: PathBuf::from(folder),
        at,
    }
}

/// Records that a worker of `run` started in `folder`.
fn started_in(space: &Space, run: &str, folder: &str) {
    let session = worker_session(run, SESSION, folder, 1);
    space.sessions().append(&session).unwrap();
}

/// Records a line of progress of `run`, which is a delivery when it names a folder.
fn progressed(space: &Space, run: &str, delivered_in: Option<&str>) {
    let progress = Progress {
        run: run.to_string(),
        at: 2,
        text: "moved an anchor".to_string(),
        done: None,
        ready: delivered_in.is_some(),
        starts: false,
        folder: delivered_in.map(PathBuf::from),
        tree: None,
        began: None,
    };
    space.progress().append(&progress).unwrap();
}

#[test]
fn work_folders_gives_the_folder_a_run_was_last_delivered_in() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    started_in(&space, "fix-anchors", "/work");
    progressed(&space, "fix-anchors", Some("/work/first"));
    progressed(&space, "fix-anchors", Some("/work/fix-anchors"));
    progressed(&space, "fix-anchors", None);

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([(
            "fix-anchors".to_string(),
            PathBuf::from("/work/fix-anchors")
        )])
    );
}

#[test]
fn work_folders_gives_the_folder_the_last_worker_of_an_undelivered_run_started_in() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    started_in(&space, "fix-anchors", "/work/old");
    started_in(&space, "fix-anchors", "/work/fix-anchors");
    progressed(&space, "fix-anchors", None);
    progressed(&space, "move-labels", Some("/work/move-labels"));

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([
            (
                "fix-anchors".to_string(),
                PathBuf::from("/work/fix-anchors")
            ),
            (
                "move-labels".to_string(),
                PathBuf::from("/work/move-labels")
            ),
        ])
    );
}

#[test]
fn work_folders_keeps_the_delivery_when_a_worker_starts_again_with_a_new_session() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    started_in(&space, "fix-anchors", "/work/main");
    progressed(&space, "fix-anchors", Some("/work/fix-anchors"));
    // A worker that can't resume its session starts again in the folder the last one
    // started in, and records a new session there.
    let again = worker_session("fix-anchors", OTHER_SESSION, "/work/main", 3);
    space.sessions().append(&again).unwrap();

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([(
            "fix-anchors".to_string(),
            PathBuf::from("/work/fix-anchors")
        )])
    );
}

#[test]
fn work_folders_is_empty_for_a_space_that_recorded_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();

    let folders = work_folders(&space).unwrap();

    assert_eq!(folders, BTreeMap::new());
}

#[test]
fn work_folders_leaves_out_a_session_that_names_no_run() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let drover = Session {
        role: Role::Drover,
        reviewer: None,
        run: None,
        ..worker_session("fix-anchors", SESSION, "/work/drover", 1)
    };
    space.sessions().append(&drover).unwrap();
    started_in(&space, "fix-anchors", "/work/fix-anchors");

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([(
            "fix-anchors".to_string(),
            PathBuf::from("/work/fix-anchors")
        )])
    );
}

/// Records that `heelr run start --worktree` made `folder` for `run` at `at`.
fn made_worktree(space: &Space, run: &str, folder: &str, at: u64) {
    let worktree = Worktree {
        run: run.to_string(),
        at,
        repository: PathBuf::from("/work/.bare"),
        folder: PathBuf::from(folder),
        branch: run.to_string(),
        commit: "abc".to_string(),
        from_branch: None,
    };
    space.worktrees().append(&worktree).unwrap();
}

#[test]
fn work_folders_gives_a_worktree_run_its_folder_before_its_worker_records_anything() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    made_worktree(&space, "fix-anchors", "/work/fix-anchors", 1);

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([(
            "fix-anchors".to_string(),
            PathBuf::from("/work/fix-anchors")
        )])
    );
}

#[test]
fn work_folders_leaves_out_what_an_earlier_run_of_the_name_recorded_before_the_worktree() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    started_in(&space, "fix-anchors", "/work/main");
    progressed(&space, "fix-anchors", Some("/work/old"));
    made_worktree(&space, "fix-anchors", "/work/fix-anchors", 5);

    let folders = work_folders(&space).unwrap();

    assert_eq!(
        folders,
        BTreeMap::from([(
            "fix-anchors".to_string(),
            PathBuf::from("/work/fix-anchors")
        )])
    );
}

#[test]
fn work_folders_takes_a_session_that_follows_the_worktree() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    made_worktree(&space, "fix-anchors", "/work/fix-anchors", 1);
    started_in(&space, "fix-anchors", "/work/session");

    let folders = work_folders(&space).unwrap();

    assert_eq!(folders["fix-anchors"], PathBuf::from("/work/session"));
}

#[test]
fn work_folders_takes_a_delivery_that_follows_the_worktree() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    made_worktree(&space, "fix-anchors", "/work/fix-anchors", 1);
    progressed(&space, "fix-anchors", Some("/work/delivered"));

    let folders = work_folders(&space).unwrap();

    assert_eq!(folders["fix-anchors"], PathBuf::from("/work/delivered"));
}
