//! What the page holds: the runs, the drover, and the news.

use super::*;

#[test]
fn page_lists_the_spaces_runs_by_name_with_status_and_latest_progress() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().progress();
    log.append(&progress("fix-anchors", 1, "Reading", Some(10)))
        .unwrap();
    log.append(&progress("fix-anchors", 2, "Moved two", Some(40)))
        .unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), 99).unwrap();

    assert_eq!(
        page.runs,
        [
            Run {
                name: "add-tests".to_string(),
                worker: seat("blocked"),
                progress: None,
            },
            Run {
                name: "fix-anchors".to_string(),
                worker: seat("working"),
                progress: Some(progress("fix-anchors", 2, "Moved two", Some(40))),
            },
        ]
    );
    assert_eq!(page.space, "sp1");
    assert_eq!(page.at, 99);
}

#[test]
fn page_keeps_a_run_whose_terminal_has_gone() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().progress();
    log.append(&progress("abandoned", 5, "Finished", Some(100)))
        .unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), 0).unwrap();

    let names: Vec<_> = page.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["abandoned", "add-tests", "fix-anchors"]);
    assert_eq!(page.runs[0].worker, None);
    assert_eq!(
        page.runs[0].progress,
        Some(progress("abandoned", 5, "Finished", Some(100)))
    );
}

#[test]
fn page_drops_a_gone_run_a_day_after_its_last_progress() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().progress();
    log.append(&progress("stale-run", 1_000, "Finished", Some(100)))
        .unwrap();
    log.append(&progress("fresh-run", 1_001, "Finished", Some(100)))
        .unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), RUN_KEPT_MS + 1_001).unwrap();

    let names: Vec<_> = page.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["add-tests", "fix-anchors", "fresh-run"]);
}

#[test]
fn page_keeps_a_live_run_however_old_its_progress_is() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().progress();
    log.append(&progress("fix-anchors", 1, "Reading", Some(10)))
        .unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), RUN_KEPT_MS * 9).unwrap();

    assert_eq!(page.runs[1].name, "fix-anchors");
    assert_eq!(
        page.runs[1].progress,
        Some(progress("fix-anchors", 1, "Reading", Some(10)))
    );
}

#[test]
fn page_keeps_a_gone_run_that_made_news_lately_and_never_reported_progress() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    log.append(&news(1_000, Kind::Ready, "stale-run", None))
        .unwrap();
    log.append(&news(1_001, Kind::Ready, "quiet-run", None))
        .unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), RUN_KEPT_MS + 1_001).unwrap();

    let quiet = page.runs.iter().find(|run| run.name == "quiet-run");
    assert_eq!(
        quiet,
        Some(&Run {
            name: "quiet-run".to_string(),
            worker: None,
            progress: None,
        })
    );
    assert!(page.runs.iter().all(|run| run.name != "stale-run"));
}

#[test]
fn page_of_builds_the_page_from_the_terminals_it_is_given() {
    let folder = tempfile::tempdir().unwrap();
    let live = vec![
        Live {
            role: Some(Role::Drover),
            run: None,
            status: Some(AgentState::Idle),
        },
        Live {
            role: Some(Role::Worker),
            run: Some("fix-anchors".to_string()),
            status: Some(AgentState::Blocked),
        },
        Live {
            role: None,
            run: None,
            status: Some(AgentState::Working),
        },
    ];

    let page = page_of(folder.path(), "sp1", live, 7).unwrap();

    assert_eq!(
        page,
        Page {
            space: "sp1".to_string(),
            at: 7,
            drover: seat("idle"),
            runs: vec![Run {
                name: "fix-anchors".to_string(),
                worker: seat("blocked"),
                progress: None,
            }],
            news: Vec::new(),
            demo: false,
        }
    );
}

#[test]
fn page_reads_the_drovers_status_from_its_terminal() {
    let folder = tempfile::tempdir().unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), 0).unwrap();

    assert_eq!(page.drover, seat("idle"));
}

#[test]
fn page_has_no_drover_when_the_space_has_none() {
    let folder = tempfile::tempdir().unwrap();

    let page = page(&herd(), folder.path(), Some("sp2"), 0).unwrap();

    assert_eq!(page.drover, None);
    assert_eq!(page.runs[0].name, "elsewhere");
}

#[test]
fn page_shows_the_newest_news_first_and_no_more_than_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    let count = NEWS_SHOWN as u64 + 3;
    for at in 1..=count {
        log.append(&news(at, Kind::Ready, "fix-anchors", None))
            .unwrap();
    }

    let page = page(&herd(), folder.path(), Some("sp1"), 0).unwrap();

    assert_eq!(page.news.len(), NEWS_SHOWN);
    assert_eq!(page.news[0].at, count);
    assert_eq!(page.news[NEWS_SHOWN - 1].at, 4);
}

#[test]
fn page_lists_no_run_for_the_drovers_end() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    let ended = News::drover_ended(1_000, "t1", "exited with code 0".to_string());
    log.append(&ended).unwrap();

    let page = page(&herd(), folder.path(), Some("sp1"), 1_001).unwrap();

    assert!(page.runs.iter().all(|run| !run.name.is_empty()), "{page:?}");
    assert_eq!(page.news, [ended]);
}
