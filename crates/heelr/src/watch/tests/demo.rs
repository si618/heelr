//! A demo's watcher, which follows only the terminals its demo started.

use super::*;

/// A worker that was killed before the watcher started. `demo` says whether the demo
/// that `in_a_demo` points at started it.
fn killed(address: &str, run: &str, demo: bool) -> Detail {
    let mut detail = Detail {
        state: Some("finished".to_string()),
        reason: Some("killed".to_string()),
        ..worker(address, run, None, 1)
    };
    if demo {
        detail
            .labels
            .insert(DEMO_LABEL.to_string(), "1".to_string());
    }
    detail
}

/// Records that `heelr run start` started `run`, as it does before its worker starts.
fn started(root: &Path, run: &str) {
    Space::new(root, "sp1")
        .unwrap()
        .progress()
        .append(&Progress {
            run: run.to_string(),
            at: 1,
            text: "started".to_string(),
            done: None,
            ready: false,
            folder: None,
            tree: None,
        })
        .unwrap();
}

fn watch_a_snapshot_of(root: &Path, terminals: Vec<Detail>) -> (FakeHc, Vec<News>) {
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(terminals.clone()),
            Event::Created(terminals[0].clone()),
        ],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        root,
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let news = Space::new(root, "sp1")
        .unwrap()
        .news()
        .read::<News>()
        .unwrap()
        .records;
    (hc, news)
}

#[test]
fn a_demos_watcher_makes_no_news_of_a_worker_the_demo_did_not_start() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());

    let (hc, news) = watch_a_snapshot_of(
        folder.path(),
        vec![killed("t2", "old-run", false), drover("t1")],
    );

    assert_eq!(news, []);
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn a_demos_watcher_makes_no_news_of_a_worker_someone_else_starts_in_the_space() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![]),
            Event::Created(worker("t2", "strays", Some("working"), 0)),
            Event::Finished {
                address: "t2".to_string(),
                exit_code: None,
                reason: Some("killed".to_string()),
            },
        ],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let space = Space::new(folder.path(), "sp1").unwrap();
    assert_eq!(space.news().read::<News>().unwrap().records, []);
}

#[test]
fn a_demos_watcher_makes_no_news_of_a_worker_an_earlier_demo_started() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let mut earlier = killed("t2", "alpha", false);
    earlier
        .labels
        .insert(DEMO_LABEL.to_string(), "0".to_string());

    let (hc, news) = watch_a_snapshot_of(folder.path(), vec![earlier, drover("t1")]);

    assert_eq!(news, []);
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn a_demos_watcher_takes_no_worker_from_labels_the_demo_did_not_set() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            relabelled("t2", "fix-anchors", &[]),
            status("t2", "working"),
            status("t2", "blocked"),
        ],
        ..FakeHc::default()
    };

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, []);
}

#[test]
fn a_demos_watcher_takes_a_worker_from_labels_the_demo_set() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            relabelled("t2", "fix-anchors", &[(DEMO_LABEL, "1")]),
            status("t2", "working"),
            status("t2", "blocked"),
        ],
        ..FakeHc::default()
    };

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::NeedsYou]);
}

#[test]
fn a_demos_watcher_reports_a_worker_the_demo_started() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    started(folder.path(), "alpha");

    let (_, news) = watch_a_snapshot_of(folder.path(), vec![killed("t2", "alpha", true)]);

    assert_eq!(news.len(), 1, "{news:?}");
    assert_eq!(news[0].run, "alpha");
    assert_eq!(news[0].kind, Kind::Failed);
}

#[test]
fn a_watcher_outside_a_demo_reports_a_worker_whatever_its_labels() {
    let folder = tempfile::tempdir().unwrap();
    started(folder.path(), "old-run");

    let (_, news) = watch_a_snapshot_of(folder.path(), vec![killed("t2", "old-run", false)]);

    assert_eq!(news.len(), 1, "{news:?}");
    assert_eq!(news[0].run, "old-run");
}
