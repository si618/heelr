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

/// Whether what this process prints to stdout can have colour.
pub fn on_stdout() -> bool {
    wanted(
        io::stdout().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    ) && drawn()
}

/// Whether colour is wanted. <https://no-color.org> says an empty `NO_COLOR` turns nothing off.
fn wanted(terminal: bool, no_color: Option<&OsStr>) -> bool {
    terminal && no_color.is_none_or(OsStr::is_empty)
}

/// A Windows console prints a colour's code as text until a program turns the codes on, which
/// `std` can't do.
#[cfg(windows)]
fn drawn() -> bool {
    anstyle_query::windows::enable_ansi_colors() == Some(true)
}

#[cfg(not(windows))]
fn drawn() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_takes_a_terminal_and_no_no_color() {
        let answers = [
            (true, None),
            (true, Some("")),
            (true, Some("1")),
            (false, None),
        ]
        .map(|(terminal, no_color)| wanted(terminal, no_color.map(OsStr::new)));

        assert_eq!(answers, [true, true, false, false]);
    }
}
