//! The check that every herd on the machine has a drover. A drover can be lost by accident,
//! and its herd lives on, so the check looks in every space wherever `heelr doctor` runs.

use std::collections::{BTreeMap, BTreeSet};

use super::{Check, Outcome, Report};
use crate::hc::{Hc, Role, SPACE_LABEL, is_not_found, space_shown};

/// A space whose herd lives and whose drover doesn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lost {
    /// The space's id.
    pub space: String,
    /// The name the Herdr app shows for the space, when one of the herd is in its tabs.
    pub name: Option<String>,
    /// The herd's live terminals.
    pub herd: Vec<String>,
}

/// The roles `hc` is asked for, by label, to find each herd. A role Heelr doesn't set has no
/// label value to ask for.
const HERD: [Role; 3] = [Role::Worker, Role::Reviewer, Role::Verifier];

/// Every space on the machine whose herd lives and whose drover doesn't, by id.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the terminals of a role, or can't describe a
/// terminal that's still there.
pub fn lost(hc: &impl Hc) -> anyhow::Result<Vec<Lost>> {
    // The space of a live terminal, and the name the app shows for it. A terminal that `hc
    // rm` removed after the listing is gone, as a finished one is. Any other failure means
    // the terminal wasn't read, and the check says so.
    let space_of = |address: &str| -> anyhow::Result<Option<(String, Option<String>)>> {
        let detail = match hc.terminal(address) {
            Err(error) if is_not_found(&error) => return Ok(None),
            read => read?,
        };
        if detail.is_finished() {
            return Ok(None);
        }
        let name = detail.space_name();
        Ok(detail
            .labels
            .get(SPACE_LABEL)
            .map(|space| (space.clone(), name)))
    };
    let mut led = BTreeSet::new();
    for listed in hc.role_terminals(&Role::Drover)? {
        if let Some((space, _)) = space_of(&listed.address)? {
            led.insert(space);
        }
    }
    let mut lost: BTreeMap<String, Lost> = BTreeMap::new();
    for role in &HERD {
        for listed in hc.role_terminals(role)? {
            let Some((space, name)) = space_of(&listed.address)? else {
                continue;
            };
            if led.contains(&space) {
                continue;
            }
            let found = lost.entry(space.clone()).or_insert_with(|| Lost {
                space,
                name: None,
                herd: Vec::new(),
            });
            found.name = found.name.take().or(name);
            found.herd.push(listed.address);
        }
    }
    Ok(lost.into_values().collect())
}

/// `report` with a check for each space in `lost`, which warns that its herd's news waits
/// for a drover. `here` is the space the `space` check already covers, which this leaves
/// out. With no other space in `lost`, one check passes. A failure to list the terminals is
/// a warning, because the check then knows nothing about the herds.
pub fn with_herds(
    mut report: Report,
    here: Option<&str>,
    lost: Result<&[Lost], &anyhow::Error>,
) -> Report {
    let id = "herds";
    let lost = match lost {
        Ok(lost) => lost,
        Err(error) => {
            report.push(Check {
                id,
                outcome: Outcome::Warn,
                summary: format!("the herds' terminals weren't read: {error:#}"),
                fix: None,
            });
            return report;
        }
    };
    let elsewhere: Vec<&Lost> = lost
        .iter()
        .filter(|found| Some(found.space.as_str()) != here)
        .collect();
    if elsewhere.is_empty() {
        let which = if here.is_some() {
            "every other space"
        } else {
            "every space"
        };
        report.push(Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("{which} with a live herd has a drover"),
            fix: None,
        });
        return report;
    }
    for found in elsewhere {
        let terminals = if found.herd.len() == 1 {
            "terminal"
        } else {
            "terminals"
        };
        report.push(Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "space {} has its herd live in {terminals} {} and no drover, so its news waits",
                space_shown(&found.space, found.name.as_deref()),
                found.herd.join(", ")
            ),
            fix: Some(format!("heelr up --space {}", found.space)),
        });
    }
    report
}
