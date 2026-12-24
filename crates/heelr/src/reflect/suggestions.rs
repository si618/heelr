//! `heelr reflect suggest` and `heelr reflect done`: what a reflector records of the
//! reflection it reads, in the space's `suggestions.jsonl`. Nothing acts on a suggestion:
//! the engineer reads it and decides.
//!
//! The log also holds which suggestions the engineer has been shown, so `heelr up` can say
//! that some wait.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Reflection, digest_id};
use crate::error::Error;
use crate::hc::{Hc, REFLECTION_LABEL, space_of};
use crate::learn::About;
use crate::roles::{self, Command};
use crate::state::Space;

/// The version of the JSON `heelr reflect suggest --json` and `heelr reflect done --json`
/// print.
pub const SCHEMA: u32 = 1;

/// One line of `suggestions.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "kebab-case")]
pub enum Record {
    /// A change a reflector suggests.
    Suggestion(Suggestion),
    /// A reflector read all of its reflection, so the learnings in it are read.
    Done { reflection: u32, at: u64 },
    /// `heelr reflect show` printed these suggestions in the engineer's terminal.
    Shown { suggestions: Vec<String>, at: u64 },
}

/// A change a reflector suggests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    /// The reflection's number and the suggestion's place in it, counted from 1: `3.1`.
    pub id: String,
    /// The reflection it comes from.
    pub reflection: u32,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Where the fix would be written.
    pub target: About,
    /// The file or the command to change.
    #[serde(rename = "where")]
    pub place: String,
    /// What's wrong, in one sentence.
    pub summary: String,
    /// What to add or change.
    pub change: String,
    /// The ids of the learnings it rests on.
    pub learnings: Vec<String>,
    /// The ids of the digest's lines it rests on.
    pub digest: Vec<String>,
}

/// What the reflector says of a change.
#[derive(Debug, Clone, Copy)]
pub struct Note<'a> {
    pub target: About,
    pub place: &'a str,
    pub summary: &'a str,
    pub change: &'a str,
    pub learnings: &'a [String],
    pub digest: &'a [String],
}

/// What `heelr reflect suggest` recorded.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Suggested {
    pub schema: u32,
    pub space: String,
    pub suggestion: Suggestion,
}

impl Suggested {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        format!("recorded suggestion {}", self.suggestion.id)
    }
}

/// What `heelr reflect done` recorded.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Finished {
    pub schema: u32,
    pub space: String,
    /// The reflection that's done.
    pub n: u32,
    /// How many suggestions it has.
    pub suggestions: usize,
}

impl Finished {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        format!(
            "reflection {} is done, with {}",
            self.n,
            super::count(self.suggestions, "suggestion", "suggestions")
        )
    }
}

/// Records a change that the reflector in this terminal suggests, at `at`. It's refused
/// when it cites nothing, cites an id that the reflection doesn't hold, or comes after
/// `heelr reflect done`.
///
/// # Errors
///
/// Returns the error [`roles::check`] gives when this terminal isn't a reflector, and
/// [`Error::NoReflectionLabel`] when it reads no known reflection. Returns [`Error::NothingCited`]
/// or [`Error::NotCitable`] for a note's citations, [`Error::ReflectionDone`] after `heelr reflect
/// done`, and [`Error::State`] when the space's logs can't be read or written.
pub fn suggest(hc: &impl Hc, root: &Path, note: Note<'_>, at: u64) -> anyhow::Result<Suggested> {
    let (space, id, reflection) = own_reflection(hc, root, Command::ReflectSuggest)?;
    check_cited(&reflection, &note)?;
    let n = reflection.n;
    let suggestion = space.suggestions().append_after(|records: Vec<Record>| {
        let earlier = suggestions_before_done(&records, n)?;
        let suggestion = Suggestion {
            id: format!("{n}.{}", earlier + 1),
            reflection: n,
            at,
            target: note.target,
            place: note.place.to_string(),
            summary: note.summary.to_string(),
            change: note.change.to_string(),
            learnings: note.learnings.to_vec(),
            digest: note.digest.to_vec(),
        };
        Ok((Some(Record::Suggestion(suggestion.clone())), suggestion))
    })?;
    Ok(Suggested {
        schema: SCHEMA,
        space: id,
        suggestion,
    })
}

/// Records at `at` that the reflector in this terminal has read all of its reflection, so
/// the learnings in it are read, and no later reflection covers them.
///
/// # Errors
///
/// Returns the error [`roles::check`] gives when this terminal isn't a reflector, and
/// [`Error::NoReflectionLabel`] when it reads no known reflection. Returns
/// [`Error::ReflectionDone`] when it's already done, and [`Error::State`] when the space's logs
/// can't be read or written.
pub fn done(hc: &impl Hc, root: &Path, at: u64) -> anyhow::Result<Finished> {
    let (space, id, reflection) = own_reflection(hc, root, Command::ReflectDone)?;
    let n = reflection.n;
    let suggestions = space.suggestions().append_after(|records: Vec<Record>| {
        let suggestions = suggestions_before_done(&records, n)?;
        Ok((Some(Record::Done { reflection: n, at }), suggestions))
    })?;
    Ok(Finished {
        schema: SCHEMA,
        space: id,
        n,
        suggestions,
    })
}

/// The space of the terminal this runs in, its id, and the reflection its reflector reads,
/// once `command` can run here.
fn own_reflection(
    hc: &impl Hc,
    root: &Path,
    command: Command,
) -> anyhow::Result<(Space, String, Reflection)> {
    roles::check(hc, command, None)?;
    let id = space_of(hc, None)?;
    let labels = match hc.own_address() {
        Some(address) => hc.terminal(address)?.labels,
        None => BTreeMap::new(),
    };
    let space = Space::of_terminal(root, &id, &labels)?;
    let n = reflection_of(&labels).ok_or_else(no_reflection_label)?;
    let reflection = space
        .reflections()
        .read::<Reflection>()?
        .records
        .into_iter()
        .find(|reflection| reflection.n == n && reflection.is_for_reflector())
        .ok_or_else(no_reflection_label)?;
    Ok((space, id, reflection))
}

/// [`Error::NoReflectionLabel`], with the terminals that run a reflector's command.
fn no_reflection_label() -> anyhow::Error {
    Error::NoReflectionLabel
        .advise("run this in a reflector that `heelr reflect --read` or `heelr down` started")
}

/// The number of the reflection that a terminal with `labels` reads.
pub(super) fn reflection_of(labels: &BTreeMap<String, String>) -> Option<u32> {
    labels.get(REFLECTION_LABEL)?.parse().ok()
}

/// Refuses `note` when it cites nothing, or an id that `reflection` doesn't hold.
fn check_cited(reflection: &Reflection, note: &Note<'_>) -> anyhow::Result<()> {
    if note.learnings.is_empty() && note.digest.is_empty() {
        return Err(Error::NothingCited.advise(
            "pass --learning with a learning's id, or --digest with the id of a line of the digest",
        ));
    }
    let lines = reflection.citable.unwrap_or(0);
    let digest: BTreeSet<String> = (1..=lines).map(digest_id).collect();
    let unknown: Vec<String> = note
        .learnings
        .iter()
        .filter(|id| !reflection.learnings.contains(id))
        .chain(note.digest.iter().filter(|id| !digest.contains(*id)))
        .cloned()
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    Err(Error::NotCitable {
        n: reflection.n,
        ids: unknown,
        learnings: reflection.learnings.clone(),
        digest: lines,
    }
    .into())
}

/// How many suggestions `records` hold of reflection `n`, which is refused when it's done.
fn suggestions_before_done(records: &[Record], n: u32) -> anyhow::Result<usize> {
    let is_done =
        |record: &Record| matches!(record, Record::Done { reflection, .. } if *reflection == n);
    if records.iter().any(is_done) {
        return Err(Error::ReflectionDone { n }.into());
    }
    let of_it = |record: &&Record| matches!(record, Record::Suggestion(suggestion) if suggestion.reflection == n);
    Ok(records.iter().filter(of_it).count())
}

/// Everything the space's reflectors recorded, the oldest first.
pub(super) fn records(space: &Space) -> Result<Vec<Record>, Error> {
    Ok(space.suggestions().read()?.records)
}

/// The reflections a reflector said it's done with.
pub(super) fn finished(space: &Space) -> Result<BTreeSet<u32>, Error> {
    let finished = |record: Record| match record {
        Record::Done { reflection, .. } => Some(reflection),
        Record::Suggestion(_) | Record::Shown { .. } => None,
    };
    Ok(records(space)?.into_iter().filter_map(finished).collect())
}

/// The suggestions in `space` that the engineer hasn't been shown, the oldest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `suggestions.jsonl` can't be read.
pub fn waiting(space: &Space) -> anyhow::Result<Vec<Suggestion>> {
    let mut waiting = Vec::new();
    let mut shown = BTreeSet::new();
    for record in records(space)? {
        match record {
            Record::Suggestion(suggestion) => waiting.push(suggestion),
            Record::Shown { suggestions, .. } => shown.extend(suggestions),
            Record::Done { .. } => {}
        }
    }
    waiting.retain(|suggestion| !shown.contains(&suggestion.id));
    Ok(waiting)
}

#[cfg(test)]
mod tests;
