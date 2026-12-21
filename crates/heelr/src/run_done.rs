//! `heelr run done`: the drover ends a run once the engineer says its work was accepted,
//! merged, or dropped. It records `done` news for the run, which takes the run out of the
//! inbox, so `heelr clean` treats it as over. Then it ends the worker's terminal, if it's
//! live. The order matters: the watcher reads the news when the terminal ends, and makes no
//! `failed` news of it.
//!
//! Without `--worktree` it never touches the run's worktree or its branch. With it, for a
//! run that `heelr run start --worktree` made a worktree for, it removes the worktree and
//! deletes the branch once the worker has ended, and refuses first while either holds work
//! that would be lost. It never touches anything on a remote.

use std::path::PathBuf;

use serde::Serialize;

use crate::error::Error;
use crate::git;
use crate::hc::{DONE_LABEL, Hc, RUN_LABEL, SPACE_LABEL, find_labelled, own_space_of};
use crate::run::worktree::{self, Worktree};
use crate::run::{check_name, latest_progress, work_folders};
use crate::state::Space;
use crate::watch::{Kind, News};

/// What `heelr run done` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Done {
    pub run: String,
    pub space: String,
    /// The worker's terminal that it ended. `None` when the run had no live terminal.
    pub ended: Option<String>,
    /// The folder of the run's work, which it found with every change committed. `None`
    /// when Heelr recorded none, or it's gone.
    pub folder: Option<PathBuf>,
    /// Why the submissions that waited for the run's worker couldn't be ended, such as an
    /// inbox that can't be written. `None` when they were, or there were none. Until
    /// they're ended, a new run that takes the name would get them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_waiting: Option<String>,
    /// Why a terminal of the run's worker couldn't be labelled `heelr.done`: the one this
    /// ended, or one that had already ended. `None` when each one was. A watcher that starts
    /// after `heelr clean` removes the run reads an unlabelled one as a failed worker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlabelled: Option<String>,
    /// The worktree it removed, with its branch, for `--worktree`. `None` without it, and
    /// when the removal failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<Worktree>,
    /// Why git didn't remove the worktree or delete its branch, for `--worktree`. The run
    /// is done all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_removed: Option<String>,
}

impl Done {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = match &self.ended {
            Some(address) => format!(
                "run {} is done: it left the inbox, and its worker's terminal {address} has ended",
                self.run
            ),
            None => format!(
                "run {} is done: it left the inbox, and it had no live terminal to end",
                self.run
            ),
        };
        if let Some(why) = &self.still_waiting {
            text.push_str(&format!(
                "\ncouldn't end the submissions that waited for its worker: {why:#}\nrun `heelr run done {run}` again once the space's inbox.jsonl can be written, or a new run named {run} would get them",
                run = self.run
            ));
        }
        if let Some(removed) = &self.removed {
            text.push_str(&format!(
                "\nits worktree {} and its branch {} were removed",
                removed.folder.display(),
                removed.branch
            ));
        }
        if let Some(why) = &self.not_removed {
            text.push_str(&format!(
                "\ncouldn't remove its worktree and branch: {why:#}\nrun `heelr run done {run} --worktree` again once that's fixed",
                run = self.run
            ));
        }
        if let Some(why) = &self.unlabelled {
            text.push_str(&format!(
                "\n{why:#}\nrun `heelr run done {run}` again, or a watcher that starts after `heelr clean` removes the run reports that worker as failed",
                run = self.run
            ));
        }
        text
    }
}

/// Ends `run` in `space`, or in the space this runs in, at the time `at`. A drover ends
/// only its own space's runs, so a `space` other than the one this terminal is in is
/// refused before anything is read or ended. It refuses a run
/// that no live terminal, news, or progress in the space names, and one whose work has
/// changes that no commit holds, naming the folder. The work's folder is where Heelr
/// recorded it: a folder that's gone, such as a worktree the engineer removed after the
/// merge, has nothing to lose, and neither has one that isn't in a repository.
///
/// It records `done` news that names the run's live terminal, or the terminal its last
/// news named, and then ends that live terminal. A run already marked `failed` is marked
/// `done` the same way, which clears it from the inbox.
///
/// With `remove_worktree`, it then removes the worktree Heelr made for the run and deletes
/// its branch. Before it records anything, it refuses a run Heelr made no worktree for, a
/// worktree with changes no commit holds, and a branch with commits no remote holds, as
/// [`git::local_commits`] counts them.
///
/// # Errors
///
/// Returns [`Error::RunName`] for a bad run name, [`Error::OtherSpace`] for another space, and
/// [`Error::UnknownRun`] when nothing in the space names the run. Returns [`Error::RunUncommitted`]
/// when its work has uncommitted changes, and with `remove_worktree`, [`Error::RunNoWorktree`] or
/// [`Error::RunNotPushed`]. Returns [`Error::State`] when the space's logs can't be read or
/// written, and the error `hc` reports when it can't end the worker's terminal.
pub fn done(
    hc: &impl Hc,
    root: &std::path::Path,
    space: Option<&str>,
    run: &str,
    remove_worktree: bool,
    at: u64,
) -> anyhow::Result<Done> {
    check_name(run)?;
    let space_id = own_space_of(hc, space, "heelr run done")?;
    let space = Space::new(root, &space_id)?;
    let live = find_labelled(hc, &space_id, RUN_LABEL, run)?;
    let last = space
        .news()
        .read::<News>()?
        .records
        .into_iter()
        .rfind(|news| news.run == run);
    let reported = latest_progress(&space)?.contains_key(run);
    if live.is_none() && last.is_none() && !reported {
        return Err(Error::UnknownRun {
            run: run.to_string(),
            space: space_id,
        }
        .into());
    }

    let folder = work_folders(&space)?
        .remove(run)
        .filter(|folder| folder.is_dir());
    if let Some(folder) = &folder
        && git::uncommitted(folder)? == Some(true)
    {
        return Err(Error::RunUncommitted {
            run: run.to_string(),
            folder: folder.clone(),
        }
        .advise("ask the engineer what becomes of the changes, because the run isn't done"));
    }

    let made = if remove_worktree {
        Some(removable(&space, run)?)
    } else {
        None
    };

    let address = live
        .clone()
        .or_else(|| last.map(|news| news.address))
        .unwrap_or_default();
    // The news goes before the kill, so the watcher finds it when the terminal ends.
    space.news().append(&News {
        at,
        kind: Kind::Done,
        run: run.to_string(),
        address,
        detail: None,
    })?;
    // A submission that waited for the worker waits no longer, so the watcher doesn't
    // start the worker again to take it, nor a new run that takes the name. It's ended
    // after the news, so a news log that can't be written leaves it waiting. One this
    // can't end, as when the inbox can't be read or written, the watcher ends while the
    // run is done, so the worker still ends. The watcher can't write that inbox either,
    // so the result says so, and running this again ends them.
    let still_waiting = crate::waiting::end(&space, run, at)
        .err()
        .map(|error| format!("{error:#}"));
    let mut unlabelled = Vec::new();
    if let Some(address) = &live {
        // The label outlasts the news, which `heelr clean` removes while `hc` still lists
        // the finished terminal. The news is what a running watcher reads when the worker
        // ends, so a label `hc` refuses doesn't keep the worker running: it's said, and
        // running this again labels the finished terminal. The label goes after the news,
        // because a watcher that hears it stops following the terminal, which a news log
        // that can't be written would leave running and unwatched.
        if let Err(error) = hc.label(address, DONE_LABEL, &at.to_string()) {
            unlabelled.push(format!(
                "couldn't label terminal {address} `heelr.done`: {error:#}"
            ));
        }
        if let Err(error) = hc.kill(address) {
            // The label's failure is said too, so running this again isn't the first sign.
            return Err(match unlabelled.pop() {
                Some(unlabelled) => Error::NotEndedNorLabelled {
                    source: error.into(),
                    unlabelled,
                },
                None => error,
            }
            .into());
        }
    }
    // A worker's terminal that had already ended gets the label too: `hc` lists it for a
    // day, and a watcher that starts after `heelr clean` would read it as a failed worker.
    // It comes after the live worker has ended, so nothing here keeps that worker running.
    if let Err(error) = label_ended(hc, &space_id, run, live.as_deref(), at) {
        unlabelled.push(format!(
            "couldn't label a terminal of its worker's that had already ended: {error:#}"
        ));
    }
    let unlabelled = (!unlabelled.is_empty()).then(|| unlabelled.join("\n"));
    // The worker has ended, so nothing works in the worktree as it goes.
    let (removed, not_removed) = match made {
        Some(made) => match git::remove_worktree(&made.repository, &made.folder, &made.branch) {
            Ok(()) => (Some(made), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        },
        None => (None, None),
    };

    Ok(Done {
        run: run.to_string(),
        space: space_id,
        ended: live,
        folder,
        still_waiting,
        unlabelled,
        removed,
        not_removed,
    })
}

/// The last worktree Heelr made for `run` in `space`, once deleting its branch loses no
/// commit: each is on a remote. [`done`] has already refused a worktree with changes that
/// no commit holds, because the run's work folder is its worktree.
fn removable(space: &Space, run: &str) -> anyhow::Result<Worktree> {
    let made = worktree::recorded(space)?
        .into_iter()
        .rfind(|made| made.run == run)
        .ok_or_else(|| {
            Error::RunNoWorktree {
                run: run.to_string(),
            }
            .advise(format!("run `heelr run done {run}` without `--worktree`"))
        })?;
    let commits = git::local_commits(&made.repository, &made.branch)?;
    if commits > 0 {
        return Err(Error::RunNotPushed {
            run: run.to_string(),
            branch: made.branch,
            commits,
        }
        .advise(format!(
            "ask the engineer whether to push the commits, or to keep the branch with `heelr run done {run}`. The run isn't done, and its worktree and branch stay"
        )));
    }
    Ok(made)
}

/// Labels `heelr.done` on each finished terminal in `space` that carries
/// `heelr.run=<run>`, other than `ended`, which this command has just ended. `ended` is
/// left unlabelled when `hc` refused its label, and running `heelr run done` again labels
/// it, because it has finished by then. A terminal `hc` drops between listing it and
/// reading it is left out. It stops at the first terminal `hc` refuses to label, and
/// running `heelr run done` again labels the rest.
fn label_ended(
    hc: &impl Hc,
    space: &str,
    run: &str,
    ended: Option<&str>,
    at: u64,
) -> anyhow::Result<()> {
    for listed in hc.run_terminals(run)? {
        if ended == Some(listed.address.as_str()) {
            continue;
        }
        let Ok(detail) = hc.terminal(&listed.address) else {
            continue;
        };
        if !detail.is_finished() || !detail.has_label(SPACE_LABEL, space) {
            continue;
        }
        hc.label(&detail.address, DONE_LABEL, &at.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
