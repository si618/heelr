use std::assert_matches;
use std::fs;
use std::path::Path;

use super::*;
use crate::error::error_of;
use crate::git::fixture::{bare_clone, repository};
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{ROLE_LABEL, Role, SPACE_LABEL};
use crate::inbox;
use crate::run::Progress;

/// A drover in space `sp1`, running in terminal `t1`, beside `others`.
fn drover_beside(others: Vec<crate::hc::Detail>) -> FakeHc {
    let mut terminals = vec![terminal(
        "t1",
        &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())],
    )];
    terminals.extend(others);
    FakeHc {
        own_address: Some("t1".to_string()),
        terminals,
        ..FakeHc::default()
    }
}

/// The live worker on `fix-anchors` in terminal `t2`.
fn live_worker() -> crate::hc::Detail {
    terminal(
        "t2",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, Role::Worker.as_str()),
            (RUN_LABEL, "fix-anchors"),
        ],
    )
}

fn space(root: &Path) -> Space {
    Space::new(root, "sp1").unwrap()
}

/// Records that `heelr run deliver` ran for `fix-anchors` in `folder` at 2.
fn delivered_in(root: &Path, folder: &Path) {
    space(root)
        .progress()
        .append(&Progress {
            run: "fix-anchors".to_string(),
            at: 2,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(folder.to_path_buf()),
            tree: None,
            began: None,
        })
        .unwrap();
}

fn news_in(root: &Path) -> Vec<News> {
    space(root).news().read::<News>().unwrap().records
}

fn told(at: u64, kind: Kind, address: &str) -> News {
    News {
        at,
        kind,
        run: "fix-anchors".to_string(),
        address: address.to_string(),
        detail: None,
    }
}

#[test]
fn done_records_done_news_and_ends_the_live_workers_terminal() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    delivered_in(state.path(), work.path());
    let hc = drover_beside(vec![live_worker()]);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(news_in(state.path()), [told(7, Kind::Done, "t2")]);
    assert_eq!(*hc.killed.borrow(), ["t2"]);
    assert_eq!(done.ended.as_deref(), Some("t2"));
    assert_eq!(done.folder.as_deref(), Some(work.path()));
    assert_eq!(
        done.to_text(),
        "run fix-anchors is done: it left the inbox, and its worker's terminal t2 has ended"
    );
}

#[test]
fn done_clears_a_run_already_in_the_inbox_as_failed() {
    let state = tempfile::tempdir().unwrap();
    let failed = News {
        detail: Some("its terminal is gone".to_string()),
        ..told(3, Kind::Failed, "t2")
    };
    space(state.path()).news().append(&failed).unwrap();
    let hc = drover_beside(Vec::new());
    let before = listed(state.path(), 4);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap();

    let after = listed(state.path(), 5);
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(after, []);
    // The news names the terminal the failed news named, which is gone.
    assert_eq!(news_in(state.path())[1], told(4, Kind::Done, "t2"));
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
    assert_eq!(
        done.to_text(),
        "run fix-anchors is done: it left the inbox, and it had no live terminal to end"
    );
}

#[test]
fn done_refuses_a_space_other_than_the_drovers_own() {
    let state = tempfile::tempdir().unwrap();
    let mut other = live_worker();
    other
        .labels
        .insert(SPACE_LABEL.to_string(), "sp2".to_string());
    let hc = drover_beside(vec![other]);
    Space::new(state.path(), "sp2")
        .unwrap()
        .news()
        .append(&told(3, Kind::Ready, "t2"))
        .unwrap();

    let refused = done(&hc, state.path(), Some("sp2"), "fix-anchors", false, 4).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "`heelr run done` acts only on the space its drover is in, which is sp1, not sp2"
    );
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
    let sp2 = Space::new(state.path(), "sp2").unwrap();
    assert_eq!(sp2.news().read::<News>().unwrap().records.len(), 1);
}

#[test]
fn done_takes_its_own_space_named_with_space() {
    let state = tempfile::tempdir().unwrap();
    let hc = drover_beside(vec![live_worker()]);

    let done = done(&hc, state.path(), Some("sp1"), "fix-anchors", false, 4).unwrap();

    assert_eq!(done.ended.as_deref(), Some("t2"));
}

#[test]
fn done_refuses_a_run_it_does_not_know() {
    let state = tempfile::tempdir().unwrap();
    let hc = drover_beside(Vec::new());

    let refused = done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "space sp1 has no run `fix-anchors`: no live terminal, news, or progress names it"
    );
    assert_eq!(news_in(state.path()), []);
}

#[test]
fn done_refuses_a_run_with_uncommitted_changes_and_names_its_folder() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    fs::write(work.path().join("new.txt"), "not committed\n").unwrap();
    delivered_in(state.path(), work.path());
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap_err();

    assert_eq!(
        format!("{refused:#}"),
        format!(
            "ask the engineer what becomes of the changes, because the run isn't done: the run `fix-anchors` has changes in {} that no commit holds",
            work.path().display()
        )
    );
    assert_eq!(news_in(state.path()), []);
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
}

#[test]
fn done_ends_a_run_started_in_the_top_folder_of_a_bare_clone() {
    let state = tempfile::tempdir().unwrap();
    let clone = bare_clone();
    delivered_in(state.path(), clone.path());
    let hc = drover_beside(vec![live_worker()]);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap();

    assert_eq!(done.folder.as_deref(), Some(clone.path()));
    assert_eq!(news_in(state.path()), [told(4, Kind::Done, "t2")]);
    assert_eq!(*hc.killed.borrow(), ["t2"]);
}

#[test]
fn done_takes_a_run_whose_folder_is_gone() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    let gone = work.path().join("removed-worktree");
    delivered_in(state.path(), &gone);
    let hc = drover_beside(vec![live_worker()]);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap();

    assert_eq!(done.folder, None);
    assert_eq!(news_in(state.path()), [told(4, Kind::Done, "t2")]);
}

/// A fake `hc` that reads the news log of space `sp1` when it ends a terminal, as the
/// watcher does when it hears the terminal ended.
struct ReadsNewsAtKill<'a> {
    hc: FakeHc,
    root: &'a Path,
    seen: std::cell::RefCell<Vec<News>>,
}

impl Hc for ReadsNewsAtKill<'_> {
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
    fn terminal(&self, address: &str) -> Result<crate::hc::Detail, Error> {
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
        self.seen.replace(news_in(self.root));
        self.hc.kill(address)
    }
    fn events(&self, space: &str) -> anyhow::Result<crate::hc::Events> {
        self.hc.events(space)
    }
}

#[test]
fn done_records_the_news_before_it_ends_the_terminal() {
    let state = tempfile::tempdir().unwrap();
    let hc = ReadsNewsAtKill {
        hc: drover_beside(vec![live_worker()]),
        root: state.path(),
        seen: Default::default(),
    };

    done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(*hc.seen.borrow(), [told(7, Kind::Done, "t2")]);
}

#[test]
fn done_labels_the_workers_terminal_with_the_time_of_its_done_news() {
    let state = tempfile::tempdir().unwrap();
    let hc = drover_beside(vec![live_worker()]);

    done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    let labelled = hc.labelled.borrow().clone();
    assert_eq!(
        labelled,
        [("t2".to_string(), DONE_LABEL.to_string(), "7".to_string())]
    );
}

/// The worker on `fix-anchors` in terminal `t2`, which has ended, in space `space`.
fn ended_worker_in(space: &str) -> crate::hc::Detail {
    let mut ended = live_worker();
    ended
        .labels
        .insert(SPACE_LABEL.to_string(), space.to_string());
    ended.state = Some("finished".to_string());
    ended.exit_code = Some(129);
    ended
}

#[test]
fn done_labels_a_workers_terminal_that_had_already_ended() {
    let state = tempfile::tempdir().unwrap();
    space(state.path())
        .news()
        .append(&told(3, Kind::Failed, "t2"))
        .unwrap();
    let hc = drover_beside(vec![ended_worker_in("sp1")]);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    let labelled = hc.labelled.borrow().clone();
    assert_eq!(
        labelled,
        [("t2".to_string(), DONE_LABEL.to_string(), "7".to_string())]
    );
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
    assert_eq!(done.ended, None);
}

#[test]
fn done_leaves_an_ended_terminal_of_a_run_with_the_name_in_another_space() {
    let state = tempfile::tempdir().unwrap();
    space(state.path())
        .news()
        .append(&told(3, Kind::Failed, "t2"))
        .unwrap();
    let hc = drover_beside(vec![ended_worker_in("sp2")]);

    done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(*hc.labelled.borrow(), [] as [(String, String, String); 0]);
}

#[test]
fn done_that_can_not_label_the_workers_terminal_still_ends_it_and_says_so() {
    let state = tempfile::tempdir().unwrap();
    let hc = drover_beside(vec![live_worker()]);
    hc.refuse_label.set(true);

    let result = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(*hc.killed.borrow(), ["t2"]);
    assert_eq!(result.ended.as_deref(), Some("t2"));
    assert!(
        result
            .to_text()
            .contains("couldn't label terminal t2 `heelr.done`"),
        "{}",
        result.to_text()
    );
}

#[test]
fn done_that_can_neither_label_nor_end_the_worker_says_both() {
    let state = tempfile::tempdir().unwrap();
    let hc = drover_beside(vec![live_worker()]);
    hc.refuse_label.set(true);
    hc.refuse_kill.set(true);

    let error = format!(
        "{:#}",
        done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap_err()
    );

    assert!(error.contains("`hc kill` failed"), "{error:#}");
    assert!(
        error.contains("couldn't label terminal t2 `heelr.done`"),
        "{error:#}"
    );
}

#[test]
fn done_refuses_a_run_whose_changes_it_can_not_check() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    fs::write(work.path().join(".git/index"), "not an index").unwrap();
    delivered_in(state.path(), work.path());
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", false, 4);

    assert_matches!(error_of(&refused), Some(Error::Git { .. }));
    assert_eq!(news_in(state.path()), []);
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
}

#[test]
fn done_ends_the_submissions_that_wait_for_the_runs_worker() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    delivered_in(state.path(), work.path());
    let waiting = crate::waiting::Waiting {
        worktree: "heelr".to_string(),
        root: work.path().to_path_buf(),
        submission: "S1".to_string(),
        round: 1,
        run: "fix-anchors".to_string(),
        pointer: "read it".to_string(),
        at: 3,
    };
    crate::waiting::keep(&space(state.path()), &waiting).unwrap();
    let hc = drover_beside(vec![live_worker()]);

    done(&hc, state.path(), None, "fix-anchors", false, 4).unwrap();

    assert_eq!(crate::waiting::waiting(&space(state.path())).unwrap(), []);
}

/// Unix alone: Windows has no read-only mode a test can give the log this way.
#[cfg(unix)]
#[test]
fn done_that_can_not_write_its_news_leaves_the_runs_submissions_waiting() {
    use std::os::unix::fs::PermissionsExt;

    let state = tempfile::tempdir().unwrap();
    let work = repository();
    delivered_in(state.path(), work.path());
    let waiting = crate::waiting::Waiting {
        worktree: "heelr".to_string(),
        root: work.path().to_path_buf(),
        submission: "S1".to_string(),
        round: 1,
        run: "fix-anchors".to_string(),
        pointer: "read it".to_string(),
        at: 3,
    };
    let space = space(state.path());
    crate::waiting::keep(&space, &waiting).unwrap();
    // A news log that can be read and not written.
    fs::write(space.news().path(), "").unwrap();
    fs::set_permissions(space.news().path(), fs::Permissions::from_mode(0o444)).unwrap();
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", false, 4);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(crate::waiting::waiting(&space).unwrap(), [waiting]);
    assert_eq!(*hc.killed.borrow(), [] as [&str; 0]);
}

/// Unix alone: Windows has no read-only mode a test can give the log this way.
#[cfg(unix)]
#[test]
fn done_ends_the_worker_when_it_can_not_end_the_runs_submissions() {
    use std::os::unix::fs::PermissionsExt;

    let state = tempfile::tempdir().unwrap();
    let work = repository();
    delivered_in(state.path(), work.path());
    let waiting = crate::waiting::Waiting {
        worktree: "heelr".to_string(),
        root: work.path().to_path_buf(),
        submission: "S1".to_string(),
        round: 1,
        run: "fix-anchors".to_string(),
        pointer: "read it".to_string(),
        at: 3,
    };
    let space = space(state.path());
    crate::waiting::keep(&space, &waiting).unwrap();
    // An inbox that can be read and not written.
    fs::set_permissions(space.inbox().path(), fs::Permissions::from_mode(0o444)).unwrap();
    let hc = drover_beside(vec![live_worker()]);

    let ended = done(&hc, state.path(), None, "fix-anchors", false, 4);

    let ended = ended.unwrap();
    assert_eq!(*hc.killed.borrow(), ["t2"]);
    assert_eq!(
        news_in(state.path()).last().map(|news| news.kind),
        Some(Kind::Done)
    );
    // The drover is told, so it can end them before a new run takes the name.
    let why = ended
        .still_waiting
        .clone()
        .expect("nothing said S1 still waits");
    let text = ended.to_text();
    assert!(
        text.ends_with(&format!(
            "\ncouldn't end the submissions that waited for its worker: {why:#}\nrun `heelr run done fix-anchors` again once the space's inbox.jsonl can be written, or a new run named fix-anchors would get them"
        )),
        "{text}"
    );

    // Run again once the inbox can be written, it ends them.
    fs::set_permissions(space.inbox().path(), fs::Permissions::from_mode(0o644)).unwrap();
    let again = done(
        &drover_beside(vec![]),
        state.path(),
        None,
        "fix-anchors",
        false,
        5,
    )
    .unwrap();
    assert_eq!(again.still_waiting, None);
    assert_eq!(crate::waiting::waiting(&space).unwrap(), []);
}

/// A fake `hc` with the trouble a test gives it. A terminal it ended reads as finished, as
/// it does in `hc`.
#[derive(Default)]
struct Troubled {
    hc: FakeHc,
    /// Whether `hc ls --all` fails.
    unlisted: bool,
    /// The terminal whose label `hc` refuses.
    refused: Option<&'static str>,
}

impl Hc for Troubled {
    fn terminals_in_space(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
        self.hc.terminals_in_space(space)
    }
    fn app_terminals(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
        self.hc.app_terminals(space)
    }
    fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<crate::hc::Listed>> {
        if self.unlisted {
            return Err(Error::HcFailed {
                args: vec!["ls".to_string(), "--all".to_string()],
                stderr: "the core isn't running".to_string(),
            }
            .into());
        }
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
    fn terminal(&self, address: &str) -> Result<crate::hc::Detail, Error> {
        let mut detail = self.hc.terminal(address)?;
        if self
            .hc
            .killed
            .borrow()
            .iter()
            .any(|killed| killed == address)
        {
            detail.state = Some("finished".to_string());
        }
        Ok(detail)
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
        if self.refused == Some(address) {
            return Err(Error::HcFailed {
                args: vec!["label".to_string(), address.to_string()],
                stderr: "no such terminal".to_string(),
            }
            .into());
        }
        self.hc.label(address, key, value)
    }
    fn kill(&self, address: &str) -> Result<(), Error> {
        self.hc.kill(address)
    }
    fn interrupt(&self, address: &str) -> anyhow::Result<()> {
        self.hc.interrupt(address)
    }
    fn events(&self, space: &str) -> anyhow::Result<crate::hc::Events> {
        self.hc.events(space)
    }
}

/// The worker that ended on `fix-anchors` in terminal `t3`, in space `sp1`, beside the live
/// one that replaced it in `t2`.
fn restarted_worker() -> FakeHc {
    let mut ended = ended_worker_in("sp1");
    ended.address = "t3".to_string();
    drover_beside(vec![live_worker(), ended])
}

#[test]
fn done_labels_the_live_worker_once_and_the_ended_one_beside_it() {
    let state = tempfile::tempdir().unwrap();
    let hc = Troubled {
        hc: restarted_worker(),
        ..Troubled::default()
    };

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    let labelled: Vec<String> = hc
        .hc
        .labelled
        .borrow()
        .iter()
        .map(|(address, _, _)| address.clone())
        .collect();
    assert_eq!(labelled, ["t2", "t3"]);
    assert_eq!(done.unlabelled, None);
}

#[test]
fn done_ends_the_live_worker_when_it_can_not_list_the_ended_ones_and_says_so() {
    let state = tempfile::tempdir().unwrap();
    let hc = Troubled {
        hc: restarted_worker(),
        unlisted: true,
        ..Troubled::default()
    };

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(*hc.hc.killed.borrow(), ["t2"]);
    assert_eq!(
        done.unlabelled.as_deref(),
        Some(
            "couldn't label a terminal of its worker's that had already ended: \
             `hc ls --all` failed: the core isn't running"
        )
    );
}

#[test]
fn done_ends_the_live_worker_when_hc_refuses_to_label_an_ended_one_and_says_so() {
    let state = tempfile::tempdir().unwrap();
    let hc = Troubled {
        hc: restarted_worker(),
        refused: Some("t3"),
        ..Troubled::default()
    };

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(*hc.hc.killed.borrow(), ["t2"]);
    assert!(
        done.to_text()
            .contains("couldn't label a terminal of its worker's that had already ended: "),
        "{}",
        done.to_text()
    );
}

/// A clone whose `main` is pushed to a bare `origin` beside it, and the worktree that
/// `heelr run start --worktree` made in it for `fix-anchors`, recorded in space `sp1` under
/// `root`, on the branch `fix-anchors` with one commit of its own. The run delivered there.
fn worktree_run(root: &Path) -> (tempfile::TempDir, Worktree) {
    use crate::git::fixture::run as git_run;

    let top = tempfile::tempdir().unwrap();
    let origin = top.path().join("origin.git");
    git_run(
        top.path(),
        &["init", "--quiet", "--bare", origin.to_str().unwrap()],
    );
    let source = repository();
    let clone = top.path().join("clone");
    let source_path = source.path().to_str().unwrap();
    git_run(
        top.path(),
        &["clone", "--quiet", source_path, clone.to_str().unwrap()],
    );
    git_run(
        &clone,
        &["remote", "set-url", "origin", origin.to_str().unwrap()],
    );
    git_run(
        &clone,
        &["push", "--quiet", "--set-upstream", "origin", "main"],
    );
    let folder = top.path().join("fix-anchors");
    let path = folder.to_str().unwrap();
    git_run(
        &clone,
        &["worktree", "add", "--quiet", "-b", "fix-anchors", path],
    );
    fs::write(folder.join("fix.txt"), "fixed\n").unwrap();
    git_run(&folder, &["add", "fix.txt"]);
    git_run(&folder, &["commit", "--quiet", "--message", "fix"]);
    let made = Worktree {
        run: "fix-anchors".to_string(),
        at: 1,
        repository: clone,
        folder: folder.clone(),
        branch: "fix-anchors".to_string(),
        commit: crate::git::head(&folder).unwrap().unwrap(),
        from_branch: None,
    };
    space(root).worktrees().append(&made).unwrap();
    delivered_in(root, &folder);
    (top, made)
}

/// Pushes the run's branch, squash-merges it into `main` on the remote, then deletes it on
/// the remote and prunes it here, as a host does once the pull request squash-merges.
fn squash_merged(made: &Worktree) {
    use crate::git::fixture::run as git_run;

    let push = ["push", "--quiet", "--set-upstream", "origin", "fix-anchors"];
    git_run(&made.folder, &push);
    // The host's merge: one commit on `main` that holds the branch's whole change.
    let clone = &made.repository;
    git_run(clone, &["merge", "--quiet", "--squash", "fix-anchors"]);
    git_run(clone, &["commit", "--quiet", "--message", "fix (#1)"]);
    git_run(clone, &["push", "--quiet", "origin", "main"]);
    git_run(clone, &["reset", "--quiet", "--hard", "HEAD~1"]);
    git_run(
        clone,
        &["push", "--quiet", "origin", "--delete", "fix-anchors"],
    );
    git_run(clone, &["fetch", "--quiet", "--prune"]);
}

#[test]
fn done_with_worktree_removes_the_worktree_and_deletes_its_branch_after_a_squash_merge() {
    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    squash_merged(&made);
    let hc = drover_beside(vec![live_worker()]);

    let done = done(&hc, state.path(), None, "fix-anchors", true, 7).unwrap();

    assert_eq!(done.removed.as_ref(), Some(&made));
    assert_eq!(done.not_removed, None);
    assert!(!made.folder.exists(), "{}", made.folder.display());
    assert!(!crate::git::has_branch(&made.repository, "fix-anchors").unwrap());
    assert_eq!(news_in(state.path()), [told(7, Kind::Done, "t2")]);
    assert_eq!(*hc.killed.borrow(), ["t2"]);
}

#[test]
fn done_with_worktree_says_it_removed_the_worktree_and_the_branch() {
    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    squash_merged(&made);
    let hc = drover_beside(vec![]);

    let text = done(&hc, state.path(), None, "fix-anchors", true, 7)
        .unwrap()
        .to_text();

    let expected = format!(
        "its worktree {} and its branch fix-anchors were removed",
        made.folder.display()
    );
    assert!(text.ends_with(&expected), "{text}");
}

#[test]
fn done_with_worktree_refuses_a_branch_with_a_commit_no_remote_holds_and_changes_nothing() {
    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", true, 7).unwrap_err();

    assert_eq!(
        format!("{refused:#}"),
        "ask the engineer whether to push the commits, or to keep the branch with `heelr run done fix-anchors`. The run isn't done, and its worktree and branch stay: the run `fix-anchors` has 1 commit on its branch fix-anchors that no remote holds"
    );
    assert!(made.folder.is_dir());
    assert!(crate::git::has_branch(&made.repository, "fix-anchors").unwrap());
    assert_eq!(news_in(state.path()), []);
    assert_eq!(hc.killed.borrow().len(), 0);
}

#[test]
fn done_with_worktree_refuses_an_untracked_file_and_changes_nothing() {
    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    squash_merged(&made);
    fs::write(made.folder.join("notes.txt"), "draft\n").unwrap();
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", true, 7).unwrap_err();

    assert_matches!(refused.downcast_ref::<Error>(), Some(Error::RunUncommitted { folder, .. }) if *folder == made.folder);
    assert!(made.folder.is_dir());
    assert!(crate::git::has_branch(&made.repository, "fix-anchors").unwrap());
    assert_eq!(news_in(state.path()), []);
}

#[test]
fn done_with_worktree_refuses_a_run_heelr_made_no_worktree_for() {
    let state = tempfile::tempdir().unwrap();
    let work = repository();
    delivered_in(state.path(), work.path());
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", true, 7).unwrap_err();

    assert_eq!(
        format!("{refused:#}"),
        "run `heelr run done fix-anchors` without `--worktree`: the run `fix-anchors` wasn't started with `--worktree`"
    );
    assert_eq!(news_in(state.path()), []);
}

#[test]
fn done_without_worktree_leaves_the_worktree_and_its_branch() {
    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    squash_merged(&made);
    let hc = drover_beside(vec![]);

    let done = done(&hc, state.path(), None, "fix-anchors", false, 7).unwrap();

    assert_eq!(done.removed, None);
    assert!(made.folder.is_dir());
    assert!(crate::git::has_branch(&made.repository, "fix-anchors").unwrap());
}

#[test]
fn done_with_worktree_refuses_a_commit_made_after_the_squash_merge_and_changes_nothing() {
    use crate::git::fixture::run as git_run;

    let state = tempfile::tempdir().unwrap();
    let (_top, made) = worktree_run(state.path());
    squash_merged(&made);
    fs::write(made.folder.join("more.txt"), "more\n").unwrap();
    git_run(&made.folder, &["add", "more.txt"]);
    git_run(&made.folder, &["commit", "--quiet", "--message", "more"]);
    let hc = drover_beside(vec![live_worker()]);

    let refused = done(&hc, state.path(), None, "fix-anchors", true, 7).unwrap_err();

    assert_matches!(
        refused.downcast_ref::<Error>(),
        Some(Error::RunNotPushed { commits: 2, .. })
    );
    assert!(made.folder.is_dir());
    assert!(crate::git::has_branch(&made.repository, "fix-anchors").unwrap());
    assert_eq!(news_in(state.path()), []);
}

/// The inbox of `sp1` at `at`, once its terminals have gone.
fn listed(root: &Path, at: u64) -> Vec<inbox::Item> {
    let space = space(root);
    let unopened = inbox::Unopened::of(&space, &[]);
    inbox::items(&[], &news_in(root), &Default::default(), &unopened, at)
}
