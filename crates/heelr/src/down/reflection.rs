//! What `heelr down` does about a reflection once it has ended the space's watcher: it
//! starts one, or says why it didn't. Nothing here fails `heelr down`, because the watcher
//! and the drover have ended by then.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{Down, down};
use crate::error::Error;
use crate::hc::{Hc, task_not_sent};
use crate::reflect::reflector::{self, Read, show_command};
use crate::reflect::{Installed, count};
use crate::settings::{self, Key, Set};
use crate::state::Space;

/// What `heelr down` did: what it ended, and what it did about a reflection.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ended {
    #[serde(flatten)]
    pub down: Down,
    pub reflection: Outcome,
}

/// What `heelr down` did about a reflection.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Outcome {
    /// It started a reflector.
    Started {
        /// The reflection's number.
        n: u32,
        /// How many unread learnings the reflection covers.
        learnings: usize,
        /// The reflector's terminal.
        address: String,
        /// Whether the task reached the reflector.
        task_sent: bool,
        reason: Option<String>,
        /// The command that prints what it suggests.
        show: String,
    },
    /// It didn't start one, and that's no failure.
    Skipped {
        #[serde(flatten)]
        why: Why,
    },
    /// It couldn't start one.
    NotStarted { reason: String },
}

/// Why `heelr down` started no reflection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum Why {
    /// `reflect.on_down` is off, and `--reflect` wasn't given.
    Off,
    /// `--no-reflect` was given.
    NotAsked {
        /// The command it was given to.
        #[serde(skip)]
        command: &'static str,
    },
    /// No learning is unread, and no run has failed or stopped since the last reflection.
    NothingToRead,
    /// A reflector of the space still reads reflection `n`, in terminal `address`.
    Reading { n: u32, address: String },
}

impl Ended {
    /// The result as a person reads it in a terminal: what ended, then one line about the
    /// reflection.
    pub fn to_text(&self) -> String {
        format!("{}\n{}", self.down.to_text(), self.reflection.to_text())
    }
}

impl Outcome {
    pub(crate) fn to_text(&self) -> String {
        match self {
            Self::Started {
                n,
                learnings,
                address,
                task_sent,
                reason,
                show,
            } => {
                let mut text = format!(
                    "started reflection {n} on {}, in terminal {address}: `{show}` prints what it suggests",
                    count(*learnings, "unread learning", "unread learnings")
                );
                if !task_sent {
                    text.push('\n');
                    text.push_str(&task_not_sent(address, reason.as_deref()));
                }
                text
            }
            Self::Skipped { why: Why::Off } => {
                "skipped the reflection: `reflect.on_down` is off, and `heelr down --reflect` starts one anyway".to_string()
            }
            Self::Skipped {
                why: Why::NotAsked { command },
            } => format!("skipped the reflection: `{command} --no-reflect` starts none"),
            Self::Skipped {
                why: Why::NothingToRead,
            } => {
                "skipped the reflection: no learning is unread, and no run has failed or stopped since the last one".to_string()
            }
            Self::Skipped {
                why: Why::Reading { n, address },
            } => format!(
                "skipped the reflection: a reflector already reads reflection {n}, in terminal {address}"
            ),
            Self::NotStarted { reason } => format!("couldn't start a reflection: {reason}"),
        }
    }
}

/// What the engineer asked of `heelr down`, and what it needs to know of the machine.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// End the space's drover too.
    pub drover: bool,
    /// Start a reflection whatever `reflect.on_down` says.
    pub reflect: bool,
    /// Start no reflection whatever `reflect.on_down` says.
    pub no_reflect: bool,
    /// The engineer's settings file.
    pub settings: Option<PathBuf>,
    pub installed: Installed,
}

/// Ends the watcher of `space`, or of the space this runs in, as [`down`] does, and then
/// starts a reflection when there's something to read and the engineer wants one. It
/// returns once the reflector has started, and doesn't wait for it to read.
///
/// # Errors
///
/// Returns the errors [`down`] returns, such as [`Error::NoSpace`] or [`Error::UnknownSpace`], and
/// the error `hc` reports when it can't end a terminal. A reflection that can't start isn't an
/// error: it's an [`Outcome::NotStarted`].
pub fn down_and_reflect(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    options: &Options,
    at: u64,
) -> anyhow::Result<Ended> {
    let down = down(hc, root, space, options.drover, at)?;
    let reflection =
        reflect(hc, root, &down.space, options, at).unwrap_or_else(|error| Outcome::NotStarted {
            reason: format!("{error:#}"),
        });
    Ok(Ended { down, reflection })
}

/// Starts a reflection of the space `id`, or says why it didn't.
fn reflect(
    hc: &impl Hc,
    root: &Path,
    id: &str,
    options: &Options,
    at: u64,
) -> anyhow::Result<Outcome> {
    if options.no_reflect {
        return Ok(Outcome::Skipped {
            why: Why::NotAsked {
                command: "heelr down",
            },
        });
    }
    let space = Space::new(root, id)?.with_settings(options.settings.clone());
    let levels = settings::levels(&space, at)?;
    let on = settings::switch(Key::ReflectOnDown, &Set::default(), &levels);
    if !options.reflect && !on {
        return Ok(Outcome::Skipped { why: Why::Off });
    }
    begin(&space, show_command(id), || {
        reflector::read(hc, root, Some(id), &options.installed, at)
    })
}

/// Has `read` start a reflection of `space` when it has something to read, or says why it
/// didn't. `show` is the command that prints what the reflector suggests.
pub(crate) fn begin(
    space: &Space,
    show: String,
    read: impl FnOnce() -> Result<Read, Error>,
) -> anyhow::Result<Outcome> {
    if !reflector::something_to_read(space)? {
        return Ok(Outcome::Skipped {
            why: Why::NothingToRead,
        });
    }
    // `read` looks for a reflector under its lock, so of two `heelr down` at once, the second
    // finds the one the first started.
    let read = match read() {
        Err(Error::ReflectorRunning { n, address }) => {
            return Ok(Outcome::Skipped {
                why: Why::Reading { n, address },
            });
        }
        read => read?,
    };
    Ok(Outcome::Started {
        n: read.reflected.n,
        learnings: read.reflected.learnings.len(),
        address: read.reflector.address,
        task_sent: read.reflector.task_sent,
        reason: read.reflector.reason,
        show,
    })
}

/// What `heelr down` would do about a reflection, as the panel's Down dialog says it before
/// the engineer ends the space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ReflectOutlook"))]
pub struct Outlook {
    /// Whether `reflect.on_down` is on, so `heelr down` starts a reflection unless told not to.
    pub on_down: bool,
    /// Whether a reflection would have something to read: a learning none has read, or a
    /// run that failed or stopped since the last one.
    pub to_read: bool,
}

/// What `heelr down` would do about a reflection of `space`, with the settings `levels`.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's learnings, reflections, or news can't be read.
pub fn outlook(space: &Space, levels: &settings::Levels) -> anyhow::Result<Outlook> {
    Ok(Outlook {
        on_down: settings::switch(Key::ReflectOnDown, &Set::default(), levels),
        to_read: reflector::something_to_read(space)?,
    })
}

#[cfg(test)]
mod tests;
