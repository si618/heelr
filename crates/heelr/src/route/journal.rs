//! The drover route's journal: what each change to the route changed, and the reasons the
//! drover noted. No session reads it when it opens.

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{SCHEMA, open, read, refuse, space_for};
use crate::error::Error;
use crate::hc::{Hc, Role, space_of};
use crate::report::utc;
use crate::roles::Command;
use crate::text::for_terminal;

/// What a command did to the route or its journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Did {
    Set,
    Add,
    Edit,
    Move,
    Remove,
    Next,
    Done,
    Note,
}

/// One line of `journal.jsonl`. It holds the new value of each thing the command changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The terminal's `heelr.role`. The engineer's terminal has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    pub did: Did,
    /// The step it's about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// The new title of the step, or of the route when `did` is `set`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_when: Option<String>,
    /// Where a step was put, counted from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<usize>,
    /// The step that became next, or `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// The reason `heelr route note` was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Entry {
    pub(super) fn new(at: u64, role: Option<Role>, did: Did, step: Option<&str>) -> Self {
        Self {
            at,
            role,
            did,
            step: step.map(str::to_string),
            title: None,
            about: None,
            base: None,
            done_when: None,
            place: None,
            next: None,
            note: None,
        }
    }

    /// Adds the entry to `out`: a line that says who did what, and what changed under it.
    fn write_to(&self, out: &mut String) {
        let who = self.role.as_ref().map_or("engineer", Role::as_str);
        let did = match self.did {
            Did::Set => "set the route",
            Did::Add => "added",
            Did::Edit => "edited",
            Did::Move => "moved",
            Did::Remove => "removed",
            Did::Next => "set what's next",
            Did::Done => "marked done",
            Did::Note => "noted",
        };
        let _ = write!(out, "{} {who} {did}", utc(self.at));
        if let Some(step) = &self.step {
            let _ = write!(out, " `{step}`");
        }
        let place = self.place.map(|place| place.to_string());
        for (name, value) in [
            ("title: ", &self.title),
            ("about: ", &self.about),
            ("base: ", &self.base),
            ("done when: ", &self.done_when),
            ("place: ", &place),
            ("next: ", &self.next),
            ("", &self.note),
        ] {
            // A note's own lines are indented, so none can read as another entry.
            for line in value.iter().flat_map(|value| value.lines()) {
                let _ = write!(out, "\n  {name}{line}");
            }
        }
        out.push('\n');
    }
}

/// What `heelr route journal` prints.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Journal {
    pub schema: u32,
    pub space: String,
    /// The entries, oldest first.
    pub entries: Vec<Entry>,
    /// How many lines of the file weren't an entry.
    pub skipped: usize,
}

impl Journal {
    /// The journal as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for entry in &self.entries {
            entry.write_to(&mut text);
        }
        if self.entries.is_empty() {
            text.push_str("the journal holds nothing\n");
        }
        if self.skipped > 0 {
            let _ = writeln!(text, "lines that couldn't be read: {}", self.skipped);
        }
        for_terminal(text.trim_end())
    }
}

/// What `heelr route note` recorded.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Noted {
    pub schema: u32,
    pub space: String,
    pub entry: Entry,
}

impl Noted {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        format!("noted in the journal of space {}", self.space)
    }
}

/// The journal of the space `named`, or of the space this runs in. With `step`, only the
/// entries about it, which a step that's no longer in the route still has.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when there's no space to read, [`Error::NoSpaceState`] when it has no
/// state folder, and [`Error::State`] when the journal can't be read.
pub fn journal(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    step: Option<&str>,
) -> anyhow::Result<Journal> {
    let id = space_of(hc, named)?;
    let space = open(root, &id)?;
    let read = space.journal().read::<Entry>()?;
    let mut entries = read.records;
    entries.retain(|entry| step.is_none() || entry.step.as_deref() == step);
    Ok(Journal {
        schema: SCHEMA,
        space: id,
        entries,
        skipped: read.skipped,
    })
}

/// Records the reason `text` in the journal at `at`, about `step` when it's given. It needs
/// no route, so a drover can note a decision before it makes one.
///
/// # Errors
///
/// Returns the errors [`super::change`] does for a terminal that can't write, and for a `step` that
/// isn't in the route. Returns [`Error::RouteRefused`] when `text` is blank.
pub fn note(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    text: &str,
    step: Option<&str>,
    at: u64,
) -> anyhow::Result<Noted> {
    let (role, id) = space_for(hc, named, Command::RouteNote)?;
    let space = open(root, &id)?;
    if text.trim().is_empty() {
        return Err(refuse("the note is empty"));
    }
    if let Some(step) = step
        && read(&space)?.is_none_or(|(_, route)| route.place(step).is_none())
    {
        return Err(Error::NoRouteStep {
            step: step.to_string(),
        }
        .into());
    }
    let entry = Entry {
        note: Some(text.to_string()),
        ..Entry::new(at, role, Did::Note, step)
    };
    space.journal().append(&entry)?;
    Ok(Noted {
        schema: SCHEMA,
        space: id,
        entry,
    })
}
