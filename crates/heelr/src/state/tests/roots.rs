//! Where the state is on each platform.

use std::assert_matches;

use super::*;
use crate::error::error_of;

/// An environment with the given variables and no others.
fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    }
}

#[test]
fn root_is_the_folder_heelr_state_names_on_every_platform() {
    let var = env_of(&[("HEELR_STATE", "/elsewhere"), ("HOME", "/home/me")]);

    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        assert_eq!(root(platform, &var).unwrap(), PathBuf::from("/elsewhere"));
    }
}

#[test]
fn root_on_linux_is_under_xdg_state_home() {
    let root = root(Platform::Linux, env_of(EVERYTHING)).unwrap();

    assert_eq!(root, Path::new("/xdg").join("heelr"));
}

#[test]
fn root_on_linux_falls_back_to_local_state_under_home() {
    let var = env_of(&[("XDG_STATE_HOME", ""), ("HOME", "/home/me")]);

    let root = root(Platform::Linux, var).unwrap();

    assert_eq!(
        root,
        Path::new("/home/me")
            .join(".local")
            .join("state")
            .join("heelr")
    );
}

#[test]
fn root_on_macos_is_under_application_support() {
    let root = root(Platform::MacOs, env_of(EVERYTHING)).unwrap();

    assert_eq!(
        root,
        Path::new("/home/me")
            .join("Library")
            .join("Application Support")
            .join("heelr")
    );
}

#[test]
fn root_on_windows_is_under_local_app_data() {
    let root = root(Platform::Windows, env_of(EVERYTHING)).unwrap();

    assert_eq!(root, Path::new("C:/Users/me/AppData/Local").join("heelr"));
}

#[test]
fn root_fails_when_the_platforms_variable_is_unset() {
    let var = env_of(&[("HOME", "/home/me")]);

    let result = root(Platform::Windows, var);

    assert_matches!(error_of(&result), Some(Error::NoStateFolder));
}
