//! Folders for the tests of what limits a role.

use std::ffi::OsString;

use super::{Folders, Place};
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

/// [`folders`] on this machine, with what its disk has at each.
pub(crate) fn located(variables: &[(&str, &str)]) -> Folders {
    folders(Platform::current(), variables).located()
}

/// A Windows machine whose Heelr config folder is `path`, and really `real`.
pub(crate) fn windows_config(path: &str, real: &str) -> Folders {
    let folders = folders(Platform::Windows, &[("USERPROFILE", r"C:\Users\ada")]);
    Folders {
        heelr_config: Some(Place {
            path: path.into(),
            real: Some(real.into()),
        }),
        ..folders
    }
}
