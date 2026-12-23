//! How long herdr-core holds a send while the engineer has an unfinished draft.

use super::*;

/// The `draft-wait` check on a settings file that holds `text`, with the file's path.
fn check_of(text: &str) -> (Check, String) {
    let folder = tempfile::tempdir().unwrap();
    let config = folder.path().join("config.toml");
    std::fs::write(&config, text).unwrap();
    let mut report = with_draft_wait(report(&healthy()), Some(&config));
    assert!(report.ok, "the check never fails the report");
    (report.checks.pop().unwrap(), config.display().to_string())
}

#[test]
fn with_draft_wait_passes_half_an_hour() {
    let (check, _) = check_of("draft_wait = 1800");

    assert_eq!(check.id, "draft-wait");
    assert_eq!(check.outcome, Outcome::Ok);
    assert_eq!(
        check.summary,
        "hc waits up to 30 minutes for your unfinished draft before it sends"
    );
    assert_eq!(check.fix, None);
}

#[test]
fn with_draft_wait_gives_a_longer_wait_in_the_largest_whole_unit() {
    let waits = ["3600", "7200", "5400", "1801.5"].map(|seconds| {
        let (check, _) = check_of(&format!("draft_wait = {seconds}"));
        let wait = check.summary.strip_prefix("hc waits up to ").unwrap();
        wait.split(" for ").next().unwrap().to_string()
    });

    assert_eq!(waits, ["1 hour", "2 hours", "90 minutes", "1801 seconds"]);
}

#[test]
fn with_draft_wait_warns_of_a_shorter_wait_and_names_the_file() {
    let (check, file) = check_of("draft_wait = 1799.5");

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        "hc holds a send for 1799.5 seconds while you have an unfinished draft, so news for the drover can land in a draft you leave for longer, and submit it"
    );
    assert_eq!(check.fix, Some(format!("set draft_wait = 1800 in {file}")));
}

#[test]
fn with_draft_wait_warns_of_the_cores_default() {
    let (check, _) = check_of("notes = false");

    assert_eq!(check.outcome, Outcome::Warn);
    assert!(
        check.summary.starts_with("hc holds a send for 60 seconds"),
        "{}",
        check.summary
    );
}

#[test]
fn with_draft_wait_warns_of_a_file_the_core_cannot_read() {
    let (check, file) = check_of("draft_wait = \"long\"");

    assert_eq!(check.outcome, Outcome::Warn);
    assert!(
        check.summary.starts_with(&format!(
            "herdr-core can't read {file}, so it holds a send for 60 seconds"
        )),
        "{}",
        check.summary
    );
    assert_eq!(
        check.fix,
        Some(format!("correct {file}, and set draft_wait = 1800 there"))
    );
}

#[test]
fn with_draft_wait_warns_when_there_is_no_settings_folder() {
    let check = with_draft_wait(report(&healthy()), None)
        .checks
        .pop()
        .unwrap();

    assert_eq!(check.id, "draft-wait");
    assert_eq!(check.outcome, Outcome::Warn);
}
