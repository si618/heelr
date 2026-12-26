//! The runs that are over, and the runs and news that stay.

use super::*;

#[test]
fn clean_lists_what_the_runs_that_are_over_left_and_removes_nothing_until_told() {
    let (state, space) = space();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        cleaned,
        Cleaned {
            schema: 1,
            space: "sp1".to_string(),
            space_name: None,
            removed: false,
            changed: false,
            removing: false,
            failed: None,
            runs: vec!["old".to_string(), "older".to_string()],
            news: 2,
            progress: 4,
            sessions: 2,
            briefs: 2,
            reviews: vec![],
            refs: 0,
            review_sessions: 0,
            closed: vec![],
            demos: Vec::new(),
            learnings: vec![],
            log: 0,
            done: vec![],
            items: cleaned.items.clone(),
        }
    );
    assert_eq!(runs_of(&space.news()), ["old", "live", "older"]);
    assert_eq!(runs_of(&space.progress()).len(), 6);
    assert_eq!(runs_of(&space.sessions()).len(), 3);
    assert!(space.brief("old").exists());
}

#[test]
fn clean_lists_no_run_for_the_drovers_end_and_keeps_its_news() {
    let (state, space) = space();
    let ended = News::drover_ended(1, "t1", "exited with code 0".to_string());
    space.news().append(&ended).unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["old", "older"]);
    assert_eq!(cleaned.news, 2);
    let kept = space.news().read::<News>().unwrap().records;
    assert_eq!(kept.last(), Some(&ended));
    assert_eq!(runs_of(&space.news()), ["live"]);
}

#[test]
fn clean_removes_what_the_runs_that_are_over_left_and_keeps_the_live_runs() {
    let (state, space) = space();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert!(cleaned.removed);
    assert_eq!(cleaned.runs, ["old", "older"]);
    assert_eq!(runs_of(&space.news()), ["live"]);
    assert_eq!(runs_of(&space.progress()), ["live", "live"]);
    assert_eq!(runs_of(&space.sessions()), ["live"]);
    assert_eq!(names(&space.briefs()).unwrap(), ["live.md"]);
}

#[test]
fn clean_leaves_the_learnings_of_the_runs_that_are_over_alone() {
    let (state, space) = space();
    let learned = Learning {
        id: "L1".to_string(),
        at: 5,
        role: Some(Role::Worker),
        run: Some("old".to_string()),
        review: None,
        round: None,
        reviewer: None,
        address: Some("t9".to_string()),
        session: None,
        folder: PathBuf::from("/work"),
        about: None,
        happened: "the brief named a file that isn't there".to_string(),
        helped: "a brief that names the folder".to_string(),
    };
    space.learnings().append(&learned).unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["old", "older"]);
    let kept = space.learnings().read::<Learning>().unwrap().records;
    assert_eq!(kept, [learned]);
}

#[test]
fn forget_runs_leaves_the_lines_of_a_run_it_was_not_given() {
    let (_state, space) = space();
    left(&space, "started-since", Kind::WorkingAgain, 7);

    forget_runs(&space, &["old".to_string(), "older".to_string()], &[], NOW).unwrap();

    assert_eq!(runs_of(&space.news()), ["live", "started-since"]);
    assert_eq!(
        runs_of(&space.progress()),
        ["live", "live", "started-since", "started-since"]
    );
    assert_eq!(runs_of(&space.sessions()), ["live", "started-since"]);
}

#[test]
fn forget_runs_keeps_what_a_run_started_again_wrote_since_the_sweep_began() {
    let (_state, space) = space();
    left(&space, "old", Kind::WorkingAgain, NOW);

    let runs = ["old".to_string(), "older".to_string()];

    forget_runs(&space, &runs, &runs, NOW).unwrap();

    assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "old.md"]);
    assert_eq!(runs_of(&space.news()), ["live", "old"]);
    assert_eq!(runs_of(&space.progress()), ["live", "live", "old", "old"]);
    assert_eq!(runs_of(&space.sessions()), ["live", "old"]);
}

#[test]
fn clean_finds_nothing_once_it_has_removed_everything() {
    let (state, _space) = space();
    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    let again = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert!(again.is_empty(), "{again:?}");
    assert_eq!(
        (again.news, again.progress, again.sessions, again.briefs),
        (0, 0, 0, 0)
    );
}

#[test]
fn clean_keeps_a_run_that_waits_on_the_engineer() {
    let (state, space) = space();
    // A run that failed in the last day is still in the inbox.
    left(&space, "failed", Kind::Failed, NOW - 1);

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["old", "older"]);
    assert_eq!(runs_of(&space.news()), ["live", "failed"]);
    assert!(space.brief("failed").exists());
}

#[test]
fn clean_keeps_a_run_whose_worker_a_submission_waits_for() {
    let (state, space) = space();
    waiting::keep(
        &space,
        &Waiting {
            worktree: "old".to_string(),
            root: PathBuf::from("/work/old"),
            submission: "S1".to_string(),
            round: 1,
            run: "old".to_string(),
            pointer: "read it".to_string(),
            at: 7,
        },
    )
    .unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["older"]);
    assert_eq!(runs_of(&space.news()), ["old", "live"]);
}

#[test]
fn clean_keeps_a_run_the_engineer_has_something_to_submit_to() {
    let (state, repo, space) = crate::reviewer::fixture::reviewed();
    left(&space, "old", Kind::Approved, 5);
    left(&space, "older", Kind::Approved, 4);
    crate::fixes::fixture::deliver(&space, "old", repo.path(), 6);
    let said = crate::comments::Said {
        body: "name this".to_string(),
        ..crate::comments::Said::default()
    };
    crate::comments::add(&space, repo.path(), said, 7).unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["older"]);
    assert_eq!(runs_of(&space.news()), ["old"]);
    assert!(space.brief("old").exists());
}

#[test]
fn clean_removes_a_brief_that_no_log_names_a_run_for() {
    let (state, space) = space();
    fs::write(space.brief("never-started"), "do it").unwrap();
    fs::write(space.brief("refused.7-12"), "do it").unwrap();
    fs::write(space.briefs().join("notes.txt"), "kept").unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        cleaned.runs,
        ["never-started", "old", "older", "refused.7-12"]
    );
    assert_eq!(cleaned.briefs, 4);
    assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "notes.txt"]);
}

#[test]
fn clean_hidden_removes_what_is_older_than_its_days_without_being_told_twice() {
    let (state, space) = aged_space();

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert!(cleaned.removed);
    assert_eq!(cleaned.runs, ["old", "older"]);
    assert_eq!(runs_of(&space.news()), ["live"]);
    assert_eq!(names(&space.briefs()).unwrap(), ["live.md"]);
}

#[test]
fn clean_hidden_keeps_a_run_with_news_as_new_as_its_days() {
    let (state, space) = aged_space();
    let since = NOW - 7 * DAY;
    left(&space, "shown", Kind::Approved, since);
    brief_written(&space, "shown", 1);
    left(&space, "hidden", Kind::Approved, since - 1);
    brief_written(&space, "hidden", 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.runs, ["hidden", "old", "older"]);
    assert_eq!(runs_of(&space.news()), ["live", "shown"]);
    assert_eq!(runs_of(&space.progress()).len(), 4);
    assert_eq!(runs_of(&space.sessions()), ["live", "shown"]);
    assert!(space.brief("shown").exists());
}

#[test]
fn clean_hidden_keeps_every_line_of_a_run_whose_newest_is_new() {
    let (state, space) = aged_space();
    left(&space, "old", Kind::Approved, NOW - 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.runs, ["older"]);
    assert_eq!(runs_of(&space.news()), ["old", "live", "old"]);
}

#[test]
fn clean_hidden_keeps_a_brief_written_within_its_days_that_no_log_names_a_run_for() {
    let (state, space) = aged_space();
    fs::write(space.brief("starting"), "do it").unwrap();
    brief_written(&space, "starting", NOW - 1);
    fs::write(space.brief("never-started"), "do it").unwrap();
    brief_written(&space, "never-started", 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.runs, ["never-started", "old", "older"]);
    assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "starting.md"]);
}
