//! Why a pull request can't be read.

use std::{fmt, io};

/// Why a pull request can't be read.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The text isn't a link to a GitHub pull request.
    Link,
    /// `gh` can't start, or the fake provider's file can't be read.
    NotStarted { source: io::Error },
    /// The provider refused, and said why.
    Refused { why: String },
    /// The provider's answer isn't a pull request that Reavr can use.
    Answer { source: serde_json::Error },
    /// The base branch's name is one git refuses, or hides text.
    Branch,
    /// The repository isn't public.
    Private { repository: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Link => f.write_str(
                "that isn't a link to a GitHub pull request, such as https://github.com/<owner>/<repository>/pull/<number>",
            ),
            Self::NotStarted { .. } => {
                f.write_str("can't ask GitHub for the pull request with `gh`")
            }
            Self::Refused { why } => write!(f, "GitHub gave no pull request: {why}"),
            Self::Answer { .. } => f.write_str("can't read what GitHub said of the pull request"),
            Self::Branch => f.write_str("the pull request's base branch has a name git refuses, or one that hides text"),
            Self::Private { repository } => write!(
                f,
                "{repository} is private, and Heelr reviews pull requests of public repositories only"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotStarted { source } => Some(source),
            Self::Answer { source } => Some(source),
            _ => None,
        }
    }
}
