//! What a watcher does at its start about the `heelr` build: it labels its own terminal with
//! the commit it was built from, so `heelr doctor` can tell a watcher left on an older
//! build, and it takes over the reviewers that a watcher of an older build started.
//!
//! Before 2026-12-15 a reviewer's `heelr.role` was `security` or `adversary`. A watcher
//! still on that build starts reviewers with those roles, and a newer CLI refuses their
//! `heelr review finding` and `heelr review done`, so their findings are lost and the round
//! never finishes. Restarting the watcher on the new build gives each such reviewer the
//! labels the new CLI reads, and asks it to record its findings again, so the round finishes
//! where it was.

use std::io;

use crate::error::Error;
use crate::hc::{BUILD_LABEL, Detail, Hc, REVIEW_LABEL, REVIEWER_LABEL, ROLE_LABEL, Role};
use crate::stamp::Stamp;
use crate::state::{Space, write_whole};

/// The value of `heelr.build` for a build without a stamp.
pub const NO_STAMP: &str = "none";

/// Records `own`, the stamp this `heelr` was built with, or [`NO_STAMP`], in `folder` and as
/// the `heelr.build` label of the terminal this runs in, when it runs in an `hc` terminal.
pub(super) fn record(hc: &impl Hc, folder: &Space, own: Option<&Stamp>) -> anyhow::Result<()> {
    let value = own.map_or_else(|| NO_STAMP.to_string(), Stamp::label);
    let labelled = hc
        .own_address()
        .map_or(Ok(()), |address| hc.label(address, BUILD_LABEL, &value));
    write_whole(&folder.watcher_build(), &value)?;
    labelled
}

/// The stamp of the space's last watcher, as [`record`] wrote it. `None` when that watcher had
/// none, or nothing is recorded.
pub(crate) fn last(folder: &Space) -> Result<Option<Stamp>, Error> {
    let path = folder.watcher_build();
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Stamp::parse(&text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::State { path, source }),
    }
}

/// What became of one reviewer that a watcher of an older build started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Adopted {
    pub address: String,
    /// The reviewer's name, which was its role.
    pub name: String,
    /// Why it wasn't relabelled or told, when it wasn't.
    pub trouble: Option<String>,
}

impl Adopted {
    /// The line the watcher's log gets for it.
    pub(super) fn to_text(&self) -> String {
        match &self.trouble {
            None => format!(
                "gave the {name} reviewer in terminal {address}, which a watcher of an older heelr started as `{name}`, the role `reviewer`, and asked it to record its findings again",
                name = self.name,
                address = self.address
            ),
            Some(why) => format!(
                "couldn't take over the {name} reviewer in terminal {address}, which a watcher of an older heelr started as `{name}`: {why:#}",
                name = self.name,
                address = self.address
            ),
        }
    }
}

/// The line a reviewer gets once it's relabelled.
pub(super) fn told(name: &str) -> String {
    format!(
        "The watcher that started you ran an older heelr, which gave this terminal the role `{name}`, so heelr refused your `heelr review finding` and `heelr review done`. This terminal now has the role `reviewer` and `heelr.reviewer={name}`. Record again each finding that was refused, with `heelr review finding`, then run `heelr review done`."
    )
}

/// Gives each live reviewer among `terminals` whose role an older build gave it the labels
/// this build reads: `heelr.reviewer` names it by that role, then `heelr.role` becomes
/// `reviewer`. The name goes first, so the `labels` event the role makes finds the reviewer
/// whole. Then it asks the reviewer to record what was refused again. A terminal that names
/// no review isn't a round's reviewer, and is left as it is.
pub(super) fn adopt(hc: &impl Hc, terminals: &[Detail]) -> Vec<Adopted> {
    terminals
        .iter()
        .filter(|terminal| !terminal.is_finished() && terminal.labels.contains_key(REVIEW_LABEL))
        .filter_map(|terminal| {
            let role = Role::of(&terminal.labels)?;
            role.is_older_reviewer().then(|| {
                let name = role.as_str().to_string();
                let trouble = relabel(hc, terminal, &name).err().map(|e| format!("{e:#}"));
                Adopted {
                    address: terminal.address.clone(),
                    name,
                    trouble,
                }
            })
        })
        .collect()
}

fn relabel(hc: &impl Hc, terminal: &Detail, name: &str) -> anyhow::Result<()> {
    let address = &terminal.address;
    if !terminal.labels.contains_key(REVIEWER_LABEL) {
        hc.label(address, REVIEWER_LABEL, name)?;
    }
    hc.label(address, ROLE_LABEL, Role::Reviewer.as_str())?;
    Ok(hc.send(address, &told(name)).map(drop)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::{FakeHc, terminal};

    fn older(address: &str, role: &str) -> Detail {
        terminal(
            address,
            &[
                ("herdr.space", "sp1"),
                (ROLE_LABEL, role),
                (REVIEW_LABEL, "work"),
            ],
        )
    }

    fn labelled(hc: &FakeHc) -> Vec<(String, String, String)> {
        hc.labelled.borrow().clone()
    }

    /// Space `sp1`, in a state folder of its own that goes when the first value is dropped.
    fn space() -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        (state, folder)
    }

    fn label(address: &str, key: &str, value: &str) -> (String, String, String) {
        (address.to_string(), key.to_string(), value.to_string())
    }

    #[test]
    fn record_labels_the_watchers_own_terminal_with_its_stamp() {
        let hc = FakeHc {
            own_address: Some("t9".to_string()),
            ..FakeHc::default()
        };
        let own = Stamp::parse("d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90-dirty").unwrap();
        let (_state, folder) = space();

        record(&hc, &folder, Some(&own)).unwrap();

        assert_eq!(
            labelled(&hc),
            [label(
                "t9",
                BUILD_LABEL,
                "d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90-dirty"
            )]
        );
    }

    #[test]
    fn record_labels_a_build_without_a_stamp_none() {
        let hc = FakeHc {
            own_address: Some("t9".to_string()),
            ..FakeHc::default()
        };
        let (_state, folder) = space();

        record(&hc, &folder, None).unwrap();

        assert_eq!(labelled(&hc), [label("t9", BUILD_LABEL, NO_STAMP)]);
    }

    #[test]
    fn record_labels_nothing_outside_an_hc_terminal() {
        let hc = FakeHc::default();
        let (_state, folder) = space();

        record(&hc, &folder, None).unwrap();

        assert_eq!(labelled(&hc), []);
    }

    #[test]
    fn last_gives_the_stamp_record_kept_even_when_hc_refused_the_label() {
        let hc = FakeHc {
            own_address: Some("t9".to_string()),
            ..FakeHc::default()
        };
        hc.refuse_label.set(true);
        let (_state, folder) = space();
        let own = Stamp::parse("d5ce815-dirty").unwrap();

        let unrecorded = last(&folder).unwrap();
        let refused = record(&hc, &folder, Some(&own)).is_err();
        let stamped = last(&folder).unwrap();

        assert_eq!((unrecorded, refused, stamped), (None, true, Some(own)));
    }

    #[test]
    fn adopt_names_an_older_reviewer_then_gives_it_the_role_reviewer_and_tells_it() {
        let hc = FakeHc::default();
        let terminals = [older("t7", "security"), older("t8", "adversary")];

        let adopted = adopt(&hc, &terminals);

        assert_eq!(
            labelled(&hc),
            [
                label("t7", REVIEWER_LABEL, "security"),
                label("t7", ROLE_LABEL, "reviewer"),
                label("t8", REVIEWER_LABEL, "adversary"),
                label("t8", ROLE_LABEL, "reviewer"),
            ]
        );
        assert_eq!(
            *hc.sent.borrow(),
            [
                ("t7".to_string(), told("security")),
                ("t8".to_string(), told("adversary")),
            ]
        );
        assert_eq!(
            adopted
                .iter()
                .map(|a| a.trouble.clone())
                .collect::<Vec<_>>(),
            [None, None]
        );
    }

    #[test]
    fn adopt_keeps_a_reviewer_name_the_terminal_already_has() {
        let hc = FakeHc::default();
        let mut named = older("t7", "security");
        named
            .labels
            .insert(REVIEWER_LABEL.to_string(), "security".to_string());

        adopt(&hc, &[named]);

        assert_eq!(labelled(&hc), [label("t7", ROLE_LABEL, "reviewer")]);
    }

    #[test]
    fn adopt_leaves_current_reviewers_other_roles_finished_terminals_and_terminals_with_no_review()
    {
        let hc = FakeHc::default();
        let mut no_review = older("t5", "security");
        no_review.labels.remove(REVIEW_LABEL);
        let terminals = [
            older("t4", "reviewer"),
            older("t6", "tester"),
            no_review,
            Detail {
                state: Some("finished".to_string()),
                ..older("t7", "security")
            },
        ];

        let adopted = adopt(&hc, &terminals);

        assert_eq!(adopted, []);
        assert_eq!(labelled(&hc), []);
    }

    #[test]
    fn adopt_says_why_a_reviewer_was_not_taken_over() {
        let hc = FakeHc::default();
        hc.refuse_label.set(true);

        let adopted = adopt(&hc, &[older("t7", "security")]);

        assert_eq!(
            adopted[0].to_text(),
            "couldn't take over the security reviewer in terminal t7, which a watcher of an older heelr started as `security`: `hc label t7` failed: no such terminal"
        );
        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn adopted_says_what_the_watcher_did() {
        let adopted = Adopted {
            address: "t7".to_string(),
            name: "adversary".to_string(),
            trouble: None,
        };

        assert_eq!(
            adopted.to_text(),
            "gave the adversary reviewer in terminal t7, which a watcher of an older heelr started as `adversary`, the role `reviewer`, and asked it to record its findings again"
        );
    }
}
