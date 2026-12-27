//! What a delivered run waits for while no news says how its review went. The watcher opens
//! each review, one at a time, so a run whose worker delivered might have no round yet. The
//! inbox leaves the run out only while a watcher is there to open one.

use std::cell::OnceCell;

use crate::hc::Role;
use crate::reviewing;
use crate::run::{Progress, last_delivery};
use crate::state::Space;
use crate::status::Entry;
use crate::watch::News;

/// What the item of a delivery whose review hasn't started says to do.
pub(super) const NOT_STARTED: &str = "its review hasn't started: run `heelr up`";

/// [`NOT_STARTED`] while the space is paused.
pub(super) const NOT_STARTED_PAUSED: &str =
    "its review hasn't started: run `heelr resume`, then `heelr up`";

/// Who has to act next on a delivered run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Awaits {
    /// The space's watcher, which opens the review or is running it.
    Watcher,
    /// The run's worker, which has findings to fix: no delivery stands.
    Worker,
    /// Nobody opens the review until the engineer runs `heelr up`.
    Up,
    /// The engineer: the delivery gets no review.
    Engineer,
}

/// Says what each delivered run of a space waits for. It reads nothing until it's asked, and
/// starts git only for a run in a space with no watcher.
pub(crate) struct Unopened<'a> {
    space: &'a Space,
    watched: bool,
    reported: OnceCell<Vec<Progress>>,
}

impl<'a> Unopened<'a> {
    /// For the runs of `space`, whose live terminals are `live`.
    pub(crate) fn of(space: &'a Space, live: &[Entry]) -> Self {
        let watched = live.iter().any(|entry| entry.role == Some(Role::Watch));
        Self {
            space,
            watched,
            reported: OnceCell::new(),
        }
    }

    /// What `run` waits for. `reviewing` says that its last news is that its review starts,
    /// which the watcher records before it opens the round.
    pub(super) fn awaits(&self, run: &str, reviewing: bool) -> Awaits {
        if self.watched {
            return Awaits::Watcher;
        }
        match reviewing::owed_at_start(self.space, run) {
            Ok(None) if reviewing && self.delivered_at(run).is_none() => Awaits::Worker,
            Ok(None) => Awaits::Engineer,
            // A round holds the delivery, so its review is under way.
            Ok(Some(owed)) if reviewing && owed.delivered.is_none() => Awaits::Watcher,
            Ok(Some(_)) => Awaits::Up,
            // The watcher calls a delivery it can't read the rules of ready, and a review it
            // said would start has still not started.
            Err(_) if reviewing => Awaits::Up,
            Err(_) => Awaits::Engineer,
        }
    }

    /// Whether `heelr run start` started a run by the name of `news`'s after it, so the news
    /// is of an earlier run. A log that can't be read says it didn't.
    pub(super) fn started_since(&self, news: &News) -> bool {
        self.reported_since(news).any(|it| it.starts)
    }

    /// When the run of `news` was delivered after it, while that delivery stands. It compares
    /// the work only for a run with such a delivery, because a comparison starts git.
    pub(super) fn delivered_after(&self, news: &News) -> Option<u64> {
        if !self.reported_since(news).any(|it| it.ready) {
            return None;
        }
        self.delivered_at(&news.run)
    }

    /// What the run of `news` reported after it. The log is read once.
    fn reported_since(&self, news: &News) -> impl Iterator<Item = &Progress> {
        self.reported
            .get_or_init(|| {
                let read = self.space.progress().read();
                read.map(|log| log.records).unwrap_or_default()
            })
            .iter()
            .filter(|it| it.run == news.run && it.at > news.at)
    }

    /// When `run` was last delivered, while that delivery stands.
    pub(super) fn delivered_at(&self, run: &str) -> Option<u64> {
        let delivery = last_delivery(self.space, run).ok().flatten();
        delivery.map(|delivered| delivered.at)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::*;
    use crate::git::fixture::{repository, run as git};
    use crate::hc::fake::{FakeHc, reported, terminal};
    use crate::hc::{Detail, ROLE_LABEL, RUN_LABEL, SPACE_LABEL, WATCHED_LABEL};
    use crate::inbox::{Item, Why, inbox};
    use crate::review;
    use crate::run::fixture::started;
    use crate::watch::Kind;

    /// Space `sp1`, whose drover works in `t1`, with a terminal for each of `others`.
    fn space_with(others: Vec<Detail>) -> FakeHc {
        let mut drover = terminal("t1", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]);
        drover.status = Some(reported("working"));
        FakeHc {
            terminals: std::iter::once(drover).chain(others).collect(),
            ..FakeHc::default()
        }
    }

    fn watcher() -> Detail {
        terminal("t9", &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")])
    }

    /// The worker of `run`, which ended its turn in `address`.
    fn done(address: &str, run: &str) -> Detail {
        let labels = [
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "worker"),
            (RUN_LABEL, run),
        ];
        let mut worker = terminal(address, &labels);
        worker.status = Some(reported("done"));
        worker
    }

    /// A repository with work that differs from its base.
    fn work() -> TempDir {
        let repo = repository();
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        repo
    }

    /// A repository with work in it whose settings turn reviews off.
    fn work_with_reviews_off() -> TempDir {
        let repo = repository();
        fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
        git(repo.path(), &["add", ".heelr.json"]);
        git(repo.path(), &["commit", "--quiet", "--message", "settings"]);
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        repo
    }

    /// Records that `run` delivered the work in `folder` at 5.
    fn deliver(root: &Path, run: &str, folder: &Path) -> Space {
        let space = Space::own(root, "sp1").unwrap();
        let delivery = Progress {
            run: run.to_string(),
            at: 5,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(folder.to_path_buf()),
            tree: crate::run::work_tree(&space, folder),
            began: None,
        };
        space.progress().append(&delivery).unwrap();
        space
    }

    /// Records that the worker of run `a` reported `text` at `at`.
    fn report(space: &Space, at: u64, text: &str) {
        let status = Progress {
            run: "a".to_string(),
            at,
            text: text.to_string(),
            done: None,
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        };
        space.progress().append(&status).unwrap();
    }

    /// The worker of `run`, which works in `address`.
    fn working(address: &str, run: &str) -> Detail {
        let mut worker = done(address, run);
        worker.status = Some(reported("working"));
        worker
    }

    fn tell(space: &Space, at: u64, kind: Kind, run: &str, address: &str) {
        let news = News {
            at,
            kind,
            run: run.to_string(),
            address: address.to_string(),
            detail: None,
        };
        space.news().append(&news).unwrap();
    }

    fn items(hc: &FakeHc, root: &Path) -> Vec<Item> {
        inbox(hc, root, Some("sp1"), 9).unwrap().items
    }

    /// Each item's run, why it's there, since when, and what it says.
    fn shown(items: &[Item]) -> Vec<(&str, Why, Option<u64>, Option<&str>)> {
        items
            .iter()
            .map(|item| {
                let run = item.run.as_deref().unwrap_or_default();
                (run, item.why, item.since, item.detail.as_deref())
            })
            .collect()
    }

    #[test]
    fn inbox_leaves_out_three_deliveries_whose_reviews_a_watcher_has_yet_to_open() {
        let state = TempDir::new().unwrap();
        let works = [work(), work(), work()];
        for (run, work) in ["a", "b", "c"].into_iter().zip(&works) {
            deliver(state.path(), run, work.path());
        }
        let hc = space_with(vec![
            watcher(),
            done("t2", "a"),
            done("t3", "b"),
            done("t4", "c"),
        ]);

        assert_eq!(items(&hc, state.path()), []);
    }

    #[test]
    fn inbox_says_a_delivery_is_not_reviewed_while_nothing_watches() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        let hc = space_with(vec![done("t2", "a")]);

        let untold = items(&hc, state.path());
        // The watcher said that the review starts, and ended before it opened the round.
        tell(&space, 6, Kind::Reviewing, "a", "t2");
        let told = items(&hc, state.path());

        let why = "its review hasn't started: run `heelr up`";
        let expected = [("a", Why::NotReviewed, Some(5), Some(why))];
        assert_eq!(shown(&untold), expected);
        assert_eq!(shown(&told), expected);
    }

    #[test]
    fn inbox_leaves_out_a_run_whose_open_round_holds_its_delivery() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::Reviewing, "a", "t2");
        review::start(&space, "sp1", work.path(), None, 7).unwrap();

        assert_eq!(items(&space_with(vec![done("t2", "a")]), state.path()), []);
    }

    #[test]
    fn inbox_calls_a_delivery_that_gets_no_review_ready_while_nothing_watches() {
        let state = TempDir::new().unwrap();
        let (off, plain) = (work_with_reviews_off(), TempDir::new().unwrap());
        deliver(state.path(), "off", off.path());
        deliver(state.path(), "plain", plain.path());
        let hc = space_with(vec![done("t2", "off"), done("t3", "plain")]);

        assert_eq!(
            shown(&items(&hc, state.path())),
            [
                ("off", Why::Ready, None, None),
                ("plain", Why::Ready, None, None)
            ]
        );
    }

    #[test]
    fn inbox_names_resume_first_for_a_delivery_in_a_paused_space_nothing_watches() {
        let (state, work) = (TempDir::new().unwrap(), work());
        deliver(state.path(), "a", work.path());
        crate::pause::fixture::pause(state.path(), "sp1", 7);

        let items = items(&space_with(vec![done("t2", "a")]), state.path());

        assert_eq!(
            shown(&items)[1],
            (
                "a",
                Why::NotReviewed,
                Some(5),
                Some("its review hasn't started: run `heelr resume`, then `heelr up`")
            )
        );
    }

    #[test]
    fn inbox_lists_a_gone_run_whose_review_never_opened_until_a_watcher_is_back() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::Reviewing, "a", "t2");

        let down = items(&space_with(Vec::new()), state.path());
        let up = items(&space_with(vec![watcher()]), state.path());

        assert_eq!(
            shown(&down),
            [("a", Why::NotReviewed, Some(5), Some(NOT_STARTED))]
        );
        assert_eq!(up, []);
    }

    #[test]
    fn inbox_calls_a_gone_run_ready_when_its_review_was_to_start_and_the_rules_give_none() {
        let (state, off) = (TempDir::new().unwrap(), work_with_reviews_off());
        let space = deliver(state.path(), "a", off.path());
        tell(&space, 6, Kind::Reviewing, "a", "t2");

        let items = items(&space_with(Vec::new()), state.path());

        assert_eq!(shown(&items), [("a", Why::Ready, Some(6), None)]);
    }

    #[test]
    fn inbox_leaves_out_a_gone_run_whose_worker_ended_part_way_through_its_fixes() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::Reviewing, "a", "t2");
        report(&space, 7, "fixing F1");

        assert_eq!(items(&space_with(Vec::new()), state.path()), []);
    }

    #[test]
    fn inbox_keeps_how_a_review_ended_when_a_question_starts_the_worker_in_a_new_terminal() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        let hc = space_with(vec![watcher(), done("t5", "a")]);

        let listed = [Kind::Ready, Kind::ReviewStopped, Kind::ConfirmedLate].map(|kind| {
            tell(&space, 6, kind, "a", "t2");
            let items = items(&hc, state.path());
            (items.len(), items[0].why, items[0].address.clone())
        });

        let whys = [Why::Ready, Why::NeedsYou, Why::NeedsYou];
        assert_eq!(listed, whys.map(|why| (1, why, "t5".to_string())));
    }

    #[test]
    fn inbox_keeps_a_late_finding_while_a_worker_in_a_new_terminal_reports_on_its_fix() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::Approved, "a", "t2");
        tell(&space, 7, Kind::ConfirmedLate, "a", "t2");
        report(&space, 8, "fixing F2");
        let hc = space_with(vec![watcher(), working("t7", "a")]);

        let fixing = items(&hc, state.path());
        started(&space, "a", 9);
        let reused = items(&hc, state.path());

        assert_eq!(shown(&fixing), [("a", Why::NeedsYou, Some(7), None)]);
        assert_eq!(reused, [], "another run has the name");
    }

    #[test]
    fn inbox_keeps_a_late_finding_when_its_restarted_worker_reports_that_it_started() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 7, Kind::ConfirmedLate, "a", "t2");
        report(&space, 8, "started");

        let items = items(
            &space_with(vec![watcher(), working("t7", "a")]),
            state.path(),
        );

        assert_eq!(shown(&items), [("a", Why::NeedsYou, Some(7), None)]);
    }

    #[test]
    fn inbox_keeps_a_late_finding_through_what_its_worker_does_until_it_is_settled() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::ConfirmedLate, "a", "t2");
        report(&space, 7, "fixing F2");
        let hc = space_with(vec![watcher(), working("t2", "a")]);
        let mut at = 7;
        let mut listed = |kind: Kind| {
            at += 1;
            tell(&space, at, kind, "a", "t2");
            items(&hc, state.path()).len()
        };

        let stays = [
            Kind::NeedsYou,
            Kind::WorkingAgain,
            Kind::TurnEnded,
            Kind::Failed,
            Kind::WorkingAgain,
        ]
        .map(&mut listed);
        let settled = listed(Kind::ChangesRequested);

        assert_eq!(stays, [1; 5]);
        assert_eq!(settled, 0);
    }

    #[test]
    fn inbox_shows_a_failed_worker_over_a_late_finding_and_the_finding_once_a_gone_one_did_less() {
        let (state, work) = (TempDir::new().unwrap(), work());
        started(&Space::own(state.path(), "sp1").unwrap(), "a", 1);
        let space = deliver(state.path(), "a", work.path());
        // Every run starts, and only a start after the news is another run's.
        let live = space_with(vec![done("t2", "a")]);
        let gone = space_with(Vec::new());
        tell(&space, 6, Kind::ConfirmedLate, "a", "t2");
        tell(&space, 7, Kind::NeedsYou, "a", "t2");

        let left = items(&gone, state.path());
        tell(&space, 8, Kind::Failed, "a", "t2");
        let failed = [&live, &gone].map(|hc| items(hc, state.path())[0].why);

        assert_eq!(shown(&left), [("a", Why::NeedsYou, Some(6), None)]);
        assert_eq!(failed, [Why::Failed; 2]);
    }

    #[test]
    fn inbox_says_a_later_delivery_is_not_reviewed_whatever_the_news_before_it_said() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let hc = space_with(vec![done("t2", "a")]);
        let kinds = [
            Kind::Ready,
            Kind::ReviewStopped,
            Kind::Approved,
            Kind::ConfirmedLate,
            Kind::ChangesRequested,
        ];

        let listed = kinds.map(|kind| {
            // The delivery at 5 is the fix, so the news of the round before it is older.
            let space = deliver(state.path(), "a", work.path());
            tell(&space, 4, kind, "a", "t2");
            items(&hc, state.path())[0].why
        });

        assert_eq!(listed, [Why::NotReviewed; 5]);
    }

    #[test]
    fn inbox_says_a_gone_runs_later_delivery_is_not_reviewed_whatever_the_news_before_it_said() {
        let kinds = [
            Kind::Ready,
            Kind::ReviewStopped,
            Kind::Approved,
            Kind::ConfirmedLate,
            Kind::ChangesRequested,
        ];

        let listed = kinds.map(|kind| {
            let (state, work) = (TempDir::new().unwrap(), work());
            let space = deliver(state.path(), "a", work.path());
            tell(&space, 4, kind, "a", "t2");
            let item = items(&space_with(Vec::new()), state.path()).remove(0);
            (item.why, item.since)
        });

        assert_eq!(listed, [(Why::NotReviewed, Some(5)); 5]);
    }

    #[test]
    fn inbox_calls_a_gone_runs_later_delivery_ready_without_the_news_before_it() {
        let (state, off) = (TempDir::new().unwrap(), work_with_reviews_off());
        let space = deliver(state.path(), "a", off.path());
        tell(&space, 4, Kind::ReviewStopped, "a", "t2");

        let items = items(&space_with(Vec::new()), state.path());

        assert_eq!(shown(&items), [("a", Why::Ready, Some(5), None)]);
    }

    #[test]
    fn inbox_shows_no_late_finding_of_an_earlier_run_on_a_gone_one_that_took_its_name() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let space = deliver(state.path(), "a", work.path());
        tell(&space, 6, Kind::ConfirmedLate, "a", "t2");
        let hc = space_with(Vec::new());

        let before = items(&hc, state.path()).len();
        started(&space, "a", 7);
        let untold = items(&hc, state.path());
        tell(&space, 8, Kind::TurnEnded, "a", "t3");
        let told = items(&hc, state.path());

        assert_eq!(before, 1);
        assert_eq!(untold, []);
        assert_eq!(told, []);
    }

    #[test]
    fn no_review_follows_whether_the_worktree_has_a_round_whatever_listed_the_run() {
        let (state, work) = (TempDir::new().unwrap(), work());
        let inside = work.path().join("deep");
        fs::create_dir(&inside).unwrap();
        let space = deliver(state.path(), "a", &inside);
        let kinds = [
            Kind::TurnEnded,
            Kind::Failed,
            Kind::ReviewStopped,
            Kind::Ready,
        ];
        let listed = |at: u64| {
            kinds.map(|kind| {
                tell(&space, at, kind, "a", "t2");
                let items = items(&space_with(vec![done("t2", "a")]), state.path());
                (items[0].why, items[0].no_review)
            })
        };

        let before = listed(6);
        let waits = {
            tell(&space, 7, Kind::WorkingAgain, "a", "t2");
            let items = items(&space_with(vec![done("t2", "a")]), state.path());
            (items[0].why, items[0].no_review)
        };
        review::start(&space, "sp1", work.path(), None, 8).unwrap();
        let after = listed(8);

        let whys = [Why::TurnEnded, Why::Failed, Why::NeedsYou, Why::Ready];
        assert_eq!(before, whys.map(|why| (why, true)));
        assert_eq!(waits, (Why::NotReviewed, true));
        assert_eq!(after, whys.map(|why| (why, false)));
    }
}
