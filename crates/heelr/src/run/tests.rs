//! The tests of a run's commands, sorted by command. What's here covers a run's name and
//! its progress log.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FirstMessage, WORKER_TEMPLATE};

mod deliver;
mod folders;
mod progress;
mod start;
mod stdin_brief;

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

        assert_matches!(error_of(&result), Some(Error::RunName { run: name }) if name == run, "{run:?} gave {result:?}");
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
        starts: false,
        folder: None,
        tree: None,
        began: None,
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
        starts: false,
        folder: None,
        tree: None,
        began: None,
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

#[test]
fn last_deliveries_gives_each_run_what_last_delivery_gives_it() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let (kept, changed) = (
        crate::git::fixture::repository(),
        crate::git::fixture::repository(),
    );
    let delivery = |run: &str, at, work: Option<&Path>| Progress {
        run: run.to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: work.map(Path::to_path_buf),
        tree: work.and_then(|work| work_tree(&space, work)),
        began: None,
    };
    let status = |run: &str, at| Progress {
        run: run.to_string(),
        at,
        text: "Delivered: checks pass".to_string(),
        done: Some(100),
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    };
    for progress in [
        delivery("standing", 1, None),
        delivery("unchanged", 1, Some(kept.path())),
        status("unchanged", 3),
        delivery("told", 1, Some(kept.path())),
        status("told", 3),
        delivery("changed", 1, Some(changed.path())),
        status("changed", 3),
        status("reported", 3),
    ] {
        space.progress().append(&progress).unwrap();
    }
    let asked = crate::watch::News {
        at: 2,
        kind: crate::watch::Kind::ChangesRequested,
        run: "told".to_string(),
        address: "t2".to_string(),
        detail: None,
    };
    space.news().append(&asked).unwrap();
    fs::write(changed.path().join("kept.txt"), "changed\n").unwrap();
    let runs = ["standing", "unchanged", "told", "changed", "reported"];
    let records = space.progress().read::<Progress>().unwrap().records;

    let batch = last_deliveries(&space, runs, &records, &[("told", 2)]);
    let one_by_one: BTreeMap<String, Progress> = runs
        .into_iter()
        .filter_map(|run| {
            let delivered = last_delivery(&space, run).unwrap()?;
            Some((run.to_string(), delivered))
        })
        .collect();

    let standing: Vec<&str> = batch.keys().map(String::as_str).collect();
    assert_eq!(standing, ["standing", "unchanged"]);
    assert_eq!(batch, one_by_one);
}

#[test]
fn last_delivery_compared_says_whether_it_compared_the_work() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let work = crate::git::fixture::repository();
    let delivery = |run: &str| Progress {
        run: run.to_string(),
        at: 1,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(work.path().to_path_buf()),
        tree: work_tree(&space, work.path()),
        began: None,
    };
    let status = Progress {
        at: 2,
        text: "Delivered: checks pass".to_string(),
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        ..delivery("followed")
    };
    for progress in [delivery("last"), delivery("followed"), status] {
        space.progress().append(&progress).unwrap();
    }

    let last = last_delivery_compared(&space, "last").unwrap().unwrap();
    let followed = last_delivery_compared(&space, "followed").unwrap().unwrap();

    assert!(
        !last.unchanged,
        "a delivery that's last needs no comparison"
    );
    assert!(followed.unchanged, "a status after it needs one");
}
