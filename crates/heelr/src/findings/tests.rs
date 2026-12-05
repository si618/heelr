//! The tests of a review's findings, sorted by the command they cover. What's here covers
//! the readers, `heelr review done`, and how a finding is printed.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::git::fixture::repository;
use crate::hc::ROLE_LABEL;

mod record;
mod threads;
mod votes;

/// A space, and a repository whose review has one round that holds `work.txt` with
/// three lines.
fn reviewed() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(
        repo.path().join("work.txt"),
        "alpha\n  beta  gamma\ndelta\n",
    )
    .unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    (state, repo, space)
}

fn report(line: u32) -> Report {
    Report {
        reader: Reader::Reviewer,
        file: "work.txt".to_string(),
        line,
        end_line: None,
        severity: Severity::Should,
        summary: "beta is never read".to_string(),
        failure_scenario: "a caller that passes beta gets gamma".to_string(),
        evidence: Some("read every caller".to_string()),
        instances: vec!["kept.txt:1".to_string()],
    }
}

fn a_vote(real: bool, pre_existing: bool) -> Vote {
    Vote {
        finding: "F1".to_string(),
        at: 0,
        real,
        reason: "read it".to_string(),
        pre_existing,
    }
}

/// An `hc` whose own terminal has the role `role` and reads round 1 of the review `work`.
fn in_terminal_of(role: &str) -> crate::hc::fake::FakeHc {
    use crate::hc::ROLE_LABEL;
    use crate::hc::fake::{FakeHc, terminal};
    let labels = [
        (ROLE_LABEL, role),
        (REVIEW_LABEL, "work"),
        (ROUND_LABEL, "1"),
    ];
    FakeHc {
        own_address: Some("t5".to_string()),
        terminals: vec![terminal("t5", &labels)],
        ..FakeHc::default()
    }
}

#[test]
fn own_reads_which_reader_a_terminal_is_from_its_role() {
    let readers = ["security", "adversary", "reviewer", "worker"]
        .map(|role| Assigned::own(&in_terminal_of(role)).unwrap().reader);

    assert_eq!(
        readers,
        [
            Reader::Security,
            Reader::Adversary,
            Reader::Reviewer,
            Reader::Reviewer
        ]
    );
}

#[test]
fn reader_names_its_role_its_brief_and_itself() {
    let security = Reader::Security;

    assert_eq!(security.role().as_str(), "security");
    assert_eq!(Reader::Reviewer.role().as_str(), "reviewer");
    assert_eq!(Reader::Adversary.role().as_str(), "adversary");
    let labelled = |role: &str| BTreeMap::from([(ROLE_LABEL.to_string(), role.to_string())]);
    assert_eq!(Reader::of(&labelled("adversary")), Some(Reader::Adversary));
    assert_eq!(Reader::of(&labelled("security")), Some(security));
    assert_eq!(Reader::of(&labelled("reviewer")), Some(Reader::Reviewer));
    assert_eq!(Reader::of(&labelled("verifier")), None);
    assert_eq!(Reader::of(&BTreeMap::new()), None);
    assert_eq!(
        (security.name(), security.title().as_str()),
        ("security", "security reviewer")
    );
    assert_eq!(Reader::Reviewer.title(), "reviewer");
}

#[test]
fn reader_a_playbook_named_is_a_reviewer_with_a_label_that_names_it() {
    let ponytail = Reader::named("ponytail").unwrap();
    let mut labels = BTreeMap::from([(ROLE_LABEL.to_string(), "reviewer".to_string())]);
    labels.insert(REVIEWER_LABEL.to_string(), "ponytail".to_string());

    assert_eq!(ponytail, Reader::Named("ponytail"));
    assert_eq!(ponytail.role().as_str(), "reviewer");
    assert_eq!(
        (ponytail.name(), ponytail.title().as_str()),
        ("ponytail", "`ponytail` reviewer")
    );
    assert_eq!(Reader::of(&labels), Some(ponytail));
    assert!(ponytail.is(&labels));
    assert!(!Reader::Reviewer.is(&labels));
}

#[test]
fn reader_named_reads_rules_as_the_reviewer_and_refuses_what_is_no_name() {
    let known = ["rules", "reviewer", "security", "adversary"].map(Reader::named);
    let refused = ["Bad Name", "../x", ""].map(|name| Reader::named(name).is_err());
    let kept = ["verifier", "fixes"].map(|name| Reader::named(name).unwrap_err());

    assert_eq!(
        known,
        [
            Ok(Reader::Reviewer),
            Ok(Reader::Reviewer),
            Ok(Reader::Security),
            Ok(Reader::Adversary)
        ]
    );
    assert_eq!(refused, [true; 3]);
    assert_eq!(
        kept[1],
        "`fixes` can't name a reviewer: a round keeps a file of its own under that name"
    );
    assert!(kept[0].starts_with("`verifier` can't name a reviewer"));
}

#[test]
fn reader_is_written_and_read_as_its_name() {
    let readers = [Reader::Reviewer, Reader::Security, Reader::Named("spec")];

    let json = serde_json::to_string(&readers).unwrap();
    let read: Vec<Reader> = serde_json::from_str(&json).unwrap();
    let rules: Reader = serde_json::from_str(r#""rules""#).unwrap();

    assert_eq!(json, r#"["reviewer","security","spec"]"#);
    assert_eq!(read, readers);
    assert_eq!(rules, Reader::Reviewer);
    assert!(serde_json::from_str::<Reader>(r#""Bad Name""#).is_err());
}

#[test]
fn tree_path_drops_dots_and_empty_parts_and_splits_on_either_slash() {
    let paths = ["./a//b/./c.rs", "a\\b\\c.rs", "a/b/c.rs"];

    let named: Vec<String> = paths.iter().map(|path| tree_path(path)).collect();

    assert_eq!(named, ["a/b/c.rs"; 3]);
}

#[test]
fn finished_says_which_schema_its_json_follows() {
    let (_state, repo, space) = reviewed();
    let finished = done(&space, repo.path(), None, Reader::Reviewer, None, 5).unwrap();

    let json = serde_json::to_value(&finished).unwrap();

    assert_eq!(json["schema"], review::SCHEMA);
    assert_eq!(json["round"], 1);
    assert_eq!(json["reader"], "reviewer");
}

#[test]
fn done_records_the_reader_and_why_it_could_not_read() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;

    let clean = done(&space, repo.path(), None, Reader::Reviewer, None, 5)
        .unwrap()
        .done;
    let failed = done(
        &space,
        repo.path(),
        None,
        Reader::Security,
        Some("no diff"),
        6,
    )
    .unwrap()
    .done;

    assert_eq!(clean.not_reviewed, None);
    assert_eq!(failed.not_reviewed.as_deref(), Some("no diff"));
    assert_eq!(failed.round, 1);
    let (_, finished) = threads(&space, &worktree, 1).unwrap();
    assert_eq!(finished, [clean, failed]);
}

#[test]
fn to_line_says_the_id_the_severity_the_verdict_the_place_and_the_summary() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();

    let (threads, _) = threads(&space, &worktree, 1).unwrap();

    assert_eq!(
        threads[0].to_line(),
        "F1 should (not verified) work.txt:2 beta is never read"
    );
}

#[test]
fn severity_and_reader_read_their_names_and_refuse_others() {
    let severities: Vec<Severity> = Severity::NAMES
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();
    let readers: Vec<Reader> = Reader::NAMES
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();

    assert_eq!(
        severities,
        [
            Severity::Must,
            Severity::Should,
            Severity::Consider,
            Severity::Note
        ]
    );
    assert_eq!(
        readers,
        [Reader::Reviewer, Reader::Security, Reader::Adversary]
    );
    assert!("blocker".parse::<Severity>().is_err());
    assert_eq!("worker".parse::<Reader>(), Ok(Reader::Named("worker")));
    assert!("Not a name".parse::<Reader>().is_err());
    assert!(Severity::Must > Severity::Should && Severity::Consider > Severity::Note);
}
