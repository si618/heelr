//! The folders a space's agents worked in, so whoever reads a reflection reads the files of
//! the repository a learning is about. `heelr reflect --space` runs from any folder, so the
//! folder it runs in says nothing about the space.

use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::hc::Role;
use crate::run::worktree::Worktree;
use crate::session::Session;
use crate::state::Space;

/// What the space's records say of where its agents worked.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Folders {
    /// Where the last drover started.
    pub drover: Option<PathBuf>,
    /// Where each run, and each review of no run, was last worked on, the first started
    /// first.
    pub work: Vec<Work>,
}

/// Where one piece of work was done.
#[derive(Debug, PartialEq, Eq)]
pub struct Work {
    pub of: Of,
    pub folder: PathBuf,
    /// The repository the folder is a worktree of, when Heelr made it.
    pub repository: Option<PathBuf>,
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

/// Reads the folders of `space` from its sessions and the worktrees Heelr made. A fake agent
/// records no session, so its run's folder comes from the worktree alone.
pub fn folders(space: &Space) -> Result<Folders, Error> {
    let sessions = space.sessions().read::<Session>()?.records;
    let worktrees = space.worktrees().read::<Worktree>()?.records;
    let mut folders = Folders::default();
    for made in worktrees {
        put(
            &mut folders.work,
            Of::Run(made.run),
            made.folder,
            Some(made.repository),
        );
    }
    for session in &sessions {
        if session.role == Role::Drover {
            folders.drover = Some(session.folder.clone());
        } else if let Some(run) = &session.run {
            put(
                &mut folders.work,
                Of::Run(run.clone()),
                session.folder.clone(),
                None,
            );
        }
    }
    for session in sessions {
        let Some(review) = session.review else {
            continue;
        };
        let is_a_runs = folders
            .work
            .iter()
            .any(|work| matches!(work.of, Of::Run(_)) && work.folder == session.folder);
        if !is_a_runs {
            put(&mut folders.work, Of::Review(review), session.folder, None);
        }
    }
    Ok(folders)
}

/// Records that `of` was worked on in `folder`. A later folder replaces an earlier one, and
/// the same folder keeps the repository it had.
fn put(work: &mut Vec<Work>, of: Of, folder: PathBuf, repository: Option<PathBuf>) {
    match work.iter_mut().find(|known| known.of == of) {
        Some(known) if known.folder == folder => {
            known.repository = repository.or_else(|| known.repository.take());
        }
        Some(known) => {
            known.folder = folder;
            known.repository = repository;
        }
        None => work.push(Work {
            of,
            folder,
            repository,
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::reflect::fixture::{sp1, state};

    fn session(space: &Space, extra: Value, folder: &Path) {
        let mut line = json!({ "session": "s", "folder": folder, "at": 1 });
        line.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        space.sessions().append(&line).unwrap();
    }

    fn made(space: &Space, run: &str, folder: &Path) {
        space
            .worktrees()
            .append(&json!({
                "run": run, "at": 1, "repository": "/repo", "folder": folder,
                "branch": run, "commit": "abc",
            }))
            .unwrap();
    }

    fn work(of: Of, folder: &str, repository: Option<&str>) -> Work {
        Work {
            of,
            folder: folder.into(),
            repository: repository.map(PathBuf::from),
        }
    }

    #[test]
    fn folders_gives_each_run_its_last_folder_and_the_repository_heelr_made_it_from() {
        let state = state();
        let space = sp1(state.path());
        made(&space, "a", Path::new("/a"));
        session(
            &space,
            json!({ "role": "worker", "run": "a" }),
            Path::new("/a"),
        );
        session(
            &space,
            json!({ "role": "worker", "run": "b" }),
            Path::new("/old"),
        );
        session(
            &space,
            json!({ "role": "worker", "run": "b" }),
            Path::new("/b"),
        );

        let found = folders(&space).unwrap();

        assert_eq!(
            found.work,
            [
                work(Of::Run("a".into()), "/a", Some("/repo")),
                work(Of::Run("b".into()), "/b", None),
            ]
        );
    }

    #[test]
    fn folders_names_a_review_only_when_it_reads_no_runs_folder() {
        let state = state();
        let space = sp1(state.path());
        session(
            &space,
            json!({ "role": "worker", "run": "a" }),
            Path::new("/a"),
        );
        session(
            &space,
            json!({ "role": "reviewer", "review": "a" }),
            Path::new("/a"),
        );
        session(
            &space,
            json!({ "role": "verifier", "review": "c" }),
            Path::new("/c"),
        );

        let found = folders(&space).unwrap();

        assert_eq!(
            found.work,
            [
                work(Of::Run("a".into()), "/a", None),
                work(Of::Review("c".into()), "/c", None),
            ]
        );
    }

    #[test]
    fn start_is_the_last_drovers_folder_then_the_latest_work_that_is_still_there() {
        let state = state();
        let space = sp1(state.path());
        let there = tempfile::tempdir().unwrap();
        let [drover, first, second] = ["drover", "first", "second"].map(|name| {
            let folder = there.path().join(name);
            std::fs::create_dir(&folder).unwrap();
            folder
        });
        session(&space, json!({ "role": "drover" }), &first);
        session(&space, json!({ "role": "drover" }), &drover);
        made(&space, "a", &first);
        made(&space, "b", &second);
        made(&space, "gone", &there.path().join("gone"));

        let found = folders(&space).unwrap();
        let with_the_drovers = found.start().map(Path::to_path_buf);
        std::fs::remove_dir(&drover).unwrap();

        assert_eq!(with_the_drovers, Some(drover));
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
