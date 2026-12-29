//! `heelr status --all`: every space on this machine that has a live drover or herd, or
//! something in its inbox, each as `heelr status` reports it. It only reads: unlike `heelr
//! status`, it starts no watcher. The `heelr` mod's signal reads it for `Space Station`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;

use super::{Report, SCHEMA, gather_from, report_of};
use crate::hc::{Hc, Role, SPACE_LABEL, Seen, WATCHED_LABEL, seen_everywhere, space_shown};
use crate::pause::State;
use crate::state::Space;

/// What `heelr status --all` prints.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllStatus"))]
pub struct All {
    pub schema: u32,
    /// Each space, by id.
    pub spaces: Vec<Report>,
}

impl All {
    /// The spaces as a person reads them in a terminal, with a blank line between them.
    pub fn to_text(&self) -> String {
        if self.spaces.is_empty() {
            return "no space has a live drover or herd, or anything in its inbox".to_string();
        }
        let spaces: Vec<String> = self
            .spaces
            .iter()
            .map(|report| match (&report.error, report.inbox.len()) {
                (Some(error), _) => format!(
                    "space {}\ncouldn't be read: {error}",
                    space_shown(&report.space, report.space_name.as_deref())
                ),
                (None, 0) => report.to_text(),
                (None, waiting) => format!(
                    "{}\n{waiting} in the inbox: run `heelr inbox --space {}`",
                    report.to_text(),
                    report.space
                ),
            })
            .collect();
        spaces.join("\n\n")
    }
}

/// Every space on this machine with a live drover or herd, or something in its inbox, at the
/// time `at`, with `news_days` days of news. A live one that can't be read has why.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the terminals or describe one, and an
/// I/O error when the state folder's spaces can't be listed.
pub fn all(
    hc: &impl Hc,
    root: &Path,
    settings: Option<&Path>,
    news_days: u32,
    at: u64,
) -> anyhow::Result<All> {
    let mut found = by_space(seen_everywhere(hc)?);
    for space in with_state(root)? {
        found.entry(space).or_default();
    }
    let spaces = found
        .into_iter()
        .filter_map(|(space, seen)| {
            let live = seen.iter().any(is_of_a_herd);
            let name = seen.iter().find_map(|seen| seen.detail.space_name());
            let read = gather_from(hc, root, &space, seen)
                .and_then(|gathered| report_of(hc, root, gathered, settings, news_days, at));
            match read {
                Ok(report) => (live || !report.inbox.is_empty()).then_some(report),
                Err(error) => live.then(|| unread(space, name, &error)),
            }
        })
        .collect();
    Ok(All {
        schema: SCHEMA,
        spaces,
    })
}

/// The terminals of `seen` under the space each belongs to. A watcher carries `heelr.space`
/// in place of `herdr.space`, and a terminal with neither is in no space.
fn by_space(seen: Vec<Seen>) -> BTreeMap<String, Vec<Seen>> {
    let mut spaces: BTreeMap<String, Vec<Seen>> = BTreeMap::new();
    for one in seen.into_iter().filter(|one| !one.detail.is_finished()) {
        let labels = &one.detail.labels;
        if let Some(space) = labels
            .get(SPACE_LABEL)
            .or_else(|| labels.get(WATCHED_LABEL))
        {
            spaces.entry(space.clone()).or_default().push(one);
        }
    }
    spaces
}

/// Whether `seen` is a drover's terminal, or one of its herd's.
fn is_of_a_herd(seen: &Seen) -> bool {
    Role::of(&seen.detail.labels).is_some_and(|role| role == Role::Drover || role.is_herd())
}

/// The ids of the spaces with state under `root`. One that points at a demo is left out,
/// because the state it names is the demo's.
fn with_state(root: &Path) -> anyhow::Result<Vec<String>> {
    let folder = match fs::read_dir(root.join("spaces")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        read => read?,
    };
    let mut ids = Vec::new();
    for entry in folder {
        let Ok(id) = entry?.file_name().into_string() else {
            continue;
        };
        if let Ok(space) = Space::own(root, &id)
            && space.dir().is_dir()
            && !space.demo_pointer().exists()
        {
            ids.push(id);
        }
    }
    Ok(ids)
}

/// The entry of a space that couldn't be read, because of `error`.
fn unread(space: String, space_name: Option<String>, error: &anyhow::Error) -> Report {
    Report {
        schema: SCHEMA,
        space,
        space_name,
        terminals: Vec::new(),
        demo: None,
        inbox: Vec::new(),
        news: Vec::new(),
        leftovers: 0,
        log: Vec::new(),
        watcher: None,
        state: State::Down,
        paused_since: None,
        reflect: None,
        error: Some(format!("{error:#}")),
    }
}

#[cfg(test)]
mod tests {
    use std::slice;

    use super::*;
    use crate::hc::fake::{FakeHc, reporting, terminal};
    use crate::hc::{ROLE_LABEL, RUN_LABEL};
    use crate::inbox::Why;
    use crate::run::Progress;
    use crate::state::{Demo, write_whole};
    use crate::watch::{Kind, News};

    /// Space `sp1` with a drover and a worker, space `sp2` with a blocked worker and no
    /// drover, and space `sp3` with a terminal Heelr didn't start.
    fn three_spaces() -> FakeHc {
        let worker = |address, space, run, state| {
            let labels = [
                (SPACE_LABEL, space),
                (ROLE_LABEL, "worker"),
                (RUN_LABEL, run),
            ];
            reporting(address, state, None, &labels)
        };
        FakeHc {
            terminals: vec![
                reporting(
                    "t1",
                    "idle",
                    None,
                    &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
                ),
                worker("t2", "sp1", "fix-anchors", "working"),
                worker("t3", "sp2", "add-tests", "blocked"),
                terminal("t4", &[(SPACE_LABEL, "sp3")]),
            ],
            ..FakeHc::default()
        }
    }

    fn ids(all: &All) -> Vec<&str> {
        all.spaces.iter().map(|one| one.space.as_str()).collect()
    }

    fn news(run: &str, kind: Kind, at: u64) -> News {
        News {
            at,
            kind,
            run: run.to_string(),
            address: "t2".to_string(),
            detail: None,
        }
    }

    /// Records a run of `space` that failed, which its inbox lists for a day.
    fn fail_a_run(root: &Path, space: &str) {
        let log = Space::new(root, space).unwrap().news();
        log.append(&news("gone", Kind::Failed, 5)).unwrap();
    }

    #[test]
    fn all_lists_the_spaces_with_a_drover_or_a_herd_from_one_listing() {
        let state = tempfile::tempdir().unwrap();
        let hc = three_spaces();

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["sp1", "sp2"]);
        assert_eq!(hc.listings.get(), 1);
        assert_eq!(*hc.got.borrow(), ["t1", "t2", "t3", "t4"]);
    }

    #[test]
    fn all_gives_each_space_the_report_heelr_status_gives_it() {
        let state = tempfile::tempdir().unwrap();
        let hc = three_spaces();
        fail_a_run(state.path(), "sp1");

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        let alone = |space| super::super::report(&hc, state.path(), Some(space), 7, 9).unwrap();
        assert_eq!(all.spaces, [alone("sp1"), alone("sp2")]);
        assert_eq!(all.spaces[1].inbox[0].why, Why::NoDrover);
    }

    #[test]
    fn all_starts_no_watcher_and_writes_nothing() {
        let state = tempfile::tempdir().unwrap();
        let hc = three_spaces();

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert!(hc.programs.borrow().is_empty());
        assert_eq!(all.spaces[0].watcher, None);
        assert_eq!(fs::read_dir(state.path()).unwrap().count(), 0);
    }

    #[test]
    fn all_lists_a_space_with_no_terminal_only_while_something_waits_there() {
        let state = tempfile::tempdir().unwrap();
        fail_a_run(state.path(), "closed");
        let quiet = Space::new(state.path(), "quiet").unwrap().news();
        quiet.append(&news("over", Kind::Done, 5)).unwrap();

        let all = all(&FakeHc::default(), state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["closed"]);
        assert_eq!(all.spaces[0].inbox[0].why, Why::Failed);
    }

    #[test]
    fn all_leaves_out_a_space_with_a_watcher_alone() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
            )],
            ..FakeHc::default()
        };

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert!(all.spaces.is_empty(), "{all:?}");
    }

    #[test]
    fn all_leaves_out_a_space_that_points_at_a_demo() {
        let state = tempfile::tempdir().unwrap();
        let demo = Demo {
            space: "sp1".to_string(),
            folder: state.path().join("demo"),
            at: 1,
            fake: true,
        };
        let pointer = Space::own(state.path(), "sp1").unwrap().demo_pointer();
        write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
        // The pointer sends this to the demo's state.
        fail_a_run(state.path(), "sp1");

        let all = all(&FakeHc::default(), state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), Vec::<&str>::new());
    }

    #[test]
    fn all_gives_a_watcher_to_the_space_it_watches() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = three_spaces();
        let labels = [(WATCHED_LABEL, "sp2"), (ROLE_LABEL, "watch")];
        hc.terminals.push(terminal("t5", &labels));

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["sp1", "sp2"]);
        assert_eq!(all.spaces[1].state, State::Up, "a watcher keeps it up");
        assert_eq!(all.spaces[1].terminals[1].address, "t5");
    }

    #[test]
    fn all_leaves_out_a_terminal_that_was_removed_after_the_listing() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            removed_after_listing: vec!["t3".to_string()],
            ..three_spaces()
        };

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["sp1"]);
    }

    #[test]
    fn all_says_why_one_space_cant_be_read_and_reports_the_others() {
        let state = tempfile::tempdir().unwrap();
        // A folder where the space's news belongs can't be read as a log.
        let log = Space::new(state.path(), "sp1").unwrap().news();
        fs::create_dir_all(log.path()).unwrap();
        let mut hc = three_spaces();
        let shown = ("where".to_string(), "Docs / 1".to_string());
        hc.terminals[0].labels.extend([shown]);

        let all = all(&hc, state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["sp1", "sp2"]);
        assert_eq!(all.spaces[0].space_name.as_deref(), Some("Docs"));
        assert!(all.spaces[0].error.is_some());
        assert_eq!(all.spaces[1].error, None);
        assert_eq!(all.spaces[1].terminals.len(), 1);
    }

    #[test]
    fn all_leaves_out_a_space_that_cant_be_read_and_has_no_terminal() {
        let state = tempfile::tempdir().unwrap();
        let log = Space::new(state.path(), "closed").unwrap().news();
        fs::create_dir_all(log.path()).unwrap();

        let all = all(&three_spaces(), state.path(), None, 7, 9).unwrap();

        assert_eq!(ids(&all), ["sp1", "sp2"]);
    }

    #[test]
    fn all_gives_a_run_its_own_latest_news() {
        let state = tempfile::tempdir().unwrap();
        let log = Space::new(state.path(), "sp1").unwrap().news();
        for (run, kind) in [
            ("fix-anchors", Kind::TurnEnded),
            ("fix-anchors", Kind::Reviewing),
            ("other", Kind::Done),
        ] {
            log.append(&news(run, kind, 5)).unwrap();
        }

        let all = all(&three_spaces(), state.path(), None, 7, 9).unwrap();

        let told = all.spaces[0].terminals[1].review_news.as_ref();
        assert_eq!(told.map(|told| told.label), Some("in review"));
    }

    #[test]
    fn all_keeps_changes_requested_through_its_workers_turns_and_nothing_else() {
        let told_after = |kinds: &[Kind]| {
            let state = tempfile::tempdir().unwrap();
            let log = Space::new(state.path(), "sp1").unwrap().news();
            for kind in kinds {
                log.append(&news("fix-anchors", *kind, 5)).unwrap();
            }
            let mut all = all(&three_spaces(), state.path(), None, 7, 9).unwrap();
            let told = all.spaces[0].terminals.remove(1).review_news;
            told.map(|told| told.news.kind)
        };
        let asked = Kind::ChangesRequested;

        for turn in [
            Kind::WorkingAgain,
            Kind::NeedsYou,
            Kind::TurnEnded,
            Kind::Failed,
        ] {
            assert_eq!(told_after(&[asked, turn]), Some(asked), "{turn:?}");
        }
        for next in [Kind::Ready, Kind::Reviewing, Kind::Approved] {
            let kinds = [asked, Kind::WorkingAgain, next];
            assert_eq!(told_after(&kinds), Some(next));
        }
        // New work ends an approval, and a review that ends during a turn makes no news.
        let turns = [Kind::WorkingAgain, Kind::NeedsYou, Kind::WorkingAgain];
        for over in [Kind::Approved, Kind::Reviewing, Kind::WorkSent] {
            let kinds = [&[asked, over][..], &turns].concat();
            assert_eq!(told_after(&kinds), Some(Kind::WorkingAgain), "{over:?}");
        }
        assert_eq!(told_after(&[Kind::WorkingAgain]), Some(Kind::WorkingAgain));
    }

    /// The kind of `review_news` the worker of `fix-anchors` in `t2` has, after `kinds` of news
    /// at 5 that name the terminal its last worker had, and `reported` as its progress.
    fn told_in_a_new_terminal(kinds: &[Kind], reported: &[Progress]) -> Option<Kind> {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        for kind in kinds {
            let mut told = news("fix-anchors", *kind, 5);
            told.address = "t0".to_string();
            space.news().append(&told).unwrap();
        }
        for progress in reported {
            space.progress().append(progress).unwrap();
        }
        let mut all = all(&three_spaces(), state.path(), None, 7, 9).unwrap();
        let told = all.spaces[0].terminals.remove(1).review_news;
        told.map(|told| told.news.kind)
    }

    fn progress(at: u64, ready: bool, starts: bool) -> Progress {
        Progress {
            run: "fix-anchors".to_string(),
            at,
            text: String::new(),
            done: None,
            ready,
            starts,
            folder: None,
            tree: None,
            began: None,
        }
    }

    #[test]
    fn all_keeps_how_a_review_stands_for_a_worker_started_again() {
        let asked = [Kind::ChangesRequested, Kind::Failed];
        let delivery = progress(3, true, false);
        let worked = progress(6, false, false);

        let approved = told_in_a_new_terminal(&[Kind::Approved], slice::from_ref(&delivery));
        let reported = [delivery, worked];
        let went_on = told_in_a_new_terminal(&[Kind::Approved], &reported);
        let changes = told_in_a_new_terminal(&asked, &reported);
        let reviewing = told_in_a_new_terminal(&[Kind::Reviewing, Kind::Unsettled], &reported);
        let sent = told_in_a_new_terminal(&[Kind::WorkSent], &reported);

        assert_eq!(approved, Some(Kind::Approved));
        assert_eq!(went_on, None, "the worker made something new");
        assert_eq!(changes, Some(Kind::ChangesRequested));
        assert_eq!(reviewing, Some(Kind::Reviewing));
        assert_eq!(sent, Some(Kind::WorkSent));
    }

    #[test]
    fn all_gives_a_run_that_reuses_a_name_none_of_the_last_ones_news() {
        let before = progress(4, false, true);
        let after = progress(6, false, true);

        let same = told_in_a_new_terminal(&[Kind::ChangesRequested], &[before]);
        let reused = told_in_a_new_terminal(&[Kind::ChangesRequested], &[after]);

        assert_eq!(same, Some(Kind::ChangesRequested));
        assert_eq!(reused, None);
    }

    #[test]
    fn to_text_separates_the_spaces_and_says_what_waits_and_what_failed() {
        let state = tempfile::tempdir().unwrap();
        let mut all = all(&three_spaces(), state.path(), None, 7, 9).unwrap();
        all.spaces.push(unread(
            "sp9".to_string(),
            Some("Docs".to_string()),
            &anyhow::anyhow!("no access"),
        ));

        let text = all.to_text();

        let blocks: Vec<&str> = text.split("\n\n").collect();
        assert_eq!(blocks[0], all.spaces[0].to_text());
        assert!(
            blocks[1].ends_with("\n2 in the inbox: run `heelr inbox --space sp2`"),
            "{text}"
        );
        assert_eq!(blocks[2], "space Docs (sp9)\ncouldn't be read: no access");
    }

    #[test]
    fn to_text_says_when_there_is_no_space() {
        let state = tempfile::tempdir().unwrap();

        let all = all(&FakeHc::default(), state.path(), None, 7, 9).unwrap();

        assert_eq!(
            all.to_text(),
            "no space has a live drover or herd, or anything in its inbox"
        );
    }
}
