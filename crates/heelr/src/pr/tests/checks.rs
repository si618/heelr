//! The check for a push, as `pr/pushes.rs` makes it.

use std::cell::Cell;
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use reavr::Over;

use super::*;
use crate::pr::pushes::{Asks, check};

const MINUTE: u64 = 60_000;

impl Site {
    /// Opens the pull request at `now`, when GitHub counts `commits` commits in it.
    fn open_at(&self, now: u64, commits: u32) -> Opened {
        self.now.store(now, Ordering::Relaxed);
        self.says(|it| it["commits"] = json!(commits));
        self.open()
    }

    /// Pushes another commit, after which GitHub counts `commits`.
    fn push_another(&self, commits: u32) {
        commit_file(&self.author(), &format!("{commits}.txt"), "more\n");
        self.push();
        self.says(|it| it["commits"] = json!(commits));
    }

    /// Checks the pull request at `now`, and gives whether GitHub was asked.
    fn check(&self, opened: &Opened, now: u64) -> bool {
        self.check_while(opened, now, || {})
    }

    /// Checks it at `now`, and runs `during` once GitHub has answered and before that's kept.
    fn check_while(&self, opened: &Opened, now: u64, during: impl FnOnce()) -> bool {
        self.ask(opened, Asks::WhenDue, now, during, || {})
    }

    /// Presses `Refresh` at `now`, and gives whether GitHub was asked.
    fn refresh(&self, opened: &Opened, now: u64) -> bool {
        self.ask(opened, Asks::AtOnce, now, || {}, || {})
    }

    /// Checks it, and runs `during` before the pull request's answer is kept, and `after` before
    /// the checks' answer is.
    fn ask(
        &self,
        opened: &Opened,
        asks: Asks,
        now: u64,
        during: impl FnOnce(),
        after: impl FnOnce(),
    ) -> bool {
        let fake = Provider::Fake(self.folder.path().to_path_buf());
        let checked = check(
            opened.record.folder.parent().unwrap(),
            2 * MINUTE,
            asks,
            || now,
            |link| {
                let said = fake.pull_request(link);
                during();
                said
            },
            |link, commit| {
                let read = fake.checks(link, commit);
                after();
                read
            },
        );
        checked.unwrap().asked
    }

    /// Where GitHub's answer for the checks of the pull request's commit is.
    fn checks_file(&self) -> PathBuf {
        let head = git::commit(&self.bare(), "refs/pull/1/head").unwrap();
        let site = self.folder.path().join("contoso").join("site");
        site.join("checks").join(format!("{}.json", head.unwrap()))
    }

    /// Writes GitHub's answer for the checks of the pull request's commit: one for each
    /// conclusion, or one that can't be read for `None`.
    fn gives_checks(&self, conclusions: Option<&[&str]>) {
        let nodes = conclusions.map(|all| {
            let run = |(n, it): (usize, &&str)| {
                json!({
                    "__typename": "CheckRun", "name": format!("check {n}"), "status": "COMPLETED",
                    "conclusion": it, "checkSuite": {"workflowRun": null},
                })
            };
            all.iter().enumerate().map(run).collect::<Vec<_>>()
        });
        let text = nodes.map_or_else(
            || "{".to_string(),
            |nodes| {
                let contexts = json!({"pageInfo": {"hasNextPage": false}, "nodes": nodes});
                let object = json!({"statusCheckRollup": {"contexts": contexts}});
                let repository = json!({"visibility": "PUBLIC", "object": object});
                json!({"data": {"repository": repository}}).to_string()
            },
        );
        state::write_whole(&self.checks_file(), &text).unwrap();
    }

    /// Makes GitHub's answer for the checks wait until the test opens the pipe this gives.
    #[cfg(unix)]
    fn holds_checks(&self) -> PathBuf {
        let pipe = self.checks_file();
        fs::create_dir_all(pipe.parent().unwrap()).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        pipe
    }
}

/// What each check kept for `opened` came to, or `None` when none are.
fn said_checks(opened: &Opened) -> Option<Vec<String>> {
    let checks = pushes_of(opened).checks?;
    Some(checks.list.into_iter().map(|check| check.says).collect())
}

fn said(all: &[&str]) -> Option<Vec<String>> {
    Some(all.iter().map(ToString::to_string).collect())
}

fn pushes_of(opened: &Opened) -> Pushes {
    diff_of(opened).pushes.unwrap()
}

/// How long after the last check the next is due, in minutes.
fn waits(opened: &Opened) -> Option<u64> {
    let pushes = pushes_of(opened);
    pushes.next.map(|next| (next - pushes.asked) / MINUTE)
}

/// Takes away what's kept of the checks, as for a review from before Heelr kept any.
fn forget(opened: &Opened) {
    fs::remove_file(opened.record.folder.with_file_name("pushes.json")).unwrap();
}

const fn pushed(commits: Option<u32>, forced: bool) -> Option<Pushed> {
    Some(Pushed { commits, forced })
}

#[test]
fn opening_counts_as_a_check_and_the_next_is_due_two_minutes_later() {
    let site = Site::new();
    let opened = site.open_at(0, 1);

    assert!(!site.check(&opened, 2 * MINUTE - 1));
    assert!(site.check(&opened, 2 * MINUTE));
    assert!(!site.check(&opened, 2 * MINUTE));
    assert_eq!(pushes_of(&opened).new, None);
    assert_eq!(waits(&opened), Some(2));
}

#[test]
fn a_clock_that_was_set_back_makes_a_check_due() {
    let site = Site::new();
    let opened = site.open_at(60 * MINUTE, 1);

    assert!(site.check(&opened, MINUTE));
}

#[test]
fn checks_at_once_ask_once() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let kept = opened.record.folder.parent().unwrap();
    let fake = Provider::Fake(site.folder.path().to_path_buf());
    let barrier = Barrier::new(8);
    let ticks = AtomicU64::new(0);
    // The first to read the clock is the last to go on, so its time is older than another's.
    let clock = || {
        let tick = ticks.fetch_add(1, Ordering::Relaxed);
        thread::sleep(Duration::from_millis(10 * 8_u64.saturating_sub(tick)));
        5 * MINUTE + tick
    };

    for asks in [Asks::WhenDue, Asks::AtOnce] {
        forget(&opened);
        ticks.store(0, Ordering::Relaxed);
        let requests = AtomicU64::new(0);
        let asked: Vec<bool> = thread::scope(|scope| {
            let ask = || {
                barrier.wait();
                let pull = |link: &Link| {
                    requests.fetch_add(1, Ordering::Relaxed);
                    fake.pull_request(link)
                };
                let checks = |link: &Link, commit: &str| {
                    requests.fetch_add(1, Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(200));
                    fake.checks(link, commit)
                };
                let checked = check(kept, 2 * MINUTE, asks, clock, pull, checks);
                // A press that waited has the other's answer, with the checks in it.
                let read = said_checks(&opened).is_some();
                (checked.unwrap().asked, read)
            };
            let all: Vec<_> = (0..8).map(|_| scope.spawn(ask)).collect();
            all.into_iter()
                .map(|it| it.join().unwrap())
                .map(|(asked, read)| {
                    assert!(read || asks == Asks::WhenDue);
                    asked
                })
                .collect()
        });

        assert_eq!(asked.iter().filter(|it| **it).count(), 1, "{asks:?}");
        assert_eq!(requests.into_inner(), 2, "{asks:?}");
    }
}

#[test]
fn each_push_adds_to_the_count_and_opens_no_round_until_the_link_is_opened() {
    let site = Site::new();
    let opened = site.open_at(0, 1);

    site.push_another(2);
    site.check(&opened, 2 * MINUTE);
    let first = pushes_of(&opened).new;
    site.push_another(3);
    site.check(&opened, 4 * MINUTE);
    let second = diff_of(&opened);
    let again = site.open_at(5 * MINUTE, 3);

    assert_eq!(first, pushed(Some(1), false));
    assert_eq!(second.pushes.unwrap().new, pushed(Some(2), false));
    assert_eq!(second.rounds.len(), 1);
    assert_eq!((again.round, pushes_of(&again).new), (2, None));
}

#[test]
fn a_push_that_replaces_commits_is_a_force_push_of_no_known_count() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let amend = ["commit", "--quiet", "--amend", "-m", "again"];
    git_run(&site.author(), &amend);
    site.push();
    site.says(|it| it["commits"] = json!(1));

    site.check(&opened, 2 * MINUTE);

    assert_eq!(pushes_of(&opened).new, pushed(None, true));
}

#[test]
fn a_push_onto_another_base_branch_has_no_known_count() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    site.push_another(2);
    site.says(|it| {
        it["commits"] = json!(9);
        it["base"]["ref"] = json!("release");
    });

    site.check(&opened, 2 * MINUTE);

    assert_eq!(pushes_of(&opened).new, pushed(None, false));
}

#[test]
fn a_commit_fetched_after_github_answered_leaves_the_count_unknown() {
    let site = Site::new();
    let stale = git::commit(&site.bare(), "refs/pull/1/head").unwrap();
    site.push_another(2);
    site.says(|it| {
        it["commits"] = json!(1);
        it["head"]["sha"] = json!(stale);
    });
    let opened = site.open();
    let before = pushes_of(&opened).new;
    site.push_another(3);

    site.check(&opened, 5 * MINUTE);

    assert_eq!(before, None);
    assert_eq!(pushes_of(&opened).new, pushed(None, false));
}

#[test]
fn a_pull_request_that_is_over_is_not_asked_about_until_it_is_opened() {
    for (merged_at, over) in [
        (json!("2027-01-01T00:00:00Z"), Over::Merged),
        (json!(null), Over::Closed),
    ] {
        let site = Site::new();
        let opened = site.open_at(0, 1);
        site.says(|it| {
            it["state"] = json!("closed");
            it["merged_at"] = merged_at;
        });

        site.check(&opened, 2 * MINUTE);

        let pushes = pushes_of(&opened);
        assert_eq!((pushes.over, pushes.next), (Some(over), None));
        assert!(!site.check(&opened, 600 * MINUTE));
        let again = site.open_at(601 * MINUTE, 1);
        assert_eq!((pushes_of(&again).over, waits(&again)), (None, Some(2)));
    }
}

#[test]
fn each_failure_waits_longer_up_to_an_hour_and_an_answer_goes_back_to_two_minutes() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let answer = site.folder.path().join("contoso/site/1.json");
    fs::write(&answer, "{").unwrap();
    let mut now = 2 * MINUTE;
    let mut waited = Vec::new();

    for _ in 0..6 {
        assert!(site.check(&opened, now));
        waited.push(waits(&opened).unwrap());
        now = pushes_of(&opened).next.unwrap();
    }
    let why = pushes_of(&opened).why.unwrap();
    site.says(|_| {});
    site.check(&opened, now);
    let answered = (waits(&opened), pushes_of(&opened).why);
    fs::write(&answer, "{").unwrap();
    site.check(&opened, now + 2 * MINUTE);
    let late = pushes(&opened.record.folder, "", now + 60 * MINUTE).why;

    assert_eq!(late.as_ref(), Some(&why));
    assert_eq!(waited, [4, 8, 16, 32, 60, 60]);
    assert!(why.starts_with("can't read GitHub's answer"), "{why}");
    assert_eq!(answered, (Some(2), None));
    assert_eq!(waits(&opened), Some(4));
}

#[test]
fn a_check_that_is_stopped_midway_makes_the_next_wait_longer() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let during = Cell::new(None);

    site.check_while(&opened, 2 * MINUTE, || during.set(waits(&opened)));

    assert_eq!(during.get(), Some(4));
}

#[test]
fn a_check_with_no_answer_says_so_after_a_minute_until_one_is_answered() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let why = |now| pushes(&opened.record.folder, "", now).why;
    let pushes_file = opened.record.folder.with_file_name("pushes.json");
    // What's kept while a check runs is what a check that was stopped leaves.
    let stop = |now| {
        let mut left = String::new();
        let asked = site.check_while(&opened, now, || {
            left = fs::read_to_string(&pushes_file).unwrap();
        });
        assert!(asked);
        fs::write(&pushes_file, left).unwrap();
    };
    let late = Some("GitHub didn't answer in time".to_string());

    stop(2 * MINUTE);
    let running = why(3 * MINUTE - 1);
    let stopped = why(3 * MINUTE);
    stop(6 * MINUTE);
    let running_again = why(6 * MINUTE);
    site.check(&opened, 14 * MINUTE);

    assert_eq!(running, None);
    assert_eq!(stopped, late);
    assert_eq!(running_again, late);
    assert_eq!(why(60 * MINUTE), None);
}

#[test]
fn a_repository_that_is_private_or_gone_stops_the_checks_and_keeps_the_review() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let stopped = |why: &str| {
        forget(&opened);
        assert!(site.check(&opened, 10 * MINUTE));
        let diff = diff_of(&opened);
        let pushes = diff.pushes.unwrap();
        let said = pushes.why.unwrap();
        assert!(said.contains(why), "{said}");
        assert_eq!(pushes.next, None, "{why}");
        assert_eq!(diff.files.len(), 1);
        assert!(!site.check(&opened, 600 * MINUTE));
    };

    site.says(|it| it["base"]["repo"]["private"] = json!(true));
    stopped("contoso/site is private");
    fs::remove_file(site.folder.path().join("contoso/site/1.json")).unwrap();
    stopped("has no pull request contoso/site#1");
}

/// GitHub sends a request for the old name on to the repository, so its answer has the new one.
#[test]
fn a_repository_that_was_renamed_is_still_checked_at_its_old_name() {
    for opened_as in ["contoso/shop", "contoso/site"] {
        let site = Site::new();
        site.says(|it| it["base"]["repo"]["full_name"] = json!(opened_as));
        let opened = site.open();
        site.push_another(2);
        site.says(|it| it["base"]["repo"]["full_name"] = json!("contoso/shop"));

        assert!(site.check(&opened, 3 * MINUTE), "{opened_as}");

        let Pushes { new, next, .. } = pushes_of(&opened);
        let heard = (pushed(None, false), Some(5 * MINUTE));
        assert_eq!((new, next), heard, "{opened_as}");
    }
}

#[test]
fn a_pull_request_opened_during_a_check_keeps_what_that_read() {
    let site = Site::new();
    let opened = site.open_at(0, 1);

    site.check_while(&opened, 2 * MINUTE, || {
        site.push_another(2);
        site.open_at(3 * MINUTE, 2);
    });

    let pushes = pushes_of(&opened);
    assert_eq!((pushes.asked, pushes.new), (3 * MINUTE, None));
}

#[test]
fn a_pull_request_removed_during_a_check_is_not_written_again_or_asked_about() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let kept = opened.record.folder.parent().unwrap();
    let remove = || fs::remove_dir_all(kept).unwrap();
    let mut read = false;

    site.ask(&opened, Asks::WhenDue, 2 * MINUTE, remove, || read = true);

    assert!(!kept.exists());
    assert!(!read);
}

#[test]
fn a_review_from_before_the_checks_says_there_is_a_push_and_not_its_count() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    forget(&opened);
    site.push_another(2);

    assert!(site.check(&opened, 1));

    assert_eq!(pushes_of(&opened).new, pushed(None, false));
}

#[test]
fn opening_reads_the_checks_and_opens_without_them_when_they_cant_be_read() {
    let site = Site::new();
    site.gives_checks(None);

    let opened = site.open_at(0, 1);
    let unread = pushes_of(&opened);
    site.gives_checks(Some(&["FAILURE"]));
    site.open_at(1, 1);

    let why = unread.checks_why.unwrap();
    assert!(why.starts_with("can't read GitHub's answer"), "{why}");
    assert_eq!((unread.checks, unread.why), (None, None));
    assert_eq!(said_checks(&opened), said(&["failed"]));
    assert_eq!(pushes_of(&opened).checks_why, None);
}

#[test]
fn a_check_reads_the_checks_of_the_latest_round_and_not_of_a_push_that_waits() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let before = said_checks(&opened);
    site.gives_checks(Some(&["SUCCESS"]));
    site.push_another(2);
    site.gives_checks(Some(&["FAILURE"]));

    site.check(&opened, 2 * MINUTE);
    let waiting = (said_checks(&opened), pushes_of(&opened).new);
    site.open_at(3 * MINUTE, 2);
    let shown = said_checks(&opened);
    site.gives_checks(Some(&["SKIPPED"]));
    site.check(&opened, 5 * MINUTE);

    assert_eq!(before, said(&[]));
    assert_eq!(waiting, (said(&["passed"]), pushed(Some(1), false)));
    assert_eq!(shown, said(&["failed"]));
    assert_eq!(said_checks(&opened), said(&["skipped"]));
}

#[test]
fn checks_of_another_commit_are_never_given() {
    let site = Site::new();
    let opened = site.open_at(0, 1);

    let of_another = pushes(&opened.record.folder, "another", 0);

    assert_eq!(said_checks(&opened), said(&[]));
    assert_eq!(of_another.checks, None);
}

#[test]
fn a_push_is_reported_when_the_checks_cant_be_read_and_the_old_ones_go() {
    let site = Site::new();
    site.gives_checks(Some(&["SUCCESS"]));
    let opened = site.open_at(0, 1);
    site.gives_checks(None);
    site.push_another(2);

    site.check(&opened, 2 * MINUTE);

    let pushes = pushes_of(&opened);
    assert_eq!((pushes.new, pushes.why), (pushed(Some(1), false), None));
    assert_eq!(pushes.checks, None);
    assert!(pushes.checks_why.is_some());
    assert_eq!(waits(&opened), Some(2));
}

#[test]
fn a_check_that_fails_keeps_the_checks_with_the_time_they_were_read() {
    let site = Site::new();
    site.gives_checks(Some(&["SUCCESS"]));
    let opened = site.open_at(7, 1);
    fs::write(site.folder.path().join("contoso/site/1.json"), "{").unwrap();

    site.check(&opened, 2 * MINUTE + 7);

    let pushes = pushes_of(&opened);
    assert_eq!((pushes.asked, pushes.read_at), (2 * MINUTE + 7, Some(7)));
    assert_eq!(said_checks(&opened), said(&["passed"]));
}

#[test]
fn a_check_stopped_before_the_checks_answer_keeps_the_push_and_drops_the_old_checks() {
    let site = Site::new();
    site.gives_checks(Some(&["SUCCESS"]));
    let opened = site.open_at(0, 1);
    site.push_another(2);
    let pushes_file = opened.record.folder.with_file_name("pushes.json");
    let mut left = String::new();
    let keep = || left = fs::read_to_string(&pushes_file).unwrap();
    site.ask(&opened, Asks::WhenDue, 2 * MINUTE, || {}, keep);
    fs::write(&pushes_file, left).unwrap();
    let head = diff_of(&opened).snapshot;
    let at = |now| pushes(&opened.record.folder, &head, now);

    let running = at(3 * MINUTE - 1);
    let stopped = at(3 * MINUTE);

    assert_eq!(running.new, pushed(Some(1), false));
    // The old ones stay until the new ones come, with their own time.
    assert!(running.checks.is_some());
    assert_eq!(running.read_at, Some(0));
    assert_eq!((stopped.checks, stopped.why), (None, None));
    let late = Some("GitHub didn't answer in time");
    assert_eq!(stopped.checks_why.as_deref(), late);
}

#[test]
fn a_pull_request_removed_while_its_checks_are_read_is_not_written_again() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let kept = opened.record.folder.parent().unwrap();
    let remove = || fs::remove_dir_all(kept).unwrap();

    site.ask(&opened, Asks::WhenDue, 2 * MINUTE, || {}, remove);

    assert!(!kept.exists());
    assert!(!site.refresh(&opened, 9 * MINUTE));
    assert!(!kept.exists());
}

#[test]
fn a_refresh_asks_at_once_unless_an_answer_is_under_ten_seconds_old() {
    let site = Site::new();
    let opened = site.open_at(0, 1);

    assert!(!site.refresh(&opened, 9_999));
    assert!(site.refresh(&opened, 10_000));
    assert!(!site.refresh(&opened, 19_999));
    assert_eq!(pushes_of(&opened).next, Some(10_000 + 2 * MINUTE));
    // An answer that can't be read is still one. A folder in its place gives none.
    site.gives_checks(None);
    assert!(site.refresh(&opened, 20_000));
    assert!(!site.refresh(&opened, 29_999));
    fs::remove_file(site.checks_file()).unwrap();
    fs::create_dir(site.checks_file()).unwrap();
    assert!(site.refresh(&opened, 30_000));
    assert!(site.refresh(&opened, 30_001));
    let last = pushes_of(&opened);
    assert_eq!((last.read_at, last.checks), (Some(10_000), None));
}

#[test]
fn a_refresh_works_once_it_is_over_and_starts_the_checks_again_only_if_it_reopened() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let answer = site.folder.path().join("contoso/site/1.json");
    site.says(|it| it["state"] = json!("closed"));
    site.check(&opened, 2 * MINUTE);
    site.gives_checks(Some(&["FAILURE"]));

    assert!(site.refresh(&opened, 3 * MINUTE));
    let closed = (pushes_of(&opened).next, said_checks(&opened));
    fs::write(&answer, "{").unwrap();
    assert!(site.refresh(&opened, 4 * MINUTE));
    let failed = pushes_of(&opened).next;
    site.says(|_| {});
    assert!(site.refresh(&opened, 5 * MINUTE));

    assert_eq!(closed, (None, said(&["failed"])));
    assert_eq!(failed, None);
    assert_eq!(pushes_of(&opened).over, None);
    assert_eq!(waits(&opened), Some(2));
}

#[test]
fn a_refresh_that_fails_waits_as_after_a_first_failure() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    fs::write(site.folder.path().join("contoso/site/1.json"), "{").unwrap();
    for now in [2, 6, 14] {
        assert!(site.check(&opened, now * MINUTE));
    }
    let long = waits(&opened);

    // A failure is no answer, so the next press asks again at once.
    assert!(site.refresh(&opened, 15 * MINUTE));
    assert!(site.refresh(&opened, 15 * MINUTE + 1));

    assert_eq!((long, waits(&opened)), (Some(16), Some(4)));
}

#[test]
fn what_an_earlier_heelr_kept_still_counts_a_push_and_gets_its_checks() {
    let site = Site::new();
    site.gives_checks(Some(&["SUCCESS"]));
    let opened = site.open_at(0, 1);
    let file = opened.record.folder.with_file_name("pushes.json");
    let mut old: serde_json::Value = state::read_record(&file).unwrap().unwrap();
    for field in ["answered", "read_at", "checks", "checks_why"] {
        old.as_object_mut().unwrap().remove(field).unwrap();
    }
    fs::write(&file, old.to_string()).unwrap();
    let before = pushes_of(&opened);
    site.push_another(2);

    site.check(&opened, 2 * MINUTE);

    assert_eq!((before.checks, before.checks_why), (None, None));
    assert_eq!(pushes_of(&opened).new, pushed(Some(1), false));
    assert_eq!(said_checks(&opened), said(&["passed"]));
}

#[test]
fn an_answer_counts_from_when_the_checks_came() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let fake = Provider::Fake(site.folder.path().to_path_buf());
    let kept = opened.record.folder.parent().unwrap();
    let now = AtomicU64::new(2 * MINUTE);

    let checks = |link: &Link, commit: &str| {
        now.fetch_add(12_000, Ordering::Relaxed);
        fake.checks(link, commit)
    };
    let clock = || now.load(Ordering::Relaxed);
    let pull = |link: &Link| fake.pull_request(link);
    check(kept, 2 * MINUTE, Asks::WhenDue, clock, pull, checks).unwrap();

    assert_eq!(pushes_of(&opened).read_at, Some(2 * MINUTE + 12_000));
}

#[test]
fn a_refresh_that_waited_takes_the_failure_it_waited_for_and_asks_nothing() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    fs::create_dir_all(site.checks_file()).unwrap();
    let kept = opened.record.folder.parent().unwrap();
    let fake = Provider::Fake(site.folder.path().to_path_buf());
    let looks = AtomicU64::new(0);
    let clock = || {
        looks.fetch_add(1, Ordering::Relaxed);
        MINUTE
    };
    let checks = |link: &Link, commit: &str| {
        // The one that asks looks once, so by the third the other one waits.
        while looks.load(Ordering::Relaxed) < 3 {
            thread::yield_now();
        }
        fake.checks(link, commit)
    };
    let pull = |link: &Link| fake.pull_request(link);
    let refresh = || check(kept, 2 * MINUTE, Asks::AtOnce, clock, pull, checks);

    let asked = thread::scope(|scope| {
        let both = [scope.spawn(refresh), scope.spawn(refresh)];
        both.map(|it| it.join().unwrap().unwrap().asked)
    });

    assert_ne!(asked[0], asked[1]);
    assert!(site.refresh(&opened, MINUTE + 1));
}

#[cfg(unix)]
#[test]
fn opening_dates_the_checks_from_their_answer_and_not_from_its_start() {
    let site = Site::new();
    let pipe = site.holds_checks();
    let provider = Provider::Fake(site.folder.path().to_path_buf());
    let now = AtomicU64::new(MINUTE);
    let clock = || now.load(Ordering::Relaxed);

    let opened = thread::scope(|scope| {
        let opens =
            scope.spawn(|| open(&site.reavr(), &provider, &site.link, &clock, |_, _| false));
        let answer = fs::File::options().write(true).open(&pipe).unwrap();
        now.store(4 * MINUTE, Ordering::Relaxed);
        let none = json!({"visibility": "PUBLIC", "object": {"statusCheckRollup": null}});
        serde_json::to_writer(answer, &json!({"data": {"repository": none}})).unwrap();
        opens.join().unwrap().unwrap()
    });

    let last = pushes_of(&opened);
    assert_eq!((last.asked, last.read_at), (MINUTE, Some(4 * MINUTE)));
}

#[cfg(unix)]
#[test]
fn opening_again_shows_nothing_new_while_github_is_slow_to_give_the_checks() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    site.push_another(2);
    let pipe = site.holds_checks();

    let (during, again) = thread::scope(|scope| {
        let opens = scope.spawn(|| site.open_at(MINUTE, 2));
        let answer = fs::File::options().write(true).open(&pipe).unwrap();
        let during = diff_of(&opened);
        drop(answer);
        (during, opens.join().unwrap())
    });

    assert_eq!((during.round, during.pushes.unwrap().new), (1, None));
    assert_eq!((again.round, pushes_of(&again).new), (2, None));
}

#[test]
fn a_check_keeps_its_step_and_message_and_one_kept_before_them_still_loads() {
    let site = Site::new();
    site.gives_checks(Some(&["FAILURE"]));
    let file = site.checks_file();
    let mut answer: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let node = "/data/repository/object/statusCheckRollup/contexts/nodes/0";
    let node = answer.pointer_mut(node).unwrap();
    let step = |number: u32| json!({"name": "Test", "conclusion": "FAILURE", "number": number});
    node["steps"] = json!({"nodes": [step(1), step(2)]});
    node["title"] = json!("2 tests failed");
    fs::write(&file, answer.to_string()).unwrap();

    let opened = site.open_at(0, 1);

    let new = pushes_of(&opened).checks.unwrap().list.remove(0);
    let kept = opened.record.folder.with_file_name("pushes.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&kept).unwrap()).unwrap();
    let check = old.pointer_mut("/checks/1/list/0").unwrap();
    for field in ["step", "more_steps", "message"] {
        check.as_object_mut().unwrap().remove(field).unwrap();
    }
    fs::write(&kept, old.to_string()).unwrap();
    let old = pushes_of(&opened).checks.unwrap().list.remove(0);
    assert_eq!((new.step.as_deref(), new.more_steps), (Some("Test"), 1));
    assert_eq!(new.message.as_deref(), Some("2 tests failed"));
    assert_eq!((old.step, old.more_steps, old.message), (None, 0, None));
    assert_eq!(old.says, "failed");
}
