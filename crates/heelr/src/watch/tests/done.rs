//! A run that `heelr run done` ended: the watcher reads its news when the terminal ends.

use super::*;
use crate::run::done_at;
use crate::run_done;

/// A drover in `t1` and the worker on `fix-anchors` in `t2`, which works.
fn a_working_run() -> FakeHc {
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals: vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
        ],
        ..FakeHc::default()
    }
}

fn space(root: &Path) -> Space {
    Space::new(root, "sp1").unwrap()
}

fn progress_at(root: &Path, at: u64) {
    space(root)
        .progress()
        .append(&Progress {
            run: "fix-anchors".to_string(),
            at,
            text: "started".to_string(),
            done: None,
            ready: false,
            folder: None,
            tree: None,
        })
        .unwrap();
}

#[test]
fn watcher_makes_no_failed_news_for_a_terminal_that_run_done_ended() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    let hc = a_working_run();
    progress_at(state.path(), 1);
    let mut runs = Runs {
        space: &folder,
        unread: None,
    };
    let mut tracker = Tracker::new(&[]);
    let snapshot = Event::Snapshot(hc.terminals.clone());
    let started = tracker.apply(snapshot, 2, &mut runs);

    run_done::done(&hc, state.path(), None, "fix-anchors", 3).unwrap();
    let ended = tracker.apply(finished("t2", None), 4, &mut runs);

    assert_eq!(started, []);
    assert_eq!(*hc.killed.borrow(), ["t2"]);
    assert_eq!(ended, [], "the watcher made news of a run that was done");
    let kinds: Vec<Kind> = folder
        .news()
        .read::<News>()
        .unwrap()
        .records
        .into_iter()
        .map(|news| news.kind)
        .collect();
    assert_eq!(kinds, [Kind::Done]);
}

/// The space as it was on 2026-12-09: `heelr run done` ended the worker on `fix-anchors`
/// in `t2`, and `heelr clean --yes` removed the run an hour later. `hc ls` then lists the
/// drover alone, and `hc events` still lists the finished terminal, as the returned
/// `FakeHc` does.
fn done_and_cleaned(root: &Path) -> FakeHc {
    progress_at(root, 1);
    run_done::done(&a_working_run(), root, None, "fix-anchors", 2).unwrap();
    let listed = FakeHc {
        terminals: vec![drover("t1")],
        ..a_working_run()
    };
    let cleaned = clean::clean(&listed, root, Some("sp1"), true, 2 + clean::DONE_KEPT_MS).unwrap();
    assert_eq!(cleaned.runs, ["fix-anchors"], "the run wasn't cleaned up");
    FakeHc {
        terminals: vec![
            drover("t1"),
            finished_terminal(worker("t2", "fix-anchors", None, 1), Some(129)),
        ],
        ..a_working_run()
    }
}

/// A tracker that starts on the news `folder` holds, and the snapshot it makes of `hc`'s terminals.
fn start_watching(folder: &Space, hc: &FakeHc, at: u64) -> (Tracker, Vec<News>) {
    let mut runs = Runs {
        space: folder,
        unread: None,
    };
    let mut tracker = Tracker::new(&folder.news().read::<News>().unwrap().records);
    let made = tracker.apply(Event::Snapshot(hc.terminals.clone()), at, &mut runs);
    (tracker, made)
}

#[test]
fn watcher_that_starts_after_a_done_run_was_cleaned_up_makes_no_news_of_its_terminal() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    let hc = done_and_cleaned(state.path());

    let (_, made) = start_watching(&folder, &hc, 3 + clean::DONE_KEPT_MS);

    assert_eq!(
        made,
        [],
        "the watcher made news of a run that was cleaned up"
    );
}

#[test]
fn watcher_that_starts_after_a_clean_reports_a_worker_that_ends_while_it_runs() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    let mut hc = done_and_cleaned(state.path());
    let at = 3 + clean::DONE_KEPT_MS;
    folder
        .progress()
        .append(&Progress {
            run: "add-tests".to_string(),
            at,
            text: "started".to_string(),
            done: None,
            ready: false,
            folder: None,
            tree: None,
        })
        .unwrap();
    hc.terminals
        .push(worker("t3", "add-tests", Some("working"), 0));
    let (mut tracker, started) = start_watching(&folder, &hc, at + 1);
    let mut runs = Runs {
        space: &folder,
        unread: None,
    };

    let ended = tracker.apply(finished("t3", Some(129)), at + 2, &mut runs);

    assert_eq!(started, []);
    let ended: Vec<(Kind, &str, Option<&str>)> = ended
        .iter()
        .map(|news| (news.kind, news.run.as_str(), news.detail.as_deref()))
        .collect();
    assert_eq!(
        ended,
        [(Kind::Failed, "add-tests", Some("exited with code 129"))]
    );
}

#[test]
fn done_at_gives_the_time_of_done_news_that_is_the_runs_last() {
    let state = tempfile::tempdir().unwrap();
    progress_at(state.path(), 1);
    let done = News {
        at: 3,
        ..news(Kind::Done, None)
    };
    space(state.path()).news().append(&done).unwrap();

    let at = done_at(&space(state.path()), "fix-anchors").unwrap();

    assert_eq!(at, Some(3));
}

#[test]
fn done_at_is_none_when_later_news_follows_done() {
    let state = tempfile::tempdir().unwrap();
    let log = space(state.path()).news();
    log.append(&News {
        at: 3,
        ..news(Kind::Done, None)
    })
    .unwrap();
    log.append(&News {
        at: 4,
        ..news(Kind::Failed, None)
    })
    .unwrap();

    let at = done_at(&space(state.path()), "fix-anchors").unwrap();

    assert_eq!(at, None);
}

#[test]
fn done_at_is_none_for_a_run_that_reuses_the_name_of_one_that_is_done() {
    let state = tempfile::tempdir().unwrap();
    space(state.path())
        .news()
        .append(&News {
            at: 3,
            ..news(Kind::Done, None)
        })
        .unwrap();
    // `heelr run start` records that the new run started.
    progress_at(state.path(), 4);

    let at = done_at(&space(state.path()), "fix-anchors").unwrap();

    assert_eq!(at, None);
}

#[test]
fn done_at_is_none_for_another_runs_done_news() {
    let state = tempfile::tempdir().unwrap();
    space(state.path())
        .news()
        .append(&News {
            at: 3,
            run: "add-tests".to_string(),
            ..news(Kind::Done, None)
        })
        .unwrap();

    let at = done_at(&space(state.path()), "fix-anchors").unwrap();

    assert_eq!(at, None);
}

#[test]
fn review_ended_writes_once_to_the_journal_when_it_cannot_read_the_news_log() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    // A folder where the log should be can't be read as one.
    std::fs::create_dir_all(folder.news().path()).unwrap();
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);
    let mut trouble = Complaint::default();
    let mut out = Vec::new();
    let mut journal = journal(&mut out);
    let ended = || ("fix-anchors", Kind::Ready, "nothing to fix".to_string());

    let first = review_ended(
        &mut tracker,
        &folder,
        ended(),
        6,
        &mut trouble,
        &mut journal,
    );
    let second = review_ended(
        &mut tracker,
        &folder,
        ended(),
        7,
        &mut trouble,
        &mut journal,
    );

    // Nothing says the run is done, so its review's end is news.
    assert_eq!(first.map(|news| news.kind), Some(Kind::Ready));
    assert_eq!(second, None, "the review's end is news once");
    let written = String::from_utf8(out).unwrap();
    assert!(
        written
            .starts_with("couldn't read whether run `fix-anchors` is done, as its review ended: "),
        "{written}"
    );
    assert_eq!(written.lines().count(), 1, "{written}");
}

#[test]
fn watcher_reports_a_finished_worker_when_it_cannot_read_whether_its_run_was_cleaned_up() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    // A folder where the log should be can't be read as one.
    std::fs::create_dir_all(folder.progress().path()).unwrap();
    let hc = FakeHc {
        terminals: vec![finished_terminal(
            worker("t2", "fix-anchors", None, 1),
            Some(129),
        )],
        ..FakeHc::default()
    };

    let (_, made) = start_watching(&folder, &hc, 5);

    let kinds: Vec<Kind> = made.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Failed]);
}
