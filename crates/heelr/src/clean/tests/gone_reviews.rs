//! The reviews whose worktree is gone, with their refs and sessions.

use super::*;

#[test]
fn clean_removes_the_review_of_a_worktree_that_is_gone_with_its_rounds_refs() {
    let (state, space) = space();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    let round = reviewed(&space, repository.path(), &gone, "gone", &head);
    let here = reviewed(&space, repository.path(), repository.path(), "here", &head);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let kept_files = names(&space.reviews()).unwrap();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(listed.reviews, ["gone"]);
    assert_eq!(listed.refs, 1);
    assert_eq!(kept_files.len(), 10, "{kept_files:?}");
    assert_eq!(cleaned.reviews, ["gone"]);
    assert_eq!(cleaned.refs, 1);
    assert_eq!(
        names(&space.reviews()).unwrap(),
        [
            "here.ask-C1.md",
            "here.jsonl",
            "here.round-1.standards.md",
            "here.submission-S1.md",
            "here.threads.jsonl",
        ]
    );
    assert_eq!(
        git::commit(repository.path(), &round.reference).unwrap(),
        None
    );
    assert_eq!(
        git::commit(repository.path(), &here.reference).unwrap(),
        Some(head)
    );
}

#[test]
fn clean_removes_the_sessions_of_a_gone_reviews_reviewers_and_verifier() {
    let (state, space) = space();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    reviewed(&space, repository.path(), &gone, "gone", &head);
    reviewed(&space, repository.path(), repository.path(), "here", &head);
    session_of(&space, Role::Drover, None, 2);
    session_of(&space, Role::Reviewer, Some("gone"), 3);
    session_of(&space, Role::Verifier, Some("gone"), 3);
    session_of(&space, Role::Reviewer, Some("here"), 3);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    let left: Vec<(Role, Option<String>)> = space
        .sessions()
        .read::<Session>()
        .unwrap()
        .records
        .into_iter()
        .map(|line| (line.role, line.review))
        .collect();
    assert_eq!(listed.review_sessions, 2);
    assert_eq!(
        left,
        [
            (Role::Worker, None),
            (Role::Drover, None),
            (Role::Reviewer, Some("here".to_string())),
        ]
    );
}

#[test]
fn clean_leaves_a_ref_that_names_another_commit_than_its_round_froze() {
    let (state, space) = space();
    let repository = repository();
    let first = head_of(repository.path());
    fs::write(repository.path().join("more.txt"), "more\n").unwrap();
    git_run(repository.path(), &["add", "more.txt"]);
    git_run(
        repository.path(),
        &["commit", "--quiet", "--message", "second"],
    );
    let gone = repository.path().join("gone");
    let round = reviewed(&space, repository.path(), &gone, "gone", &first);
    // A later worktree of the same name opened its own round 1.
    git::name(
        repository.path(),
        &round.reference,
        &head_of(repository.path()),
    )
    .unwrap();

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.reviews, ["gone"]);
    assert_eq!(cleaned.refs, 0);
    assert_eq!(
        git::commit(repository.path(), &round.reference).unwrap(),
        Some(head_of(repository.path()))
    );
    assert_eq!(names(&space.reviews()).unwrap(), Vec::<String>::new());
}

#[test]
fn clean_removes_a_gone_review_whose_folder_was_in_no_repository() {
    let (state, space) = space();
    let repository = repository();
    let head = head_of(repository.path());
    let elsewhere = tempfile::tempdir().unwrap();
    let gone = elsewhere.path().join("gone");
    let round = reviewed(&space, repository.path(), &gone, "gone", &head);

    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.reviews, ["gone"]);
    assert_eq!(cleaned.refs, 0);
    assert_eq!(names(&space.reviews()).unwrap(), Vec::<String>::new());
    assert_eq!(
        git::commit(repository.path(), &round.reference).unwrap(),
        Some(head)
    );
}

#[test]
fn clean_hidden_keeps_a_gone_review_with_a_round_as_new_as_its_days() {
    let (state, space) = aged_space();
    let repository = repository();
    let head = head_of(repository.path());
    let old = repository.path().join("old-work");
    let new = repository.path().join("new-work");
    reviewed(&space, repository.path(), &old, "old-work", &head);
    let mut round = reviewed(&space, repository.path(), &new, "new-work", &head);
    round.n = 2;
    round.at = NOW - 7 * DAY;
    round.reference = reference("sp1", "new-work", 2);
    space.review("new-work").append(&round).unwrap();

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.reviews, ["old-work"]);
    assert!(space.reviews().join("new-work.jsonl").exists());
    assert!(!space.reviews().join("old-work.jsonl").exists());
}

#[test]
fn of_review_takes_a_reviews_own_files_and_no_other_reviews() {
    let own = [
        "fix.jsonl",
        "fix.threads.jsonl",
        "fix.round-2.fixes.md",
        "fix.submission-S1.md",
        "fix.ask-C1.md",
        "fix.follow-up-C1.md",
    ];
    let others = [
        "fix-anchors.jsonl",
        "fix.other",
        "fixes.jsonl",
        "a-fix.jsonl",
    ];

    let taken: Vec<_> = own.iter().filter(|name| of_review(name, "fix")).collect();
    let refused: Vec<_> = others
        .iter()
        .filter(|name| of_review(name, "fix"))
        .collect();

    assert_eq!(taken.len(), own.len(), "{taken:?}");
    assert_eq!(refused, Vec::<&&str>::new());
}
