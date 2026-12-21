//! `heelr down`: ends a space's watcher, and its drover when asked. It undoes `heelr up`.
//!
//! The watcher has no tab to close, because it carries no `herdr.space` label, so this is
//! how the engineer ends one, or makes room for `heelr up` to start another. Then
//! [`reflection`] starts an agent on what the space's agents learned.

use std::path::Path;

use serde::Serialize;

use crate::error::Error;
use crate::hc::{DONE_LABEL, Detail, Hc, Role, live_terminals, space_name, space_of, space_shown};
use crate::state::Space;
use crate::up;

pub mod reflection;

/// What `heelr down` ended.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Down {
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    /// The terminal of each watcher it ended. A space has one, and none when it had none.
    pub watchers: Vec<String>,
    /// The terminal of each drover it ended. None without `--drover`.
    pub drovers: Vec<String>,
}

impl Down {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        let ended = |what: &str, terminals: &[String]| {
            format!(
                "ended the {what} of space {space} in terminal {}",
                terminals.join(", ")
            )
        };
        let mut lines = Vec::new();
        if self.watchers.is_empty() {
            lines.push(format!("space {space} has no watcher"));
        } else {
            lines.push(ended("watcher", &self.watchers));
        }
        if !self.drovers.is_empty() {
            lines.push(ended("drover", &self.drovers));
        }
        lines.join("\n")
    }
}

/// Ends the watcher of `space`, or of the space this runs in, and its drover too when
/// `drover` is set. Workers are left: a worker outlives its drover, and `heelr up` gives
/// a new drover the runs that are live. The terminal this runs in is never ended. It
/// records under `root`, at `at`, that the engineer ended the watcher, before it ends it,
/// so no command starts another on its own until `heelr up` does. A drover it ends gets
/// `heelr.done` first, so the next watcher makes no news of its end.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] or [`Error::UnknownSpace`] when there's no space to end, and
/// [`Error::State`] when the hold can't be recorded. Returns [`Error::DownHeld`] when `hc` fails to
/// list, label, or end a terminal after the hold is recorded.
pub fn down(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    drover: bool,
    at: u64,
) -> anyhow::Result<Down> {
    let space = space_of(hc, space)?;
    let folder = Space::new(root, &space)?;
    // A mistyped id would otherwise get a state folder, and a hold in it.
    if !folder.dir().exists() && live_terminals(hc, &space)?.is_empty() {
        return Err(Error::UnknownSpace { space }.advise("check the space's id"));
    }
    // Held until the watcher has ended, so a command that starts the watcher either starts
    // it before this lists the terminals, or finds the hold and starts nothing.
    let _lock = up::lock(&folder)?;
    up::hold(&folder, at)?;
    let ended = (|| {
        let terminals = live_terminals(hc, &space)?;
        let end = |role: Role| -> anyhow::Result<Vec<String>> {
            let mut ended = Vec::new();
            let with_role = |detail: &&Detail| {
                detail.has_role(&role) && hc.own_address() != Some(detail.address.as_str())
            };
            for detail in terminals.iter().filter(with_role) {
                // The watcher has ended already, so none hears this drover end. The label
                // tells the next watcher that the engineer ended it, and it wasn't lost.
                let drover = role == Role::Drover;
                if drover {
                    hc.label(&detail.address, DONE_LABEL, &at.to_string())?;
                }
                if let Err(error) = hc.kill(&detail.address) {
                    // The drover lives on, and with the label a later end of it would be
                    // no news. `heelr up` clears the label too, if this can't.
                    if drover {
                        let _ = hc.label(&detail.address, DONE_LABEL, "");
                    }
                    return Err(error.into());
                }
                ended.push(detail.address.clone());
            }
            Ok(ended)
        };
        let watchers = end(Role::Watch)?;
        let drovers = if drover {
            end(Role::Drover)?
        } else {
            Vec::new()
        };
        Ok((terminals, watchers, drovers))
    })();
    let (terminals, watchers, drovers) =
        ended.map_err(|source: anyhow::Error| Error::DownHeld {
            space: space.clone(),
            source,
        })?;
    Ok(Down {
        space_name: space_name(&terminals),
        space,
        watchers,
        drovers,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL, WATCHED_LABEL, WHERE_LABEL};

    /// Space `sp1` with a drover, a watcher, and a worker, and a watcher in space `sp2`.
    fn hc() -> FakeHc {
        FakeHc {
            terminals: vec![
                terminal("t1", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]),
                terminal("t2", &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")]),
                terminal("t3", &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")]),
                terminal("t4", &[(WATCHED_LABEL, "sp2"), (ROLE_LABEL, "watch")]),
            ],
            ..FakeHc::default()
        }
    }

    #[test]
    fn down_holds_the_lock_while_it_lists_and_ends_the_watcher() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let hc = FakeHc {
            lock_file: Some(folder.watcher_lock()),
            ..hc()
        };

        down(&hc, state.path(), Some("sp1"), false, 5).unwrap();

        // The first listing asks whether the space is known, before the lock.
        assert_eq!(
            *hc.watched.borrow(),
            [("ls", false), ("ls", true), ("kill", true)]
        );
    }

    #[test]
    fn down_refuses_a_space_it_knows_nothing_of_and_writes_nothing() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let result = down(&hc, state.path(), Some("sp3"), true, 5);

        assert_matches!(error_of(&result), Some(Error::UnknownSpace { space }) if space == "sp3");
        assert!(!Space::new(state.path(), "sp3").unwrap().dir().exists());
    }

    #[test]
    fn down_says_the_hold_is_in_place_when_it_fails_after_writing_it() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();
        hc.refuse_kill.set(true);

        let result = down(&hc, state.path(), Some("sp1"), false, 5);

        let error = result.unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "couldn't end the terminals of space sp1, whose watcher stays held until `heelr up`: `hc kill` failed: the core stopped"
        );
        assert!(
            Space::new(state.path(), "sp1")
                .unwrap()
                .watcher_down()
                .exists()
        );
    }

    #[test]
    fn down_ends_the_spaces_watcher_and_leaves_its_drover_and_workers() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let down = down(&hc, state.path(), Some("sp1"), false, 5).unwrap();

        assert_eq!(*hc.killed.borrow(), ["t2"]);
        assert_eq!(
            down,
            Down {
                space: "sp1".to_string(),
                space_name: None,
                watchers: vec!["t2".to_string()],
                drovers: vec![],
            }
        );
        assert_eq!(
            down.to_text(),
            "ended the watcher of space sp1 in terminal t2"
        );
    }

    #[test]
    fn down_names_the_space_by_its_name_and_its_id() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = hc();
        hc.terminals[0]
            .labels
            .insert(WHERE_LABEL.to_string(), "Heelr / 1".to_string());

        let down = down(&hc, state.path(), Some("sp1"), false, 5).unwrap();

        assert_eq!(
            down.to_text(),
            "ended the watcher of space Heelr (sp1) in terminal t2"
        );
    }

    #[test]
    fn down_ends_the_drover_too_when_asked() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let down = down(&hc, state.path(), Some("sp1"), true, 5).unwrap();

        assert_eq!(*hc.killed.borrow(), ["t2", "t1"]);
        assert_eq!(
            down.to_text(),
            "ended the watcher of space sp1 in terminal t2\n\
             ended the drover of space sp1 in terminal t1"
        );
    }

    #[test]
    fn down_labels_the_drover_done_before_it_ends_it_and_leaves_the_rest_unlabelled() {
        let state = tempfile::tempdir().unwrap();
        let with_drover = hc();
        let without = hc();

        down(&with_drover, state.path(), Some("sp1"), true, 5).unwrap();
        down(&without, state.path(), Some("sp1"), false, 5).unwrap();

        assert_eq!(
            *with_drover.labelled.borrow(),
            [("t1".to_string(), DONE_LABEL.to_string(), "5".to_string())]
        );
        assert_eq!(*without.labelled.borrow(), []);
    }

    #[test]
    fn down_takes_heelr_done_off_a_drover_it_could_not_end() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
            )],
            ..FakeHc::default()
        };
        hc.refuse_kill.set(true);

        let result = down(&hc, state.path(), Some("sp1"), true, 5);

        assert_matches!(error_of(&result), Some(Error::DownHeld { .. }));
        assert_eq!(
            *hc.labelled.borrow(),
            [
                ("t1".to_string(), DONE_LABEL.to_string(), "5".to_string()),
                ("t1".to_string(), DONE_LABEL.to_string(), String::new()),
            ]
        );
    }

    #[test]
    fn down_ends_no_drover_whose_label_hc_refuses() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();
        hc.refuse_label.set(true);

        let result = down(&hc, state.path(), Some("sp1"), true, 5);

        assert_matches!(error_of(&result), Some(Error::DownHeld { .. }));
        assert_eq!(*hc.killed.borrow(), ["t2"]);
    }

    #[test]
    fn down_ends_a_watcher_from_before_it_had_a_label_of_its_own() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = hc();
        hc.terminals[1] = terminal("t2", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "watch")]);

        down(&hc, state.path(), Some("sp1"), false, 5).unwrap();

        assert_eq!(*hc.killed.borrow(), ["t2"]);
    }

    #[test]
    fn down_says_so_when_the_space_has_no_watcher() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        // The space is known by its state, and has no live terminal.
        std::fs::create_dir_all(Space::new(state.path(), "sp3").unwrap().dir()).unwrap();

        let down = down(&hc, state.path(), Some("sp3"), true, 5).unwrap();

        assert!(hc.killed.borrow().is_empty());
        assert_eq!(down.to_text(), "space sp3 has no watcher");
    }

    #[test]
    fn down_leaves_a_terminal_that_has_finished_and_the_one_it_runs_in() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = hc();
        hc.terminals[1].state = Some("finished".to_string());
        hc.own_address = Some("t1".to_string());

        let down = down(&hc, state.path(), None, true, 5).unwrap();

        assert!(hc.killed.borrow().is_empty());
        assert_eq!(down.space, "sp1");
        assert_eq!((down.watchers.len(), down.drovers.len()), (0, 0));
    }

    #[test]
    fn down_records_that_the_engineer_ended_the_watcher() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        down(&hc, state.path(), Some("sp1"), false, 5).unwrap();

        let held = Space::new(state.path(), "sp1").unwrap().watcher_down();
        assert_eq!(std::fs::read_to_string(held).unwrap(), "5");
    }
}
