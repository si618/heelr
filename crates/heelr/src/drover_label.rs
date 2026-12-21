//! The `heelr.verdict` label on the space's drover, which a command that records news for
//! the watcher sets, so the watcher hears of it at once instead of at its next heartbeat.

use serde::Serialize;

use crate::hc::{Hc, ROLE_LABEL, Role, VERDICT_LABEL, find_labelled};

/// What came of labelling the space's drover with a verdict that `heelr review submit`
/// recorded. The submission stands whatever it is, and the watcher tells the verdict at its
/// next heartbeat when the drover wasn't labelled.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum DroverLabel {
    /// The drover in `address` carries the verdict's label.
    Labelled { address: String },
    /// The space has no live drover to label.
    NoDrover,
    /// `hc` couldn't list the space or set the label, for `reason`.
    Failed { reason: String },
}

/// Sets `heelr.verdict` on the space's live drover to `value`, so the watcher hears at once
/// of what the command just recorded: a verdict, or work handed to a worker. It says what
/// came of it. `listed` is the drover a listing of the space already found, if the command
/// made one. The record is already kept, and the watcher reads it at its next heartbeat
/// anyway, so neither a space with no drover nor a label `hc` refuses fails the command.
pub(crate) fn tell_drover(
    hc: &impl Hc,
    space_id: &str,
    listed: Option<Option<String>>,
    value: &str,
) -> DroverLabel {
    let drover = match listed {
        Some(listed) => listed,
        None => match find_labelled(hc, space_id, ROLE_LABEL, Role::Drover.as_str()) {
            Ok(found) => found,
            Err(error) => {
                return DroverLabel::Failed {
                    reason: format!("{error:#}"),
                };
            }
        },
    };
    let Some(address) = drover else {
        return DroverLabel::NoDrover;
    };
    match hc.label(&address, VERDICT_LABEL, value) {
        Ok(()) => DroverLabel::Labelled { address },
        Err(error) => DroverLabel::Failed {
            reason: format!("{error:#}"),
        },
    }
}

#[cfg(test)]
mod tests {
    /// The modules that use the label, which it mustn't use back.
    const USERS: [&str; 2] = ["submit", "handed"];

    #[test]
    fn drover_label_depends_on_no_module_that_uses_it() {
        let source = include_str!("drover_label.rs");

        let used: Vec<&str> = USERS
            .into_iter()
            .filter(|module| source.contains(&format!("crate::{module}")))
            .collect();

        assert_eq!(used, [""; 0]);
    }

    #[test]
    fn handed_does_not_depend_on_submit_which_depends_on_it() {
        let handed = include_str!("handed.rs");
        let submit = include_str!("submit.rs");

        let both = [
            handed.contains(&format!("crate::{}", "submit")),
            submit.contains(&format!("crate::{}", "handed")),
        ];

        assert_eq!(both, [false, true], "sibling modules depend one way");
    }
}
