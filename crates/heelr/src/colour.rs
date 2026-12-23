//! Whether `heelr` prints colour, and the codes that do it. This module owns what each
//! platform's terminal needs before it draws one.

use std::ffi::OsStr;
use std::io::{self, IsTerminal};

/// A colour of the terminal's own theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    Red,
    Green,
    Yellow,
}

impl Colour {
    /// `text` in this colour, then the terminal's own again.
    pub fn paint(self, text: &str) -> String {
        let code = match self {
            Self::Red => 31,
            Self::Green => 32,
            Self::Yellow => 33,
        };
        format!("\x1b[{code}m{text}\x1b[39m")
    }
}

/// How a text for a person is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Plain,
    Coloured,
}

/// The style of what this process prints to stdout.
pub fn on_stdout() -> Style {
    let coloured = wanted(
        io::stdout().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
    ) && drawn();
    if coloured {
        Style::Coloured
    } else {
        Style::Plain
    }
}

/// Whether colour is wanted. <https://no-color.org> says an empty `NO_COLOR` turns nothing off,
/// and a terminal that can't draw colour says so with `TERM=dumb`.
fn wanted(terminal: bool, no_color: Option<&OsStr>, term: Option<&OsStr>) -> bool {
    terminal && no_color.is_none_or(OsStr::is_empty) && term.is_none_or(|term| term != "dumb")
}

/// A Windows console prints a colour's code as text until a program turns the codes on, which
/// `std` can't do.
#[cfg(windows)]
fn drawn() -> bool {
    let enabled = anstyle_query::windows::enable_ansi_colors() == Some(true);
    stdout_draws(enabled, io::stderr().is_terminal())
}

#[cfg(not(windows))]
fn drawn() -> bool {
    true
}

/// Whether stdout draws the codes. `anstyle-query` turns them on for stdout first, so a failure
/// while stderr goes elsewhere says nothing of stdout: docs/doctor.md.
#[cfg(any(windows, test))]
fn stdout_draws(both_enabled: bool, stderr_is_terminal: bool) -> bool {
    both_enabled || !stderr_is_terminal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_takes_a_terminal_that_draws_colour_and_no_no_color() {
        let answers = [
            (true, None, None),
            (true, Some(""), Some("xterm-256color")),
            (true, Some("1"), None),
            (true, None, Some("dumb")),
            (false, None, None),
        ]
        .map(|(terminal, no_color, term)| {
            wanted(terminal, no_color.map(OsStr::new), term.map(OsStr::new))
        });

        assert_eq!(answers, [true, true, false, false, false]);
    }

    #[test]
    fn stdout_draws_when_only_a_redirected_stderr_failed() {
        let answers =
            [(true, true), (false, false), (false, true)].map(|(on, err)| stdout_draws(on, err));

        assert_eq!(answers, [true, true, false]);
    }
}
