//! `heelr run status`: the progress a worker reports.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn report_progress_appends_to_the_log_of_the_workers_space() {
    let folder = tempfile::tempdir().unwrap();

    let progress =
        report_progress(&worker(), folder.path(), "Moved two anchors", Some(40), 7).unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let records = space.progress().read::<Progress>().unwrap().records;

    let expected = Progress {
        run: "fix-anchors".to_string(),
        at: 7,
        text: "Moved two anchors".to_string(),
        done: Some(40),
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    };
    assert_eq!(progress, expected);
    assert_eq!(records, [expected]);
}

#[test]
fn report_progress_labels_its_terminal_with_the_time_of_the_report() {
    let folder = tempfile::tempdir().unwrap();
    let hc = worker();
    let address = hc.own_address.clone().unwrap();

    report_progress(&hc, folder.path(), "Moved two anchors", Some(40), 7).unwrap();

    assert_eq!(
        *hc.labelled.borrow(),
        [(address, "heelr.progress".to_string(), "7".to_string())]
    );
}

#[test]
fn report_progress_keeps_the_record_when_the_label_cannot_be_set() {
    let folder = tempfile::tempdir().unwrap();
    let hc = worker();
    hc.refuse_label.set(true);

    let result = report_progress(&hc, folder.path(), "Moved two anchors", None, 7);

    let space = Space::new(folder.path(), "sp1").unwrap();
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        space.progress().read::<Progress>().unwrap().records.len(),
        1
    );
}

#[test]
fn report_progress_sets_no_label_when_it_refuses_the_report() {
    let folder = tempfile::tempdir().unwrap();
    let hc = drover();

    let _ = report_progress(&hc, folder.path(), "Working", None, 1);

    assert!(hc.labelled.borrow().is_empty());
}

#[test]
fn report_progress_refuses_a_terminal_without_a_run() {
    let folder = tempfile::tempdir().unwrap();

    let result = report_progress(&drover(), folder.path(), "Working", None, 1);

    assert_matches!(error_of(&result), Some(Error::NoRun));
}

#[test]
fn report_progress_refuses_outside_a_terminal() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        own_address: None,
        ..worker()
    };

    let result = report_progress(&hc, folder.path(), "Working", None, 1);

    assert_matches!(error_of(&result), Some(Error::NoRun));
}
