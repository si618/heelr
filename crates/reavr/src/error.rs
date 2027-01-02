//! Why a pull request can't be read.

use std::{fmt, io};

/// Why a pull request can't be read. [`Error::kind`] says which failure it is.
#[derive(Debug)]
pub struct Error(Box<Repr>);

/// Which failure an [`Error`] is, for a caller that branches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The text is neither a link to a GitHub pull request nor a number.
    Link,
    /// The text needs a repository that it doesn't name.
    Repository,
    /// `gh` can't start.
    NotStarted,
    /// The provider has no such pull request, or doesn't show it to you because it's private.
    Gone,
    /// GitHub gave no pull request, or no checks, for another reason, or the `fake` provider's
    /// folder can't be read.
    Refused,
    /// The provider's answer, about a pull request or its checks, isn't one that Reavr can use.
    Answer,
    /// The base branch's name is one git refuses, or hides text.
    Branch,
    /// The repository isn't public.
    Private,
}

/// What an [`Error`] holds: each kind, with what its message or its source needs.
#[derive(Debug)]
pub(crate) enum Repr {
    Link,
    /// What to type instead.
    Repository(String),
    NotStarted {
        source: io::Error,
    },
    /// The `fake` provider's folder gave no answer for the pull request.
    Fake(String, io::Error),
    Gone {
        why: String,
    },
    Refused {
        why: String,
    },
    /// Why GitHub gave no checks.
    NoChecks {
        why: String,
    },
    /// The repository lacks the commit whose checks were asked for.
    NoCommit,
    /// `gh` was ended, because it took too long.
    Late,
    Answer {
        source: serde_json::Error,
    },
    Branch,
    Private {
        repository: String,
    },
}

impl Error {
    /// Which failure it is.
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match *self.0 {
            Repr::Link => ErrorKind::Link,
            Repr::Repository(_) => ErrorKind::Repository,
            Repr::NotStarted { .. } => ErrorKind::NotStarted,
            Repr::Gone { .. } => ErrorKind::Gone,
            Repr::Fake(_, ref source) if is_missing(source) => ErrorKind::Gone,
            Repr::Refused { .. }
            | Repr::Fake(..)
            | Repr::NoChecks { .. }
            | Repr::NoCommit
            | Repr::Late => ErrorKind::Refused,
            Repr::Answer { .. } => ErrorKind::Answer,
            Repr::Branch => ErrorKind::Branch,
            Repr::Private { .. } => ErrorKind::Private,
        }
    }

    /// Whether the provider's answer came, though it isn't what was asked for. It didn't when `gh`
    /// failed or took too long, whatever `gh` gives as the reason.
    #[must_use]
    pub fn is_answer(&self) -> bool {
        matches!(
            *self.0,
            Repr::Answer { .. } | Repr::NoCommit | Repr::Branch | Repr::Private { .. }
        )
    }
}

impl From<Repr> for Error {
    fn from(repr: Repr) -> Self {
        Self(Box::new(repr))
    }
}

/// Whether the message says all that `source` does: that there's no such file.
fn is_missing(source: &io::Error) -> bool {
    source.kind() == io::ErrorKind::NotFound
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.0 {
            Repr::Link => f.write_str(
                "that names no GitHub pull request: give its number, such as 271, or its link, such as https://github.com/<owner>/<repository>/pull/<number>",
            ),
            Repr::Repository(instead) => write!(
                f,
                "can't tell which repository that's in: give `{instead}`, or the pull request's link"
            ),
            Repr::NotStarted { .. } => {
                f.write_str("can't ask GitHub for the pull request with `gh`")
            }
            Repr::Fake(pull, source) if is_missing(source) => write!(
                f,
                "the stand-in for GitHub that `REAVR_FAKE` names has no pull request {pull}"
            ),
            Repr::Fake(pull, _) => write!(
                f,
                "can't read pull request {pull} from the stand-in for GitHub that `REAVR_FAKE` names"
            ),
            Repr::Gone { why } => write!(
                f,
                "GitHub shows no such pull request, so it's gone, or its repository is private: {why}"
            ),
            Repr::Refused { why } => write!(f, "GitHub gave no pull request: {why}"),
            Repr::NoChecks { why } => write!(f, "GitHub gave none: {why}"),
            Repr::NoCommit => f.write_str("GitHub no longer has the commit"),
            Repr::Late => f.write_str("GitHub didn't answer in time"),
            Repr::Answer { .. } => f.write_str("can't read GitHub's answer"),
            Repr::Branch => f.write_str("the pull request's base branch has a name git refuses, or one that hides text"),
            Repr::Private { repository } => write!(
                f,
                "{repository} is private, and Heelr reviews pull requests of public repositories only"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &*self.0 {
            Repr::NotStarted { source } => Some(source),
            Repr::Fake(_, source) if !is_missing(source) => Some(source),
            Repr::Answer { source } => Some(source),
            Repr::Link
            | Repr::Repository(_)
            | Repr::Fake(..)
            | Repr::Gone { .. }
            | Repr::Refused { .. }
            | Repr::NoChecks { .. }
            | Repr::NoCommit
            | Repr::Late
            | Repr::Branch
            | Repr::Private { .. } => None,
        }
    }
}
