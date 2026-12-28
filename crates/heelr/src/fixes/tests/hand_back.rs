//! Handing a round's findings back: the file, the line the worker is sent, and a worker
//! that has to be started again first.

use std::assert_matches;

use super::*;

#[test]
fn hand_back_writes_the_findings_and_sends_the_worker_one_line_that_names_them() {
    let (_state, repo, space) = confirmed();
    let hc = with_worker();
    let threads = threads_of(&space, &repo);
    let round = round_one(&space, &repo);

    let back = hand_back(
        &hc,
        &space,
        "sp1",
        &name_of(&repo),
        &round,
        &to_fix(&threads),
        &[],
        &BTreeSet::new(),
        &6,
    )
    .unwrap();

    let expected = HandedBack {
        run: "fix-anchors".to_string(),
        address: "t3".to_string(),
        findings: vec!["F1".to_string()],
        reached: Reached::Live,
        line_sent: true,
        reason: None,
        turn: 1,
    };
    assert_eq!(back, Some(expected));
    let written = fs::read_to_string(space.fixes(&name_of(&repo), 1)).unwrap();
    assert!(written.contains("### F1: must"), "{written}");
    let line = format!(
        "Round 1 of the review of your work confirmed 1 finding for you to fix. Run `heelr review read --round 1` in {}, and follow it.",
        round.root.display()
    );
    assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
}

#[test]
fn hand_back_goes_to_the_run_delivered_last_in_the_worktree() {
    let (_state, repo, space) = confirmed();
    let elsewhere = repository();
    deliver(&space, "fix-anchors-again", repo.path(), 4);
    deliver(&space, "other-work", elsewhere.path(), 5);
    let mut hc = with_worker();
    hc.terminals.push(worker("t4", "fix-anchors-again"));
    hc.terminals.push(worker("t7", "other-work"));
    let threads = threads_of(&space, &repo);

    let back = hand_back(
        &hc,
        &space,
        "sp1",
        &name_of(&repo),
        &round_one(&space, &repo),
        &to_fix(&threads),
        &[],
        &BTreeSet::new(),
        &6,
    )
    .unwrap()
    .unwrap();

    assert_eq!(back.run, "fix-anchors-again");
    assert_eq!(back.address, "t4");
}

#[test]
fn hand_back_hands_nothing_back_when_no_run_was_delivered_in_the_worktree() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 3).unwrap();
    let hc = with_worker();
    let threads = threads_of(&space, &repo);

    let back = hand_back(
        &hc,
        &space,
        "sp1",
        &name_of(&repo),
        &round_one(&space, &repo),
        &to_fix(&threads),
        &[],
        &BTreeSet::new(),
        &6,
    )
    .unwrap();

    assert_eq!(back, None);
    assert!(!space.fixes(&name_of(&repo), 1).exists());
    assert_eq!(hc.sent.borrow().len(), 0);
}

#[test]
fn hand_back_waits_for_a_worker_that_is_still_starting() {
    let (_state, repo, space) = confirmed();
    let mut hc = without_worker();
    hc.terminals.push(Detail {
        turn: 0,
        ..stopped("t3", "fix-anchors")
    });

    let result = hand_round_one_back(&hc, &space, &repo);

    assert_matches!(&result, Err(Error::WorkerStarting { run }) if run == "fix-anchors");
    assert!(!space.fixes(&name_of(&repo), 1).exists());
    assert_eq!(hc.killed.borrow().len(), 0);
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn hand_back_resumes_the_session_of_a_worker_whose_terminal_ended() {
    let (state, repo, space) = confirmed();
    record_session(&space, state.path());
    let hc = without_worker();
    let round = round_one(&space, &repo);

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Resumed);
    assert_eq!(back.address, "t99");
    assert!(back.line_sent);
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].template, WORKER_TEMPLATE);
    let labels = [
        (SPACE_LABEL, "sp1"),
        (ROLE_LABEL, Role::Worker.as_str()),
        (RUN_LABEL, "fix-anchors"),
        (SESSION_LABEL, SESSION),
        (AGENT_LABEL, "claude-code"),
    ]
    .map(|(key, value)| (key.to_string(), value.to_string()));
    assert_eq!(launched[0].labels, labels);
    assert_eq!(launched[0].cwd, Some(state.path().to_path_buf()));
    assert_eq!(
        launched[0].task,
        format!(
            "Round 1 of the review of your work confirmed 1 finding for you to fix. Run `heelr review read --round 1` in {}, and follow it.",
            round.root.display()
        )
    );
    assert_eq!(hc.sent.borrow().len(), 0);
    assert!(space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_waits_a_heartbeat_before_it_ends_the_shell_a_stopped_worker_left() {
    let (_state, repo, space) = confirmed();
    let mut hc = without_worker();
    hc.terminals.push(stopped("t3", "fix-anchors"));

    let result = hand_round_one_back(&hc, &space, &repo);

    assert_matches!(&result, Err(Error::WorkerLeft { run, address }) if run == "fix-anchors" && address == "t3");
    assert_eq!(hc.killed.borrow().len(), 0);
    assert_eq!(hc.launched.borrow().len(), 0);
    assert!(!space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_ends_the_shell_it_finds_a_second_time_and_starts_the_worker_again() {
    let (state, repo, space) = confirmed();
    record_session(&space, state.path());
    let mut hc = without_worker();
    hc.terminals.push(stopped("t3", "fix-anchors"));
    hand_round_one_back(&hc, &space, &repo).unwrap_err();

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(*hc.killed.borrow(), ["t3"]);
    assert_eq!(back.address, "t99");
    assert_eq!(back.reached, Reached::Resumed);
    assert!(!space.left(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_waits_again_for_a_shell_in_another_terminal() {
    let (_state, repo, space) = confirmed();
    let mut hc = without_worker();
    hc.terminals.push(stopped("t3", "fix-anchors"));
    hand_round_one_back(&hc, &space, &repo).unwrap_err();
    hc.terminals[1].address = "t4".to_string();

    let result = hand_round_one_back(&hc, &space, &repo);

    assert_matches!(&result, Err(Error::WorkerLeft { address, .. }) if address == "t4");
    assert_eq!(hc.killed.borrow().len(), 0);
}

#[test]
fn hand_back_forgets_a_shell_once_an_agent_reports_in_its_terminal() {
    let (_state, repo, space) = confirmed();
    let mut hc = without_worker();
    hc.terminals.push(stopped("t3", "fix-anchors"));
    hand_round_one_back(&hc, &space, &repo).unwrap_err();
    hc.terminals[1] = worker("t3", "fix-anchors");

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Live);
    assert_eq!(hc.killed.borrow().len(), 0);
    assert!(!space.left(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_starts_a_new_session_in_the_worktree_when_the_workers_folder_is_gone() {
    let (state, repo, space) = confirmed();
    record_session(&space, &state.path().join("gone"));
    let hc = without_worker();
    let round = round_one(&space, &repo);

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Fresh);
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].cwd, Some(round.root.clone()));
}

#[test]
fn hand_back_hands_nothing_back_for_a_round_that_opened_before_any_run_was_delivered() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 3).unwrap();
    deliver(&space, "fix-anchors", repo.path(), 4);
    let hc = with_worker();

    let back = hand_round_one_back(&hc, &space, &repo).unwrap();

    assert_eq!(back, None);
    assert_eq!(hc.sent.borrow().len(), 0);
}

#[test]
fn hand_back_starts_a_worker_that_recorded_no_session_with_its_brief() {
    let (_state, repo, space) = confirmed();
    let hc = without_worker();
    let round = round_one(&space, &repo);

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Fresh);
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert!(
        !launched[0]
            .labels
            .iter()
            .any(|(key, _)| key == SESSION_LABEL),
        "{:?}",
        launched[0].labels
    );
    assert_eq!(launched[0].cwd, Some(round.root.clone()));
    assert_eq!(
        launched[0].task,
        format!(
            "Your run is `fix-anchors`. Its worker stopped before the run's review ended, and you take the run over: read its brief at {} for what it asked. Round 1 of the review of your work confirmed 1 finding for you to fix. Run `heelr review read --round 1` in {}, and follow it.",
            space.brief("fix-anchors").display(),
            round.root.display()
        )
    );
}

#[test]
fn hand_back_starts_a_new_session_when_the_agent_ends_instead_of_resuming() {
    let (state, repo, space) = confirmed();
    record_session(&space, state.path());
    let mut hc = without_worker();
    hc.first_message = Some(FirstMessage {
        sent: false,
        reason: Some("the program ended".to_string()),
    });

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Fresh);
    assert!(!back.line_sent);
    assert_eq!(back.reason.as_deref(), Some("the program ended"));
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 2);
    let resumes = |launch: &Launch| launch.labels.iter().any(|(key, _)| key == SESSION_LABEL);
    assert!(resumes(&launched[0]));
    assert!(!resumes(&launched[1]));
    assert_eq!(launched[1].cwd, Some(state.path().to_path_buf()));
    assert_eq!(hc.killed.borrow().len(), 0);
    assert!(space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_keeps_a_resumed_worker_that_is_live_and_has_not_reported() {
    let (state, repo, space) = confirmed();
    record_session(&space, state.path());
    let mut hc = without_worker();
    hc.first_message = Some(FirstMessage {
        sent: false,
        reason: Some("a dialogue is open".to_string()),
    });
    hc.started_status.borrow_mut().push_back(None);

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.reached, Reached::Resumed);
    assert!(!back.line_sent);
    assert_eq!(back.reason.as_deref(), Some("a dialogue is open"));
    assert_eq!(hc.launched.borrow().len(), 1);
    assert_eq!(hc.killed.borrow().len(), 0);
    assert!(space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_removes_the_file_when_the_worker_does_not_start_again() {
    let (_state, repo, space) = confirmed();
    let hc = without_worker();
    hc.refuse_start.set(true);

    let result = hand_round_one_back(&hc, &space, &repo);

    assert_matches!(result, Err(Error::HcFailed { .. }));
    assert!(!space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_refuses_to_start_a_worker_again_without_its_template() {
    let (_state, repo, space) = confirmed();
    let hc = shell();

    let result = hand_round_one_back(&hc, &space, &repo);

    assert_matches!(&result, Err(Error::NoTemplate { template }) if template == WORKER_TEMPLATE);
    assert!(!space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_removes_the_file_when_the_line_is_not_sent() {
    let (_state, repo, space) = confirmed();
    let hc = with_worker();
    hc.refuse_send.set(true);
    let threads = threads_of(&space, &repo);

    let result = hand_back(
        &hc,
        &space,
        "sp1",
        &name_of(&repo),
        &round_one(&space, &repo),
        &to_fix(&threads),
        &[],
        &BTreeSet::new(),
        &6,
    );

    assert_matches!(result, Err(Error::HcFailed { .. }));
    assert!(!space.fixes(&name_of(&repo), 1).exists());
}

/// Records F2 on line 1 of the review of `repo`, a `must` that no verifier has judged.
fn record_a_second(space: &Space, repo: &TempDir) {
    let on_line_one = Report {
        line: 1,
        ..a_finding()
    };
    findings::record(space, repo.path(), None, on_line_one, 4).unwrap();
}

/// Hands back what round 1 of the review of `repo` has to fix now, as a round whose
/// file holds `written` does.
fn hand_back_since(
    hc: &FakeHc,
    space: &Space,
    repo: &TempDir,
) -> Result<Option<HandedBack>, Error> {
    let threads = threads_of(space, repo);
    hand_back(
        hc,
        space,
        "sp1",
        &name_of(repo),
        &round_one(space, repo),
        &to_fix(&threads),
        &[],
        &written(space, &name_of(repo), 1).unwrap(),
        &6,
    )
}

#[test]
fn hand_back_names_only_a_finding_confirmed_since_the_others_went_back() {
    let (_state, repo, space) = confirmed();
    record_a_second(&space, &repo);
    let hc = with_worker();
    hand_round_one_back(&hc, &space, &repo).unwrap();
    findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 5).unwrap();

    let back = hand_back_since(&hc, &space, &repo).unwrap().unwrap();

    let round = round_one(&space, &repo);
    let line = format!(
        "Round 1 of the review of your work has since confirmed F2 for you to fix as well. Run `heelr review read --round 1` in {}, and follow it for F2.",
        round.root.display()
    );
    assert_eq!(back.findings, ["F2"]);
    assert_eq!(hc.sent.borrow().len(), 2);
    assert_eq!(hc.sent.borrow()[1], ("t3".to_string(), line));
    assert_eq!(
        written(&space, &name_of(&repo), 1).unwrap(),
        BTreeSet::from(["F1".to_string(), "F2".to_string()])
    );
}

#[test]
fn hand_back_leaves_out_a_defect_whose_other_finding_went_back() {
    let (_state, repo, space) = confirmed();
    let hc = with_worker();
    hand_round_one_back(&hc, &space, &repo).unwrap();
    findings::fixture::record_graver(&space, &repo, 4);
    findings::fixture::vote_same(&space, &repo, "F2", "F1", true);
    record_a_second(&space, &repo);
    findings::fixture::vote(&space, repo.path(), "F3", true, "traced it", false, 5).unwrap();

    let back = hand_back_since(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(back.findings, ["F3"]);
}

#[test]
fn hand_back_leaves_the_file_as_it_was_when_a_later_line_is_not_sent() {
    let (_state, repo, space) = confirmed();
    record_a_second(&space, &repo);
    let hc = with_worker();
    hand_round_one_back(&hc, &space, &repo).unwrap();
    let before = fs::read_to_string(space.fixes(&name_of(&repo), 1)).unwrap();
    findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 5).unwrap();
    hc.refuse_send.set(true);

    let result = hand_back_since(&hc, &space, &repo);

    let after = fs::read_to_string(space.fixes(&name_of(&repo), 1)).unwrap();
    assert_matches!(result, Err(Error::HcFailed { .. }));
    assert_eq!(after, before);
}

#[test]
fn hand_back_says_the_line_was_not_taken_when_the_worker_starts_no_turn() {
    let (_state, repo, space) = confirmed();
    let hc = with_worker();
    hc.not_started.set(true);

    let back = hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    assert_eq!(hc.sent.borrow().len(), 1, "the line was typed once");
    assert_eq!((back.reached, back.line_sent), (Reached::Live, false));
    assert_eq!(back.reason.as_deref(), Some(NOT_STARTED));
    // The line might wait in the worker's prompt, so the file stays for it to read.
    assert!(space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_hands_nothing_back_to_a_run_that_is_done() {
    let (state, repo, space) = confirmed();
    record_session(&space, state.path());
    let hc = without_worker();
    space
        .news()
        .append(&crate::watch::News {
            at: 10,
            kind: crate::watch::Kind::Done,
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            detail: None,
        })
        .unwrap();

    let back = hand_round_one_back(&hc, &space, &repo).unwrap();

    assert_eq!(back, None);
    assert_eq!(
        hc.launched.borrow().len(),
        0,
        "a run that's done started again"
    );
    assert!(!space.fixes(&name_of(&repo), 1).exists());
}

#[test]
fn hand_back_keeps_the_model_of_the_workers_session() {
    let (state, repo, space) = confirmed();
    record_session_on(&space, state.path(), Some("sonnet"));
    let hc = without_worker();

    hand_round_one_back(&hc, &space, &repo).unwrap().unwrap();

    let model = ("heelr.model".to_string(), "sonnet".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}
