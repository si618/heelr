//! Heelr drives a lead agent for a Herdr space. This library holds the behaviour of
//! the `heelr` command, so tests can call it without starting a process.

pub mod ask;
pub mod checks;
pub mod clean;
pub mod comments;
pub mod demo;
pub mod diff;
pub mod dock;
pub mod doctor;
pub mod down;
pub mod error;
pub mod findings;
pub mod fixes;
pub mod follow_ups;
pub mod git;
pub mod hc;
pub mod inbox;
pub mod learn;
pub mod marks;
#[cfg(test)]
mod mod_types;
pub mod playbook;
pub mod publish_artifact;
pub mod publish_file;
pub mod reflect;
pub mod report;
pub mod review;
pub mod reviewer;
pub mod reviewers;
pub mod reviewing;
pub mod roles;
pub mod run;
pub mod run_done;
pub mod session;
pub mod settings;
pub mod space_state;
pub mod state;
pub mod status;
mod subjects;
pub mod submit;
pub mod unsent;
pub mod up;
pub mod usage;
pub mod verdicts;
pub mod verifier;
pub mod waiting;
pub mod watch;
