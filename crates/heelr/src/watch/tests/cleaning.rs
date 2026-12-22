//! What the watcher removes on its own when the engineer's `clean.auto` is on.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use super::*;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// The time the watcher's clock starts at, long after the news the tests record.
const NOW: u64 = 10 * DAY_MS;

/// Records that the run `name` was approved at `at`, in a terminal that has since gone.
fn approved(space: &Space, name: &str, at: u64) {
    let item = News {
        at,
        run: name.to_string(),
        address: "t9".to_string(),
        ..news(Kind::Approved, None)
    };
    space.news().append(&item).unwrap();
}

/// A state folder whose space `sp1` has news of the run `old` from long ago, and the
/// engineer's settings file beside it, holding `settings`.
fn space_with(settings: &str) -> (TempDir, Space, PathBuf) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    approved(&space, "old", 1);
    let file = state.path().join("settings.json");
    crate::settings::fixture::recorded(&file, settings);
    (state, space, file)
}

/// What a watcher of `sp1` writes when it follows a snapshot and then one heartbeat for
/// each time in `later`, with a clock that reads `NOW` for the line the watcher starts with
/// and for the snapshot, and then those times. `before` runs as the clock is read for each
/// heartbeat.
fn follow(state: &TempDir, settings: Option<&Path>, later: &[u64], before: impl Fn()) -> String {
    let hc = FakeHc {
        events: std::iter::once(Event::Snapshot(vec![drover("t1")]))
            .chain(later.iter().map(|_| Event::Heartbeat))
            .collect(),
        ..FakeHc::default()
    };
    let read = Cell::new(0);
    let clock = || {
        let n = read.replace(read.get() + 1);
        if n < 2 {
            return NOW;
        }
        before();
        later[n - 2]
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        state.path(),
        settings,
        Some("sp1"),
        clock,
        &mut out,
        false,
        |_| false,
    );

    String::from_utf8(out).unwrap()
}

fn runs_told(space: &Space) -> Vec<String> {
    let records = space.news().read::<News>().unwrap().records;
    records
        .into_iter()
        .filter(News::is_of_run)
        .map(|news| news.run)
        .collect()
}

#[test]
fn watch_removes_what_a_finished_run_left_when_clean_auto_is_on() {
    let (state, space, file) = space_with(r#"{"clean": {"auto": true}}"#);

    let out = follow(&state, Some(&file), &[], || {});

    assert_eq!(runs_told(&space), Vec::<String>::new());
    assert!(
        out.contains(
            "`clean.auto` is on: space sp1: removed\n  1 run that is over: old\n    \
             1 piece of news, 0 lines of progress, 0 sessions, 0 briefs\n"
        ),
        "{out}"
    );
}

#[test]
fn watch_removes_nothing_on_its_own_unless_clean_auto_is_on() {
    let (state, space, file) = space_with(r#"{"clean": {"auto": false}}"#);

    let off = follow(&state, Some(&file), &[], || {});
    fs::remove_file(&file).unwrap();
    let unset = follow(&state, Some(&file), &[], || {});

    assert_eq!(runs_told(&space), ["old"]);
    assert!(!off.contains("`clean.auto` is on"), "{off}");
    assert!(!unset.contains("`clean.auto` is on"), "{unset}");
}

#[test]
fn watch_keeps_what_is_as_new_as_the_engineers_days_of_news() {
    let (state, space, file) = space_with(r#"{"clean": {"auto": true}, "news": {"days": 3}}"#);
    approved(&space, "shown", NOW - 3 * DAY_MS);
    approved(&space, "hidden", NOW - 3 * DAY_MS - 1);

    follow(&state, Some(&file), &[], || {});

    assert_eq!(runs_told(&space), ["shown"]);
}

#[test]
fn watch_looks_for_something_to_clean_up_once_in_five_minutes() {
    let (state, space, file) = space_with(r#"{"clean": {"auto": true}}"#);
    // Each watcher cleans up at its first event, and the run is left after that.
    let leave = |run: &'static str| {
        let space = space.clone();
        move || approved(&space, run, 2)
    };

    follow(
        &state,
        Some(&file),
        &[NOW + CLEAN_EVERY_MS - 1],
        leave("early"),
    );
    let early = runs_told(&space);
    follow(&state, Some(&file), &[NOW + CLEAN_EVERY_MS], leave("due"));
    let on_time = runs_told(&space);

    assert_eq!(early, ["early"]);
    assert_eq!(on_time, Vec::<String>::new());
}

#[test]
fn watch_removes_a_closed_space_once_its_files_are_older_than_the_days_of_news() {
    let (state, _space, file) = space_with(r#"{"clean": {"auto": true}}"#);
    let old = Space::new(state.path(), "sp2").unwrap();
    approved(&old, "done", 1);
    let written = std::time::UNIX_EPOCH + std::time::Duration::from_millis(1);
    let log = fs::File::options()
        .write(true)
        .open(old.dir().join("news.jsonl"))
        .unwrap();
    log.set_modified(written).unwrap();
    // This one's log was written when the test ran, which is after the clock's time.
    let new = Space::new(state.path(), "sp3").unwrap();
    approved(&new, "done", 1);

    let out = follow(&state, Some(&file), &[], || {});

    assert!(!old.dir().exists());
    assert!(new.dir().is_dir());
    assert!(
        out.contains("everything left by 1 space that has closed: sp2"),
        "{out}"
    );
}

#[test]
fn watch_removes_its_logs_old_lines_and_writes_no_line_about_them() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let file = state.path().join("settings.json");
    crate::settings::fixture::recorded(&file, r#"{"clean": {"auto": true}}"#);
    logged(&space, 1..=LINES_KEPT as u64 + 2);

    let out = follow(&state, Some(&file), &[], || {});

    let gap = "the last watcher wrote its last line at 1970-01-01 00:00 UTC, 239 hours before this one started";
    assert_eq!(out, format!("watching space sp1\n{gap}\n"));
    let lines = space.watch_log().read::<Logged>().unwrap().records;
    // The newest lines the log keeps include the two this watcher started with.
    assert_eq!(lines.len(), LINES_KEPT);
    assert_eq!(lines[0].text, "line 5");
    assert_eq!(lines.last().unwrap().text, gap);
}

#[test]
fn watch_says_once_that_it_could_not_clean_up_and_carries_on() {
    let (state, space, file) = space_with("{ half");

    let out = follow(&state, Some(&file), &[NOW + CLEAN_EVERY_MS], || {});

    assert_eq!(runs_told(&space), ["old"]);
    assert_eq!(
        out.matches("couldn't clean up on its own").count(),
        1,
        "{out}"
    );
}

#[test]
fn watch_says_as_it_starts_that_a_setting_changed_while_no_watcher_ran() {
    let (state, space, file) = space_with(r#"{"clean": {"auto": false}}"#);
    follow(&state, Some(&file), &[], || {});
    fs::write(&file, r#"{"clean": {"auto": false}, "news": {"days": 2}}"#).unwrap();

    let out = follow(&state, Some(&file), &[], || {});

    let said = "setting: `news.days` changed at the user level from not set to 2, outside `heelr`";
    assert!(out.contains(said), "{out}");
    let news = space.news().read::<News>().unwrap().records;
    assert_eq!(news.last().map(|news| news.kind), Some(Kind::Setting));
}

/// What a watcher writes of the profile files that `follow` saw it compare.
fn profile_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|line| line.contains("agents")).collect()
}

#[test]
fn watch_says_as_it_starts_that_a_profile_file_changed_while_no_watcher_ran() {
    let (state, _space, file) = space_with("{}");
    follow(&state, Some(&file), &[], || {});
    fs::create_dir(state.path().join("agents")).unwrap();
    fs::write(state.path().join("agents").join("pi.toml"), "").unwrap();

    let out = follow(&state, Some(&file), &[], || {});

    let said = profile_lines(&out);
    assert_eq!(said.len(), 1, "{out}");
    assert!(said[0].contains("`agents/pi.toml` was added"), "{out}");
}

#[test]
fn watch_says_that_a_profile_file_changed_while_it_runs() {
    let (state, _space, file) = space_with("{}");
    let agents = state.path().join("agents");
    let later = [NOW + CLEAN_EVERY_MS, NOW + 2 * CLEAN_EVERY_MS];

    let out = follow(&state, Some(&file), &later, || {
        fs::create_dir_all(&agents).unwrap();
        fs::write(agents.join("pi.toml"), "").unwrap();
    });

    assert_eq!(profile_lines(&out).len(), 1, "{out}");
}

#[test]
fn watch_says_once_that_it_could_not_read_the_profile_files_and_carries_on() {
    let (state, _space, file) = space_with("{}");
    fs::write(state.path().join("agents"), "a file where the folder goes").unwrap();

    let out = follow(&state, Some(&file), &[NOW + CLEAN_EVERY_MS], || {});

    let said = profile_lines(&out);
    assert_eq!(said.len(), 1, "{out}");
    assert!(
        said[0].contains("couldn't compare the profile files"),
        "{out}"
    );
}
