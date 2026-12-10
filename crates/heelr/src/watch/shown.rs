//! The space's live terminals as the progress report shows them, kept from the events the
//! watcher follows.

use std::collections::BTreeMap;

use crate::hc::{AgentState, Detail, Event, PROGRESS_LABEL, RUN_LABEL, Role};
use crate::report;

/// What the progress report shows of one live terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    role: Option<Role>,
    run: Option<String>,
    /// What its agent reports.
    status: Option<AgentState>,
    /// The `heelr.progress` label, which `heelr run status` sets on each report.
    progress: Option<String>,
}

impl Seen {
    fn of(detail: &Detail) -> Self {
        Self {
            status: detail.status.as_ref().map(|status| status.state.clone()),
            ..Self::labelled(&detail.labels)
        }
    }

    /// What the labels say, with no status.
    fn labelled(labels: &BTreeMap<String, String>) -> Self {
        Self {
            role: Role::of(labels),
            run: labels.get(RUN_LABEL).cloned(),
            status: None,
            progress: labels.get(PROGRESS_LABEL).cloned(),
        }
    }

    /// Whether the page has a line for this terminal: a worker's run, or the drover.
    fn on_page(&self) -> bool {
        self.run.is_some() || self.role == Some(Role::Drover)
    }
}

/// The space's live terminals as the progress report shows them, kept from the events
/// the watcher follows, so a render asks `hc` nothing. It also decides which events
/// change the page. `hc` sends many that don't: a status with the same word and a new
/// message, labels the Herdr app sets, and everything about a shell or the watcher's own
/// terminal.
#[derive(Debug, Default)]
pub(super) struct Shown {
    terminals: BTreeMap<String, Seen>,
}

impl Shown {
    /// Takes one event, and returns whether the page is now out of date. That's so when a
    /// terminal on the page arrives or goes, its status word changes, or its worker
    /// reports progress.
    pub(super) fn changed(&mut self, event: &Event) -> bool {
        match event {
            Event::Snapshot(terminals) => {
                // A snapshot lists a finished terminal for a day, and the page doesn't.
                self.terminals = terminals
                    .iter()
                    .filter(|detail| !detail.is_finished())
                    .map(|detail| (detail.address.clone(), Seen::of(detail)))
                    .collect();
                true
            }
            Event::Created(detail) => {
                if detail.is_finished() {
                    return false;
                }
                let seen = Seen::of(detail);
                let on_page = seen.on_page();
                self.terminals.insert(detail.address.clone(), seen);
                on_page
            }
            Event::Finished { address, .. }
            | Event::Removed { address }
            | Event::Left { address } => self
                .terminals
                .remove(address)
                .is_some_and(|seen| seen.on_page()),
            Event::Status { address, status } => {
                let Some(seen) = self.terminals.get_mut(address) else {
                    return false;
                };
                let state = status.as_ref().map(|status| &status.state);
                if seen.status.as_ref() == state {
                    return false;
                }
                seen.status = state.cloned();
                seen.on_page()
            }
            Event::Labels { address, labels } => {
                let Some(seen) = self.terminals.get_mut(address) else {
                    return false;
                };
                let now = Seen {
                    status: seen.status.clone(),
                    ..Seen::labelled(labels)
                };
                let changed = *seen != now && (seen.on_page() || now.on_page());
                *seen = now;
                changed
            }
            Event::Heartbeat | Event::Other | Event::Unreadable | Event::Silent => false,
        }
    }

    /// Whether the space has no live terminal but `own`, the watcher's. The app labels a
    /// watcher it gives a tab with the space, so the watcher can be among them.
    pub(super) fn is_empty_but(&self, own: Option<&str>) -> bool {
        self.terminals
            .keys()
            .all(|address| Some(address.as_str()) == own)
    }

    /// The runs that have a live terminal.
    pub(super) fn runs(&self) -> Vec<String> {
        self.terminals
            .values()
            .filter_map(|seen| seen.run.clone())
            .collect()
    }

    /// The terminals the page has a line for.
    pub(super) fn live(&self) -> Vec<report::Live> {
        self.terminals
            .values()
            .filter(|seen| seen.on_page())
            .map(|seen| report::Live {
                role: seen.role.clone(),
                run: seen.run.clone(),
                status: seen.status.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::status;
    use crate::watch::fixture::*;

    #[test]
    fn shown_changes_when_a_terminal_on_the_page_leaves_the_space() {
        let mut shown = shown_a_working_worker();
        let left = Event::Left {
            address: "t2".to_string(),
        };

        let changes = [shown.changed(&left), shown.changed(&left)];

        assert_eq!(changes, [true, false]);
        assert_eq!(shown.live(), []);
    }

    fn ended(address: &str) -> Event {
        Event::Finished {
            address: address.to_string(),
            exit_code: Some(0),
            reason: None,
        }
    }

    fn live(role: Option<&str>, run: Option<&str>, status: Option<&str>) -> report::Live {
        report::Live {
            role: role.map(Role::from),
            run: run.map(str::to_string),
            status: status.map(AgentState::from),
        }
    }

    /// What the report shows once a snapshot held a working worker in `t2`.
    fn shown_a_working_worker() -> Shown {
        let mut shown = Shown::default();
        shown.changed(&Event::Snapshot(vec![worker(
            "t2",
            "fix-anchors",
            Some("working"),
            0,
        )]));
        shown
    }

    #[test]
    fn shown_changes_when_a_terminal_on_the_page_arrives_or_goes() {
        let mut shown = Shown::default();

        let changes = [
            shown.changed(&Event::Snapshot(vec![drover("t1")])),
            shown.changed(&Event::Created(worker("t2", "fix-anchors", None, 0))),
            shown.changed(&ended("t2")),
            shown.changed(&removed("t2")),
            shown.changed(&removed("t1")),
        ];

        assert_eq!(
            changes,
            [true, true, true, false, true],
            "a terminal that finished is already off the page when it's removed"
        );
    }

    #[test]
    fn shown_does_not_change_for_a_terminal_the_page_has_no_line_for() {
        let mut shown = shown_a_working_worker();

        let changes = [
            shown.changed(&Event::Created(shell("t7"))),
            shown.changed(&status("t7", "blocked")),
            shown.changed(&Event::Labels {
                address: "t7".to_string(),
                labels: BTreeMap::from([("heelr.progress".to_string(), "7".to_string())]),
            }),
            shown.changed(&ended("t7")),
            shown.changed(&status("t99", "working")),
            shown.changed(&removed("t99")),
        ];

        assert_eq!(changes, [false; 6]);
    }

    #[test]
    fn shown_changes_when_labels_put_a_terminal_on_the_page_or_take_it_off() {
        let mut shown = shown_a_working_worker();
        shown.changed(&Event::Created(shell("t7")));

        let changes = [
            shown.changed(&relabelled("t7", "add-tests", &[])),
            shown.changed(&relabelled("t7", "add-tests", &[])),
            shown.changed(&Event::Labels {
                address: "t7".to_string(),
                labels: BTreeMap::new(),
            }),
        ];

        assert_eq!(changes, [true, false, true]);
    }

    #[test]
    fn shown_changes_only_when_the_status_word_does() {
        let mut shown = shown_a_working_worker();

        let changes = [
            shown.changed(&status_with_message("t2", "working", "Reading")),
            shown.changed(&status_with_message("t2", "working", "Editing")),
            shown.changed(&status("t2", "blocked")),
            shown.changed(&status("t2", "blocked")),
            shown.changed(&Event::Status {
                address: "t2".to_string(),
                status: None,
            }),
        ];

        assert_eq!(changes, [false, false, true, false, true]);
    }

    #[test]
    fn shown_changes_only_when_the_progress_label_does() {
        let mut shown = shown_a_working_worker();

        let changes = [
            shown.changed(&relabelled("t2", "fix-anchors", &[("where", "Heelr")])),
            shown.changed(&relabelled("t2", "fix-anchors", &[("heelr.progress", "7")])),
            shown.changed(&relabelled(
                "t2",
                "fix-anchors",
                &[("heelr.progress", "7"), ("herdr.seen", "3")],
            )),
            shown.changed(&relabelled("t2", "fix-anchors", &[("heelr.progress", "9")])),
        ];

        assert_eq!(changes, [false, true, false, true]);
    }

    #[test]
    fn shown_keeps_each_terminals_status_and_progress_apart() {
        let mut shown = Shown::default();
        shown.changed(&Event::Snapshot(vec![
            worker("t2", "fix-anchors", Some("working"), 0),
            worker("t3", "add-tests", Some("blocked"), 0),
        ]));

        let changes = [
            shown.changed(&status("t3", "working")),
            shown.changed(&status("t2", "working")),
            shown.changed(&relabelled("t2", "fix-anchors", &[("heelr.progress", "7")])),
            shown.changed(&relabelled("t3", "add-tests", &[("heelr.progress", "7")])),
        ];

        assert_eq!(changes, [true, false, true, true]);
    }

    #[test]
    fn shown_reads_the_status_and_progress_a_snapshot_already_holds() {
        let mut labelled = worker("t2", "fix-anchors", Some("working"), 0);
        labelled
            .labels
            .insert("heelr.progress".to_string(), "7".to_string());
        let mut shown = Shown::default();
        shown.changed(&Event::Snapshot(vec![labelled]));

        let changes = [
            shown.changed(&status("t2", "working")),
            shown.changed(&relabelled("t2", "fix-anchors", &[("heelr.progress", "7")])),
        ];

        assert_eq!(changes, [false, false]);
    }

    #[test]
    fn shown_does_not_change_for_what_heelr_passes_over() {
        let mut shown = shown_a_working_worker();

        let changes = [
            shown.changed(&Event::Heartbeat),
            shown.changed(&Event::Other),
            shown.changed(&Event::Unreadable),
        ];

        assert_eq!(changes, [false, false, false]);
    }

    #[test]
    fn shown_gives_the_page_its_live_terminals_with_their_latest_status() {
        let mut shown = Shown::default();
        let mut gone = worker("t4", "old-run", None, 1);
        gone.state = Some("finished".to_string());
        shown.changed(&Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
            shell("t7"),
            gone,
        ]));
        shown.changed(&status("t2", "blocked"));
        shown.changed(&Event::Created(worker("t3", "add-tests", None, 0)));

        let live_now = shown.live();
        shown.changed(&ended("t2"));
        let after_one_ended = shown.live();

        assert_eq!(
            live_now,
            [
                live(Some(Role::Drover.as_str()), None, Some("idle")),
                live(Some("worker"), Some("fix-anchors"), Some("blocked")),
                live(Some("worker"), Some("add-tests"), None),
            ]
        );
        assert_eq!(
            after_one_ended,
            [
                live(Some(Role::Drover.as_str()), None, Some("idle")),
                live(Some("worker"), Some("add-tests"), None),
            ]
        );
    }
}
