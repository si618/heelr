//! The tests of a review's findings, sorted by the command they cover. What's here covers
//! the reviewers, `heelr review done`, and how a finding is printed.

use std::fs;

use tempfile::TempDir;

use super::fixture::vote;
use super::*;
use crate::git::fixture::repository;
use crate::hc::ROLE_LABEL;
use crate::reviewer::fixture::reviewed_after_a_merge;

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
        reviewer: Reviewer::Standards,
        file: "work.txt".to_string(),
        line,
        end_line: None,
        severity: Severity::Should,
        summary: "beta is never read".to_string(),
        failure_scenario: "a caller that passes beta gets gamma".to_string(),
        evidence: Some("read every caller".to_string()),
        instances: vec!["kept.txt:1".to_string()],
        not_same: Vec::new(),
    }
}

fn a_vote(real: bool, pre_existing: bool) -> Vote {
    Vote {
        finding: "F1".to_string(),
        at: 0,
        real,
        reason: "read it".to_string(),
        pre_existing,
        same_as: None,
    }
}

/// Votes on `id`, and says it's the same defect as `other`.
fn vote_same(space: &Space, repo: &TempDir, id: &str, other: &str, real: bool) {
    let vote = Vote {
        finding: id.to_string(),
        same_as: Some(other.to_string()),
        ..a_vote(real, false)
    };
    cast(space, repo.path(), vote).unwrap();
}

/// The labels of a terminal with the role `role`, and with `heelr.reviewer=<reviewer>`
/// when there's one.
fn labelled(role: &str, reviewer: Option<&str>) -> BTreeMap<String, String> {
    [(ROLE_LABEL, Some(role)), (REVIEWER_LABEL, reviewer)]
        .into_iter()
        .filter_map(|(key, value)| Some((key.to_string(), value?.to_string())))
        .collect()
}

#[test]
fn own_reads_which_reviewer_a_terminal_is_from_its_label() {
    use crate::hc::fake::{FakeHc, terminal};
    let own = |role: &str, reviewer: &str| {
        let labels = [
            (ROLE_LABEL, role),
            (REVIEWER_LABEL, reviewer),
            (REVIEW_LABEL, "work"),
            (ROUND_LABEL, "1"),
        ];
        let hc = FakeHc {
            own_address: Some("t5".to_string()),
            terminals: vec![terminal("t5", &labels)],
            ..FakeHc::default()
        };
        Assigned::own(&hc).unwrap().reviewer
    };

    let reviewers =
        ["security", "adversary", "standards", "lean"].map(|name| own("reviewer", name));
    let worker = own("worker", "security");

    assert_eq!(
        reviewers,
        [
            Reviewer::Security,
            Reviewer::Adversary,
            Reviewer::Standards,
            Reviewer::Named("lean")
        ]
    );
    assert_eq!(worker, Reviewer::Standards);
}

#[test]
fn reviewer_of_reads_the_label_only_of_a_terminal_with_the_role_reviewer() {
    let read = [
        ("reviewer", Some("security")),
        ("reviewer", Some("ponytail")),
        ("reviewer", None),
        ("reviewer", Some("Bad Name")),
        ("verifier", Some("security")),
    ]
    .map(|(role, reviewer)| Reviewer::of(&labelled(role, reviewer)));

    assert_eq!(
        read,
        [
            Some(Reviewer::Security),
            Some(Reviewer::Named("ponytail")),
            Some(Reviewer::Standards),
            Some(Reviewer::Standards),
            None
        ]
    );
    assert_eq!(Reviewer::of(&BTreeMap::new()), None);
}

#[test]
fn reviewer_of_takes_the_flag_then_the_terminal_then_the_reviewer() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    let assigned = Assigned {
        review: "work".to_string(),
        round: 1,
        reviewer: Reviewer::Security,
    };

    let reviewers = [
        reviewer_of(&space, root.path(), Some("adversary"), Some(&assigned)).unwrap(),
        reviewer_of(&space, root.path(), Some("standards"), Some(&assigned)).unwrap(),
        reviewer_of(&space, root.path(), None, Some(&assigned)).unwrap(),
        reviewer_of(&space, root.path(), None, None).unwrap(),
    ];

    assert_eq!(
        reviewers,
        [
            Reviewer::Adversary,
            Reviewer::Standards,
            Reviewer::Security,
            Reviewer::Standards
        ]
    );
}

#[test]
fn reviewer_of_refuses_standards_in_a_plain_terminal_when_the_reviews_have_none() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    crate::state::write_whole(&space.playbook(), "---\nreviewers: spec\n---\n").unwrap();

    let error = reviewer_of(&space, root.path(), None, None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "`standards` isn't a reviewer of this space's reviews: they have `spec`"
    );
}

#[test]
fn reviewer_of_refuses_a_name_the_spaces_reviews_do_not_have() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();

    let error = reviewer_of(&space, root.path(), Some("performance"), None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "`performance` isn't a reviewer of this space's reviews: they have `security`, `adversary`, `standards`"
    );
}

#[test]
fn reviewer_is_so_only_for_the_one_its_label_names() {
    let labels = labelled("reviewer", Some("ponytail"));

    assert!(Reviewer::Named("ponytail").is(&labels));
    assert!(!Reviewer::Standards.is(&labels));
}

#[test]
fn reviewer_gives_its_name_and_what_a_person_calls_it() {
    let reviewers = ["security", "adversary", "standards", "ponytail"]
        .map(|name| Reviewer::named(name).unwrap())
        .map(|reviewer| (reviewer.name(), reviewer.title()));

    let expected = [
        ("security", "security reviewer"),
        ("adversary", "adversarial reviewer"),
        ("standards", "standards reviewer"),
        ("ponytail", "`ponytail` reviewer"),
    ]
    .map(|(name, title)| (name, title.to_string()));
    assert_eq!(reviewers, expected);
}

#[test]
fn reviewer_named_reads_rules_as_the_reviewer_and_refuses_what_is_no_name() {
    let known = ["standards", "reviewer", "security", "adversary"].map(Reviewer::named);
    let refused = ["Bad Name", "../x", ""].map(|name| Reviewer::named(name).is_err());
    let kept = ["verifier", "fixes"].map(|name| Reviewer::named(name).unwrap_err());

    assert_eq!(
        known,
        [
            Ok(Reviewer::Standards),
            Ok(Reviewer::Standards),
            Ok(Reviewer::Security),
            Ok(Reviewer::Adversary)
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
fn reviewer_is_written_and_read_as_its_name() {
    let reviewers = [
        Reviewer::Standards,
        Reviewer::Security,
        Reviewer::Named("spec"),
    ];

    let json = serde_json::to_string(&reviewers).unwrap();
    let read: Vec<Reviewer> = serde_json::from_str(&json).unwrap();
    // The name it was written under while it was the only reviewer.
    let rules: Reviewer = serde_json::from_str(r#""reviewer""#).unwrap();

    assert_eq!(json, r#"["standards","security","spec"]"#);
    assert_eq!(read, reviewers);
    assert_eq!(rules, Reviewer::Standards);
    // And the name it had after that.
    assert_eq!(
        serde_json::from_str::<Reviewer>(r#""rules""#).unwrap(),
        Reviewer::Standards
    );
    assert!(serde_json::from_str::<Reviewer>(r#""Bad Name""#).is_err());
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
    let finished = done(&space, repo.path(), None, Reviewer::Standards, None, 5).unwrap();

    let json = serde_json::to_value(&finished).unwrap();

    assert_eq!(json["schema"], review::SCHEMA);
    assert_eq!(json["round"], 1);
    assert_eq!(json["reviewer"], "standards");
}

#[test]
fn done_records_the_reviewer_and_why_it_could_not_read() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;

    let clean = done(&space, repo.path(), None, Reviewer::Standards, None, 5)
        .unwrap()
        .done;
    let failed = done(
        &space,
        repo.path(),
        None,
        Reviewer::Security,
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
fn severity_and_reviewer_read_their_names_and_refuse_others() {
    let severities: Vec<Severity> = Severity::NAMES
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();
    let reviewers: Vec<Reviewer> = Reviewer::NAMES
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
        reviewers,
        [Reviewer::Standards, Reviewer::Security, Reviewer::Adversary]
    );
    assert!("blocker".parse::<Severity>().is_err());
    assert_eq!("worker".parse::<Reviewer>(), Ok(Reviewer::Named("worker")));
    assert!("Not a name".parse::<Reviewer>().is_err());
    assert!(Severity::Must > Severity::Should && Severity::Consider > Severity::Note);
}

#[test]
fn done_and_a_finding_read_the_reviewer_under_the_name_the_field_had() {
    let done: Done = serde_json::from_str(r#"{"round":1,"at":5,"reader":"reviewer"}"#).unwrap();
    let written = serde_json::to_value(&done).unwrap();

    assert_eq!(done.reviewer, Reviewer::Standards);
    assert_eq!(written["reviewer"], "standards");
    assert_eq!(written.get("reader"), None);
}

#[test]
fn read_by_gives_each_reviewer_that_finished_once_in_the_order_the_round_started_them() {
    let done = |reviewer, not_reviewed: Option<&str>| Done {
        round: 1,
        at: 1,
        reviewer,
        not_reviewed: not_reviewed.map(str::to_string),
    };
    let said = [
        done(Reviewer::Standards, None),
        done(Reviewer::Named("spec"), Some("no diff")),
        done(Reviewer::Adversary, None),
        done(Reviewer::Standards, None),
        done(Reviewer::Security, None),
    ];
    let started = [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards];

    let read = read_by(&said, &started);

    assert_eq!(read, started);
    assert_eq!(named(&read), "`security`, `adversary`, and `standards`");
    assert_eq!(named(&read[..2]), "`security` and `adversary`");
    assert_eq!(named(&read[..1]), "`security`");
    assert_eq!(named(&[]), "");
    // One the round's list leaves out comes after the ones it names.
    assert_eq!(
        read_by(&said, &[Reviewer::Adversary]),
        [Reviewer::Adversary, Reviewer::Standards, Reviewer::Security]
    );
}
