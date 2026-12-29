//! `heelr demo end`: stops a demo's terminals, keeps what it learned, removes everything else
//! it wrote, and starts a reflector on what it kept.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::kept::Kept;
use super::{SCHEMA, halt, kept, live_demo_terminal, recorded, remove, stop};
use crate::down::reflection::{Outcome, Why, begin};
use crate::error::Error;
use crate::hc::{DEMO_LABEL, DEMO_SPACE, DEMO_SPACES, FAKE_DEMO_SPACE, Hc};
use crate::publish_artifact;
use crate::reflect::Installed;
use crate::reflect::reflector::{read_kept, show_kept_command};
use crate::state::{Demo, Space, demo_folder, read_demo};

/// What the engineer asked of `heelr demo end`, and what it needs to know of the machine.
#[derive(Debug, Clone, Default)]
pub struct EndOptions {
    /// Start no reflection.
    pub no_reflect: bool,
    pub installed: Installed,
}

/// What `heelr demo end` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ended {
    pub schema: u32,
    pub space: String,
    /// The terminals it stopped.
    pub stopped: Vec<String>,
    /// The folder it removed.
    pub folder: PathBuf,
    /// The artifact the demo's drover published, which the CLI can't remove.
    pub artifact: Option<String>,
    /// The folder that keeps what the demo learned. `None` when it learned nothing.
    pub kept: Option<PathBuf>,
    pub reflection: Outcome,
}

impl Ended {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let stopped = if self.stopped.is_empty() {
            "no terminal of it was live".to_string()
        } else {
            format!("stopped {}", self.stopped.join(", "))
        };
        let mut text = format!(
            "ended the demo in space {}: {stopped}, and removed {}",
            self.space,
            self.folder.display()
        );
        if let Some(kept) = &self.kept {
            text.push_str(&format!("\nkept what it learned in {}", kept.display()));
        }
        if let Some(url) = &self.artifact {
            text.push_str(&format!(
                "\nits artifact is still at {url}: delete it there if you don't want it"
            ));
        }
        text.push('\n');
        text.push_str(&self.reflection.to_text());
        text
    }
}

/// Ends the demo this machine runs, whatever space this runs in, and starts a reflector on
/// what it keeps of it: docs/demo.md. It can run again after it failed part way.
///
/// # Errors
///
/// Returns [`Error::NoDemo`] when no demo runs and none left a trace. Returns the error `hc`
/// reports when it can't list or stop a demo's terminal, and [`Error::State`] when the demo's files
/// can't be kept or removed.
pub fn end(hc: &impl Hc, root: &Path, options: &EndOptions, at: u64) -> anyhow::Result<Ended> {
    let pointed: Vec<&str> = DEMO_SPACES
        .into_iter()
        .filter(|space| Space::own(root, space).is_ok_and(|own| own.demo_pointer().is_file()))
        .collect();
    let live = live_demo_terminal(hc)?;
    if pointed.is_empty() && live.is_none() && !demo_folder(root).exists() {
        return Err(Error::NoDemo.into());
    }
    // The demo's record names its space. One that can't be read is removed with the rest.
    let demo = recorded(root)
        .ok()
        .flatten()
        .or_else(|| pointed_at(root, &pointed))
        .map_or_else(
            || unrecorded(hc, root, pointed.first().copied(), live.as_ref(), at),
            Ok,
        )?;
    let space_id = demo.space.clone();

    // A record can name a space that isn't a demo space, so that space is cleared too.
    let spaces: Vec<&str> = Some(space_id.as_str())
        .filter(|space| !DEMO_SPACES.contains(space))
        .into_iter()
        .chain(DEMO_SPACES)
        .collect();

    let artifact = Space::own(root, &space_id)?
        .demo_pointer()
        .is_file()
        .then(|| Space::new(root, &space_id))
        .and_then(Result::ok)
        .and_then(|space| publish_artifact::setting(&space).ok())
        .and_then(|setting| setting.url);

    let (ended, stopped) = halt(&Space::of_demo(root), at, || {
        let ended = kept::mark(hc, root, demo, &spaces)?;
        // A terminal that can't be stopped returns before the next space is tried and before
        // anything is removed, on purpose: the state stays, so running `end` again recovers.
        let mut stopped = Vec::new();
        for space in &spaces {
            stopped.extend(stop(hc, space, None)?);
        }
        Ok((ended, stopped))
    })?;
    let kept = kept::keep(root, &ended)?;
    let owns = spaces
        .iter()
        .map(|space| Space::own(root, space))
        .collect::<Result<Vec<_>, _>>()?;
    remove(root, &owns)?;
    // Last, so an end that failed before now starts none, and the one that runs again does.
    let reflection = reflect(hc, kept.as_ref(), &ended.demo, options, at).unwrap_or_else(|error| {
        Outcome::NotStarted {
            reason: format!("{error:#}"),
        }
    });

    Ok(Ended {
        schema: SCHEMA,
        space: space_id,
        stopped,
        folder: demo_folder(root),
        artifact,
        kept: kept.map(|kept| kept.space.dir().to_path_buf()),
        reflection,
    })
}

/// The demo that the first readable `demo.json` of the spaces `pointed` names.
fn pointed_at(root: &Path, pointed: &[&str]) -> Option<Demo> {
    pointed.iter().find_map(|space| {
        let own = Space::own(root, space).ok()?;
        read_demo(&own.demo_pointer()).ok().flatten()
    })
}

/// A demo that no record describes, from the space `pointed` at it or its `live` terminal,
/// whose label says when it started. One with neither counts as started at `at`.
fn unrecorded(
    hc: &impl Hc,
    root: &Path,
    pointed: Option<&str>,
    live: Option<&(&'static str, String)>,
    at: u64,
) -> anyhow::Result<Demo> {
    let started = match live {
        Some((_, address)) => hc
            .terminal(address)?
            .labels
            .get(DEMO_LABEL)
            .and_then(|label| label.parse().ok()),
        None => None,
    };
    let space = pointed
        .or(live.map(|(space, _)| *space))
        .unwrap_or(DEMO_SPACE);
    Ok(Demo {
        space: space.to_string(),
        folder: demo_folder(root),
        at: started.unwrap_or(at),
        fake: space == FAKE_DEMO_SPACE,
    })
}

/// Starts a reflection of what's `kept` of `demo`, or says why it didn't.
fn reflect(
    hc: &impl Hc,
    kept: Option<&Kept>,
    demo: &Demo,
    options: &EndOptions,
    at: u64,
) -> anyhow::Result<Outcome> {
    if options.no_reflect {
        return Ok(Outcome::Skipped {
            why: Why::NotAsked {
                command: "heelr demo end",
            },
        });
    }
    let Some(kept) = kept else {
        return Ok(Outcome::Skipped {
            why: Why::NothingToRead,
        });
    };
    let Kept { space, held } = kept;
    begin(space, show_kept_command(demo.at), || {
        read_kept(hc, space, demo, &options.installed, at, held)
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;
    use std::thread;
    use std::time::Duration;

    use super::super::fixture::*;
    use super::*;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{Detail, ROLE_LABEL, RUN_LABEL, SPACE_LABEL};
    use crate::publish_artifact::Setting;
    use crate::reflect::fixture::learned;
    use crate::run::Progress;
    use crate::state::{lock_file, reflector_lock, try_lock_file, write_whole};
    use crate::watch::{Kind, News};

    #[test]
    fn end_stops_the_demos_terminals_in_the_space_and_removes_every_trace() {
        let root = tempfile::tempdir().unwrap();
        let own = Space::own(root.path(), "heelr-demo").unwrap();
        own.news().append(&"kept").unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let hc = hc_in_a_demo();

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(
            ended,
            Ended {
                schema: 1,
                space: "heelr-demo".to_string(),
                stopped: vec!["t5".to_string(), "t6".to_string()],
                folder: root.path().join("demo"),
                artifact: None,
                kept: None,
                reflection: Outcome::Skipped {
                    why: Why::NothingToRead
                },
            }
        );
        assert_eq!(*hc.killed.borrow(), ["t5", "t6"]);
        assert!(!root.path().join("demo").exists());
        assert!(!own.demo_pointer().exists());
        let space = Space::new(root.path(), "heelr-demo").unwrap();
        assert_eq!(space.demo(), None);
        assert_eq!(space.news().read::<String>().unwrap().records, ["kept"]);
        assert_eq!(
            ended.to_text(),
            format!(
                "ended the demo in space heelr-demo: stopped t5, t6, and removed {}\nskipped the reflection: no learning is unread, and no run has failed or stopped since the last one",
                root.path().join("demo").display()
            )
        );
    }

    #[test]
    fn end_removes_the_folder_of_a_space_that_held_only_the_demo() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();

        end_in(&hc_in_a_demo(), root.path()).unwrap();

        let left: Vec<_> = fs::read_dir(root.path())
            .unwrap()
            .chain(fs::read_dir(root.path().join("spaces")).unwrap())
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["spaces"]);
    }

    #[test]
    fn end_leaves_the_terminal_it_runs_in_alone() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let mut hc = hc_in_a_demo();
        hc.own_address = Some("t6".to_string());

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(ended.stopped, ["t5"]);
    }

    #[test]
    fn end_gives_the_url_of_the_artifact_it_cannot_remove() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let url = "https://claude.ai/artifact/abc";
        Space::new(root.path(), "heelr-demo")
            .unwrap()
            .report_artifact()
            .append(&Setting {
                at: 1,
                on: true,
                url: Some(url.to_string()),
            })
            .unwrap();

        let ended = end_in(&hc_in_a_demo(), root.path()).unwrap();

        assert_eq!(ended.artifact.as_deref(), Some(url));
        assert!(
            ended.to_text().contains(
                "\nits artifact is still at https://claude.ai/artifact/abc: delete it there if you don't want it\n"
            ),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_refuses_when_no_demo_runs_and_stops_nothing() {
        let root = tempfile::tempdir().unwrap();
        let mut hc = hc();
        // An engineer's own herd in a demo space is no demo.
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "heelr-demo"), (ROLE_LABEL, "drover")],
        ));

        let result = end_in(&hc, root.path());

        assert_matches!(error_of(&result), Some(Error::NoDemo));
        assert_eq!(
            result.unwrap_err().to_string(),
            "no demo runs on this machine"
        );
        assert!(hc.killed.borrow().is_empty());
    }

    #[test]
    fn end_from_another_space_or_none_ends_the_demo() {
        for own_address in [Some("t1".to_string()), None] {
            let root = tempfile::tempdir().unwrap();
            start_in(&hc(), root.path(), options()).unwrap();
            let mut elsewhere = hc_in_a_demo();
            elsewhere.own_address = own_address;

            let ended = end_in(&elsewhere, root.path()).unwrap();

            assert_eq!(ended.space, "heelr-demo");
            assert_eq!(*elsewhere.killed.borrow(), ["t5", "t6"]);
            assert!(!root.path().join("demo").exists());
        }
    }

    #[test]
    fn end_ends_a_demo_in_the_space_its_record_names_and_in_both_demo_spaces() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let record = root.path().join("demo").join("demo.json");
        let moved = fs::read_to_string(&record)
            .unwrap()
            .replace("heelr-demo", "sp2");
        fs::write(&record, &moved).unwrap();
        let pointer = Space::own(root.path(), "sp2").unwrap().demo_pointer();
        write_whole(&pointer, &moved).unwrap();
        Space::new(root.path(), "sp2")
            .unwrap()
            .report_artifact()
            .append(&Setting {
                at: 1,
                on: true,
                url: Some("https://claude.ai/artifact/sp2".to_string()),
            })
            .unwrap();
        let hc = hc_in_a_demo();

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(ended.space, "sp2");
        assert_eq!(*hc.killed.borrow(), ["t7", "t5", "t6"]);
        assert!(!pointer.exists());
        assert_eq!(
            ended.artifact.as_deref(),
            Some("https://claude.ai/artifact/sp2")
        );
    }

    #[test]
    fn end_removes_a_demo_whose_record_cannot_be_read() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        fs::write(root.path().join("demo").join("demo.json"), "{").unwrap();
        let hc = hc_in_a_demo();

        end_in(&hc, root.path()).unwrap();

        assert_eq!(*hc.killed.borrow(), ["t5", "t6"]);
        assert!(!root.path().join("demo").exists());
    }

    #[test]
    fn end_removes_a_demo_whose_space_was_never_pointed_at_it() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let own = Space::own(root.path(), "heelr-demo").unwrap();
        fs::remove_file(own.demo_pointer()).unwrap();

        let ended = end_in(&hc(), root.path()).unwrap();

        assert!(ended.stopped.is_empty());
        assert!(!root.path().join("demo").exists());
        assert!(
            ended
                .to_text()
                .contains("no terminal of it was live, and removed"),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_removes_a_demo_whose_pointer_cannot_be_read() {
        let root = tempfile::tempdir().unwrap();
        let pointer = Space::own(root.path(), "heelr-demo")
            .unwrap()
            .demo_pointer();
        write_whole(&pointer, "{\"space\":").unwrap();

        end_in(&hc(), root.path()).unwrap();

        assert!(!pointer.exists());
    }

    /// A demo at 60000 whose worker of `alpha`, still open in `t8`, recorded learning `L1`.
    fn a_demo_that_learned(root: &Path) -> FakeHc {
        start_in(&hc(), root, options()).unwrap();
        learned(
            &Space::new(root, "heelr-demo").unwrap(),
            "L1",
            Some("worker"),
            Some("alpha"),
        );
        let mut hc = hc_in_a_demo();
        hc.terminals.push(terminal(
            "t8",
            &[
                (SPACE_LABEL, "heelr-demo"),
                (ROLE_LABEL, "worker"),
                (RUN_LABEL, "alpha"),
                (DEMO_LABEL, "60000"),
            ],
        ));
        hc
    }

    #[test]
    fn end_keeps_what_the_demo_learned_where_no_space_reads_it() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());

        let ended = end_in(&hc, root.path()).unwrap();

        let kept = root.path().join("demos").join("60000");
        assert_eq!(ended.kept.as_deref(), Some(kept.as_path()));
        assert!(kept.join("learnings.jsonl").is_file());
        assert!(!root.path().join("demo").exists());
        let space = Space::new(root.path(), "heelr-demo").unwrap();
        assert!(!space.learnings().path().exists());
        assert!(
            ended
                .to_text()
                .contains(&format!("\nkept what it learned in {}\n", kept.display())),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_starts_a_reflector_on_the_kept_copy_that_no_demos_end_stops() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());

        let ended = end_in(&hc, root.path()).unwrap();

        let launched = hc.launched.borrow();
        let demos = root.path().join("demos");
        let file = demos.join("60000").join("reflections").join("1.md");
        assert_eq!(launched.len(), 1);
        assert_eq!(launched[0].template, "heelr-reflector");
        assert_eq!(
            launched[0].task,
            format!(
                "You read reflection 1 of a demo that ended in space `heelr-demo`. It's at {}. Read it, and record what you suggest.",
                file.display()
            )
        );
        assert_eq!(launched[0].cwd, Some(demos));
        let labels = &launched[0].labels;
        assert!(labels.contains(&("heelr.kept-demo".to_string(), "60000".to_string())));
        assert!(!labels.iter().any(|(key, _)| key == DEMO_LABEL));
        assert!(
            ended
                .to_text()
                .ends_with("`heelr reflect show --demo=60000` prints what it suggests"),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_names_the_run_it_stopped_in_the_reflections_digest() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());

        end_in(&hc, root.path()).unwrap();

        let kept = Space::of_kept_demo(root.path(), 60_000).unwrap().unwrap();
        let text = fs::read_to_string(kept.reflection(1)).unwrap();
        assert_eq!(kept.stopped_runs(), ["alpha"]);
        assert!(
            text.contains("**Still open:** **D1**, the engineer ended the demo"),
            "{text}"
        );
        assert!(
            text.starts_with("# Reflection 1 of the demo of 1970-01-01 00:01 UTC, which ran in space heelr-demo\n"),
            "{text}"
        );
    }

    /// The runs a demo's end records as stopped, when `alpha` was delivered at each of
    /// `deliveries` and its news was `kinds`, one at each time from 2.
    fn stopped_after(deliveries: &[u64], kinds: &[Kind]) -> Vec<String> {
        let reported: Vec<_> = deliveries.iter().map(|&at| (at, true)).collect();
        stopped_after_reports(&reported, kinds)
    }

    /// As [`stopped_after`], with each report's time and whether it was a delivery.
    fn stopped_after_reports(reported: &[(u64, bool)], kinds: &[Kind]) -> Vec<String> {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());
        let space = Space::new(root.path(), "heelr-demo").unwrap();
        for &(at, ready) in reported {
            report(&space, "alpha", at, ready);
        }
        for (at, &kind) in (2..).zip(kinds) {
            tell(&space, "alpha", at, kind);
        }

        stopped_by_ending(&hc, root.path())
    }

    /// Records that the worker of `run` reported at `at`, as a delivery when it's `ready`.
    fn report(space: &Space, run: &str, at: u64, ready: bool) {
        let progress = Progress {
            run: run.to_string(),
            at,
            text: "a report".to_string(),
            done: None,
            ready,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        };
        space.progress().append(&progress).unwrap();
    }

    /// Records news of `run` at `at`.
    fn tell(space: &Space, run: &str, at: u64, kind: Kind) {
        let told = News {
            at,
            kind,
            run: run.to_string(),
            address: "t8".to_string(),
            detail: None,
        };
        space.news().append(&told).unwrap();
    }

    /// Ends the demo, and gives the runs its record says the end stopped.
    fn stopped_by_ending(hc: &FakeHc, root: &Path) -> Vec<String> {
        end_in(hc, root).unwrap();

        let kept = Space::of_kept_demo(root, 60_000).unwrap().unwrap();
        kept.stopped_runs().to_vec()
    }

    /// [`a_demo_that_learned`] with a live worker of `beta` too, each run delivered at 1.
    fn a_demo_of_two_runs(root: &Path) -> (FakeHc, Space) {
        let mut hc = a_demo_that_learned(root);
        hc.terminals.push(terminal(
            "t9",
            &[
                (SPACE_LABEL, "heelr-demo"),
                (ROLE_LABEL, "worker"),
                (RUN_LABEL, "beta"),
                (DEMO_LABEL, "60000"),
            ],
        ));
        let space = Space::new(root, "heelr-demo").unwrap();
        report(&space, "alpha", 1, true);
        report(&space, "beta", 1, true);
        (hc, space)
    }

    #[test]
    fn end_counts_a_run_as_open_when_only_another_run_was_approved() {
        let root = tempfile::tempdir().unwrap();
        let (hc, space) = a_demo_of_two_runs(root.path());
        tell(&space, "alpha", 2, Kind::Ready);
        tell(&space, "beta", 3, Kind::Approved);

        let stopped = stopped_by_ending(&hc, root.path());

        assert_eq!(stopped, ["alpha"]);
    }

    #[test]
    fn end_counts_an_approved_run_as_over_whatever_another_run_did_since() {
        let root = tempfile::tempdir().unwrap();
        let (hc, space) = a_demo_of_two_runs(root.path());
        tell(&space, "alpha", 2, Kind::Approved);
        report(&space, "beta", 3, false);
        tell(&space, "beta", 4, Kind::NeedsYou);

        let stopped = stopped_by_ending(&hc, root.path());

        assert_eq!(stopped, ["beta"]);
    }

    #[test]
    fn end_counts_an_approved_run_as_over_whatever_its_worker_did_with_what_it_was_sent() {
        let since = [
            &[][..],
            &[Kind::WorkSent],
            &[Kind::WorkSent, Kind::WorkingAgain],
            &[Kind::WorkSent, Kind::WorkingAgain, Kind::TurnEnded],
            &[Kind::WorkSent, Kind::Ready],
        ];

        for later in since {
            let kinds = [&[Kind::Approved], later].concat();
            assert_eq!(
                stopped_after(&[1], &kinds),
                Vec::<String>::new(),
                "{kinds:?}"
            );
        }
    }

    #[test]
    fn end_counts_a_run_as_open_once_its_approval_no_longer_holds() {
        let delivered_again = stopped_after(&[1, 3], &[Kind::Approved, Kind::WorkingAgain]);
        let sent_back = stopped_after(
            &[1],
            &[Kind::Approved, Kind::ChangesRequested, Kind::WorkingAgain],
        );
        let blocked = stopped_after(&[1], &[Kind::Approved, Kind::NeedsYou]);
        let failed = stopped_after(&[1], &[Kind::Approved, Kind::Failed]);
        let never_approved = stopped_after(&[1], &[Kind::Ready, Kind::WorkSent]);

        assert_eq!(delivered_again, ["alpha"]);
        assert_eq!(sent_back, ["alpha"]);
        assert_eq!(blocked, ["alpha"]);
        assert_eq!(failed, ["alpha"]);
        assert_eq!(never_approved, ["alpha"]);
    }

    #[test]
    fn end_counts_an_approved_run_as_open_when_newer_work_made_no_news_yet() {
        let delivered = stopped_after(&[1, 3], &[Kind::Approved]);
        let reported = stopped_after_reports(&[(1, true), (3, false)], &[Kind::Approved]);

        assert_eq!(delivered, ["alpha"]);
        assert_eq!(reported, ["alpha"]);
    }

    #[test]
    fn end_counts_an_approved_run_as_over_when_its_worker_reported_before_the_approval() {
        let kinds = [Kind::Ready, Kind::WorkSent, Kind::Ready, Kind::Approved];

        let stopped = stopped_after_reports(&[(1, true), (4, false)], &kinds);

        assert_eq!(stopped, Vec::<String>::new());
    }

    #[test]
    fn end_counts_a_done_run_as_over_until_one_starts_under_its_name() {
        let done = stopped_after(&[1], &[Kind::Done]);
        let started_again = stopped_after_reports(&[(1, true), (3, false)], &[Kind::Done]);

        assert_eq!(done, Vec::<String>::new());
        assert_eq!(started_again, ["alpha"]);
    }

    #[test]
    fn end_keeps_the_learnings_and_starts_no_reflector_with_no_reflect() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());
        let options = EndOptions {
            no_reflect: true,
            ..EndOptions::default()
        };

        let ended = end(&hc, root.path(), &options, 120_000).unwrap();

        assert!(hc.launched.borrow().is_empty());
        assert!(ended.kept.unwrap().join("learnings.jsonl").is_file());
        assert_eq!(
            serde_json::to_value(&ended.reflection).unwrap(),
            serde_json::json!({ "state": "skipped", "why": "not-asked" })
        );
        assert_eq!(
            ended.reflection.to_text(),
            "skipped the reflection: `heelr demo end --no-reflect` starts none"
        );
    }

    #[test]
    fn end_keeps_nothing_of_a_demo_that_learned_nothing() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();

        let ended = end_in(&hc_in_a_demo(), root.path()).unwrap();

        assert_eq!(ended.kept, None);
        assert!(!root.path().join("demos").exists());
    }

    #[test]
    fn end_stops_the_watcher_and_then_the_drover_first() {
        let root = tempfile::tempdir().unwrap();
        let mut hc = a_demo_that_learned(root.path());
        hc.terminals.reverse();

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(ended.stopped, ["t5", "t6", "t8"]);
    }

    #[test]
    fn end_run_again_after_it_failed_past_the_move_reflects_on_the_kept_copy() {
        let root = tempfile::tempdir().unwrap();
        a_demo_that_learned(root.path());
        let demo = recorded(root.path()).unwrap().unwrap();
        let ended = kept::mark(&hc(), root.path(), demo, &[]).unwrap();
        kept::keep(root.path(), &ended).unwrap();
        let hc = hc();

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(ended.kept, Some(root.path().join("demos").join("60000")));
        assert_eq!(hc.launched.borrow().len(), 1);
        assert!(!root.path().join("demo").exists());
    }

    #[test]
    fn end_lists_and_stops_the_terminals_while_no_watcher_can_start() {
        let root = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            lock_file: Some(Space::of_demo(root.path()).watcher_lock()),
            ..a_demo_that_learned(root.path())
        };

        end_in(&hc, root.path()).unwrap();

        let watched = hc.watched.borrow();
        let first = watched
            .iter()
            .position(|(call, _)| *call == "kill")
            .unwrap();
        // The two listings that mark the runs and the one that finds what to stop come first.
        assert_eq!(
            watched[first - 3..first + 3],
            [
                ("ls", true),
                ("ls", true),
                ("ls", true),
                ("kill", true),
                ("kill", true),
                ("kill", true),
            ]
        );
        // Whoever waited for the lock then finds the hold, until the state is moved.
        let kept = Space::of_kept_demo(root.path(), 60_000).unwrap().unwrap();
        assert!(kept.watcher_down().exists());
    }

    #[test]
    fn halt_closes_the_lock_file_so_windows_can_move_its_folder() {
        let root = tempfile::tempdir().unwrap();
        let state = Space::of_demo(root.path());

        halt(&state, 5, || Ok(())).unwrap();

        assert!(try_lock_file(&state.watcher_lock()).unwrap().is_some());
    }

    #[test]
    fn end_that_cannot_stop_a_terminal_lets_the_demo_have_a_watcher_again() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());
        let state = Space::of_demo(root.path());
        hc.refuse_kill.set(true);

        end_in(&hc, root.path()).unwrap_err();
        let after_ours = state.watcher_down().exists();
        crate::up::hold(&state, 5).unwrap();
        end_in(&hc, root.path()).unwrap_err();

        assert!(!after_ours);
        assert!(
            state.watcher_down().exists(),
            "the hold of `heelr down` stays"
        );
    }

    #[test]
    fn end_leaves_no_hold_on_the_next_demos_watcher() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());
        end_in(&hc, root.path()).unwrap();

        start_in(&super::super::fixture::hc(), root.path(), options()).unwrap();

        assert!(!Space::of_demo(root.path()).watcher_down().exists());
    }

    #[test]
    fn end_holds_the_reflectors_lock_until_its_reflector_has_started() {
        let root = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            lock_file: Some(reflector_lock(root.path())),
            ..a_demo_that_learned(root.path())
        };

        end_in(&hc, root.path()).unwrap();

        let watched = hc.watched.borrow();
        assert_eq!(watched.last(), Some(&("start", true)));
        assert!(watched.contains(&("kill", false)), "{watched:?}");
    }

    #[test]
    fn end_keeps_a_demo_where_it_can_be_found_only_once_it_has_the_reflectors_lock() {
        let root = tempfile::tempdir().unwrap();
        let kept = root.path().join("demos").join("60000");
        let held = lock_file(&reflector_lock(root.path())).unwrap();

        let found_early = thread::scope(|scope| {
            let ending = scope.spawn(|| {
                let hc = a_demo_that_learned(root.path());
                end_in(&hc, root.path()).unwrap();
            });
            thread::sleep(Duration::from_millis(200));
            let found_early = kept.is_dir();
            drop(held);
            ending.join().unwrap();
            found_early
        });

        assert!(!found_early);
        assert!(kept.is_dir());
    }

    #[test]
    fn end_run_again_still_names_the_runs_the_first_one_stopped() {
        let root = tempfile::tempdir().unwrap();
        let fake = a_demo_that_learned(root.path());
        let first = Stubborn {
            hc: &fake,
            stubborn: "t5",
            gone: false,
        };
        end_in(&first, root.path()).unwrap_err();

        end_in(&hc_in_a_demo(), root.path()).unwrap();

        let kept = Space::of_kept_demo(root.path(), 60_000).unwrap().unwrap();
        assert_eq!(kept.stopped_runs(), ["alpha"]);
    }

    #[test]
    fn end_ends_the_demo_when_its_reflector_cannot_start() {
        let root = tempfile::tempdir().unwrap();
        let hc = a_demo_that_learned(root.path());
        hc.refuse_start.set(true);

        let ended = end_in(&hc, root.path()).unwrap();

        assert_matches!(ended.reflection, Outcome::NotStarted { .. });
        assert!(!root.path().join("demo").exists());
        let kept = Space::of_kept_demo(root.path(), 60_000).unwrap().unwrap();
        assert_eq!(crate::reflect::unread(&kept).unwrap().len(), 1);
    }

    /// `hc` that can't stop the terminal `stubborn`. `gone` says that terminal ended on
    /// its own, so `hc` no longer knows it.
    struct Stubborn<'a> {
        hc: &'a FakeHc,
        stubborn: &'a str,
        gone: bool,
    }

    impl Hc for Stubborn<'_> {
        fn terminals_in_space(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.terminals_in_space(space)
        }

        fn app_terminals(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.app_terminals(space)
        }

        fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<crate::hc::Listed>> {
            self.hc.run_terminals(run)
        }

        fn role_terminals(&self, role: &crate::hc::Role) -> anyhow::Result<Vec<crate::hc::Listed>> {
            self.hc.role_terminals(role)
        }

        fn review_terminals(&self, worktree: &str) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.review_terminals(worktree)
        }

        fn live_terminals(&self) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.live_terminals()
        }

        fn terminal(&self, address: &str) -> Result<Detail, Error> {
            let tried = self
                .hc
                .killed
                .borrow()
                .iter()
                .any(|killed| killed == address);
            if self.gone && address == self.stubborn && tried {
                return self.hc.terminal("no such terminal");
            }
            self.hc.terminal(address)
        }

        fn own_address(&self) -> Option<&str> {
            self.hc.own_address()
        }

        fn templates(&self) -> Result<Vec<String>, Error> {
            self.hc.templates()
        }

        fn start(&self, launch: &crate::hc::Launch) -> Result<crate::hc::Started, Error> {
            self.hc.start(launch)
        }

        fn first_message(&self, template: &str, task: &str) -> Option<String> {
            self.hc.first_message(template, task)
        }

        fn run_program(&self, program: &crate::hc::Program) -> Result<crate::hc::Started, Error> {
            self.hc.run_program(program)
        }

        fn send(&self, address: &str, text: &str) -> Result<crate::hc::Typed, Error> {
            self.hc.send(address, text)
        }
        fn start_send(
            &self,
            address: &str,
            text: &str,
        ) -> anyhow::Result<Box<dyn crate::hc::Sending + '_>> {
            self.hc.start_send(address, text)
        }

        fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()> {
            self.hc.label(address, key, value)
        }

        fn interrupt(&self, address: &str) -> anyhow::Result<()> {
            self.hc.interrupt(address)
        }
        fn kill(&self, address: &str) -> Result<(), Error> {
            self.hc.kill(address)?;
            if address == self.stubborn {
                return Err(Error::HcFailed {
                    args: vec!["kill".to_string(), address.to_string()],
                    stderr: "couldn't stop it".to_string(),
                });
            }
            Ok(())
        }

        fn events(&self, space: &str) -> anyhow::Result<crate::hc::Events> {
            self.hc.events(space)
        }
    }

    #[test]
    fn end_stops_the_rest_and_keeps_the_demo_when_a_terminal_cannot_be_stopped() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let fake = hc_in_a_demo();
        let hc = Stubborn {
            hc: &fake,
            stubborn: "t5",
            gone: false,
        };

        let result = end_in(&hc, root.path());

        assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
        assert_eq!(*fake.killed.borrow(), ["t5", "t6"]);
        assert!(
            Space::new(root.path(), "heelr-demo")
                .unwrap()
                .demo()
                .is_some()
        );
    }

    #[test]
    fn end_counts_a_terminal_that_ended_on_its_own_as_stopped() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let fake = hc_in_a_demo();
        let hc = Stubborn {
            hc: &fake,
            stubborn: "t5",
            gone: true,
        };

        let ended = end_in(&hc, root.path()).unwrap();

        assert_eq!(ended.stopped, ["t6"]);
        assert!(!root.path().join("demo").exists());
    }
}
