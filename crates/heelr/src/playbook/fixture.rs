//! What tests share of the playbooks: where to find the folders Heelr ships.

use std::path::PathBuf;

/// The root of this checkout, which holds `playbooks/` and `reviewers/`.
///
/// Cargo sets `CARGO_MANIFEST_DIR` when it runs a test program, and `just verify-windows`
/// sets it to the crate's folder as Windows sees it. The folder fixed at build time is
/// the fallback for a program run some other way. From WSL it's a Linux path, which a
/// Windows process can't open.
pub(crate) fn checkout() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
        .join("../..")
}
