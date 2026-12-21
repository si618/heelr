//! A pause for other modules' tests, written as `heelr pause` writes it, without the role
//! check that refuses an agent's terminal.

use std::path::Path;

use super::{Paused, write_paused};
use crate::state::Space;

/// Pauses `space` under `root` at `at`, with no agent recorded.
pub(crate) fn pause(root: &Path, space: &str, at: u64) {
    pause_stopping(root, space, at, &[]);
}

/// Pauses `space` under `root` at `at`, with the agents in `stopped` recorded as stopped.
pub(crate) fn pause_stopping(root: &Path, space: &str, at: u64, stopped: &[&str]) {
    let folder = Space::new(root, space).unwrap();
    let paused = Paused {
        at,
        agents: Vec::new(),
        stopped: stopped.iter().map(ToString::to_string).collect(),
    };
    write_paused(&folder, &paused).unwrap();
}
