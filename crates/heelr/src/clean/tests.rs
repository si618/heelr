//! The tests of `heelr clean`. Each cleans a state folder of its own beside a fake `hc`, and
//! the modules sort them by what is listed or removed.

use tempfile::TempDir;

use super::*;
use crate::git::fixture::{repository, run as git_run};
use crate::hc::Role;
use crate::hc::fake::{FakeHc, reporting};
use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL, WATCHED_LABEL, WHERE_LABEL};
use crate::learn::Learning;
use crate::profile::CLAUDE_CODE;
use crate::reflect::fixture::suggested;
use crate::review::{BaseFrom, reference};
use crate::run::Progress;
use crate::session::Session;
use crate::waiting;
use crate::watch::fixture::logged;
use crate::watch::{Kind, News};

mod closed_spaces;
mod contents;
mod done_runs;
mod gone_reviews;
mod kept_demos;
mod listed;
mod old_lines;
mod over_runs;
mod removals;
mod text;

/// A line of the watcher's log, read for its time alone.
#[derive(Deserialize)]
struct OfLog {
    at: u64,
}

const DAY: u64 = inbox::FAILED_KEPT_MS;
/// The time every test cleans at, long after the news the tests record.
const NOW: u64 = 10 * DAY;

/// Space `sp1` with a live worker on the run `live`.
fn hc() -> FakeHc {
    FakeHc {
        terminals: vec![reporting(
            "t2",
            "working",
            None,
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "worker"),
                (RUN_LABEL, "live"),
            ],
        )],
        ..FakeHc::default()
    }
}

/// Records everything a run leaves: a piece of news, two lines of progress, a session,
/// and a brief.
fn left(space: &Space, run: &str, kind: Kind, at: u64) {
    space
        .news()
        .append(&News {
            at,
            kind,
            run: run.to_string(),
            address: "t9".to_string(),
            detail: None,
        })
        .unwrap();
    for text in ["started", "moved an anchor"] {
        space
            .progress()
            .append(&Progress {
                run: run.to_string(),
                at,
                text: text.to_string(),
                done: None,
                ready: false,
                starts: false,
                folder: None,
                tree: None,
                began: None,
            })
            .unwrap();
    }
    space
        .sessions()
        .append(&Session {
            role: Role::Worker,
            reviewer: None,
            run: Some(run.to_string()),
            review: None,
            round: None,
            address: Some("t9".to_string()),
            agent: Some(CLAUDE_CODE.name.to_string()),
            model: None,
            session: "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60".to_string(),
            folder: PathBuf::from("/work"),
            at,
        })
        .unwrap();
    fs::create_dir_all(space.briefs()).unwrap();
    fs::write(space.brief(run), "do it").unwrap();
}

/// A space with the run `live`, which has a terminal, and the runs `old` and `older`,
/// which have none.
fn space() -> (TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    left(&space, "old", Kind::Ready, 5);
    left(&space, "live", Kind::WorkingAgain, 6);
    left(&space, "older", Kind::Failed, 4);
    (state, space)
}

fn runs_of(log: &crate::state::Log) -> Vec<String> {
    runs_in(log).unwrap()
}

/// Records a review of one round for a worktree named `worktree` at `root`, with the
/// round's ref naming `named` in the repository at `repository`.
fn reviewed(space: &Space, repository: &Path, root: &Path, worktree: &str, named: &str) -> Round {
    let round = Round {
        n: 1,
        at: 3,
        root: root.to_path_buf(),
        base: named.to_string(),
        base_from: BaseFrom::Head,
        snapshot: named.to_string(),
        reference: reference("sp1", worktree, 1),
        head: None,
        merges: Vec::new(),
        own_from: None,
        left_out: Vec::new(),
        size: None,
        held_back: Vec::new(),
        commits: None,
        included: Vec::new(),
    };
    git::name(repository, &round.reference, named).unwrap();
    space.review(worktree).append(&round).unwrap();
    fs::write(
        space.reviews().join(format!("{worktree}.threads.jsonl")),
        "",
    )
    .unwrap();
    fs::write(space.standards_brief(worktree, 1), "read it").unwrap();
    fs::write(space.submission(worktree, "S1"), "sent").unwrap();
    fs::write(space.question(worktree, "C1"), "asked").unwrap();
    round
}

fn head_of(repository: &Path) -> String {
    git::head(repository).unwrap().unwrap()
}

/// What `clean` lists for `sp1` now, item by item.
fn items_of(state: &TempDir) -> Items {
    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    listed.items.unwrap()
}

/// Removes what was listed as `listed`.
fn remove_listed(state: &TempDir, listed: &str) -> Cleaned {
    clean_listed(&hc(), state.path(), Some("sp1"), listed, NOW).unwrap()
}

/// Writes the watcher's log of `space` as lines of one event, so they share a time.
fn logged_at_once(space: &Space, names: impl IntoIterator<Item = usize>) {
    let lines: String = names
        .into_iter()
        .map(|name| format!("{{\"at\":5,\"text\":\"line {name}\"}}\n"))
        .collect();
    fs::create_dir_all(space.dir()).unwrap();
    fs::write(space.watch_log().path(), lines).unwrap();
}

/// Records a session of `role` in `space`, of the review of `review` when it's given.
fn session_of(space: &Space, role: Role, review: Option<&str>, at: u64) {
    space
        .sessions()
        .append(&Session {
            role,
            reviewer: None,
            run: None,
            review: review.map(str::to_string),
            round: review.map(|_| 1),
            address: Some("t5".to_string()),
            agent: Some(CLAUDE_CODE.name.to_string()),
            model: None,
            session: "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52".to_string(),
            folder: PathBuf::from("/work"),
            at,
        })
        .unwrap();
}

/// Makes every file under `folder` as old as `at`.
fn all_written(folder: &Path, at: u64) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all_written(&path, at);
            continue;
        }
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(UNIX_EPOCH + std::time::Duration::from_millis(at))
            .unwrap();
    }
}

/// Makes the brief of `run` as old as `at`.
fn brief_written(space: &Space, run: &str, at: u64) {
    let brief = fs::File::options()
        .write(true)
        .open(space.brief(run))
        .unwrap();
    brief
        .set_modified(UNIX_EPOCH + std::time::Duration::from_millis(at))
        .unwrap();
}

/// The space of [`space`], with each brief as old as its run's news.
fn aged_space() -> (TempDir, Space) {
    let (state, space) = space();
    for (run, at) in [("old", 5), ("live", 6), ("older", 4)] {
        brief_written(&space, run, at);
    }
    (state, space)
}

/// Gives the space `name` in `state` what a run left, with no terminal in `hc`.
fn closed(state: &TempDir, name: &str) -> Space {
    let space = Space::new(state.path(), name).unwrap();
    left(&space, "done", Kind::Approved, 3);
    space
}

/// Records learning `id` in `space`.
fn learned(space: &Space, id: &str) {
    space
        .learnings()
        .append(&serde_json::json!({
            "id": id, "at": 1, "folder": "/work", "happened": "h", "helped": "w",
        }))
        .unwrap();
}

/// Records in `space` a reflection that covered learning `L1`, with its file.
fn reflected(space: &Space) {
    learned(space, "L1");
    space
        .reflections()
        .append(&reflect::Reflection {
            n: 1,
            at: 2,
            learnings: vec!["L1".to_string()],
            citable: None,
        })
        .unwrap();
    fs::create_dir_all(space.reflections_folder()).unwrap();
    fs::write(space.reflection(1), "# Reflection 1").unwrap();
}

/// A space with the run `live`, and the run `finished`, which `heelr run done` ended at
/// `at`.
fn done_at(at: u64) -> (TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    left(&space, "live", Kind::WorkingAgain, 6);
    left(&space, "finished", Kind::Ready, at - 1);
    space
        .news()
        .append(&News {
            at,
            kind: Kind::Done,
            run: "finished".to_string(),
            address: "t9".to_string(),
            detail: None,
        })
        .unwrap();
    (state, space)
}
