use std::assert_matches;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{REVIEWER_LABEL, ROLE_LABEL};
use crate::profile::CLAUDE_CODE;

const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";
const OTHER_SESSION: &str = "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52";

const NOTE: Note<'static> = Note {
    happened: "the brief named a file that isn't there",
    helped: "a brief that names the folder",
    about: Some(About::Prompt),
};

/// What `record` reads when no reflection has read a learning.
fn none_read(_: &Space) -> anyhow::Result<BTreeSet<String>> {
    Ok(BTreeSet::new())
}

/// What `record` reads when a reflection has read `L1`.
fn l1_read(_: &Space) -> anyhow::Result<BTreeSet<String>> {
    Ok(BTreeSet::from(["L1".to_string()]))
}

/// A state folder that holds space `sp1`.
fn state() -> TempDir {
    let state = tempfile::tempdir().unwrap();
    fs::create_dir_all(state.path().join("spaces").join("sp1")).unwrap();
    state
}

fn sp1(root: &Path) -> Space {
    Space::new(root, "sp1").unwrap()
}

/// This process runs in terminal `t2` of space `sp1`, which carries `labels` as well.
fn in_terminal(labels: &[(&str, &str)]) -> FakeHc {
    let labels: Vec<(&str, &str)> = [(SPACE_LABEL, "sp1")]
        .into_iter()
        .chain(labels.iter().copied())
        .collect();
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        ..FakeHc::default()
    }
}

/// Records that the terminal at `address` started `session`.
fn started(space: &Space, address: &str, session: &str) {
    space
        .sessions()
        .append(&Session {
            role: Role::Worker,
            reviewer: None,
            run: None,
            review: None,
            round: None,
            address: Some(address.to_string()),
            agent: Some(CLAUDE_CODE.name.to_string()),
            model: None,
            session: session.to_string(),
            folder: PathBuf::from("/work"),
            at: 1,
        })
        .unwrap();
}

/// Records [`NOTE`] in `hc`'s terminal, in `/work`, at 7, and gives what was recorded.
fn learned(hc: &FakeHc, root: &Path) -> Learning {
    record(hc, root, None, Path::new("/work"), NOTE, 7, none_read)
        .unwrap()
        .learning
}

/// Records `happened` and `helped` in `hc`'s terminal, as [`learned`] records [`NOTE`].
fn noted(hc: &FakeHc, root: &Path, happened: &str, helped: &str) -> anyhow::Result<Learned> {
    let note = Note {
        happened,
        helped,
        about: None,
    };
    record(hc, root, None, Path::new("/work"), note, 7, none_read)
}

/// The record [`NOTE`] makes as `L1` in `/work` at 7, with no labels.
fn bare() -> Learning {
    Learning {
        id: "L1".to_string(),
        at: 7,
        role: None,
        run: None,
        review: None,
        round: None,
        reviewer: None,
        address: None,
        session: None,
        folder: PathBuf::from("/work"),
        about: Some(About::Prompt),
        happened: NOTE.happened.to_string(),
        helped: NOTE.helped.to_string(),
    }
}

#[test]
fn record_writes_a_workers_line_with_its_run_address_and_session() {
    let state = state();
    started(&sp1(state.path()), "t2", SESSION);
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);

    let learning = learned(&hc, state.path());

    let line = fs::read_to_string(sp1(state.path()).learnings().path()).unwrap();
    // The field names are what a reflection reads, so the line itself is checked.
    assert_eq!(
        line,
        format!(
            concat!(
                r#"{{"id":"L1","at":7,"role":"worker","run":"fix-anchors","address":"t2","#,
                r#""session":"{}","folder":"/work","about":"prompt","#,
                r#""happened":"the brief named a file that isn't there","#,
                r#""helped":"a brief that names the folder"}}"#,
                "\n"
            ),
            SESSION
        )
    );
    assert_eq!(
        learning,
        Learning {
            role: Some(Role::Worker),
            run: Some("fix-anchors".to_string()),
            address: Some("t2".to_string()),
            session: Some(SESSION.to_string()),
            ..bare()
        }
    );
}

#[test]
fn record_gives_a_reviewer_its_review_round_and_reviewer() {
    let state = state();
    let hc = in_terminal(&[
        (ROLE_LABEL, "reviewer"),
        (REVIEW_LABEL, "fix-anchors"),
        (ROUND_LABEL, "2"),
        (REVIEWER_LABEL, "lauren-tan"),
    ]);

    let learning = learned(&hc, state.path());

    assert_eq!(
        learning,
        Learning {
            role: Some(Role::Reviewer),
            review: Some("fix-anchors".to_string()),
            round: Some(2),
            reviewer: Some(Reviewer::Named("lauren-tan")),
            address: Some("t2".to_string()),
            ..bare()
        }
    );
}

#[test]
fn record_names_each_reviewer_heelr_builds_in() {
    for name in ["standards", "security", "adversary"] {
        let state = state();
        let hc = in_terminal(&[(ROLE_LABEL, "reviewer"), (REVIEWER_LABEL, name)]);

        learned(&hc, state.path());

        let line = fs::read_to_string(sp1(state.path()).learnings().path()).unwrap();
        let line: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(line["role"], "reviewer", "{line}");
        assert_eq!(line["reviewer"], name, "{line}");
    }
}

#[test]
fn record_after_a_line_whose_role_is_no_longer_set_reads_that_line_and_numbers_the_next() {
    let state = state();
    let old = serde_json::json!({
        "id": "L1", "at": 1, "role": "security", "review": "fix-anchors", "round": 1,
        "folder": "/work", "happened": "a", "helped": "b",
    });
    sp1(state.path()).learnings().append(&old).unwrap();
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let learning = learned(&hc, state.path());

    assert_eq!(learning.id, "L2");
    let read = sp1(state.path()).learnings().read::<Learning>().unwrap();
    let roles: Vec<_> = read.records.into_iter().map(|line| line.role).collect();
    assert_eq!(
        roles,
        [
            Some(Role::Other("security".to_string())),
            Some(Role::Worker)
        ]
    );
}

#[test]
fn record_gives_a_verifier_its_review_and_round() {
    let state = state();
    let hc = in_terminal(&[
        (ROLE_LABEL, "verifier"),
        (REVIEW_LABEL, "fix-anchors"),
        (ROUND_LABEL, "3"),
    ]);

    let learning = learned(&hc, state.path());

    assert_eq!(
        learning,
        Learning {
            role: Some(Role::Verifier),
            review: Some("fix-anchors".to_string()),
            round: Some(3),
            address: Some("t2".to_string()),
            ..bare()
        }
    );
}

#[test]
fn record_gives_the_drover_its_role() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "drover")]);

    let learning = learned(&hc, state.path());

    assert_eq!(
        learning,
        Learning {
            role: Some(Role::Drover),
            address: Some("t2".to_string()),
            ..bare()
        }
    );
}

#[test]
fn record_from_a_terminal_with_no_role_leaves_the_role_out() {
    let state = state();
    let hc = in_terminal(&[]);

    let learning = learned(&hc, state.path());

    assert_eq!(
        learning,
        Learning {
            address: Some("t2".to_string()),
            ..bare()
        }
    );
}

#[test]
fn record_outside_a_terminal_goes_to_the_space_named_and_leaves_the_terminal_out() {
    let state = state();
    let hc = FakeHc::default();
    let note = Note {
        about: None,
        ..NOTE
    };

    let learned = record(
        &hc,
        state.path(),
        Some("box/sp1"),
        Path::new("/work"),
        note,
        7,
        none_read,
    )
    .unwrap();

    assert_eq!(learned.space, "sp1");
    assert_eq!(
        learned.learning,
        Learning {
            about: None,
            ..bare()
        }
    );
    let recorded = sp1(state.path()).learnings().read::<Learning>().unwrap();
    assert_eq!(recorded.records, [learned.learning]);
}

#[test]
fn record_takes_the_session_the_terminal_last_started() {
    let state = state();
    let space = sp1(state.path());
    started(&space, "t2", OTHER_SESSION);
    started(&space, "t2", SESSION);
    started(&space, "t3", OTHER_SESSION);
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let learning = learned(&hc, state.path());

    assert_eq!(learning.session.as_deref(), Some(SESSION));
}

#[test]
fn record_numbers_each_learning_after_those_already_recorded() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let first = learned(&hc, state.path());
    let second = noted(&hc, state.path(), NOTE.happened, "another help")
        .unwrap()
        .learning;

    assert_eq!(first.id, "L1");
    assert_eq!(second.id, "L2");
}

#[test]
fn record_refuses_when_no_space_is_named_and_the_terminal_is_in_none() {
    let state = state();
    let outside = FakeHc::default();
    let spaceless = FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &[(ROLE_LABEL, "worker")])],
        ..FakeHc::default()
    };

    for hc in [outside, spaceless] {
        let result = record(
            &hc,
            state.path(),
            None,
            Path::new("/work"),
            NOTE,
            7,
            none_read,
        );

        assert_matches!(error_of(&result), Some(Error::NoSpace));
    }
    assert!(
        Error::NoSpace.to_string().contains("pass --space"),
        "the refusal says what to do"
    );
}

#[test]
fn record_refuses_a_space_with_no_state_and_makes_no_folder() {
    let state = state();
    let hc = FakeHc::default();

    let result = record(
        &hc,
        state.path(),
        Some("sp9"),
        Path::new("/work"),
        NOTE,
        7,
        none_read,
    );

    assert_matches!(error_of(&result), Some(Error::NoSpaceState { space }) if space == "sp9");
    assert!(!state.path().join("spaces").join("sp9").exists());
}

#[test]
fn record_waits_while_another_handle_holds_the_lock() {
    let state = state();
    let log = sp1(state.path()).learnings();
    fs::write(log.path(), "").unwrap();
    let holder = File::open(log.path()).unwrap();
    holder.lock().unwrap();
    let (done, recorded) = mpsc::channel();
    let root = state.path().to_path_buf();
    let writer = thread::spawn(move || {
        let hc = in_terminal(&[(ROLE_LABEL, "worker")]);
        learned(&hc, &root);
        done.send(()).unwrap();
    });

    let while_locked = recorded.recv_timeout(Duration::from_millis(300));
    holder.unlock().unwrap();
    let after_unlock = recorded.recv_timeout(Duration::from_secs(10));
    writer.join().unwrap();

    assert!(while_locked.is_err(), "record didn't wait for the lock");
    assert!(after_unlock.is_ok(), "record never finished");
}

#[test]
fn about_reads_each_name_it_writes() {
    for name in About::NAMES {
        let about: About = name.parse().unwrap();

        assert_eq!(about.to_string(), name);
        assert_eq!(
            serde_json::to_string(&about).unwrap(),
            format!("\"{name}\"")
        );
    }
    assert!("code".parse::<About>().is_err());
}

#[test]
fn learned_says_which_learning_it_recorded_where() {
    let learned = Learned {
        schema: SCHEMA,
        space: "sp1".to_string(),
        learning: bare(),
    };

    assert_eq!(learned.to_text(), "recorded learning L1 in space sp1");
}

#[test]
fn record_into_another_space_takes_the_session_from_the_terminals_own_space() {
    let state = state();
    fs::create_dir_all(state.path().join("spaces").join("sp2")).unwrap();
    started(&sp1(state.path()), "t2", SESSION);
    started(
        &Space::new(state.path(), "sp2").unwrap(),
        "t2",
        OTHER_SESSION,
    );
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let learned = record(
        &hc,
        state.path(),
        Some("sp2"),
        Path::new("/work"),
        NOTE,
        7,
        none_read,
    )
    .unwrap();

    assert_eq!(learned.space, "sp2");
    assert_eq!(learned.learning.session.as_deref(), Some(SESSION));
}

#[test]
fn record_gives_its_json_a_schema() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let learned = record(
        &hc,
        state.path(),
        None,
        Path::new("/work"),
        NOTE,
        7,
        none_read,
    )
    .unwrap();

    let json = serde_json::to_value(&learned).unwrap();
    assert_eq!(json["schema"], 1);
}

#[test]
fn record_refuses_what_its_run_already_recorded_and_names_that_learning() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    learned(&hc, state.path());

    let again = record(
        &hc,
        state.path(),
        None,
        Path::new("/work"),
        NOTE,
        8,
        none_read,
    );

    match error_of(&again) {
        Some(Error::DuplicateLearning { space, id, by }) => {
            assert_eq!((space.as_str(), id.as_str()), ("sp1", "L1"));
            assert_eq!(by, "run fix-anchors");
        }
        _ => panic!("expected a refusal, got {again:?}"),
    }
    let lines = fs::read_to_string(sp1(state.path()).learnings().path()).unwrap();
    assert_eq!(lines.lines().count(), 1, "{lines}");
}

#[test]
fn record_refuses_a_repeat_that_differs_only_in_surrounding_whitespace() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    learned(&hc, state.path());

    let again = noted(
        &hc,
        state.path(),
        &format!("  {}\n", NOTE.happened),
        &format!("\t{} ", NOTE.helped),
    );

    assert_matches!(error_of(&again), Some(Error::DuplicateLearning { id, .. }) if id == "L1");
}

#[test]
fn record_keeps_a_repeat_whose_helped_text_differs() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    learned(&hc, state.path());

    let other = noted(
        &hc,
        state.path(),
        NOTE.happened,
        "a brief that names the file",
    )
    .unwrap();

    assert_eq!(other.learning.id, "L2");
}

#[test]
fn record_keeps_a_repeat_from_another_run() {
    let state = state();
    let first = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    let second = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-labels")]);
    learned(&first, state.path());

    let other = learned(&second, state.path());

    assert_eq!(other.id, "L2");
    assert_eq!(other.run.as_deref(), Some("fix-labels"));
}

#[test]
fn record_with_no_run_refuses_what_its_role_already_recorded() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "drover")]);
    learned(&hc, state.path());

    let again = record(
        &hc,
        state.path(),
        None,
        Path::new("/work"),
        NOTE,
        8,
        none_read,
    );

    match error_of(&again) {
        Some(Error::DuplicateLearning { id, by, .. }) => {
            assert_eq!(id, "L1");
            assert_eq!(by, "the drover");
        }
        _ => panic!("expected a refusal, got {again:?}"),
    }
}

#[test]
fn record_with_no_run_keeps_a_repeat_from_another_role_or_a_run() {
    let state = state();
    let drover = in_terminal(&[(ROLE_LABEL, "drover")]);
    let worker = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    let engineer = in_terminal(&[]);
    learned(&drover, state.path());
    learned(&worker, state.path());

    let theirs = learned(&engineer, state.path());
    let again = noted(&engineer, state.path(), NOTE.happened, NOTE.helped);

    assert_eq!(theirs.id, "L3");
    assert_matches!(error_of(&again), Some(Error::DuplicateLearning { id, by, .. }) if id == "L3" && by == "the engineer");
}

#[test]
fn record_with_no_run_keeps_a_repeat_its_role_recorded_for_a_run() {
    let state = state();
    let in_run = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")]);
    let no_run = in_terminal(&[(ROLE_LABEL, "worker")]);
    learned(&in_run, state.path());

    let other = learned(&no_run, state.path());

    assert_eq!(other.id, "L2");
}

#[test]
fn record_refuses_what_the_same_reviewer_recorded_in_the_same_round() {
    let state = state();
    let hc = in_terminal(&[
        (ROLE_LABEL, "reviewer"),
        (REVIEWER_LABEL, "security"),
        (REVIEW_LABEL, "fix-anchors"),
        (ROUND_LABEL, "2"),
    ]);
    learned(&hc, state.path());

    let again = noted(&hc, state.path(), NOTE.happened, NOTE.helped);

    match error_of(&again) {
        Some(Error::DuplicateLearning { id, by, .. }) => {
            assert_eq!(id, "L1");
            assert_eq!(by, "the security reviewer of review fix-anchors, round 2");
        }
        _ => panic!("expected a refusal, got {again:?}"),
    }
}

#[test]
fn record_keeps_a_repeat_from_another_review_round_or_reviewer() {
    let state = state();
    let reviewer = |reviewer: &'static str, review: &'static str, round: &'static str| {
        in_terminal(&[
            (ROLE_LABEL, "reviewer"),
            (REVIEWER_LABEL, reviewer),
            (REVIEW_LABEL, review),
            (ROUND_LABEL, round),
        ])
    };
    learned(&reviewer("security", "fix-anchors", "1"), state.path());

    let review = learned(&reviewer("security", "fix-labels", "1"), state.path());
    let round = learned(&reviewer("security", "fix-anchors", "2"), state.path());
    let other = learned(&reviewer("standards", "fix-anchors", "1"), state.path());

    let ids = [review.id, round.id, other.id];
    assert_eq!(ids, ["L2", "L3", "L4"]);
}

#[test]
fn record_keeps_a_repeat_of_a_learning_a_reflection_has_read() {
    let state = state();
    let hc = in_terminal(&[(ROLE_LABEL, "drover")]);
    learned(&hc, state.path());

    let again = record(
        &hc,
        state.path(),
        None,
        Path::new("/work"),
        NOTE,
        8,
        l1_read,
    )
    .unwrap();

    assert_eq!(again.learning.id, "L2");
}
