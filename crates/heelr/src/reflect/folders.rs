//! The folders a space's agents worked in, so whoever reads a reflection reads the files of
//! the repository a learning is about. `heelr reflect --space` runs from any folder, so the
//! folder it runs in says nothing about the space.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::digest::{inside, of_no_run};
use crate::error::Error;
use crate::hc::Role;
use crate::review::{self, Round};
use crate::run::{Progress, work_folders, worktree};
use crate::session::Session;
use crate::state::Space;

/// What the space's records say of where its agents worked.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Folders {
    /// Where the last drover started.
    pub drover: Option<PathBuf>,
    /// Where the work of each run, and of each review of no run, is. The latest is last.
    pub work: Vec<Work>,
}

/// Where one piece of work was done.
#[derive(Debug, PartialEq, Eq)]
pub struct Work {
    pub of: Of,
    pub folder: PathBuf,
    /// The repository, when the folder is in a worktree Heelr made for the run.
    pub repository: Option<PathBuf>,
    /// When the space last recorded something of it, in milliseconds since the Unix epoch.
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Of {
    Run(String),
    Review(String),
}

impl Folders {
    /// Where a reflector starts: the last drover's folder, else the folder of the latest work
    /// that's still there. An agent has run in either, so the agent trusts it. `None` when the
    /// space records no folder that's there.
    pub fn start(&self) -> Option<&Path> {
        self.drover
            .iter()
            .chain(self.work.iter().rev().map(|work| &work.folder))
            .map(PathBuf::as_path)
            .find(|folder| folder.is_dir())
    }
}

/// Reads the folders of `space`. A run's folder and whether a review is of a run are what
/// [`digest`](super::digest) says of them, so the two sections of a reflection agree.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's worktrees, sessions, progress, or reviews can't be
/// read.
pub fn folders(space: &Space) -> Result<Folders, Error> {
    let runs = work_folders(space)?;
    let reviews: BTreeMap<String, Vec<Round>> = review::all(space)?.into_iter().collect();
    let sessions = space.sessions().read::<Session>()?.records;
    let progress = space.progress().read::<Progress>()?.records;
    let made: BTreeMap<String, worktree::Worktree> = worktree::recorded(space)?
        .into_iter()
        .map(|made| (made.run.clone(), made))
        .collect();

    let mut work: Vec<Work> = of_no_run(&runs, &reviews)
        .into_iter()
        .filter_map(|(name, rounds)| {
            let last = rounds.last()?;
            Some(Work {
                of: Of::Review(name.clone()),
                folder: last.root.clone(),
                repository: None,
                at: last.at,
            })
        })
        .collect();
    for (run, folder) in runs {
        let made = made.get(&run);
        let at = made
            .map(|made| made.at)
            .into_iter()
            .chain(
                sessions
                    .iter()
                    .filter(|session| session.run.as_ref() == Some(&run))
                    .map(|session| session.at),
            )
            .chain(
                progress
                    .iter()
                    .filter(|progress| progress.run == run)
                    .map(|progress| progress.at),
            )
            .max()
            .unwrap_or_default();
        work.push(Work {
            repository: made
                .filter(|made| inside(&folder, &made.folder))
                .map(|made| made.repository.clone()),
            of: Of::Run(run),
            folder,
            at,
        });
    }
    work.sort_by_key(|work| work.at);
    let drover = sessions
        .into_iter()
        .rfind(|session| session.role == Role::Drover)
        .map(|session| session.folder);
    Ok(Folders { drover, work })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::reflect::fixture::{sp1, state};

    fn drover(space: &Space, folder: &Path) {
        space
            .sessions()
            .append(&json!({ "role": "drover", "session": "s", "folder": folder, "at": 1 }))
            .unwrap();
    }

    fn worker(space: &Space, run: &str, folder: &Path, at: u64) {
        space
            .sessions()
            .append(&json!({
                "role": "worker", "run": run, "session": "s", "folder": folder, "at": at,
            }))
            .unwrap();
    }

    fn delivered(space: &Space, run: &str, folder: &Path, at: u64) {
        space
            .progress()
            .append(&json!({ "run": run, "at": at, "text": "done", "done": 100, "ready": true, "folder": folder }))
            .unwrap();
    }

    fn made(space: &Space, run: &str, folder: &Path, at: u64) {
        space
            .worktrees()
            .append(&json!({
                "run": run, "at": at, "repository": "/repo", "folder": folder,
                "branch": run, "commit": "abc",
            }))
            .unwrap();
    }

    fn reviewed(space: &Space, name: &str, root: &Path, at: u64) {
        space
            .review(name)
            .append(&json!({
                "n": 1, "at": at, "root": root, "base": "b", "base_from": "branch-point",
                "snapshot": "s", "reference": "r", "head": null,
            }))
            .unwrap();
    }

    fn work(of: Of, folder: &str, repository: Option<&str>, at: u64) -> Work {
        Work {
            of,
            folder: folder.into(),
            repository: repository.map(PathBuf::from),
            at,
        }
    }

    fn run(name: &str) -> Of {
        Of::Run(name.to_string())
    }

    #[test]
    fn folders_gives_a_run_the_folder_it_delivered_in_and_its_review() {
        let state = state();
        let space = sp1(state.path());
        worker(&space, "a", Path::new("/main"), 1);
        delivered(&space, "a", Path::new("/a"), 2);
        reviewed(&space, "a", Path::new("/a"), 3);

        let found = folders(&space).unwrap();

        assert_eq!(found.work, [work(run("a"), "/a", None, 2)]);
    }

    #[test]
    fn folders_gives_a_review_to_the_run_that_worked_inside_its_checkout() {
        let state = state();
        let space = sp1(state.path());
        worker(&space, "a", Path::new("/a/crates"), 1);
        reviewed(&space, "a", Path::new("/a"), 2);
        reviewed(&space, "c", Path::new("/c"), 3);

        let found = folders(&space).unwrap();

        assert_eq!(
            found.work,
            [
                work(run("a"), "/a/crates", None, 1),
                work(Of::Review("c".to_string()), "/c", None, 3),
            ]
        );
    }

    #[test]
    fn folders_leaves_out_a_session_from_before_the_runs_worktree_was_made() {
        let state = state();
        let space = sp1(state.path());
        worker(&space, "a", Path::new("/main"), 1);
        made(&space, "a", Path::new("/a"), 2);

        let found = folders(&space).unwrap();

        assert_eq!(found.work, [work(run("a"), "/a", Some("/repo"), 2)]);
    }

    #[test]
    fn folders_gives_no_repository_to_a_run_that_left_its_worktree() {
        let state = state();
        let space = sp1(state.path());
        made(&space, "a", Path::new("/a"), 1);
        delivered(&space, "a", Path::new("/elsewhere"), 2);

        let found = folders(&space).unwrap();

        assert_eq!(found.work, [work(run("a"), "/elsewhere", None, 2)]);
    }

    #[test]
    fn start_is_the_last_drovers_folder_then_the_latest_work_that_is_still_there() {
        let state = state();
        let space = sp1(state.path());
        let there = tempfile::tempdir().unwrap();
        let [last, first, second] = ["last", "first", "second"].map(|name| {
            let folder = there.path().join(name);
            std::fs::create_dir(&folder).unwrap();
            folder
        });
        drover(&space, &first);
        drover(&space, &last);
        // By name, `a` comes first, and it's the later of the two.
        made(&space, "a", &second, 3);
        made(&space, "b", &first, 2);
        made(&space, "gone", &there.path().join("gone"), 4);

        let found = folders(&space).unwrap();
        let with_the_drovers = found.start().map(Path::to_path_buf);
        std::fs::remove_dir(&last).unwrap();

        assert_eq!(with_the_drovers, Some(last));
        assert_eq!(found.start(), Some(second.as_path()));
    }

    #[test]
    fn start_is_none_when_the_space_records_no_folder() {
        let state = state();

        let found = folders(&sp1(state.path())).unwrap();

        assert_eq!(found, Folders::default());
        assert_eq!(found.start(), None);
    }
}
