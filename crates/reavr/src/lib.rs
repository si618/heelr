//! Reavr reads a pull request from its provider: what its link names, and what the provider
//! says of it. It knows nothing of Heelr, whose `pr` module is the one part that uses it.
//! What a provider sends is a stranger's text, so it's checked here before anything uses it.

#![warn(clippy::indexing_slicing, clippy::unwrap_used)]

mod checks;
mod error;
mod link;
mod provider;

pub use checks::{Check, CheckState, Checks};
pub use error::{Error, ErrorKind};
pub use link::Link;
pub use provider::{FAKE_VARIABLE, Over, Provider, PullRequest};
