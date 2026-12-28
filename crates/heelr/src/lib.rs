//! Heelr drives a lead agent for a Herdr space. This library holds the behaviour of
//! the `heelr` command, so tests can call it without starting a process.

// `clippy.toml` lets tests index and unwrap.
#![warn(clippy::indexing_slicing, clippy::unwrap_used)]

pub mod ask;
mod change;
pub mod checks;
pub mod clean;
pub mod clock;
pub mod colour;
pub mod commands;
pub mod comments;
pub mod decisions;
pub mod demo;
pub mod diff;
pub mod dock;
pub mod doctor;
pub mod down;
pub mod drover_label;
pub mod error;
pub mod findings;
pub mod finish;
pub mod fixes;
pub mod git;
pub mod hc;
pub mod inbox;
pub mod learn;
pub mod limits;
#[cfg(test)]
mod mod_types;
pub mod news_wait;
pub mod pause;
pub mod playbook;
pub mod pr;
pub mod process;
pub mod profile;
pub mod publish_artifact;
pub mod publish_file;
pub mod reach;
pub mod record;
pub mod reflect;
pub mod replies;
pub mod report;
pub mod review;
pub mod reviewer;
pub mod reviewers;
pub mod reviewing;
pub mod roles;
pub mod route;
pub mod run;
pub mod run_done;
pub mod session;
pub mod settings;
pub mod skills;
pub mod space_state;
pub mod stamp;
pub mod start;
pub mod state;
pub mod status;
pub mod submit;
mod text;
pub mod threads;
pub mod unsent;
pub mod up;
pub mod usage;
pub mod verdicts;
pub mod verifier;
pub mod waiting;
pub mod watch;
