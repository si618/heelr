//! `heelr run session`: the agent session a worker starts with or takes up again.

use super::*;

const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";
const OTHER_SESSION: &str = "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52";

/// The worker of `fix-anchors`, in a terminal that carries `heelr.session=<session>`.
fn resumed_worker(session: &str) -> FakeHc {
    let mut hc = worker();
    hc.terminals[0]
        .labels
        .insert(SESSION_LABEL.to_string(), session.to_string());
    hc
}

fn sessions(root: &Path) -> Vec<Session> {
    let space = Space::new(root, "sp1").unwrap();
    space.sessions().read::<Session>().unwrap().records
}

#[test]
fn session_gives_a_new_worker_a_session_and_records_it_with_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let new_id = || SESSION.to_string();

    let arguments = session(
        &worker(),
        folder.path(),
        Path::new("/work/drover"),
        new_id,
        7,
    )
    .unwrap();

    assert_eq!(arguments, format!("--session-id {SESSION}"));
    let expected = Session {
        run: "fix-anchors".to_string(),
        at: 7,
        session: SESSION.to_string(),
        folder: PathBuf::from("/work/drover"),
    };
    assert_eq!(sessions(folder.path()), [expected]);
}

#[test]
fn session_resumes_the_session_its_terminal_is_labelled_with_and_records_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let hc = resumed_worker(SESSION);
    let new_id = || OTHER_SESSION.to_string();

    let arguments = session(&hc, folder.path(), Path::new("/work"), new_id, 7).unwrap();

    assert_eq!(arguments, format!("--resume {SESSION}"));
    assert_eq!(sessions(folder.path()), []);
}

#[test]
fn session_starts_a_new_session_for_a_label_that_is_not_a_session() {
    let folder = tempfile::tempdir().unwrap();
    let hc = resumed_worker("x; rm -rf ~");
    let new_id = || SESSION.to_string();

    let arguments = session(&hc, folder.path(), Path::new("/work"), new_id, 7).unwrap();

    assert_eq!(arguments, format!("--session-id {SESSION}"));
}

#[test]
fn session_refuses_a_terminal_without_a_run() {
    let folder = tempfile::tempdir().unwrap();
    let new_id = || SESSION.to_string();

    let result = session(&drover(), folder.path(), Path::new("/work"), new_id, 7);

    assert!(matches!(result, Err(Error::NoRun)), "{result:?}");
    assert_eq!(sessions(folder.path()), []);
}

#[test]
fn is_session_id_accepts_only_the_text_of_a_uuid() {
    let refused = [
        "",
        "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b6",
        "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b600",
        "0b9f6a52 7c1e-4d38-9a41-5e2c8f7d3b60",
        "0b9f6a527-c1e-4d38-9a41-5e2c8f7d3b60",
        "0b9f6a5;-7c1e-4d38-9a41-5e2c8f7d3b60",
    ];

    assert!(is_session_id(SESSION));
    for session in refused {
        assert!(!is_session_id(session), "{session:?} was accepted");
    }
}

#[test]
fn last_session_is_the_latest_one_the_run_recorded() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let record = |run: &str, session: &str| {
        let session = Session {
            run: run.to_string(),
            at: 1,
            session: session.to_string(),
            folder: PathBuf::from("/work"),
        };
        space.sessions().append(&session).unwrap();
    };
    record("fix-anchors", OTHER_SESSION);
    record("fix-anchors", SESSION);
    record("other-work", OTHER_SESSION);

    let last = last_session(&space, "fix-anchors").unwrap();
    let none = last_session(&space, "no-such-run").unwrap();

    assert_eq!(
        last.map(|session| session.session),
        Some(SESSION.to_string())
    );
    assert_eq!(none, None);
}

/// Records that a worker of `run` started in `folder`.
fn started_in(space: &Space, run: &str, folder: &str) {
    let session = Session {
        run: run.to_string(),
        at: 1,
        session: SESSION.to_string(),
        folder: PathBuf::from(folder),
    };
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
        folder: delivered_in.map(PathBuf::from),
        tree: None,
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
    let again = Session {
        run: "fix-anchors".to_string(),
        at: 3,
        session: OTHER_SESSION.to_string(),
        folder: PathBuf::from("/work/main"),
    };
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

/// Records that `heelr run start --worktree` made `folder` for `run` at `at`.
fn made_worktree(space: &Space, run: &str, folder: &str, at: u64) {
    let worktree = Worktree {
        run: run.to_string(),
        at,
        repository: PathBuf::from("/work/.bare"),
        folder: PathBuf::from(folder),
        branch: run.to_string(),
        commit: "abc".to_string(),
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
