//! Whether the drover's agent can load the skills the space's playbook names.

use std::path::PathBuf;

use super::*;
use crate::skills::{Skills, Unavailable, Why};

fn checked(unavailable: Vec<Unavailable>) -> Skills {
    Skills::Checked {
        named: vec!["tdd".to_string(), "to-spec".to_string()],
        unavailable,
    }
}

#[test]
fn with_skills_adds_nothing_for_a_space_whose_playbook_names_none() {
    let before = report(&healthy());

    let after = with_skills(report(&healthy()), None, None);

    assert_eq!(after, before);
}

#[test]
fn with_skills_passes_when_the_agent_can_load_every_skill() {
    let mut report = with_skills(report(&healthy()), Some(&checked(Vec::new())), None);
    let check = report.checks.pop().unwrap();

    assert_eq!(check.id, "skills");
    assert_eq!(check.outcome, Outcome::Ok);
    assert_eq!(check.fix, None);
}

#[test]
fn with_skills_warns_of_a_skill_that_is_not_installed_and_names_the_fix() {
    let config = PathBuf::from("home").join(".claude");
    let skills = checked(vec![Unavailable {
        skill: "tdd".to_string(),
        why: Why::NotInstalled,
    }]);

    let mut report = with_skills(report(&healthy()), Some(&skills), Some(&config));
    let check = report.checks.pop().unwrap();

    assert!(report.ok, "a warning doesn't fail the report");
    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(check.summary, skills.summary());
    assert_eq!(check.fix, skills.fix(Some(&config)));
    assert_ne!(check.fix, None);
}

#[test]
fn with_skills_says_the_check_was_skipped_for_another_agent() {
    let skills = Skills::Skipped {
        reason: "the drover runs `pi`, and Heelr checks skills for Claude Code alone".to_string(),
    };

    let mut report = with_skills(report(&healthy()), Some(&skills), None);
    let check = report.checks.pop().unwrap();

    assert_eq!(check.outcome, Outcome::Skipped);
    assert_eq!(
        check.summary,
        "the playbook's skills weren't checked: the drover runs `pi`, and Heelr checks skills for Claude Code alone"
    );
    assert_eq!(check.fix, None);
}
