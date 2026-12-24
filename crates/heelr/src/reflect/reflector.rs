//! `heelr reflect --read`: starts an agent that reads a reflection and suggests changes. It
//! follows how a reviewer starts: a brief in the space's state, which is the reflection
//! itself, labels that say what it is, and a template that can only read.
//!
//! It needs no watcher and no drover, because `heelr down` starts one as it ends them: what
//! it finds goes through `heelr reflect suggest`, and the engineer reads it later.

use std::fs::File;
use std::path::Path;

use serde::Serialize;

use super::folders::folders;
use super::suggestions::{self, reflection_of};
use super::{Audience, Installed, Reflected, Reflection, checked_space, is_read, unread, write};
use crate::error::Error;
use crate::hc::{
    Detail, Hc, KEPT_DEMO_LABEL, Launch, Parent, REFLECTION_LABEL, ROLE_LABEL, Role, SPACE_LABEL,
    live_terminals, reflector_template, require_template, task_not_sent, terminal_name,
};
use crate::profile::Runs;
use crate::reviewer::{demo_label, is_fake};
use crate::roles::{self, Command};
use crate::state::{Demo, Space, lock_file, reflector_lock};
use crate::watch::{Kind, News};

/// The reflector Heelr started.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Reflector {
    pub address: String,
    /// Whether the task reached the reflector. When it didn't, the reflector is still
    /// running, and its screen says what it's waiting for.
    pub task_sent: bool,
    pub reason: Option<String>,
}

/// What `heelr reflect --read` did: the reflection it wrote, and the reflector that reads it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Read {
    #[serde(flatten)]
    pub reflected: Reflected,
    pub reflector: Reflector,
}

impl Read {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let reflector = &self.reflector;
        let mut text = format!(
            "{}\nstarted the reflector in terminal {}: `{}` prints what it suggests",
            self.reflected.to_text(),
            reflector.address,
            show_command(&self.reflected.space)
        );
        if !reflector.task_sent {
            text.push('\n');
            text.push_str(&task_not_sent(
                &reflector.address,
                reflector.reason.as_deref(),
            ));
        }
        text
    }
}

/// The command that prints what the reflectors of the demo that started at `at` suggested.
pub(crate) fn show_kept_command(at: u64) -> String {
    format!("heelr reflect show --demo={at}")
}

/// The command that prints what the reflectors of `space`, whose id is `id`, suggested,
/// whether it's a space or a kept demo.
pub(crate) fn command_for(space: &Space, id: &str) -> String {
    space
        .kept_demo()
        .map_or_else(|| show_command(id), |demo| show_kept_command(demo.at))
}

/// The command that prints what the reflectors of `space` suggested.
pub(crate) fn show_command(space: &str) -> String {
    format!("heelr reflect show --space {space}")
}

/// Writes the next reflection of the space `named`, else of the space of the terminal this
/// runs in, and starts a reflector on it. One reflector reads in a space at a time. The
/// drover and the engineer can run it.
///
/// # Errors
///
/// Returns the error [`crate::roles::check`] gives when this terminal can't run `heelr reflect`,
/// and [`Error::NoSpaceState`] for a space with no state folder. Returns [`Error::NoTemplate`] when
/// `hc` has no reflector template, [`Error::ReflectorRunning`] when a reflector already reads, and
/// [`Error::ReflectorNotStarted`] when `hc` can't start one. Returns [`Error::State`] when the
/// space's state can't be read or written.
pub fn read(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    installed: &Installed,
    at: u64,
) -> Result<Read, Error> {
    let (space, id) = checked_space(hc, root, named, Command::Reflect)?;
    let held = lock_file(&reflector_lock(root))?;
    // `heelr clean` can have removed a closed space while this waited.
    if !space.dir().is_dir() {
        return Err(Error::NoSpaceState { space: id });
    }
    start(hc, &space, &id, installed, at, &held)
}

/// [`read`] for `kept`, which `heelr demo end` kept of `demo`, under the [`reflector_lock`]
/// that it has `held` since before anything could find `kept`.
///
/// # Errors
///
/// Returns the errors [`read`] returns, apart from [`Error::NoSpaceState`].
pub(crate) fn read_kept(
    hc: &impl Hc,
    kept: &Space,
    demo: &Demo,
    installed: &Installed,
    at: u64,
    held: &File,
) -> Result<Read, Error> {
    roles::check(hc, Command::Reflect, None)?;
    start(hc, kept, &demo.space, installed, at, held)
}

/// [`read`] for `space`, whose id is `id`, under the [`reflector_lock`] the caller has `_held`.
/// A reflection whose reflector `hc` can't start stays, with its learnings unread.
fn start(
    hc: &impl Hc,
    space: &Space,
    id: &str,
    installed: &Installed,
    at: u64,
    _held: &File,
) -> Result<Read, Error> {
    let template = reflector_template(is_fake(space));
    require_template(hc, template)?;
    if let Some((n, address)) = reading(space, &live_terminals(hc, id)?)? {
        return Err(Error::ReflectorRunning { n, address });
    }
    let kept = space.kept_demo();
    // `--space` runs from any folder, which might be another repository. A demo's folders are
    // gone, so its reflector starts in the folder every kept demo shares, trusted once.
    let cwd = match kept {
        Some(_) => space.dir().parent().map(Path::to_path_buf),
        None => folders(space)?.start().map(Path::to_path_buf),
    };
    let reflected = write(space, id, installed, Audience::Reflector, at)?;
    let n = reflected.n;
    let launch = Launch {
        template: template.to_string(),
        task: format!(
            "You read reflection {n} of {}space `{id}`. It's at {}. Read it, and record what you suggest.",
            kept.map_or("", |_| "a demo that ended in "),
            reflected.path.display()
        ),
        labels: [
            (SPACE_LABEL.to_string(), id.to_string()),
            (ROLE_LABEL.to_string(), Role::Reflector.into()),
            (REFLECTION_LABEL.to_string(), n.to_string()),
        ]
        .into_iter()
        .chain(Runs::default().labels(is_fake(space)))
        .chain(demo_label(space))
        .collect(),
        // The terminal this runs in can close, and `heelr down --drover` ends the drover.
        parent: Parent::None,
        // The number is in the name, because the last reflector's tab can still be open.
        name: Some(terminal_name(&format!("reflector-{n}"), id)),
        cwd,
    };
    let started = hc
        .start(&launch)
        .map_err(|source| Error::ReflectorNotStarted {
            n,
            path: reflected.path.clone(),
            source: source.into(),
        })?;
    let (address, task_sent, reason) = started.into_parts();
    Ok(Read {
        reflected,
        reflector: Reflector {
            address,
            task_sent,
            reason,
        },
    })
}

/// The reflection that one of the `live` terminals of `space` still reads, with the
/// terminal's address. A reflector that said it's done reads none, even while it's live.
pub(crate) fn reading(space: &Space, live: &[Detail]) -> Result<Option<(u32, String)>, Error> {
    let finished = suggestions::finished(space)?;
    // The reflector of a demo that ended carries the demo's space, and reads none of it.
    let kept = space.kept_demo().map(Demo::label);
    Ok(live
        .iter()
        .filter(|detail| detail.has_role(&Role::Reflector))
        .filter(|detail| detail.labels.get(KEPT_DEMO_LABEL) == kept.as_ref())
        .filter_map(|detail| Some((reflection_of(&detail.labels)?, detail.address.clone())))
        .find(|(n, _)| !finished.contains(n)))
}

/// Whether a reflection of `space` would have something to read: a learning none has read,
/// or a run that failed or whose review stopped after the last one that was read was
/// written. Older news was in that one.
pub(crate) fn something_to_read(space: &Space) -> anyhow::Result<bool> {
    if !unread(space)?.is_empty() {
        return Ok(true);
    }
    let finished = suggestions::finished(space)?;
    let last = space
        .reflections()
        .read::<Reflection>()?
        .records
        .iter()
        .filter(|reflection| is_read(reflection, &finished))
        .map(|reflection| reflection.at)
        .max();
    let news = space.news().read::<News>()?.records;
    Ok(news
        .iter()
        .filter(|told| matches!(told.kind, Kind::Failed | Kind::ReviewStopped))
        .any(|told| last.is_none_or(|last| told.at > last)))
}

/// The last reflection of `space` when its reflector never started, or ended without
/// `heelr reflect done`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unfinished {
    pub n: u32,
    /// How many of its learnings no reflection has read since.
    pub learnings: usize,
}

/// The last reflection written for a reflector in `space`, when it isn't done and none of
/// the `live` terminals reads it.
pub(crate) fn unfinished(space: &Space, live: &[Detail]) -> anyhow::Result<Option<Unfinished>> {
    let reflections = space.reflections().read::<Reflection>()?.records;
    let Some(last) = reflections
        .iter()
        .rfind(|reflection| reflection.is_for_reflector())
    else {
        return Ok(None);
    };
    if suggestions::finished(space)?.contains(&last.n) || reading(space, live)?.is_some() {
        return Ok(None);
    }
    let learnings = unread(space)?
        .iter()
        .filter(|learning| last.learnings.contains(&learning.id))
        .count();
    Ok(Some(Unfinished {
        n: last.n,
        learnings,
    }))
}

#[cfg(test)]
mod tests;
