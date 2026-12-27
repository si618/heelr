//! A run that `heelr run done` ended: the watcher reads its news when the terminal ends.

use super::*;
use crate::run::{done_at, done_times, latest_progress};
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
            starts: false,
            folder: None,
            tree: None,
            began: None,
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
        pause_unread: None,
    };
    let mut tracker = Tracker::new(&[]);
    let snapshot = Event::Snapshot(hc.terminals.clone());
    let started = tracker.apply(snapshot, 2, &mut runs);

    run_done::done(&hc, state.path(), None, "fix-anchors", false, 3).unwrap();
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

/// What `heelr clean --yes` removes of space `sp1` an hour after `at`, when `hc ls` lists
/// the drover alone. It lists no finished terminal.
fn clean_after(root: &Path, at: u64) -> clean::Cleaned {
    let listed = FakeHc {
        terminals: vec![drover("t1")],
        ..a_working_run()
    };
    clean::clean(&listed, root, Some("sp1"), true, at + clean::DONE_KEPT_MS).unwrap()
}

/// A fake `hc` whose `hc events` lists the drover and the worker `t2` on `fix-anchors`,
/// which has ended with code 129, carrying `labels` beside its own.
fn ended_worker(labels: &[(String, String)]) -> FakeHc {
    let mut ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(129));
    ended.labels.extend(labels.iter().cloned());
    FakeHc {
        terminals: vec![drover("t1"), ended],
        ..a_working_run()
    }
}

/// A tracker that starts on the news `folder` holds, and the news it makes of a snapshot of
/// `hc`'s terminals.
fn start_watching(folder: &Space, hc: &FakeHc, at: u64) -> (Tracker, Vec<News>) {
    let mut runs = Runs {
        space: folder,
        unread: None,
        pause_unread: None,
    };
    let mut tracker = Tracker::new(&folder.news().read::<News>().unwrap().records);
    let made = tracker.apply(Event::Snapshot(hc.terminals.clone()), at, &mut runs);
    (tracker, made)
}

#[test]
fn watcher_that_starts_after_a_done_run_was_cleaned_up_makes_no_news_of_its_terminal() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    progress_at(state.path(), 1);
    let hc = a_working_run();
    run_done::done(&hc, state.path(), None, "fix-anchors", false, 2).unwrap();
    let cleaned = clean_after(state.path(), 2);
    // `hc` keeps the labels `heelr run done` set on the terminal it ended.
    let labels: Vec<(String, String)> = hc
        .labelled
        .borrow()
        .iter()
        .map(|(_, key, value)| (key.clone(), value.clone()))
        .collect();

    let (_, made) = start_watching(&folder, &ended_worker(&labels), 3 + clean::DONE_KEPT_MS);

    assert_eq!(cleaned.runs, ["fix-anchors"], "the run wasn't cleaned up");
    assert_eq!(made, [], "the watcher made news of a run that was done");
}

#[test]
fn watcher_makes_no_news_of_a_worker_that_ended_before_run_done_once_the_run_is_cleaned_up() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    progress_at(state.path(), 1);
    // As on 2026-12-09: the worker's terminal ended while a watcher ran, which made the
    // run's news, and `heelr run done` came hours later.
    folder
        .news()
        .append(&News {
            at: 2,
            ..news(Kind::Failed, Some("exited with code 129"))
        })
        .unwrap();
    let hc = ended_worker(&[]);
    run_done::done(&hc, state.path(), None, "fix-anchors", false, 3).unwrap();
    let cleaned = clean_after(state.path(), 3);
    let labels: Vec<(String, String)> = hc
        .labelled
        .borrow()
        .iter()
        .map(|(_, key, value)| (key.clone(), value.clone()))
        .collect();

    let (_, made) = start_watching(&folder, &ended_worker(&labels), 4 + clean::DONE_KEPT_MS);

    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
    assert_eq!(cleaned.runs, ["fix-anchors"], "the run wasn't cleaned up");
    assert_eq!(made, [], "the watcher made news of a run that was done");
}

#[test]
fn watcher_that_starts_after_a_clean_reports_a_worker_that_failed_while_none_ran() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    progress_at(state.path(), 1);
    let cleaned = clean_after(state.path(), 2);

    let (_, made) = start_watching(&folder, &ended_worker(&[]), 3 + clean::DONE_KEPT_MS);

    assert_eq!(cleaned.runs, ["fix-anchors"], "the run wasn't cleaned up");
    let made: Vec<(Kind, Option<&str>)> = made
        .iter()
        .map(|news| (news.kind, news.detail.as_deref()))
        .collect();
    assert_eq!(made, [(Kind::Failed, Some("exited with code 129"))]);
}

#[test]
fn watcher_that_starts_after_a_clean_reports_a_worker_that_ends_while_it_runs() {
    let state = tempfile::tempdir().unwrap();
    let folder = space(state.path());
    progress_at(state.path(), 1);
    let hc = a_working_run();
    run_done::done(&hc, state.path(), None, "fix-anchors", false, 2).unwrap();
    clean_after(state.path(), 2);
    let at = 3 + clean::DONE_KEPT_MS;
    let mut watched = FakeHc {
        terminals: vec![drover("t1")],
        ..a_working_run()
    };
    watched
        .terminals
        .push(worker("t3", "add-tests", Some("working"), 0));
    let (mut tracker, started) = start_watching(&folder, &watched, at);
    let mut runs = Runs {
        space: &folder,
        unread: None,
        pause_unread: None,
    };

    let ended = tracker.apply(finished("t3", Some(129)), at + 1, &mut runs);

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
fn done_times_gives_every_run_that_is_done_from_one_read_of_each_log() {
    let state = tempfile::tempdir().unwrap();
    let log = space(state.path()).news();
    for (run, kind, at) in [
        ("fix-anchors", Kind::Done, 3),
        ("add-tests", Kind::Done, 4),
        ("add-tests", Kind::Failed, 5),
        ("tidy", Kind::Done, 6),
        ("ready-run", Kind::Ready, 7),
    ] {
        log.append(&News {
            at,
            run: run.to_string(),
            ..news(kind, None)
        })
        .unwrap();
    }
    // `fix-anchors` started again after its `done`.
    progress_at(state.path(), 8);
    let progress = latest_progress(&space(state.path())).unwrap();

    let done = done_times(&space(state.path()), &progress).unwrap();

    assert_eq!(done, BTreeMap::from([("tidy".to_string(), 6)]));
}

#[test]
fn done_times_reads_the_progress_it_is_given_and_not_the_log() {
    let state = tempfile::tempdir().unwrap();
    space(state.path())
        .news()
        .append(&News {
            at: 3,
            ..news(Kind::Done, None)
        })
        .unwrap();
    progress_at(state.path(), 4);
    let progress = latest_progress(&space(state.path())).unwrap();
    // The log now holds nothing that says the run started again.
    std::fs::remove_file(space(state.path()).progress().path()).unwrap();

    let done = done_times(&space(state.path()), &progress).unwrap();

    assert_eq!(done, BTreeMap::new());
}

#[test]
fn done_at_reads_no_progress_for_a_run_that_is_not_done() {
    let state = tempfile::tempdir().unwrap();
    let log = space(state.path()).news();
    log.append(&News {
        at: 3,
        run: "add-tests".to_string(),
        ..news(Kind::Done, None)
    })
    .unwrap();
    log.append(&news(Kind::Ready, None)).unwrap();
    // A progress log that can't be read fails any read of it.
    std::fs::create_dir_all(space(state.path()).progress().path()).unwrap();

    let at = done_at(&space(state.path()), "fix-anchors").unwrap();

    assert_eq!(at, None);
}
