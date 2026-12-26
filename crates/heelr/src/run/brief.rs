//! The brief a run starts with: read from a file or from standard input, and kept when a
//! start that read standard input is refused.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::check_name;
use crate::error::Error;
use crate::hc::{Hc, space_of};
use crate::state::{Space, write_whole};

/// Where a run's brief comes from.
#[derive(Debug, Clone, Copy)]
pub enum Brief<'a> {
    File(&'a Path),
    /// The text [`from_stdin`] read. When the run can't start, it's kept and the error says where.
    Stdin(&'a str),
}

impl Brief<'_> {
    /// The brief's text.
    pub(super) fn text(self) -> Result<String, Error> {
        match self {
            Self::File(path) => fs::read_to_string(path).map_err(|source| Error::Brief {
                path: path.to_path_buf(),
                source,
            }),
            Self::Stdin(text) => Ok(text.to_string()),
        }
    }
}

/// Reads a brief from `input`, which is standard input. `is_terminal` says whether that's a
/// terminal, which would wait for someone to type.
///
/// # Errors
///
/// Returns [`Error::BriefInput`] when `input` is a terminal, holds nothing but white space, or
/// isn't UTF-8, and [`Error::Brief`] when it can't be read.
pub fn from_stdin(mut input: impl Read, is_terminal: bool) -> anyhow::Result<String> {
    let refused = |why, advice: &'static str| Err(Error::BriefInput { why }.advise(advice));
    if is_terminal {
        return refused(
            "it's a terminal",
            "send the brief's text to the command, or name its file with `--brief <file>`",
        );
    }
    let mut bytes = Vec::new();
    input
        .read_to_end(&mut bytes)
        .map_err(|source| Error::Brief {
            path: PathBuf::from("-"),
            source,
        })?;
    match String::from_utf8(bytes) {
        Ok(text) if text.trim().is_empty() => refused(
            "it's empty",
            "send the brief's text to the command, or name its file with `--brief <file>`",
        ),
        Ok(text) => Ok(text),
        Err(_) => refused("it isn't UTF-8", "send the brief again as UTF-8"),
    }
}

/// `error`, which refused `run`, with the path of a file that holds `text`. That's the run's
/// own copy when the start got that far, and otherwise a new file that `heelr clean` removes.
pub(super) fn keep(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    run: &str,
    text: &str,
    at: u64,
    error: anyhow::Error,
) -> anyhow::Error {
    let kept = || -> anyhow::Result<PathBuf> {
        let space = Space::new(root, &space_of(hc, space)?)?;
        if check_name(run).is_ok()
            && fs::read(space.brief(run)).is_ok_and(|held| held == text.as_bytes())
        {
            return Ok(space.brief(run));
        }
        // A run's name of at most 32 characters, so `heelr clean` takes it as a brief.
        let file = space.brief(&format!("refused-{at}-{}", std::process::id()));
        write_whole(&file, text)?;
        Ok(file)
    };
    match kept() {
        Ok(path) => error.context(format!(
            "the brief is kept, so start the run again with `--brief '{}'`",
            path.display()
        )),
        Err(why) => error.context(format!("the brief wasn't kept: {why:#}")),
    }
}
