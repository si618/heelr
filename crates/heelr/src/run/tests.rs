//! The tests of a run's commands, sorted by command. What's here covers a run's name and
//! its progress log.

use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, WORKER_TEMPLATE};

mod deliver;
mod folders;
mod progress;
mod start;

/// A drover in space `sp1`, running in terminal `t1`, with the worker template installed.
fn drover() -> FakeHc {
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals: vec![terminal(
            "t1",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        )],
        templates: vec!["reviewer".to_string(), WORKER_TEMPLATE.to_string()],
        first_message: Some(FirstMessage {
            sent: true,
            reason: None,
        }),
        ..FakeHc::default()
    }
}

/// A worker on the run `fix-anchors` in space `sp1`, running in terminal `t2`.
fn worker() -> FakeHc {
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal(
            "t2",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, Role::Worker.as_str()),
                (RUN_LABEL, "fix-anchors"),
            ],
        )],
        ..FakeHc::default()
    }
}

fn brief_file(folder: &Path) -> PathBuf {
    let path = folder.join("brief.md");
    fs::write(&path, "Move the anchors.\n").unwrap();
    path
}

#[test]
fn check_name_accepts_what_a_terminal_name_accepts() {
    for run in ["a", "fix-anchors", "run_2", &"x".repeat(32)] {
        assert!(check_name(run).is_ok(), "{run:?} was refused");
    }
}

#[test]
fn check_name_refuses_what_a_terminal_name_refuses() {
    for run in ["", "Fix", "a b", "a/b", "..", "a.md", &"x".repeat(33)] {
        let result = check_name(run);

        assert!(
            matches!(&result, Err(Error::RunName { run: name }) if name == run),
            "{run:?} gave {result:?}"
        );
    }
}

#[test]
fn progress_writes_ready_only_on_the_record_run_ready_makes() {
    let record = |ready| Progress {
        run: "a".to_string(),
        at: 1,
        text: "t".to_string(),
        done: None,
        ready,
        folder: None,
        tree: None,
    };

    let plain = serde_json::to_string(&record(false)).unwrap();
    let ready = serde_json::to_string(&record(true)).unwrap();
    let old: Progress = serde_json::from_str(&plain).unwrap();

    assert_eq!(plain, r#"{"run":"a","at":1,"text":"t","done":null}"#);
    assert_eq!(
        ready,
        r#"{"run":"a","at":1,"text":"t","done":null,"ready":true}"#
    );
    assert_eq!(old, record(false));
}

#[test]
fn latest_progress_keeps_the_last_record_for_each_run() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let record = |run: &str, at, done| Progress {
        run: run.to_string(),
        at,
        text: format!("{run} at {at}"),
        done,
        ready: false,
        folder: None,
        tree: None,
    };
    for progress in [
        record("a", 1, Some(10)),
        record("b", 2, None),
        record("a", 3, Some(50)),
    ] {
        space.progress().append(&progress).unwrap();
    }

    let latest = latest_progress(&space).unwrap();

    assert_eq!(latest.len(), 2);
    assert_eq!(latest["a"], record("a", 3, Some(50)));
    assert_eq!(latest["b"], record("b", 2, None));
}
