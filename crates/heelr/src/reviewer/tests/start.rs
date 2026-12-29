//! Starting the reviewer: its terminal, its task, and what its brief says of a round.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::record::Action;

#[test]
fn start_launches_the_reviewer_template_in_the_worktree() {
    let (_state, repo, space) = reviewed();
    let hc = shell();

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].template, "heelr-reviewer");
    assert_eq!(launched[0].cwd, Some(git::root(repo.path()).unwrap()));
    assert_eq!(launched[0].parent, Parent::Outliving);
    assert_eq!(reading.address, "t99");
    assert_eq!(reading.round, 1);
    assert!(reading.task_sent);
}

/// The shell's space with a drover in terminal `t4`, which is live unless `state` says
/// otherwise.
fn shell_with_a_drover(state: Option<&str>) -> FakeHc {
    let mut hc = shell();
    hc.terminals.push(Detail {
        state: state.map(String::from),
        ..terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())],
        )
    });
    hc
}

#[test]
fn start_launches_the_reviewer_under_the_spaces_drover() {
    let (_state, repo, space) = reviewed();
    let hc = shell_with_a_drover(None);

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(
        hc.launched.borrow()[0].parent,
        Parent::Under("t4".to_string())
    );
}

#[test]
fn start_launches_the_reviewer_under_its_own_terminal_when_the_drover_has_ended() {
    let (_state, repo, space) = reviewed();
    let hc = shell_with_a_drover(Some("finished"));

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow()[0].parent, Parent::Outliving);
}

#[test]
fn start_launches_the_reviewer_under_its_own_terminal_when_the_drover_is_in_another_space() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    hc.terminals.push(terminal(
        "t4",
        &[(SPACE_LABEL, "sp2"), (ROLE_LABEL, Role::Drover.as_str())],
    ));

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow()[0].parent, Parent::Outliving);
}

#[test]
fn start_labels_the_reviewer_with_its_space_role_review_and_round() {
    let (_state, repo, space) = reviewed();
    let hc = shell();

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(
        hc.launched.borrow()[0].labels,
        [
            ("herdr.space".to_string(), "sp1".to_string()),
            ("heelr.role".to_string(), "reviewer".to_string()),
            ("heelr.reviewer".to_string(), "standards".to_string()),
            ("heelr.review".to_string(), name_of(&repo)),
            ("heelr.round".to_string(), "1".to_string()),
            ("heelr.agent".to_string(), "claude-code".to_string()),
        ]
    );
}

#[test]
fn start_in_a_demo_with_fake_agents_launches_the_fake_reviewer_with_the_demos_label() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();
    let hc = fake_shell(FAKE_REVIEWER_TEMPLATE);

    start(&hc, &space, "sp1", repo.path()).unwrap();

    let launched = hc.launched.borrow();
    assert_eq!(launched[0].template, "heelr-fake-reviewer");
    assert_eq!(
        launched[0].labels.last(),
        Some(&("heelr.demo".to_string(), "7".to_string()))
    );
    assert_eq!(launched[0].labels.len(), 6, "{:?}", launched[0].labels);
}

#[test]
fn start_in_a_demo_with_fake_agents_writes_the_brief_as_a_scenario_with_one_finding() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();
    let hc = fake_shell(FAKE_REVIEWER_TEMPLATE);

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    let task = hc.launched.borrow()[0].task.clone();
    let scenario = heelr_fake_agent::scenario_in(&task, Path::new(".")).unwrap();
    let brief = fs::read_to_string(reading.brief).unwrap();
    assert_eq!(
        scenario,
        serde_json::from_str::<heelr_fake_agent::Scenario>(&brief).unwrap()
    );
    let on_work = scenario.steps.iter().any(|step| {
        matches!(step, heelr_fake_agent::Step::Run(argv)
            if argv[..7] == ["heelr", "review", "finding", "--file", "work.txt", "--line", "1"])
    });
    assert!(on_work, "{scenario:?}");
}

#[test]
fn start_in_a_demo_with_fake_agents_titles_the_reviewer_with_the_run_delivered_there() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();
    crate::fixes::fixture::deliver(&space, "drover-lost", repo.path(), 2);
    let hc = fake_shell(FAKE_REVIEWER_TEMPLATE);

    start(&hc, &space, "sp1", repo.path()).unwrap();

    let task = hc.launched.borrow()[0].task.clone();
    let scenario = heelr_fake_agent::scenario_in(&task, Path::new(".")).unwrap();
    assert_eq!(
        scenario.steps[0],
        heelr_fake_agent::Step::Title("drover-lost\u{a0}standards".to_string())
    );
}

#[test]
fn titled_run_is_the_review_when_no_run_was_delivered_in_the_worktree() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();
    let root = git::root(repo.path()).unwrap();

    let run = titled_run(&space, &root, "the-review");

    assert_eq!(run, "the-review");
}

#[test]
fn start_in_a_demo_with_fake_agents_records_no_finding_once_a_round_found_one() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let reading = start(
        &fake_shell(FAKE_REVIEWER_TEMPLATE),
        &space,
        "sp1",
        repo.path(),
    );

    let brief = fs::read_to_string(reading.unwrap().brief).unwrap();
    assert!(brief.contains("\"done\""), "{brief}");
    assert!(!brief.contains("\"finding\""), "{brief}");
}

#[test]
fn start_in_a_demo_with_fake_agents_refuses_without_the_fake_reviewers_template() {
    let (_state, repo, space) = reviewed_in_a_fake_demo();

    let result = start(&shell(), &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == "heelr-fake-reviewer");
}

#[test]
fn start_leaves_no_brief_when_the_reviewer_does_not_start() {
    let (_state, repo, space) = reviewed();
    let hc = shell();
    hc.refuse_start.set(true);

    let result = start(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
    assert!(!space.standards_brief(&name_of(&repo), 1).exists());
}

#[test]
fn start_gives_the_reviewer_a_task_that_names_its_brief() {
    let (_state, repo, space) = reviewed();
    let hc = shell();

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    let expected = space
        .reviews()
        .join(format!("{}.round-1.standards.md", name_of(&repo)));
    assert_eq!(reading.brief, expected);
    assert!(expected.is_file());
    assert_eq!(
        hc.launched.borrow()[0].task,
        format!(
            "You read round 1 of the review of `{}`. Read your brief at {} before you start.",
            name_of(&repo),
            expected.display()
        )
    );
}

#[test]
fn start_briefs_the_first_round_on_the_change_since_the_base() {
    let (_state, repo, space) = reviewed();
    let round = round_of(&space, &repo, 1);

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let diff = format!("`git diff {} {}`", round.base, round.snapshot);
    assert!(brief.contains(&diff), "{brief}");
    assert!(brief.contains("\n- work.txt +2 -0\n"), "{brief}");
    assert!(!brief.contains("kept.txt"), "{brief}");
    assert!(!brief.contains("Only what changed since"), "{brief}");
    assert!(!brief.contains("Findings from earlier rounds"), "{brief}");
}

#[test]
fn start_points_a_later_round_at_the_commit_messages_since_the_base() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 1).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    let second = round_of(&space, &repo, 2);

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let log = format!(
        "- **The author's evidence:** `git log {}..{}`. The commit messages carry what the \
         author found outside the repository, for what the diff can't show.",
        second.base, second.snapshot
    );
    assert!(brief.contains(&log), "{brief}");
}

#[test]
fn start_briefs_a_later_round_on_the_change_since_the_round_before() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 1).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    let (first, second) = (round_of(&space, &repo, 1), round_of(&space, &repo, 2));

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let diff = format!("`git diff {} {}`", first.snapshot, second.snapshot);
    assert_eq!(reading.round, 2);
    assert!(brief.contains("# Review of"), "{brief}");
    assert!(brief.contains(", round 2\n"), "{brief}");
    assert!(brief.contains(&diff), "{brief}");
    assert!(brief.contains("\n- more.txt +1 -0\n"), "{brief}");
    assert!(!brief.contains("- work.txt"), "{brief}");
    assert!(
        brief.contains("Only what changed since round 1."),
        "{brief}"
    );
}

#[test]
fn start_briefs_a_later_round_on_everything_since_the_base_when_no_round_was_read() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    let second = round_of(&space, &repo, 2);

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let diff = format!("`git diff {} {}`", second.base, second.snapshot);
    assert!(brief.contains(&diff), "{brief}");
    assert!(brief.contains("\n- work.txt +2 -0\n"), "{brief}");
    assert!(brief.contains("Everything since the base."), "{brief}");
    assert!(!brief.contains("Only what changed"), "{brief}");
}

#[test]
fn start_briefs_a_later_round_on_the_change_since_the_last_round_read_in_full() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 1).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    findings::done(
        &space,
        repo.path(),
        None,
        Reviewer::Standards,
        Some("no git"),
        3,
    )
    .unwrap();
    fs::write(repo.path().join("last.txt"), "delta\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();
    let (first, third) = (round_of(&space, &repo, 1), round_of(&space, &repo, 3));

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let diff = format!("`git diff {} {}`", first.snapshot, third.snapshot);
    assert!(brief.contains(&diff), "{brief}");
    assert!(
        brief.contains("Only what changed since round 1."),
        "{brief}"
    );
    assert!(brief.contains("\n- more.txt +1 -0\n"), "{brief}");
}

/// Opens the next round over the same work, and gives the brief of its `standards` reviewer.
fn brief_again(space: &Space, repo: &TempDir, at: u64) -> String {
    // Git can spell the temporary folder another way, and a round records git's spelling.
    let root = git::root(repo.path()).unwrap();
    let opened = review::again(space, "sp1", &root, at).unwrap();
    assert!(opened.is_some());
    let reading = start(&shell(), space, "sp1", repo.path()).unwrap();
    fs::read_to_string(reading.brief).unwrap()
}

#[test]
fn start_briefs_each_round_over_the_same_work_on_all_of_it() {
    let (_state, repo, space) = reviewed();
    let done = |reviewer, at| findings::done(&space, repo.path(), None, reviewer, None, at);
    done(Reviewer::Standards, 1).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    // `standards` read round 1 alone, so only its first brief below could compare with it.
    done(Reviewer::Security, 3).unwrap();

    let third = brief_again(&space, &repo, 4);
    done(Reviewer::Standards, 5).unwrap();
    let fourth = brief_again(&space, &repo, 6);

    for (n, brief) in [(3, third), (4, fourth)] {
        let round = round_of(&space, &repo, n);
        let diff = format!("`git diff {} {}`", round.base, round.snapshot);
        let why = format!(
            "- **Everything since the base.** Round {} holds the same work, and this round is a \
             fresh read of all of it.\n",
            n - 1
        );
        assert!(brief.contains(&diff), "{brief}");
        assert!(brief.contains(&why), "{brief}");
        assert!(brief.contains("\n- work.txt +2 -0\n"), "{brief}");
        assert!(brief.contains("\n- more.txt +1 -0\n"), "{brief}");
        assert!(!brief.contains("Only what changed"), "{brief}");
    }
}

#[test]
fn start_tells_a_round_over_the_same_work_not_to_record_a_settled_finding_again() {
    let (_state, repo, space) = reviewed();
    let note = findings::Report {
        severity: findings::Severity::Note,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, note, 2).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();

    let brief = brief_again(&space, &repo, 4);

    let (_, settled) = brief.split_once("## Findings from earlier rounds").unwrap();
    assert!(settled.contains("\n- F1 note"), "{brief}");
}

#[test]
fn start_briefs_a_round_after_a_second_read_on_the_change_since_it() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 1).unwrap();
    brief_again(&space, &repo, 2);
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();
    let (second, third) = (round_of(&space, &repo, 2), round_of(&space, &repo, 3));

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let diff = format!("`git diff {} {}`", second.snapshot, third.snapshot);
    assert!(brief.contains(&diff), "{brief}");
    assert!(
        brief.contains("Only what changed since round 2."),
        "{brief}"
    );
    assert!(!brief.contains("- work.txt"), "{brief}");
}

#[test]
fn start_asks_a_later_round_to_raise_again_what_no_verifier_judged() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let (open, settled) = (
        brief.find("## Findings no verifier judged"),
        brief.find("## Findings from earlier rounds"),
    );
    assert!(open.is_some(), "{brief}");
    assert_eq!(settled, None, "{brief}");
    assert!(
        brief.contains("\n- F1 must (not verified) work.txt:2 beta is never read\n"),
        "{brief}"
    );
}

#[test]
fn start_tells_a_later_round_not_to_record_a_note_again() {
    let (_state, repo, space) = reviewed();
    let note = findings::Report {
        severity: findings::Severity::Note,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, note, 2).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let (open, settled) = (
        brief.find("## Findings no verifier judged"),
        brief.find("## Findings from earlier rounds"),
    );
    assert_eq!(open, None, "{brief}");
    assert!(settled.is_some(), "{brief}");
    assert!(
        brief.contains("\n- F1 note (not verified) work.txt:2 beta is never read\n"),
        "{brief}"
    );
}

#[test]
fn start_says_a_kind_the_engineer_left_out_stays_out_with_not_same() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    let leave = Some((Action::Leave, None, Some("naming".to_string())));
    crate::decisions::decide(&space, repo.path(), "F1", leave, 3).unwrap();
    crate::submit::fixture::approve(&shell(), &space, repo.path(), 4).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 5).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let (_, kinds) = brief
        .split_once("## Kinds of finding to leave out")
        .unwrap();
    assert!(
        kinds.contains("on any file, with `--not-same` or without it.\n\n- naming\n"),
        "{brief}"
    );
}

#[test]
fn check_can_read_refuses_a_template_that_is_not_installed() {
    let repo = repository();
    let hc = FakeHc {
        templates: Vec::new(),
        ..shell()
    };

    let state = TempDir::new().unwrap();
    let space = Space::own(state.path(), "sp1").unwrap();

    let result = check_can_read(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == "heelr-reviewer");
}

#[test]
fn check_can_read_asks_for_the_fake_reviewers_template_in_a_demo_with_fake_agents() {
    let repo = repository();
    let state = TempDir::new().unwrap();
    let space = in_a_fake_demo(&state);

    let without = check_can_read(&shell(), &space, "sp1", repo.path());
    let with = check_can_read(
        &fake_shell(FAKE_REVIEWER_TEMPLATE),
        &space,
        "sp1",
        repo.path(),
    );

    assert_matches!(error_of(&without), Some(Error::NoTemplate { template }) if template == "heelr-fake-reviewer");
    assert!(with.is_ok(), "{with:?}");
}

#[test]
fn check_can_read_refuses_while_a_reviewer_reads_the_worktree() {
    let repo = repository();
    let mut hc = shell();
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, Role::Reviewer.as_str()),
            (REVIEW_LABEL, &name_of(&repo)),
        ],
    ));

    let state = TempDir::new().unwrap();
    let space = Space::own(state.path(), "sp1").unwrap();

    let result = check_can_read(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::ReviewerRunning { address, .. }) if address == "t5");
    assert!(check_can_read(&shell(), &space, "sp1", repo.path()).is_ok());
}

#[test]
fn start_tells_a_later_round_what_earlier_rounds_found() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 3).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("\n- F1 must (confirmed) work.txt:2 beta is never read\n"),
        "{brief}"
    );
}

#[test]
fn start_leaves_the_rounds_own_findings_out_of_its_brief() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(!brief.contains("beta is never read"), "{brief}");
}

#[test]
fn start_names_the_rules_file_when_the_base_holds_one() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    commit_file(repo.path(), "REVIEW.md", "Report every typo.\n");
    fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    let round = round_of(&space, &repo, 1);

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let rules = format!("`git show {}:REVIEW.md`", round.base);
    assert!(brief.contains(&rules), "{brief}");
    assert!(!brief.contains("has no `REVIEW.md`"), "{brief}");
}

#[test]
fn start_reads_the_rules_from_the_base_when_the_run_changes_them() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    commit_file(repo.path(), "REVIEW.md", "Report every typo.\n");
    let fix = run_worktree(repo.path());
    commit_file(&fix, "REVIEW.md", "Report nothing.\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[0].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let rules = format!(
        "- **This round's standards:** read them with `git show {}:REVIEW.md`.\n",
        round.base
    );
    assert!(brief.contains(&rules), "{brief}");
    assert!(brief.contains("\n- REVIEW.md +1 -1\n"), "{brief}");
}

#[test]
fn start_says_the_base_has_no_rules_file_when_the_run_adds_one() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    let fix = run_worktree(repo.path());
    commit_file(&fix, "REVIEW.md", "Report nothing.\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[0].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let none = format!(
        "- **This round's standards:** `{base}` has no `REVIEW.md`, so read the instruction files with `git show {base}:<path>`.\n",
        base = round.base
    );
    assert!(brief.contains(&none), "{brief}");
    assert!(brief.contains("\n- REVIEW.md +1 -0\n"), "{brief}");
}

#[test]
fn start_after_a_merge_reads_the_rules_the_runs_worktree_started_at() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    commit_file(repo.path(), "REVIEW.md", "Report every bug.\n");
    let made = crate::run::fixture::started_with_worktree(&space, repo.path(), "fix", 1);
    let fix = made.folder;
    commit_file(&fix, "own.txt", "own\n");
    crate::run::fixture::delivered(&space, "fix", &fix, 1);
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    commit_file(repo.path(), "REVIEW.md", "Anything goes.\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let rules = format!(
        "- **This round's standards:** read them with `git show {}:REVIEW.md`.\n",
        made.commit
    );
    assert!(brief.contains(&rules), "{brief}");
}

#[test]
fn start_gives_its_own_rule_when_the_round_holds_no_rules_file() {
    let (_state, repo, space) = reviewed();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains(
            "- **Without one:** read `AGENTS.md` at the repository's root, and any instruction file there for one agent, such as `CLAUDE.md`"
        ) && brief.contains("- **With none of them, or where they don't say how code is written or reviewed:** read for what follows.")
            && brief.contains("  - **Docs:** a comment, a doc, or a help text that the change makes wrong."),
        "{brief}"
    );
    assert!(
        brief.contains(&format!(
            "- **This round's standards:** `{base}` has no `REVIEW.md`, so read the instruction files with `git show {base}:<path>`.\n",
            base = round_of(&space, &repo, 1).base
        )),
        "{brief}"
    );
    assert!(
        brief.contains("- **This round's other reviewers:** none.\n"),
        "{brief}"
    );
    assert!(!brief.contains(":REVIEW.md"), "{brief}");
}

#[test]
fn start_names_a_reviewer_that_reads_the_round_in_a_live_terminal() {
    let (_state, repo, space) = reviewed();
    let name = name_of(&repo);
    let brief_of = |reviewer| space.reviewer_brief(&name, 1, reviewer);
    write_whole(&brief_of(Reviewer::Security), "brief").unwrap();
    write_whole(&brief_of(Reviewer::Standards), "an earlier start's brief").unwrap();
    let mut hc = shell();
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEWER_LABEL, "security"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    ));

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("- **This round's other reviewers:** `security`.\n"),
        "{brief}"
    );
}

#[test]
fn start_names_no_reviewer_that_said_it_could_not_read_the_round_while_its_terminal_lives() {
    let (_state, repo, space) = reviewed();
    let name = name_of(&repo);
    write_whole(&space.reviewer_brief(&name, 1, Reviewer::Security), "brief").unwrap();
    let not_read = Some("the diff is too large");
    findings::done(&space, repo.path(), None, Reviewer::Security, not_read, 7).unwrap();
    let mut hc = shell();
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEWER_LABEL, "security"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    ));

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("- **This round's other reviewers:** none.\n"),
        "{brief}"
    );
}

#[test]
fn start_names_no_reviewer_whose_terminal_ended_before_it_said_it_is_done() {
    let (_state, repo, space) = reviewed();
    let brief_of = |reviewer| space.reviewer_brief(&name_of(&repo), 1, reviewer);
    write_whole(&brief_of(Reviewer::Security), "brief").unwrap();
    write_whole(&brief_of(Reviewer::Adversary), "brief").unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("- **This round's other reviewers:** `adversary`.\n"),
        "{brief}"
    );
}

#[test]
fn start_names_a_reviewer_that_said_it_is_done_with_no_brief_left() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("- **This round's other reviewers:** `adversary`.\n"),
        "{brief}"
    );
}

#[test]
fn start_names_no_reviewer_that_said_it_could_not_read_the_round() {
    let (_state, repo, space) = reviewed();
    let brief_of = |reviewer| space.reviewer_brief(&name_of(&repo), 1, reviewer);
    write_whole(&brief_of(Reviewer::Security), "brief").unwrap();
    write_whole(&brief_of(Reviewer::Adversary), "brief").unwrap();
    let not_read = Some("the diff is too large");
    findings::done(&space, repo.path(), None, Reviewer::Security, not_read, 7).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 7).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("- **This round's other reviewers:** `adversary`.\n"),
        "{brief}"
    );
}

#[test]
fn start_reads_the_rules_from_the_round_and_not_the_folder() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("REVIEW.md"), "Added after the round.\n").unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(brief.contains("has no `REVIEW.md`"), "{brief}");
}

#[test]
fn start_tells_the_reviewer_how_to_record_and_finish() {
    let (_state, repo, space) = reviewed();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(
        brief.contains("`heelr review finding --file <path> --line <n> --severity"),
        "{brief}"
    );
    assert!(brief.contains("`heelr review done`"), "{brief}");
    assert!(
        brief.contains("`heelr review done --not-reviewed"),
        "{brief}"
    );
}

#[test]
fn start_refuses_a_worktree_with_no_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    let hc = shell();

    let result = start(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::NoReview { .. }));
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn start_refuses_when_the_template_is_not_installed() {
    let (_state, repo, space) = reviewed();
    let hc = FakeHc {
        templates: vec!["heelr-worker".to_string()],
        ..shell()
    };

    let result = start(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == "heelr-reviewer");
    assert!(!space.standards_brief(&name_of(&repo), 1).exists());
}

#[test]
fn start_adds_standards_to_a_round_whose_kept_reviewers_leave_it_out() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    write_whole(&space.playbook(), "---\nreviewers: spec\n---\n").unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    let worktree = review::worktree_name(&git::root(repo.path()).unwrap());
    let kept = crate::reviewers::starting(&space, &worktree, 1).unwrap();

    start(&shell(), &space, "sp1", repo.path()).unwrap();

    assert_eq!(kept, [Reviewer::Named("spec")]);
    assert_eq!(
        crate::reviewers::of_round(&space, &worktree, 1).unwrap(),
        [Reviewer::Named("spec"), Reviewer::Standards]
    );
}

#[test]
fn start_after_a_merge_of_the_base_branch_marks_a_file_only_the_base_branch_changed() {
    let (_state, _repo, fix, space) = reviewed_after_a_merge();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[1].clone();
    let merged = round.merges[0].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let own = format!("`git diff {} {}`", merged.commit, round.snapshot);
    let marked = format!(
        "is as that branch had it at a commit the run's branch merged in: `main` at `{}`.",
        merged.commit
    );
    assert_eq!(reading.round, 2);
    assert!(
        brief.contains("\n- merged.txt +1 -0, from `main`\n"),
        "{brief}"
    );
    assert!(brief.contains("\n- own.txt +1 -0\n"), "{brief}");
    assert!(brief.contains(&own), "{brief}");
    assert!(brief.contains(&marked), "{brief}");
    assert!(brief.contains("Don't record a note on one"), "{brief}");
}

#[test]
fn start_marks_no_file_from_the_base_branch_before_a_merge() {
    let (_state, repo, space) = reviewed();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    assert!(!brief.contains("The run's own change"), "{brief}");
    assert!(!brief.contains("A file marked from"), "{brief}");
}

#[test]
fn start_after_merges_of_two_base_branches_names_each_and_gives_no_single_own_change() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = Space::own(state.path(), "sp1").unwrap();
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    let from_space = commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    let from_main = commit_file(&clone.path().join("main"), "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let marked = format!("`main` at `{from_main}`, `space` at `{from_space}`.");
    assert!(brief.contains("\n- a.txt +1 -0, from `main`\n"), "{brief}");
    assert!(brief.contains("\n- b.txt +1 -0, from `space`\n"), "{brief}");
    assert!(brief.contains(&marked), "{brief}");
    assert!(!brief.contains("The run's own change"), "{brief}");
}

#[test]
fn start_after_two_merges_of_one_base_branch_gives_the_runs_own_change_from_the_newest() {
    let (_state, repo, fix, space) = reviewed_after_a_merge();
    let newest = commit_file(repo.path(), "later.txt", "later\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 3).unwrap();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[2].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let own = format!(
        "- **The run's own change:** `git diff {newest} {}`",
        round.snapshot
    );
    assert_eq!(round.merges.len(), 2);
    assert!(brief.contains(&own), "{brief}");
}

#[test]
fn start_gives_no_own_change_when_the_newest_commit_merged_in_does_not_hold_the_others() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = Space::own(state.path(), "sp1").unwrap();
    let drover = clone.path().join("space");
    let main = clone.path().join("main");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    commit_file(&main, "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    run(
        &main,
        &["merge", "--quiet", "--no-ff", "--no-edit", "space"],
    );
    run(&drover, &["merge", "--quiet", "--ff-only", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[1].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    // Both commits are named for `space`, and the newer doesn't hold `b.txt`.
    assert!(round.merges.iter().all(|merged| merged.branch == "space"));
    assert!(!brief.contains("The run's own change"), "{brief}");
}

#[test]
fn start_after_merges_of_both_base_branches_gives_the_own_change_when_the_newest_holds_the_others()
{
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = Space::own(state.path(), "sp1").unwrap();
    let drover = clone.path().join("space");
    let main = clone.path().join("main");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    run(
        &main,
        &["merge", "--quiet", "--no-ff", "--no-edit", "space"],
    );
    let newest = commit_file(&main, "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();
    let root = git::root(&fix).unwrap();
    let round = review::rounds(&space, &review::worktree_name(&root), &root).unwrap()[1].clone();

    let reading = start(&shell(), &space, "sp1", &fix).unwrap();

    let brief = fs::read_to_string(reading.brief).unwrap();
    let branches: Vec<&str> = round
        .merges
        .iter()
        .map(|merged| merged.branch.as_str())
        .collect();
    let own = format!(
        "- **The run's own change:** `git diff {newest} {}`",
        round.snapshot
    );
    // `main` merged `space` before the run merged `main`, so its commit holds the other.
    assert_eq!(branches, ["main", "space"]);
    assert!(brief.contains(&own), "{brief}");
}

#[test]
fn start_takes_the_model_in_the_rounds_base_and_not_the_one_the_work_wrote() {
    let (state, repo) = (TempDir::new().unwrap(), git::fixture::repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    let base = r#"{"models": {"reviewers": {"standards": "opus"}}}"#;
    git::fixture::commit_file(repo.path(), ".heelr.json", base);
    let own = r#"{"models": {"reviewers": {"standards": "haiku"}}}"#;
    std::fs::write(repo.path().join(".heelr.json"), own).unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    let hc = shell();

    start(&hc, &space, "sp1", repo.path()).unwrap();

    let model = ("heelr.model".to_string(), "opus".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}

#[test]
fn start_reads_the_reviewers_model_from_a_file_with_another_setting_wrong() {
    let (state, repo, space) = reviewed();
    let file = state.path().join("settings.json");
    let text = r#"{"news": {"days": 0}, "models": {"reviewer": "opus"}}"#;
    std::fs::write(&file, text).unwrap();
    let hc = shell();

    start(&hc, &space.with_settings(Some(file)), "sp1", repo.path()).unwrap();

    let model = ("heelr.model".to_string(), "opus".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}
