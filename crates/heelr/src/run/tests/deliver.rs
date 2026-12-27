//! `heelr run deliver`: the checks it runs and the record it makes.

use std::assert_matches;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;

/// Makes `folder` a repository's root that declares `checks`.
fn declare(folder: &Path, checks: &str) {
    fs::create_dir(folder.join(".git")).unwrap();
    fs::write(
        folder.join(".heelr.json"),
        format!(r#"{{"checks": {checks}}}"#),
    )
    .unwrap();
}

#[test]
fn ready_runs_each_check_the_repository_declares_in_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "check"], ["cargo", "test"]]"#);
    let mut ran = Vec::new();

    deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |folder, command| {
            ran.push((folder.to_path_buf(), command.join(" ")));
            Ok(Some(0))
        },
    )
    .unwrap();

    assert_eq!(
        ran,
        [
            (repo.path().to_path_buf(), "just check".to_string()),
            (repo.path().to_path_buf(), "cargo test".to_string()),
        ]
    );
}

#[test]
fn ready_says_how_many_checks_passed_and_where() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "check"], ["cargo", "test"]]"#);

    let ready = deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    )
    .unwrap();

    assert_eq!(
        ready,
        Delivered {
            run: "fix-anchors".to_string(),
            checks: 2,
            folder: Some(repo.path().to_path_buf()),
            held_back: Vec::new(),
        }
    );
}

#[test]
fn ready_fails_when_the_watcher_cannot_be_told() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let hc = worker();
    hc.refuse_label.set(true);

    let result = deliver(
        &hc,
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    );

    assert!(result.is_err(), "{result:?}");
}

#[test]
fn ready_records_the_run_as_ready_and_done() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "check"]]"#);
    let space = Space::new(folder.path(), "sp1").unwrap();
    let clock = std::cell::Cell::new(3);

    deliver(
        &worker(),
        folder.path(),
        repo.path(),
        Some("Moved the anchors"),
        || clock.replace(7),
        |_, _| Ok(Some(0)),
    )
    .unwrap();

    assert_eq!(
        space.progress().read::<Progress>().unwrap().records,
        [Progress {
            run: "fix-anchors".to_string(),
            at: 7,
            text: "Moved the anchors".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(repo.path().to_path_buf()),
            tree: None,
            began: Some(3),
        }]
    );
}

#[test]
fn a_progress_record_from_before_deliveries_named_a_folder_still_reads() {
    let record: Progress = serde_json::from_str(
        r#"{"run":"fix-anchors","at":7,"text":"ready","done":100,"ready":true}"#,
    )
    .unwrap();

    assert!(record.ready);
    assert_eq!(record.folder, None);
}

#[test]
fn ready_records_the_time_its_checks_passed_and_not_the_time_they_started() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "verify"]]"#);
    let space = Space::new(folder.path(), "sp1").unwrap();
    let clock = std::cell::Cell::new(7);

    deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || clock.get(),
        |_, _| {
            clock.set(180_007);
            Ok(Some(0))
        },
    )
    .unwrap();

    let records = space.progress().read::<Progress>().unwrap().records;
    assert_eq!(records[0].at, 180_007);
}

#[test]
fn ready_records_nothing_when_a_check_fails() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "check"]]"#);
    let hc = worker();

    let result = deliver(
        &hc,
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(2)),
    );

    let space = Space::new(folder.path(), "sp1").unwrap();
    assert_matches!(error_of(&result), Some(Error::CheckFailed { command, code: Some(2), .. }) if command == "just check");
    assert_eq!(space.progress().read::<Progress>().unwrap().records, []);
    assert!(hc.labelled.borrow().is_empty());
}

#[test]
fn ready_passes_a_repository_that_declares_no_checks() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    fs::create_dir(repo.path().join(".git")).unwrap();

    let ready = deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| panic!("no check is declared"),
    )
    .unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let records = space.progress().read::<Progress>().unwrap().records;

    assert_eq!(
        ready,
        Delivered {
            run: "fix-anchors".to_string(),
            checks: 0,
            folder: None,
            held_back: Vec::new(),
        }
    );
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].text, "ready");
    assert!(records[0].ready);
}

#[test]
fn ready_labels_its_terminal_with_the_time_so_the_watcher_hears_of_it() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    fs::create_dir(repo.path().join(".git")).unwrap();
    let hc = worker();

    deliver(
        &hc,
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    )
    .unwrap();

    assert_eq!(
        *hc.labelled.borrow(),
        [(
            "t2".to_string(),
            "heelr.progress".to_string(),
            "7".to_string()
        )]
    );
}

#[test]
fn ready_refuses_a_terminal_without_a_run_before_it_runs_a_check() {
    let folder = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    declare(repo.path(), r#"[["just", "check"]]"#);
    let mut ran = 0;

    let result = deliver(
        &drover(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| {
            ran += 1;
            Ok(Some(0))
        },
    );

    assert_matches!(error_of(&result), Some(Error::NoRun));
    assert_eq!(ran, 0);
}

#[test]
fn ready_to_text_says_how_many_checks_passed_and_where() {
    let ready = |checks, folder: Option<&str>| Delivered {
        run: "fix-anchors".to_string(),
        checks,
        folder: folder.map(PathBuf::from),
        held_back: Vec::new(),
    };

    let none = ready(0, None).to_text();
    let one = ready(1, Some("repo")).to_text();
    let two = ready(2, Some("repo")).to_text();

    assert_eq!(
        none,
        "run fix-anchors is ready: no `.heelr.json` declares checks for this folder"
    );
    assert_eq!(one, "run fix-anchors is ready: 1 check passed in repo");
    assert_eq!(two, "run fix-anchors is ready: 2 checks passed in repo");
}

#[test]
fn ready_records_the_tree_of_the_work_in_a_repository() {
    let folder = tempfile::tempdir().unwrap();
    let repo = crate::git::fixture::repository();
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();

    deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    )
    .unwrap();

    let records = space.progress().read::<Progress>().unwrap().records;
    let tree = records[0].tree.clone().unwrap();
    let files = crate::git::fixture::run(repo.path(), &["ls-tree", "-r", "--name-only", &tree]);
    assert_eq!(files, "kept.txt\nnew.txt\n");
}

#[test]
fn unchanged_says_whether_a_file_changed_since_delivery() {
    let folder = tempfile::tempdir().unwrap();
    let repo = crate::git::fixture::repository();
    let space = Space::new(folder.path(), "sp1").unwrap();
    deliver(
        &worker(),
        folder.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    )
    .unwrap();
    let delivered = space
        .progress()
        .read::<Progress>()
        .unwrap()
        .records
        .remove(0);

    let before = unchanged(&space, &delivered);
    fs::write(repo.path().join("kept.txt"), "changed\n").unwrap();
    let after = unchanged(&space, &delivered);

    assert_eq!(before, Some(true));
    assert_eq!(after, Some(false));
}

#[test]
fn unchanged_cannot_say_for_a_record_with_no_tree() {
    let folder = tempfile::tempdir().unwrap();
    let repo = crate::git::fixture::repository();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let record = Progress {
        run: "fix-anchors".to_string(),
        at: 7,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(repo.path().to_path_buf()),
        tree: None,
        began: None,
    };

    assert_eq!(unchanged(&space, &record), None);
}

#[test]
fn deliver_names_the_new_files_a_review_holds_back_and_leaves_them_out_of_its_tree() {
    let state = tempfile::tempdir().unwrap();
    let repo = crate::git::fixture::repository();
    let space = Space::new(state.path(), "sp1").unwrap();
    let before = work_tree(&space, repo.path());
    fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();

    let ready = deliver(
        &worker(),
        state.path(),
        repo.path(),
        None,
        || 7,
        |_, _| Ok(Some(0)),
    )
    .unwrap();

    let records = space.progress().read::<Progress>().unwrap().records;
    assert_eq!(ready.held_back.len(), 1);
    assert_eq!(
        ready.to_text(),
        "run fix-anchors is ready: no `.heelr.json` declares checks for this folder\n\
         no reviewer reads these new files, because they're large or named like a secret: \
         `.env` (named like a secret). If the work needs one that holds no secret, commit it \
         and deliver again. If you can't commit one it needs, say so when you end your turn: \
         only the engineer can add it, with `heelr review start --include <path> --read`"
    );
    assert!(before.is_some());
    assert_eq!(records[0].tree, before);
}

/// Delivers the work in `repo` at `at`, and gives what came of it with its record.
fn delivered_at(state: &TempDir, repo: &TempDir, at: u64) -> (Delivered, Progress) {
    let checks = |_: &Path, _: &[String]| Ok(Some(0));
    let ready = deliver(&worker(), state.path(), repo.path(), None, || at, checks).unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let mut records = space.progress().read::<Progress>().unwrap().records;
    (ready, records.pop().unwrap())
}

/// Opens a round at `at` with the file at `path` in it.
fn include(state: &TempDir, repo: &TempDir, path: &str, at: u64) {
    let space = Space::new(state.path(), "sp1").unwrap();
    let include = [PathBuf::from(path)];
    crate::review::start_with(&space, "sp1", repo.path(), None, &include, at).unwrap();
}

#[test]
fn deliver_leaves_out_of_its_list_a_file_the_review_includes() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    for name in ["one.key", "two.key"] {
        fs::write(repo.path().join(name), "key\n").unwrap();
    }
    let listed = |ready: &Delivered| -> Vec<String> {
        let files = ready.held_back.iter();
        files.map(|file| file.path.clone()).collect()
    };

    let (before, _) = delivered_at(&state, &repo, 5);
    include(&state, &repo, "one.key", 6);
    let (after, _) = delivered_at(&state, &repo, 7);

    assert_eq!(listed(&before), ["one.key", "two.key"]);
    assert_eq!(listed(&after), ["two.key"]);
}

#[test]
fn unchanged_sees_an_edit_to_an_included_file() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::new(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("one.key"), "key\n").unwrap();
    include(&state, &repo, "one.key", 6);
    let (_, delivered) = delivered_at(&state, &repo, 7);

    let before = unchanged(&space, &delivered);
    fs::write(repo.path().join("one.key"), "edited\n").unwrap();
    let after = unchanged(&space, &delivered);

    assert_eq!((before, after), (Some(true), Some(false)));
}

#[test]
fn unchanged_sees_an_edit_to_a_file_included_after_the_delivery() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::new(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("one.key"), "key\n").unwrap();
    let (_, delivered) = delivered_at(&state, &repo, 5);
    include(&state, &repo, "one.key", 6);

    let before = unchanged(&space, &delivered);
    fs::write(repo.path().join("one.key"), "edited\n").unwrap();
    let after = unchanged(&space, &delivered);

    assert_eq!((before, after), (Some(true), Some(false)));
}

#[test]
fn unchanged_sees_an_edit_that_a_round_with_a_newly_included_file_froze() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::new(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("one.key"), "key\n").unwrap();
    let (_, delivered) = delivered_at(&state, &repo, 5);
    fs::write(repo.path().join("kept.txt"), "edited\n").unwrap();
    include(&state, &repo, "one.key", 6);

    assert_eq!(unchanged(&space, &delivered), Some(false));
}

#[test]
fn deliver_has_a_file_that_was_included_while_the_round_already_had_it() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::new(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("data.sql"), "small\n").unwrap();
    let (_, small) = delivered_at(&state, &repo, 5);
    crate::review::start(&space, "sp1", repo.path(), None, 6).unwrap();
    include(&state, &repo, "data.sql", 7);

    let before = unchanged(&space, &small);
    let limit = usize::try_from(crate::git::held_back::LARGEST).unwrap();
    fs::write(repo.path().join("data.sql"), vec![b'x'; limit + 1]).unwrap();
    let grown = unchanged(&space, &small);
    let (ready, large) = delivered_at(&state, &repo, 8);

    assert_eq!((before, grown), (Some(true), Some(false)));
    assert_eq!(ready.held_back, []);
    assert_eq!(unchanged(&space, &large), Some(true));
}

#[test]
fn unchanged_sees_an_edit_that_a_round_after_the_including_one_froze() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::new(state.path(), "sp1").unwrap();
    for name in ["one.key", "two.key"] {
        fs::write(repo.path().join(name), "key\n").unwrap();
    }
    let (_, delivered) = delivered_at(&state, &repo, 5);
    include(&state, &repo, "one.key", 6);
    include(&state, &repo, "two.key", 7);

    let before = unchanged(&space, &delivered);
    fs::write(repo.path().join("one.key"), "edited\n").unwrap();
    crate::review::start(&space, "sp1", repo.path(), None, 8).unwrap();
    let after = unchanged(&space, &delivered);
    fs::write(repo.path().join("one.key"), "key\n").unwrap();
    let undone = unchanged(&space, &delivered);

    assert_eq!((before, after), (Some(true), Some(false)));
    assert_eq!(undone, Some(true));
}
