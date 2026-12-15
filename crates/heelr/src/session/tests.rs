use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{REVIEWER_LABEL, WORKER_TEMPLATE};

const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";
const OTHER_SESSION: &str = "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52";

/// This process runs in terminal `t2` of space `sp1`, which carries `labels` as well.
fn in_terminal(labels: &[(&str, &str)]) -> FakeHc {
    let labels: Vec<(&str, &str)> = [(SPACE_LABEL, "sp1")]
        .into_iter()
        .chain(labels.iter().copied())
        .collect();
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        templates: vec![WORKER_TEMPLATE.to_string()],
        ..FakeHc::default()
    }
}

/// The worker of `fix-anchors`.
fn worker() -> FakeHc {
    in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")])
}

/// The worker of `fix-anchors`, started again with `heelr.session=<session>`.
fn resumed_worker(session: &str) -> FakeHc {
    in_terminal(&[
        (ROLE_LABEL, "worker"),
        (RUN_LABEL, "fix-anchors"),
        (SESSION_LABEL, session),
    ])
}

/// A terminal of round 2 of the review of `fix-anchors` with the role `role`.
fn of_round(role: &str) -> FakeHc {
    in_terminal(&[
        (ROLE_LABEL, role),
        (REVIEW_LABEL, "fix-anchors"),
        (ROUND_LABEL, "2"),
    ])
}

/// No run was delivered where the terminal starts.
fn nothing_delivered(_: &Space, _: &Path) -> Option<String> {
    None
}

fn sessions(root: &Path) -> Vec<Session> {
    let space = Space::new(root, "sp1").unwrap();
    space.sessions().read::<Session>().unwrap().records
}

/// Runs `heelr session` in `hc`'s terminal, in `/work`, at 7, with [`SESSION`] as the new
/// session, and gives its arguments and the lines it left.
fn started(hc: &FakeHc) -> (String, Vec<Session>) {
    let root = tempfile::tempdir().unwrap();
    let arguments = start(
        hc,
        root.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        nothing_delivered,
    )
    .unwrap();
    (arguments, sessions(root.path()))
}

/// The line a new session in `t2`, in `/work`, at 7, records for `role`.
fn line(role: Role) -> Session {
    Session {
        role,
        run: None,
        review: None,
        round: None,
        address: Some("t2".to_string()),
        agent: Some("claude-code".to_string()),
        session: SESSION.to_string(),
        folder: PathBuf::from("/work"),
        at: 7,
    }
}

/// The line a new session of a terminal of round 2 of `fix-anchors` records for `role`.
fn round_line(role: Role) -> Session {
    Session {
        review: Some("fix-anchors".to_string()),
        round: Some(2),
        ..line(role)
    }
}

#[test]
fn start_gives_a_new_worker_a_session_and_records_its_run() {
    let (arguments, lines) = started(&worker());

    assert_eq!(arguments, format!("--session-id {SESSION} -n fix-anchors"));
    let expected = Session {
        run: Some("fix-anchors".to_string()),
        ..line(Role::Worker)
    };
    assert_eq!(lines, [expected]);
}

#[test]
fn start_records_the_drover_without_a_run_or_a_review() {
    let hc = in_terminal(&[(ROLE_LABEL, "drover")]);

    let (arguments, lines) = started(&hc);

    assert_eq!(
        arguments,
        format!("--session-id {SESSION} -n space\u{a0}drover")
    );
    assert_eq!(lines, [line(Role::Drover)]);
}

#[test]
fn start_records_the_review_and_round_of_a_reviewer() {
    let (arguments, lines) = started(&of_round("reviewer"));

    assert_eq!(
        arguments,
        format!("--session-id {SESSION} -n fix-anchors\u{a0}standards")
    );
    assert_eq!(lines, [round_line(Role::Reviewer)]);
}

#[test]
fn start_records_a_named_reviewer_as_a_reviewer() {
    let mut hc = of_round("reviewer");
    hc.terminals[0]
        .labels
        .insert(REVIEWER_LABEL.to_string(), "sceptic".to_string());

    let (_, lines) = started(&hc);

    assert_eq!(lines, [round_line(Role::Reviewer)]);
}

#[test]
fn start_records_the_security_reviewer_by_its_role() {
    let (_, lines) = started(&of_round("security"));

    assert_eq!(lines, [round_line(Role::Security)]);
}

#[test]
fn start_records_the_adversary_by_its_role() {
    let (_, lines) = started(&of_round("adversary"));

    assert_eq!(lines, [round_line(Role::Adversary)]);
}

#[test]
fn start_records_the_review_and_round_of_a_verifier() {
    let (arguments, lines) = started(&of_round("verifier"));

    assert_eq!(
        arguments,
        format!("--session-id {SESSION} -n fix-anchors\u{a0}verifier")
    );
    assert_eq!(lines, [round_line(Role::Verifier)]);
}

/// The title `heelr session` gives the terminal of round 2 of `fix-anchors` with `role`,
/// and with `heelr.reviewer=<reviewer>` when there's one.
fn round_title_of(role: &str, reviewer: Option<&str>) -> Option<String> {
    let mut hc = of_round(role);
    if let Some(reviewer) = reviewer {
        hc.terminals[0]
            .labels
            .insert(REVIEWER_LABEL.to_string(), reviewer.to_string());
    }
    let (arguments, _) = started(&hc);
    arguments
        .split_once(" -n ")
        .map(|(_, title)| title.to_string())
}

#[test]
fn start_titles_each_reviewer_with_its_review_and_then_its_name() {
    let standards = round_title_of("reviewer", None);
    let named = round_title_of("reviewer", Some("sceptic"));
    let security = round_title_of("security", None);
    let adversary = round_title_of("adversary", None);

    assert_eq!(standards.as_deref(), Some("fix-anchors\u{a0}standards"));
    assert_eq!(named.as_deref(), Some("fix-anchors\u{a0}sceptic"));
    assert_eq!(security.as_deref(), Some("fix-anchors\u{a0}security"));
    assert_eq!(adversary.as_deref(), Some("fix-anchors\u{a0}adversary"));
}

/// The title `heelr session` gives the terminal with `role` of round 2 of the review
/// `main`, which starts in `/work`, when `run` was the last delivered there.
fn title_after_delivery(role: &str, run: Option<&str>) -> Option<String> {
    let state = tempfile::tempdir().unwrap();
    let hc = in_terminal(&[
        (ROLE_LABEL, role),
        (REVIEW_LABEL, "main"),
        (ROUND_LABEL, "2"),
    ]);
    let delivered = |_: &Space, folder: &Path| {
        assert_eq!(folder, Path::new("/work"));
        run.map(str::to_string)
    };

    let arguments = start(
        &hc,
        state.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        delivered,
    )
    .unwrap();

    arguments
        .split_once(" -n ")
        .map(|(_, title)| title.to_string())
}

#[test]
fn start_titles_a_reviewer_with_the_run_delivered_where_it_starts_and_not_the_folder() {
    let reviewer = title_after_delivery("reviewer", Some("drover-lost"));
    let security = title_after_delivery("security", Some("drover-lost"));
    let adversary = title_after_delivery("adversary", Some("drover-lost"));

    assert_eq!(reviewer.as_deref(), Some("drover-lost\u{a0}standards"));
    assert_eq!(security.as_deref(), Some("drover-lost\u{a0}security"));
    assert_eq!(adversary.as_deref(), Some("drover-lost\u{a0}adversary"));
}

#[test]
fn start_titles_a_verifier_with_the_run_delivered_where_it_starts_and_not_the_folder() {
    let verifier = title_after_delivery("verifier", Some("drover-lost"));

    assert_eq!(verifier.as_deref(), Some("drover-lost\u{a0}verifier"));
}

#[test]
fn start_titles_a_round_with_its_review_when_no_run_it_can_name_was_delivered() {
    let none = title_after_delivery("security", None);
    let unsafe_name = title_after_delivery("security", Some("drover lost"));

    assert_eq!(none.as_deref(), Some("main\u{a0}security"));
    assert_eq!(unsafe_name.as_deref(), Some("main\u{a0}security"));
}

#[test]
fn start_titles_a_worker_and_the_drover_without_asking_what_was_delivered() {
    let state = tempfile::tempdir().unwrap();
    let asked = |_: &Space, _: &Path| -> Option<String> { panic!("asked what was delivered") };

    let worker = start(
        &worker(),
        state.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        asked,
    )
    .unwrap();
    let drover = start(
        &in_terminal(&[(ROLE_LABEL, "drover")]),
        state.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        asked,
    )
    .unwrap();

    assert_eq!(worker, format!("--session-id {SESSION} -n fix-anchors"));
    assert_eq!(
        drover,
        format!("--session-id {SESSION} -n space\u{a0}drover")
    );
}

#[test]
fn start_titles_a_reflector_after_the_space() {
    let (arguments, _) = started(&in_terminal(&[(ROLE_LABEL, "reflector")]));

    assert_eq!(
        arguments,
        format!("--session-id {SESSION} -n space\u{a0}reflector")
    );
}

#[test]
fn start_gives_a_title_that_a_shell_keeps_as_one_word() {
    let (arguments, _) = started(&of_round("security"));

    let words: Vec<&str> = arguments.split_ascii_whitespace().collect();

    assert_eq!(
        words,
        ["--session-id", SESSION, "-n", "fix-anchors\u{a0}security"]
    );
}

#[test]
fn start_gives_no_title_for_a_run_a_command_line_would_not_keep_whole() {
    let refused = [
        "",
        "fix anchors",
        "fix*",
        "fix?",
        "-fix",
        "$(fix)",
        "fix;ls",
    ];

    for run in refused {
        let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, run)]);
        let (arguments, _) = started(&hc);
        assert_eq!(arguments, format!("--session-id {SESSION}"), "{run:?}");
    }
}

#[test]
fn start_titles_a_run_named_as_a_branch_is() {
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (RUN_LABEL, "feat/Fix_anchors.2")]);

    let (arguments, _) = started(&hc);

    assert_eq!(
        arguments,
        format!("--session-id {SESSION} -n feat/Fix_anchors.2")
    );
}

#[test]
fn start_gives_no_title_to_a_role_that_has_none() {
    let (watch, _) = started(&in_terminal(&[(ROLE_LABEL, "watch")]));
    let (other, _) = started(&in_terminal(&[(ROLE_LABEL, "scribe")]));
    let (worker, _) = started(&in_terminal(&[(ROLE_LABEL, "worker")]));
    let (verifier, _) = started(&in_terminal(&[(ROLE_LABEL, "verifier")]));

    assert_eq!(watch, format!("--session-id {SESSION}"));
    assert_eq!(other, format!("--session-id {SESSION}"));
    assert_eq!(worker, format!("--session-id {SESSION}"));
    assert_eq!(verifier, format!("--session-id {SESSION}"));
}

#[test]
fn start_resumes_the_session_its_terminal_is_labelled_with_and_records_the_terminal() {
    let hc = resumed_worker(OTHER_SESSION);

    let (arguments, lines) = started(&hc);

    assert_eq!(
        arguments,
        format!("--resume {OTHER_SESSION} -n fix-anchors")
    );
    let expected = Session {
        run: Some("fix-anchors".to_string()),
        session: OTHER_SESSION.to_string(),
        ..line(Role::Worker)
    };
    assert_eq!(lines, [expected]);
}

#[test]
fn start_gives_a_resumed_drover_its_title() {
    let hc = in_terminal(&[(ROLE_LABEL, "drover"), (SESSION_LABEL, OTHER_SESSION)]);

    let (arguments, _) = started(&hc);

    assert_eq!(
        arguments,
        format!("--resume {OTHER_SESSION} -n space\u{a0}drover")
    );
}

#[test]
fn start_starts_a_new_session_for_a_label_that_is_not_a_session() {
    let hc = resumed_worker("x; rm -rf ~");

    let (arguments, lines) = started(&hc);

    assert_eq!(arguments, format!("--session-id {SESSION} -n fix-anchors"));
    assert_eq!(
        lines.iter().map(|line| &line.session).collect::<Vec<_>>(),
        [SESSION]
    );
}

#[test]
fn start_adds_a_second_line_for_a_second_session_in_the_same_terminal() {
    let root = tempfile::tempdir().unwrap();
    let hc = worker();

    start(
        &hc,
        root.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        nothing_delivered,
    )
    .unwrap();
    start(
        &hc,
        root.path(),
        Path::new("/work"),
        || OTHER_SESSION.to_string(),
        9,
        nothing_delivered,
    )
    .unwrap();

    let lines = sessions(root.path());
    let recorded: Vec<(&str, u64)> = lines
        .iter()
        .map(|line| (line.session.as_str(), line.at))
        .collect();
    assert_eq!(recorded, [(SESSION, 7), (OTHER_SESSION, 9)]);
}

#[test]
fn start_refuses_a_terminal_without_a_role_and_records_nothing() {
    let root = tempfile::tempdir().unwrap();
    let hc = in_terminal(&[(RUN_LABEL, "fix-anchors")]);

    let result = start(
        &hc,
        root.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        nothing_delivered,
    );

    assert!(matches!(result, Err(Error::NoRole)), "{result:?}");
    assert_eq!(sessions(root.path()), []);
}

#[test]
fn start_refuses_a_process_outside_a_terminal() {
    let root = tempfile::tempdir().unwrap();
    let hc = FakeHc::default();

    let result = start(
        &hc,
        root.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        nothing_delivered,
    );

    assert!(matches!(result, Err(Error::NoRole)), "{result:?}");
}

#[test]
fn session_writes_the_fields_it_has_and_leaves_out_the_rest() {
    let session = Session {
        run: Some("fix-anchors".to_string()),
        ..line(Role::Worker)
    };

    let written = serde_json::to_string(&session).unwrap();

    assert_eq!(
        written,
        format!(
            r#"{{"role":"worker","run":"fix-anchors","address":"t2","agent":"claude-code","session":"{SESSION}","folder":"/work","at":7}}"#
        )
    );
}

#[test]
fn session_reads_a_line_written_before_heelr_session_as_a_workers() {
    let old = format!(r#"{{"run":"fix-anchors","at":7,"session":"{SESSION}","folder":"/work"}}"#);

    let read: Session = serde_json::from_str(&old).unwrap();

    let expected = Session {
        run: Some("fix-anchors".to_string()),
        address: None,
        agent: None,
        ..line(Role::Worker)
    };
    assert_eq!(read, expected);
}

#[test]
fn is_session_id_accepts_only_the_text_of_a_uuid() {
    let refused = [
        "",
        "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b6",
        "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b600",
        "0b9f6a52 7c1e-4d38-9a41-5e2c8f7d3b60",
        "0b9f6a527-c1e-4d38-9a41-5e2c8f7d3b60",
        "0b9f6a5;-7c1e-4d38-9a41-5e2c8f7d3b60",
    ];

    assert!(is_session_id(SESSION));
    for session in refused {
        assert!(!is_session_id(session), "{session:?} was accepted");
    }
}

#[test]
fn last_session_is_the_latest_one_the_run_recorded() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    let record = |run: Option<&str>, session: &str| {
        let session = Session {
            run: run.map(str::to_string),
            session: session.to_string(),
            ..line(Role::Worker)
        };
        space.sessions().append(&session).unwrap();
    };
    record(Some("fix-anchors"), OTHER_SESSION);
    record(Some("fix-anchors"), SESSION);
    record(Some("other-work"), OTHER_SESSION);
    record(None, OTHER_SESSION);

    let last = last_session(&space, "fix-anchors").unwrap();
    let none = last_session(&space, "no-such-run").unwrap();

    assert_eq!(
        last.map(|session| session.session),
        Some(SESSION.to_string())
    );
    assert_eq!(none, None);
}
