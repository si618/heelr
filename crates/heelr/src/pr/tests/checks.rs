//! The check for a push, as `pr/pushes.rs` makes it.

use std::cell::Cell;
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use reavr::Over;

use super::*;
use crate::pr::pushes::check;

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
        let fake = Provider::Fake(self.folder.path().to_path_buf());
        let kept = opened.record.folder.parent().unwrap();
        let checked = check(
            kept,
            2 * MINUTE,
            || now,
            |link| {
                let said = fake.pull_request(link);
                during();
                said
            },
        );
        checked.unwrap().asked
    }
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
        thread::sleep(Duration::from_millis(10 * (8 - tick)));
        5 * MINUTE + tick
    };

    let asked: Vec<bool> = thread::scope(|scope| {
        let ask = || {
            barrier.wait();
            let checked = check(kept, 2 * MINUTE, clock, |link| fake.pull_request(link));
            checked.unwrap().asked
        };
        let all: Vec<_> = (0..8).map(|_| scope.spawn(ask)).collect();
        all.into_iter().map(|it| it.join().unwrap()).collect()
    });

    assert_eq!(asked.iter().filter(|it| **it).count(), 1);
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
    assert!(why.starts_with("can't read what GitHub said"), "{why}");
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
fn a_pull_request_removed_during_a_check_is_not_written_again() {
    let site = Site::new();
    let opened = site.open_at(0, 1);
    let kept = opened.record.folder.parent().unwrap();

    site.check_while(&opened, 2 * MINUTE, || fs::remove_dir_all(kept).unwrap());

    assert!(!kept.exists());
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
