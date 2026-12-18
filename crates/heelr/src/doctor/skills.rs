//! The `skills` check: whether the agent the space's drover runs can load the skills its
//! playbook names.

use std::path::Path;

use super::{Check, Outcome, Report};
use crate::skills::Skills;

/// `report` with the `skills` check, from what [`crate::skills::of_space`] found. `None`
/// adds nothing: the space has no playbook, or it names no skill. A skill the agent can't
/// load is a warning, because the drover then works from the playbook's summary. `config`
/// is Claude Code's config folder, which the fix names.
pub fn with_skills(mut report: Report, skills: Option<&Skills>, config: Option<&Path>) -> Report {
    if let Some(skills) = skills {
        report.push(Check {
            id: "skills",
            outcome: match skills {
                Skills::Skipped { .. } => Outcome::Skipped,
                _ if skills.warns() => Outcome::Warn,
                _ => Outcome::Ok,
            },
            summary: skills.summary(),
            fix: skills.fix(config),
        });
    }
    report
}
