//! How a demo runs, and which options one refuses before anything starts.

use std::path::Path;

use crate::error::Error;
use crate::settings::{Key, Value};
use crate::up::Named;

/// The most tasks a demo takes. Each is a run, with a worker and its reviewers.
pub const MOST_TASKS: usize = 3;

/// How `heelr demo` runs.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// The program the watcher runs, which is this one.
    pub heelr: &'a Path,
    /// Whether the drover publishes the report as an artifact, a page outside the machine.
    pub artifact: bool,
    /// Whether the watcher starts with `--debug`.
    pub debug: bool,
    /// Whether the drover and the workers are fake agents, which need no model.
    pub fake: bool,
    /// The engineer's settings file, whose models a demo with real agents reads.
    pub settings: Option<&'a Path>,
    /// The playbook the drover follows, and the reviewers it names. `None` is the reviewers
    /// Heelr builds in, and no stages.
    pub named: Option<Named<'a>>,
    /// The settings for this demo alone.
    pub set: &'a [(Key, Value)],
    /// The tasks the workers do, one for each run. Empty is the two the demo comes with.
    pub tasks: &'a [String],
}

impl Options<'_> {
    /// Refuses an option this demo would otherwise ignore, and a task a route can't hold.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DemoOption`], which names the option and says why.
    pub(super) fn check(&self) -> Result<(), Error> {
        let refuse = |option, reason: String| Err(Error::DemoOption { option, reason });
        if self.fake && !self.set.is_empty() {
            return refuse(
                "--set",
                "fake agents use no model, and their script counts on the default review settings"
                    .to_string(),
            );
        }
        if self.fake && !self.tasks.is_empty() {
            return refuse(
                "--task",
                "fake agents play a fixed script, so they can't do another task".to_string(),
            );
        }
        if let Some((key, _)) = self.set.iter().find(|(key, _)| !key.is_in_demo()) {
            return refuse("--set", key.not_in_demo());
        }
        if self.tasks.len() > MOST_TASKS {
            return refuse(
                "--task",
                format!(
                    "a demo has {MOST_TASKS} tasks at most, because each has a worker and reviewers of its own, and this names {}",
                    self.tasks.len()
                ),
            );
        }
        if self.tasks.iter().any(|task| task.trim().is_empty()) {
            return refuse("--task", "a task is empty".to_string());
        }
        // A task is the rest of one line of the route, so a second line would read as the route's.
        if self.tasks.iter().any(|task| task.chars().any(breaks_line)) {
            return refuse("--task", "a task is one line of text".to_string());
        }
        if self.tasks.iter().any(|task| task.chars().any(hides)) {
            return refuse(
                "--task",
                "a task holds a character that doesn't show".to_string(),
            );
        }
        Ok(())
    }
}

/// Whether `c` could end a line.
fn breaks_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Whether `c` hides text or its order from a reader: a zero-width character, a change of
/// direction, or a tag.
fn hides(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}')
}
