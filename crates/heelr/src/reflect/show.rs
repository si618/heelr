//! `heelr reflect show`: what the space's reflectors suggested, for the engineer to read.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::reflector::{command_for, reading};
use super::suggestions::{Record, Suggestion, finished, records, waiting};
use super::{Reflection, checked_space, count, one_line};
use crate::demo::kept::{all, newest_reflected};
use crate::error::Error;
use crate::hc::{Hc, live_terminals};
use crate::report::utc;
use crate::roles::{self, Command};
use crate::state::Space;

/// The version of the JSON `heelr reflect show --json` prints.
pub const SCHEMA: u32 = 1;

/// How far a reflector has got with its reflection.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Progress {
    /// It ran `heelr reflect done`.
    Done,
    /// It still reads, in a live terminal.
    Reading { address: String },
    /// It ended, or never started, without `heelr reflect done`.
    Unfinished,
}

/// A reflection written for a reflector, and what came of it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub n: u32,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The file it's in.
    pub path: PathBuf,
    /// The ids of the learnings it covers.
    pub learnings: Vec<String>,
    #[serde(flatten)]
    pub progress: Progress,
    pub suggestions: Vec<Suggestion>,
}

/// Whose suggestions `heelr reflect show` prints.
#[derive(Debug, Clone, Copy)]
pub enum Of<'a> {
    /// The space named, else the one of the terminal this runs in.
    Space(Option<&'a str>),
    /// The demo that ended and started at this time, else the newest that has a reflection, else
    /// the newest.
    Demo(Option<u64>),
}

/// What `heelr reflect show` found.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub schema: u32,
    pub space: String,
    /// When the demo started, when these are of a demo that ended in that space.
    pub demo: Option<u64>,
    /// The reflections written for a reflector, the first first.
    pub reflections: Vec<Reading>,
    /// How to read what a demo that ended left. `None` for a space.
    #[serde(skip)]
    pub to_read: Option<String>,
}

impl Shown {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        if self.reflections.is_empty() {
            if let Some(at) = self.demo {
                let mut text = format!("no reflector has read the demo of {}", utc(at));
                if let Some(to_read) = &self.to_read {
                    let _ = write!(text, ": {to_read}");
                }
                return text;
            }
            return format!(
                "no reflector has read space {}: `heelr reflect --read --space {}` starts one",
                self.space, self.space
            );
        }
        let heading = self
            .demo
            .map(|at| format!("the demo of {}, in space {}", utc(at), self.space));
        let readings = self.reflections.iter().map(|reading| reading.to_text(self));
        let reflections: Vec<String> = heading.into_iter().chain(readings).collect();
        reflections.join("\n\n")
    }
}

/// How to read what's kept of a demo that no later reflection covers: what it learned, or its
/// runs' news when it learned nothing. `None` for a space, or when it holds neither.
fn to_read(space: &Space) -> Option<String> {
    let at = space.kept_demo()?.at;
    let (file, what) = [
        (space.learnings(), "what it learned"),
        (space.news(), "the news of its runs"),
    ]
    .into_iter()
    .find(|(log, _)| log.path().is_file())?;
    let file = file.path().file_name()?.to_string_lossy();
    Some(format!(
        "`heelr state --demo {at} --file {file}` prints {what}"
    ))
}

impl Reading {
    /// The reflection as text, as one of `shown`.
    fn to_text(&self, shown: &Shown) -> String {
        let made = count(self.suggestions.len(), "suggestion", "suggestions");
        let mut text = format!("reflection {}: {made}", self.n);
        match &self.progress {
            Progress::Done => {}
            Progress::Reading { address } => {
                let _ = write!(
                    text,
                    " so far, and its reflector still reads in terminal {address}"
                );
            }
            Progress::Unfinished => {
                text.push_str(", and its reflector didn't finish");
                if let Some(to_read) = &shown.to_read {
                    let _ = write!(text, ": {to_read}");
                } else if shown.demo.is_none() {
                    text.push_str(", so the next reflection covers the same learnings");
                }
            }
        }
        for suggestion in &self.suggestions {
            let cited: Vec<&str> = suggestion
                .learnings
                .iter()
                .chain(&suggestion.digest)
                .map(String::as_str)
                .collect();
            let _ = write!(
                text,
                "\n  {} `{}`, {}: {}\n    change: {}\n    cites: {}",
                suggestion.id,
                suggestion.target,
                one_line(&suggestion.place),
                one_line(&suggestion.summary),
                one_line(&suggestion.change),
                cited.join(", ")
            );
        }
        if !self.suggestions.is_empty() {
            let _ = write!(text, "\n  the reflection is in {}", self.path.display());
        }
        text
    }
}

/// What the reflectors of the space or the demo `of` suggested: of reflection `n` alone, or of
/// each one. The drover and the engineer can run it.
/// It records nothing, so JSON for a program doesn't count as the engineer reading.
///
/// # Errors
///
/// Returns [`Error::EngineerOrRole`] when an agent other than the drover runs it, and
/// [`Error::NoSpaceState`] when the space has no state folder. Returns [`Error::NoKeptDemo`] when
/// no such demo is kept, and [`Error::NoReflection`] when `n` names no reflection for a reflector, and [`Error::State`] when a log can't be read.
pub fn show(hc: &impl Hc, root: &Path, of: Of<'_>, n: Option<u32>) -> anyhow::Result<Shown> {
    let (space, id) = checked(hc, root, of)?;
    shown(hc, &space, id, n)
}

/// The state that holds what `of` names, and its space's id, once `heelr reflect show` can run
/// here.
fn checked(hc: &impl Hc, root: &Path, of: Of<'_>) -> Result<(Space, String), Error> {
    let started = match of {
        Of::Space(named) => return checked_space(hc, root, named, Command::ReflectShow),
        Of::Demo(started) => started,
    };
    roles::check(hc, Command::ReflectShow, None)?;
    let kept = match started {
        Some(at) => Space::of_kept_demo(root, at)?,
        None => match newest_reflected(root)? {
            Some(kept) => Some(kept),
            None => all(root)?.pop(),
        },
    };
    let kept = kept.ok_or(Error::NoKeptDemo)?;
    let id = kept.demo().map(|demo| demo.space.clone());
    Ok((kept, id.ok_or(Error::NoKeptDemo)?))
}

fn shown(hc: &impl Hc, space: &Space, id: String, n: Option<u32>) -> anyhow::Result<Shown> {
    Ok(Shown {
        schema: SCHEMA,
        reflections: readings(hc, space, &id, n)?,
        demo: space.kept_demo().map(|demo| demo.at),
        to_read: to_read(space),
        space: id,
    })
}

/// Writes what [`show`] finds to `out` as text. In the engineer's terminal, it then records
/// at `at` that they've been shown the suggestions, so `heelr up` stops saying that they wait.
/// When the text can't be written, such as to a pager that has closed, they still wait.
///
/// # Errors
///
/// Returns what [`show`] returns, and [`Error::Print`] when the text can't be written to `out`.
/// Returns [`Error::State`] when the record that the engineer was shown the suggestions can't be
/// written.
pub fn print(
    hc: &impl Hc,
    root: &Path,
    of: Of<'_>,
    n: Option<u32>,
    at: u64,
    out: &mut impl Write,
) -> anyhow::Result<()> {
    let (space, id) = checked(hc, root, of)?;
    let shown = shown(hc, &space, id, n)?;
    let to_the_engineer = roles::check(hc, Command::ReflectShow, None)?.is_none();
    writeln!(out, "{}", shown.to_text())
        .and_then(|()| out.flush())
        .map_err(|source| Error::Print { source })?;
    if to_the_engineer {
        mark_shown(&space, &shown.reflections, at)?;
    }
    Ok(())
}

/// Each reflection of `space` written for a reflector, or `n` alone, with what came of it.
fn readings(hc: &impl Hc, space: &Space, id: &str, n: Option<u32>) -> anyhow::Result<Vec<Reading>> {
    let reflections = space.reflections().read::<Reflection>()?.records;
    let live = reading(space, &live_terminals(hc, id)?)?;
    let finished = finished(space)?;
    let suggestions: Vec<Suggestion> = records(space)?
        .into_iter()
        .filter_map(|record| match record {
            Record::Suggestion(suggestion) => Some(suggestion),
            Record::Done { .. } | Record::Shown { .. } => None,
        })
        .collect();
    let readings: Vec<Reading> = reflections
        .into_iter()
        .filter(|reflection| reflection.is_for_reflector())
        .filter(|reflection| n.is_none_or(|n| reflection.n == n))
        .map(|reflection| Reading {
            n: reflection.n,
            at: reflection.at,
            path: space.reflection(reflection.n),
            learnings: reflection.learnings,
            progress: match &live {
                _ if finished.contains(&reflection.n) => Progress::Done,
                Some((n, address)) if *n == reflection.n => Progress::Reading {
                    address: address.clone(),
                },
                _ => Progress::Unfinished,
            },
            suggestions: suggestions
                .iter()
                .filter(|suggestion| suggestion.reflection == reflection.n)
                .cloned()
                .collect(),
        })
        .collect();
    match n {
        Some(n) if readings.is_empty() => Err(Error::NoReflection {
            space: id.to_string(),
            n,
        }
        .advise(format!(
            "`{}` lists the reflections a reflector read",
            command_for(space, id)
        ))),
        _ => Ok(readings),
    }
}

/// Records at `at` that the engineer has been shown the suggestions in `reflections` that
/// wait. One recorded since `reflections` was read isn't in it, and still waits.
fn mark_shown(space: &Space, reflections: &[Reading], at: u64) -> anyhow::Result<()> {
    let printed: Vec<String> = waiting(space)?
        .into_iter()
        .filter(|waiting| {
            reflections
                .iter()
                .any(|reading| reading.suggestions.contains(waiting))
        })
        .map(|suggestion| suggestion.id)
        .collect();
    if printed.is_empty() {
        return Ok(());
    }
    space.suggestions().append(&Record::Shown {
        suggestions: printed,
        at,
    })
}

#[cfg(test)]
mod tests;
