//! `heelr --commands`: the commands the engineer runs, each with one line on what it does,
//! for the Herdr app's help dialog. Each command's line is its own `--help` summary, so the
//! dialog can't drift from `heelr --help`.

use serde::Serialize;

/// The version of the JSON `heelr --commands --json` prints.
pub const SCHEMA: u32 = 1;

/// Who runs a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// The engineer, in their own terminal or from a mod.
    Engineer,
    /// Only an agent Heelr started, or a template's command.
    Agent,
    /// The engineer and the agents, each with commands of their own under it.
    Both,
}

impl Audience {
    /// Whether the engineer runs the command, so the help dialog lists it.
    pub const fn is_engineers(self) -> bool {
        matches!(self, Self::Engineer | Self::Both)
    }
}

/// What `heelr --commands` prints.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Commands {
    pub schema: u32,
    /// Each of the engineer's commands, in the order `heelr --help` lists them.
    pub commands: Vec<Line>,
}

/// One command of [`Commands`].
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CommandLine"))]
pub struct Line {
    /// The command as it's typed, such as `heelr up`.
    pub command: String,
    /// What it does, as `heelr --help` says it.
    pub about: String,
}

impl Commands {
    /// The engineer's commands from `all`, each a name, what it does, and who runs it.
    pub fn of<'a>(all: impl IntoIterator<Item = (&'a str, &'a str, Audience)>) -> Self {
        Self {
            schema: SCHEMA,
            commands: all
                .into_iter()
                .filter(|(_, _, audience)| audience.is_engineers())
                .map(|(name, about, _)| Line {
                    command: format!("heelr {name}"),
                    about: about.to_string(),
                })
                .collect(),
        }
    }

    /// The commands as a person reads them in a terminal: one line each.
    pub fn to_text(&self) -> String {
        let width = self
            .commands
            .iter()
            .map(|line| line.command.len())
            .max()
            .unwrap_or(0);
        self.commands
            .iter()
            .map(|line| format!("{:<width$}  {}", line.command, line.about))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_keeps_the_engineers_commands_and_the_shared_ones_in_order() {
        let all = [
            ("up", "Start it", Audience::Engineer),
            ("run", "Start workers", Audience::Agent),
            ("review", "Review it", Audience::Both),
        ];

        let commands = Commands::of(all);

        let names: Vec<&str> = commands
            .commands
            .iter()
            .map(|line| line.command.as_str())
            .collect();
        assert_eq!(names, ["heelr up", "heelr review"]);
        assert_eq!(commands.commands[0].about, "Start it");
    }

    #[test]
    fn to_text_lines_up_what_each_command_does() {
        let commands = Commands::of([
            ("up", "Start it", Audience::Engineer),
            ("review", "Review it", Audience::Both),
        ]);

        let text = commands.to_text();

        assert_eq!(text, "heelr up      Start it\nheelr review  Review it");
    }
}
