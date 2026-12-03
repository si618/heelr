//! The tests of the state on disk, sorted by what holds it.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use super::*;

mod logs;
mod roots;
mod spaces;
mod whole_files;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Note {
    n: u32,
}

const EVERYTHING: &[(&str, &str)] = &[
    ("XDG_STATE_HOME", "/xdg"),
    ("HOME", "/home/me"),
    ("LOCALAPPDATA", "C:/Users/me/AppData/Local"),
];
