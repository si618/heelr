//! The `draft-wait` check: how long herdr-core holds a send while the engineer has an
//! unfinished draft in a terminal.

use std::path::Path;
use std::time::Duration;

use super::{Check, Outcome, Report};
use crate::hc::{DRAFT_WAIT_ADVISED, DRAFT_WAIT_DEFAULT, draft_wait};

/// `report` with the `draft-wait` check: herdr-core's `draft_wait`, from its settings file
/// `config`, is long enough to keep Heelr's lines out of what the engineer is typing. A
/// short one is a warning, because Heelr works and only a draft left alone is at risk.
pub fn with_draft_wait(mut report: Report, config: Option<&Path>) -> Report {
    report.push(check_draft_wait(config));
    report
}

fn check_draft_wait(config: Option<&Path>) -> Check {
    let id = "draft-wait";
    let advised = DRAFT_WAIT_ADVISED.as_secs();
    let Some(config) = config else {
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: "herdr-core's settings file isn't known, so its draft_wait wasn't read"
                .to_string(),
            fix: Some("set HOME (APPDATA on Windows)".to_string()),
        };
    };
    let file = config.display();
    match draft_wait(config) {
        Ok(wait) if wait >= DRAFT_WAIT_ADVISED => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!(
                "hc waits up to {} for your unfinished draft before it sends",
                spoken(wait)
            ),
            fix: None,
        },
        Ok(wait) => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "hc holds a send for {} seconds while you have an unfinished draft, so news for the drover can land in a draft you leave for longer, and submit it",
                wait.as_secs_f64()
            ),
            fix: Some(format!("set draft_wait = {advised} in {file}")),
        },
        Err(error) => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "herdr-core can't read {file}, so it holds a send for {} seconds while you have an unfinished draft: {error:#}",
                DRAFT_WAIT_DEFAULT.as_secs()
            ),
            fix: Some(format!(
                "correct {file}, and set draft_wait = {advised} there"
            )),
        },
    }
}

/// `wait` in the largest unit that holds it whole, down to seconds: `30 minutes`, `1 hour`.
fn spoken(wait: Duration) -> String {
    let seconds = wait.as_secs();
    let (count, unit) = if seconds.is_multiple_of(3600) {
        (seconds / 3600, "hour")
    } else if seconds.is_multiple_of(60) {
        (seconds / 60, "minute")
    } else {
        (seconds, "second")
    };
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}
