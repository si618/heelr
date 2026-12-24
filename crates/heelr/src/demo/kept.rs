//! What `heelr demo end` keeps of a demo: its whole state folder, moved to
//! `demos/<started>/`, so its learnings and what a reflector makes of them outlive it.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use super::record;
use crate::error::Error;
use crate::hc::{DEMO_LABEL, Hc, RUN_LABEL, Role, live_terminals};
use crate::reflect::Reflection;
use crate::reflect::reflector::something_to_read;
use crate::run::latest_progress;
use crate::state::{
    DEMO, Demo, EndedDemo, Log, Space, demo_folder, kept_demos_folder, lock_file, move_folder,
    names, read_record, reflector_lock, write_whole,
};
use crate::watch::{Kind, News};

/// Records in the demo's own record which runs its end stops in `spaces`, and returns it.
/// The runs that an earlier end stopped before it failed count too.
pub(super) fn mark(
    hc: &impl Hc,
    root: &Path,
    demo: Demo,
    spaces: &[&str],
) -> anyhow::Result<EndedDemo> {
    let path = record(root);
    let earlier: Option<EndedDemo> = read_record(&path).ok().flatten();
    let mut stopped = earlier.map(|ended| ended.stopped).unwrap_or_default();
    for space in spaces {
        let workers = live_terminals(hc, space)?.into_iter().filter(|detail| {
            detail.has_role(&Role::Worker) && detail.labels.contains_key(DEMO_LABEL)
        });
        stopped.extend(workers.filter_map(|worker| worker.labels.get(RUN_LABEL).cloned()));
    }
    let state = Space::of_demo(root);
    // News that can't be read settles no run.
    let news = state
        .news()
        .read::<News>()
        .map(|read| read.records)
        .unwrap_or_default();
    stopped.retain(|run| !is_settled(&state, &news, run));
    stopped.sort();
    stopped.dedup();
    let ended = EndedDemo { demo, stopped };
    if demo_folder(root).is_dir() {
        write_whole(&path, &as_json(&ended))?;
    }
    Ok(ended)
}

/// Whether `run` waits on nobody: it's done, or the engineer approved it, and it has reported
/// nothing since. What can't be read settles no run.
fn is_settled(state: &Space, news: &[News], run: &str) -> bool {
    let told = || news.iter().rev().filter(|told| told.run == run);
    if told()
        .next()
        .is_none_or(|last| matches!(last.kind, Kind::NeedsYou | Kind::Failed))
    {
        return false;
    }
    let decided = told().find(|told| {
        matches!(
            told.kind,
            Kind::Approved | Kind::Done | Kind::ChangesRequested
        )
    });
    let Some(settled) = decided.filter(|told| told.kind != Kind::ChangesRequested) else {
        return false;
    };
    latest_progress(state).is_ok_and(|reported| {
        reported
            .get(run)
            .is_none_or(|progress| progress.at <= settled.at)
    })
}

/// What's kept of a demo, and the [`reflector_lock`], which keeps `heelr clean` off it until
/// this is dropped.
pub(super) struct Kept {
    pub(super) space: Space,
    pub(super) held: File,
}

/// Moves the state of the demo that `ended` to a folder of its own, in one rename under the
/// [`reflector_lock`], or finds it where an earlier end did. `None` when it learned nothing.
pub(super) fn keep(root: &Path, ended: &EndedDemo) -> anyhow::Result<Option<Kept>> {
    let at = ended.demo.at;
    let state = Space::of_demo(root);
    let to = kept_demos_folder(root).join(at.to_string());
    if !to.is_dir() && !is_worth_keeping(&state) {
        return Ok(None);
    }
    let held = lock_file(&reflector_lock(root))?;
    if !to.is_dir() && is_worth_keeping(&state) {
        write_whole(&state.dir().join(DEMO), &as_json(ended))?;
        let failed = |source: io::Error| Error::State {
            path: to.clone(),
            source,
        };
        fs::create_dir_all(kept_demos_folder(root)).map_err(failed)?;
        move_folder(state.dir(), &to).map_err(failed)?;
    }
    Ok(Space::of_kept_demo(root, at)?.map(|space| Kept { space, held }))
}

/// Every demo that ended and was kept, the oldest first. A folder with no demo's name or no
/// record isn't one.
///
/// # Errors
///
/// Returns [`Error::State`] when the folder can't be listed, or a demo's record can't be read.
pub(crate) fn all(root: &Path) -> Result<Vec<Space>, Error> {
    let mut started: Vec<u64> = names(&kept_demos_folder(root))?
        .into_iter()
        .filter_map(|name| name.parse().ok())
        .collect();
    started.sort_unstable();
    started
        .into_iter()
        .filter_map(|at| Space::of_kept_demo(root, at).transpose())
        .collect()
}

/// The newest kept demo that has a reflection for a reflector.
///
/// # Errors
///
/// Returns the errors of [`all`], and [`Error::State`] when a demo's reflections can't be read.
pub(crate) fn newest_reflected(root: &Path) -> Result<Option<Space>, Error> {
    for kept in all(root)?.into_iter().rev() {
        let reflections = kept.reflections().read::<Reflection>()?.records;
        if reflections.iter().any(Reflection::is_for_reflector) {
            return Ok(Some(kept));
        }
    }
    Ok(None)
}

/// Whether `state` holds a learning, a reflection, or news a reflection would read. What
/// can't be read is kept, so nothing is lost unseen.
fn is_worth_keeping(state: &Space) -> bool {
    let held = |log: Log| fs::metadata(log.path()).is_ok_and(|file| file.len() > 0);
    held(state.learnings()) || held(state.reflections()) || something_to_read(state).unwrap_or(true)
}

fn as_json(ended: &EndedDemo) -> String {
    serde_json::to_string(ended).expect("a demo should always serialise as JSON")
}
