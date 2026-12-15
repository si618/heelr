//! A run that `heelr run done` ended, which stays for an hour after its news.

use super::*;

#[test]
fn clean_keeps_the_done_news_of_a_run_done_less_than_an_hour_ago() {
    let (state, space) = done_at(NOW - 1);

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, [] as [&str; 0]);
    assert_eq!(cleaned.done, ["finished"]);
    let news = space.news().read::<News>().unwrap().records;
    let last = news.iter().rfind(|told| told.run == "finished");
    assert_eq!(last.map(|told| told.kind), Some(Kind::Done));
}

#[test]
fn clean_removes_a_done_run_once_its_done_news_is_an_hour_old() {
    let (state, space) = done_at(NOW - DONE_KEPT_MS);

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.runs, ["finished"]);
    assert_eq!(cleaned.done, [] as [&str; 0]);
    assert_eq!(runs_of(&space.news()), ["live"]);
}

#[test]
fn clean_hidden_keeps_a_run_done_less_than_an_hour_ago_whatever_its_days() {
    let (state, space) = done_at(NOW);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 0, NOW).unwrap();

    assert_eq!(cleaned.done, ["finished"]);
    assert_eq!(runs_of(&space.news()), ["live", "finished", "finished"]);
}

#[test]
fn clean_hidden_removes_a_done_run_once_its_news_is_older_than_its_days() {
    let (state, space) = done_at(NOW - DAY - 1);
    brief_written(&space, "finished", NOW - DAY - 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 1, NOW).unwrap();

    assert_eq!(cleaned.runs, ["finished"]);
    assert_eq!(runs_of(&space.news()), ["live"]);
}

#[test]
fn lately_done_leaves_a_run_whose_newest_news_is_not_done() {
    let told = |at, kind| News {
        at,
        kind,
        run: "reused".to_string(),
        address: "t9".to_string(),
        detail: None,
    };
    let news = [told(NOW - 2, Kind::Done), told(NOW - 1, Kind::Failed)];

    let done = lately_done(&news, NOW);

    assert_eq!(done, BTreeSet::new());
}

#[test]
fn leftovers_leaves_out_a_run_done_less_than_an_hour_ago() {
    let (_state, space) = done_at(NOW);
    let news = space.news().read::<News>().unwrap().records;

    let count = leftovers(&space, &kept(&[], &[], &[], &news, NOW)).unwrap();

    // `live` has no terminal here, so it's the one leftover.
    assert_eq!(count, 1);
}
