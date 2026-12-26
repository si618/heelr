//! The integration tests, as one program with a module for each area, so the crate is
//! linked once for all of them. They run the built `heelr`, most of them against a real
//! `hc` core.
//!
//! `just verify-windows` runs each test program on another machine, where the paths cargo
//! gives don't exist, so these run on Unix alone.
#![cfg(unix)]

mod common;
mod complete;
mod herd;
mod pause;
mod pr;
mod review;
mod roles;
mod route;
mod skill;
mod start;
mod watcher;
