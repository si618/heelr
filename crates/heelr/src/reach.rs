//! Where work the engineer sent a run found its worker. The watcher records it once it has
//! told the drover, so a watcher that starts again can tell whether the worker's turn on that
//! work has ended.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hc::{Detail, RUN_LABEL, Role};
use crate::state::Space;

/// The line of `inbox.jsonl` that holds a reach.
#[derive(Serialize)]
struct Record<'a> {
    kind: &'static str,
    run: &'a str,
    reach: &'a Reach,
}

/// Where work the engineer sent found the run's worker: its terminal, and how many turns
/// `hc` said it had ended. A later listing of the terminal that counts more turns, or of
/// another terminal for the run, says the worker's turn on the work has ended, so a watcher
/// that wasn't following then still knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    /// The worker's terminal. Empty when the run had no live worker, so Heelr started one
    /// for the work, and every terminal for the run is another.
    pub address: String,
    pub turn: u64,
}

impl Reach {
    /// Where the live worker of `run` is among `live`, as [`crate::hc::live_terminals`]
    /// lists them. A run with no live worker gets one Heelr starts for the work, so its
    /// reach names no terminal, and the first turn that worker ends is the turn on the work.
    pub fn of(live: &[Detail], run: &str) -> Self {
        live.iter()
            .find(|terminal| terminal.has_role(&Role::Worker) && terminal.has_label(RUN_LABEL, run))
            .map_or_else(
                || Self {
                    address: String::new(),
                    turn: 0,
                },
                |worker| Self {
                    address: worker.address.clone(),
                    turn: worker.turn,
                },
            )
    }
}

/// Records that the watcher told the drover of work that found the worker of `run` at
/// `reach`, so a watcher that starts again knows where the work the run waits on found it.
/// Work taken back, or told as no news, records nothing, so it can't hide that work.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the space's `inbox.jsonl` can't be written.
pub fn reached(space: &Space, run: &str, reach: &Reach) -> anyhow::Result<()> {
    space.inbox().append(&Record {
        kind: "reached",
        run,
        reach,
    })
}

/// A line of `inbox.jsonl`, with only what [`reaches`] reads of it. A verdict told as news
/// of its run says so in the same field as work told is.
#[derive(Deserialize)]
struct Line {
    kind: String,
    run: Option<String>,
    reach: Option<Reach>,
    news_of: Option<String>,
}

/// Where the latest work the watcher told the drover of found each run's worker, as
/// [`reached`] recorded it. Work told as news of a run since ends the run's earlier reach,
/// so a reach that couldn't be written leaves the run with none. A watcher that starts
/// reads it, because the news log doesn't hold it.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when the space's `inbox.jsonl` can't be read.
pub fn reaches(space: &Space) -> anyhow::Result<BTreeMap<String, Reach>> {
    let mut reaches = BTreeMap::new();
    for line in space.inbox().read::<Line>()?.records {
        match line {
            Line {
                kind,
                run: Some(run),
                reach: Some(reach),
                ..
            } if kind == "reached" => {
                reaches.insert(run, reach);
            }
            Line {
                news_of: Some(run), ..
            } => {
                reaches.remove(&run);
            }
            Line { .. } => {}
        }
    }
    Ok(reaches)
}

