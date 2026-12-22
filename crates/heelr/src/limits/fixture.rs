//! Folders for the tests of what limits a role.

use std::ffi::OsString;

use super::Folders;
use crate::state::Platform;

/// The folders on `platform` in an environment with the given variables and no others.
pub(crate) fn folders(platform: Platform, variables: &[(&str, &str)]) -> Folders {
    Folders::of(platform, |name| {
        variables
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    })
}
