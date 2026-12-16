//! What a list gives of each item, for a person to read before it goes.

use super::*;

#[test]
fn clean_gives_each_run_its_own_lines_the_newest_first_and_its_brief() {
    let (state, space) = space();
    left(&space, "old", Kind::Failed, 7);

    let items = items_of(&state);

    let runs: Vec<&str> = items.runs.iter().map(|run| run.run.as_str()).collect();
    assert_eq!(runs, ["old", "older"]);
    let old = &items.runs[0];
    let news: Vec<_> = old
        .news
        .iter()
        .map(|told| (told.news.at, told.label))
        .collect();
    assert_eq!(news, [(7, "failed"), (5, "ready")]);
    let progress: Vec<_> = old
        .progress
        .iter()
        .map(|line| (line.at, line.text.as_str()))
        .collect();
    assert_eq!(
        progress,
        [
            (7, "moved an anchor"),
            (7, "started"),
            (5, "moved an anchor"),
            (5, "started"),
        ]
    );
    let sessions: Vec<u64> = old.sessions.iter().map(|session| session.at).collect();
    assert_eq!(sessions, [7, 5]);
    let brief = old.brief.as_ref().unwrap();
    assert_eq!((brief.path.as_str(), brief.size), ("briefs/old.md", 5));
    assert!(brief.written > 0);
}

#[test]
fn clean_gives_no_brief_for_a_run_that_has_none() {
    let (state, space) = space();
    fs::remove_file(space.brief("old")).unwrap();

    let items = items_of(&state);

    assert_eq!(items.runs[0].brief, None);
    assert!(items.runs[1].brief.is_some());
}

#[test]
fn clean_gives_a_gone_reviews_rounds_sessions_and_files_and_no_other_reviews() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    reviewed(&space, repository.path(), &gone, "gone", &head);
    reviewed(&space, repository.path(), repository.path(), "here", &head);
    session_of(&space, Role::Reviewer, Some("gone"), 3);
    session_of(&space, Role::Verifier, Some("gone"), 4);
    session_of(&space, Role::Reviewer, Some("here"), 5);

    let items = items_of(&state);

    let [review] = items.reviews.as_slice() else {
        panic!("{:?}", items.reviews);
    };
    assert_eq!(review.worktree, "gone");
    assert_eq!(review.root, gone);
    assert_eq!((review.rounds.len(), review.refs), (1, 1));
    assert_eq!(review.rounds[0].snapshot, head);
    let sessions: Vec<_> = review
        .sessions
        .iter()
        .map(|session| (session.role.clone(), session.round))
        .collect();
    assert_eq!(
        sessions,
        [(Role::Verifier, Some(1)), (Role::Reviewer, Some(1))]
    );
    let files: Vec<&str> = review.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(files.len(), 5, "{files:?}");
    assert!(
        files.iter().all(|path| path.starts_with("reviews/gone.")),
        "{files:?}"
    );
}

#[test]
fn clean_gives_which_reviewer_each_session_of_a_gone_review_was() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let repository = repository();
    let gone = repository.path().join("gone");
    let head = head_of(repository.path());
    reviewed(&space, repository.path(), &gone, "gone", &head);
    // The third is as heelr wrote a security reviewer's session before 2026-12-15.
    let lines: String = [
        r#""role":"reviewer","reviewer":"adversary""#,
        r#""role":"reviewer","reviewer":"spec""#,
        r#""role":"security""#,
        r#""role":"verifier""#,
    ]
    .map(|who| {
        format!(
            "{{{who},\"review\":\"gone\",\"round\":1,\"session\":\"7d3b\",\"folder\":\"/work\",\"at\":3}}\n"
        )
    })
    .concat();
    fs::write(space.sessions().path(), lines).unwrap();

    let items = serde_json::to_value(items_of(&state)).unwrap();

    let who: Vec<_> = items["reviews"][0]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|session| ["role", "reviewer", "reviewer_title"].map(|field| session[field].as_str()))
        .collect();
    assert_eq!(
        who,
        [
            [Some("verifier"), None, None],
            [Some("security"), None, None],
            [Some("reviewer"), Some("spec"), Some("`spec` reviewer")],
            [
                Some("reviewer"),
                Some("adversary"),
                Some("adversarial reviewer")
            ],
        ]
    );
}

#[test]
fn clean_gives_a_closed_spaces_name_folder_learnings_and_files() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    reflected(&gone);
    learned(&gone, "L2");
    session_of(&gone, Role::Drover, None, 2);
    fs::write(
        gone.watch_log().path(),
        "{\"at\":1,\"text\":\"watching space Old name (sp2)\"}\n\
         {\"at\":2,\"text\":\"watching space Notes (sp2)\"}\n\
         {\"at\":3,\"text\":\"watching space sp2\"}\n",
    )
    .unwrap();
    fs::write(gone.watcher_heartbeat(), "1").unwrap();
    fs::write(gone.watcher_lock(), "").unwrap();

    let items = items_of(&state);

    let [space] = items.closed.as_slice() else {
        panic!("{:?}", items.closed);
    };
    assert_eq!(space.space, "sp2");
    assert_eq!(space.name.as_deref(), Some("Notes"));
    assert_eq!(space.folder.as_deref(), Some(Path::new("/work")));
    let unread: Vec<_> = space
        .unread
        .iter()
        .map(|left| {
            (
                left.id.as_str(),
                left.happened.as_str(),
                left.helped.as_str(),
            )
        })
        .collect();
    assert_eq!(unread, [("L2", "h", "w")]);
    assert_eq!(space.reflections, ["reflections/1.md"]);
    let files: Vec<&str> = space.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        files,
        [
            "briefs/done.md",
            "reflections/1.md",
            "learnings.jsonl",
            "news.jsonl",
            "progress.jsonl",
            "reflections.jsonl",
            "sessions.jsonl",
            "watch.jsonl",
        ]
    );
}

#[test]
fn clean_gives_a_closed_spaces_suggestions_the_engineer_has_not_been_shown() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    reflected(&gone);
    for id in ["1.1", "1.2"] {
        suggested(&gone, id, 1);
    }
    gone.suggestions()
        .append(&serde_json::json!({ "record": "shown", "suggestions": ["1.1"], "at": 1 }))
        .unwrap();

    let items = items_of(&state);

    assert_eq!(
        serde_json::to_value(&items.closed[0].suggestions).unwrap(),
        serde_json::json!([{
            "id": "1.2", "at": crate::reflect::fixture::AT, "target": "repository",
            "where": "AGENTS.md", "summary": "1.2 is wrong", "change": "change 1.2",
        }])
    );
}

#[test]
fn clean_gives_no_name_for_a_closed_space_whose_log_names_none() {
    let (state, _space) = space();
    closed(&state, "sp2");

    let items = items_of(&state);

    assert_eq!(items.closed[0].name, None);
    assert_eq!(items.closed[0].folder, None);
}

#[test]
fn clean_gives_the_old_lines_of_the_watchers_log_the_newest_first() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged(&space, 1..=watch::LINES_KEPT as u64 + 2);

    let items = items_of(&state);

    let lines: Vec<&str> = items.log.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(lines, ["line 2", "line 1"]);
}

#[test]
fn clean_gives_the_newest_old_lines_of_a_long_log_and_still_counts_and_removes_them_all() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged(&space, (1..=watch::LINES_KEPT as u64).map(|n| NOW + n));
    let newer = fs::read_to_string(space.watch_log().path()).unwrap();
    let long = "x".repeat(300 * 1024);
    let old: String = (1..=30)
        .map(|at| format!("{{\"at\":{at},\"text\":\"{long}\"}}\n"))
        .collect();
    fs::write(space.watch_log().path(), old + &newer).unwrap();

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let printed = serde_json::to_string(&listed).unwrap().len();
    let items = listed.items.unwrap();
    let cleaned = remove_listed(&state, &items.listed);

    let times: Vec<u64> = items.log.iter().map(|line| line.at).collect();
    assert_eq!(times, [30, 29, 28]);
    assert_eq!(listed.log, 30);
    assert!(printed < 2 * 1024 * 1024, "{printed}");
    assert_eq!(cleaned.log, 30);
    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert_eq!(kept.len(), watch::LINES_KEPT);
}

#[test]
fn clean_bounds_a_long_history_and_still_removes_all_of_it() {
    let (state, space) = space();
    let long = "x".repeat(4096);
    let lines: String = (0..3_000)
        .map(|at| format!("{{\"run\":\"old\",\"at\":{at},\"text\":\"{long}\"}}\n"))
        .collect();
    fs::write(space.progress().path(), lines).unwrap();

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let printed = serde_json::to_string(&listed).unwrap().len();
    let cleaned = remove_listed(&state, &listed.items.as_ref().unwrap().listed);

    assert!(printed <= items::MOST_BYTES, "{printed}");
    assert_eq!(listed.progress, 3_000);
    assert!(cleaned.removed);
    assert_eq!(runs_of(&space.progress()), Vec::<String>::new());
}
