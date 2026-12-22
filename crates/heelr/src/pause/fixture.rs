//! A pause for other modules' tests, written as `heelr pause` writes it, without the role
//! check that refuses an agent's terminal.

use std::path::Path;

use super::{Agent, Paused, write_paused};
use crate::state::Space;

/// Pauses `space` under `root` at `at`, with no agent recorded.
pub(crate) fn pause(root: &Path, space: &str, at: u64) {
    pause_stopping(root, space, at, &[]);
}

/// Pauses `space` under `root` at `at`, with the agents in `stopped` recorded as stopped,
/// each a worker with how many turns it had ended before the one the pause stopped.
pub(crate) fn pause_stopping(root: &Path, space: &str, at: u64, stopped: &[(&str, u64)]) {
    let folder = Space::new(root, space).unwrap();
    let paused = Paused {
        at,
        agents: stopped
            .iter()
            .map(|(address, turns)| Agent {
                address: address.to_string(),
                role: "worker".to_string(),
                run: None,
                status: Some("working".to_string()),
                turns: Some(*turns),
            })
            .collect(),
        stopped: stopped
            .iter()
            .map(|(address, _)| address.to_string())
            .collect(),
    };
    write_paused(&folder, &paused).unwrap();
}
