use proptest::prelude::*;

use super::*;

/// The example in PLAN.md, which holds every line of the format but `stage` on a done step.
const EXAMPLE: &str = "\
# Anchors that follow their lines

Make a review thread's anchor follow its line when lines are added above it.

base: main
next: docs

- [DONE] `anchor-parse`: Parse anchors from a diff
  - run: anchor-parse
  - approved: 7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3 at 2026-12-11T04:12:09Z
- [ACTIVE] `anchor-move`: Move an anchor when lines are added above it
  - run: anchor-move
  - done when: a thread on line 10 shows on line 12 after two lines are added above it
- `docs`: Document how anchors move
  - stage: Implement
";

/// A route's file with `steps` under a head that says `next`.
fn with(next: &str, steps: &str) -> String {
    format!("# T\n\nWhat for.\n\nbase: main\nnext: {next}\n\n{steps}")
}

#[test]
fn parse_reads_every_line_of_the_format() {
    let route = parse(EXAMPLE).unwrap();

    let expected = Route {
        title: "Anchors that follow their lines".to_string(),
        about: "Make a review thread's anchor follow its line when lines are added above it."
            .to_string(),
        base: "main".to_string(),
        next: Some("docs".to_string()),
        steps: vec![
            Step {
                marker: Some(Marker::Done),
                run: Some("anchor-parse".to_string()),
                approved: Some(Approved {
                    tree: "7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3".to_string(),
                    at: "2026-12-11T04:12:09Z".to_string(),
                }),
                ..Step::new("anchor-parse", "Parse anchors from a diff")
            },
            Step {
                marker: Some(Marker::Active),
                run: Some("anchor-move".to_string()),
                done_when: Some(
                    "a thread on line 10 shows on line 12 after two lines are added above it"
                        .to_string(),
                ),
                ..Step::new(
                    "anchor-move",
                    "Move an anchor when lines are added above it",
                )
            },
            Step {
                stage: Some("Implement".to_string()),
                ..Step::new("docs", "Document how anchors move")
            },
        ],
    };
    assert_eq!(route, expected);
}

#[test]
fn a_route_is_written_as_it_was_read() {
    let marked = with(
        "none",
        "- [READY] `a`: A\n- [BLOCKED] `b`: B\n  - run: b\n  - done when: it's so\n  - stage: Plan\n",
    );

    for text in [EXAMPLE, marked.as_str(), with("none", "").trim_end()] {
        let written = parse(text).unwrap().to_string();

        assert_eq!(written.trim_end(), text.trim_end());
    }
}

#[test]
fn parse_reads_a_file_an_editor_gave_windows_line_ends_and_blank_lines() {
    let edited = EXAMPLE.replace("\n- ", "\n\n- ").replace('\n', "\r\n");

    let route = parse(&edited).unwrap();

    assert_eq!(route.to_string(), EXAMPLE);
}

#[test]
fn parse_names_the_line_it_cannot_read() {
    let head = |text: &str| text.to_string();
    let files = [
        (head(""), 1, "ends before the title"),
        (head("Title\n"), 1, "the title belongs here"),
        (head("# T\n"), 1, "ends before what the space is for"),
        (
            head("# T\n\nFor.\n\nnext: none\n"),
            5,
            "the base branch belongs here",
        ),
        (
            head("# T\n\nFor.\n\nbase: a b\n"),
            5,
            "isn't a branch's name",
        ),
        (
            head("# T\n\nFor.\n\nbase: main\n"),
            5,
            "ends before the next step",
        ),
        (
            with("gone", "- `a`: A\n"),
            6,
            "`gone` isn't a step with no marker",
        ),
        (
            with("a", "- [DONE] `a`: A\n"),
            6,
            "`a` isn't a step with no marker",
        ),
        (
            with("none", "Some words.\n"),
            8,
            "neither a step nor a line of one",
        ),
        (
            with("none", "  - run: a\n"),
            8,
            "neither a step nor a line of one",
        ),
        (with("none", "- [WIP] `a`: A\n"), 8, "`[WIP]` isn't"),
        (with("none", "- a: A\n"), 8, "its id in backticks"),
        (with("none", "- `A`: A\n"), 8, "`A` isn't a step's id"),
        (
            with("none", "- `a`:  A\n"),
            8,
            "starts or ends with white space",
        ),
        (
            with("none", "- `a`: A\n- `a`: B\n"),
            9,
            "`a` is already a step",
        ),
        (
            with("none", "- `a`: A\n  - size: 3\n"),
            9,
            "has no line `size`",
        ),
        (with("none", "- `a`: A\n  - run\n"), 9, "the text is empty"),
        (with("none", "- `a`: A\n  - run: A B\n"), 9, "A B"),
        (
            with("none", "- `a`: A\n  - stage: x\n  - stage: y\n"),
            10,
            "already has a line `stage`",
        ),
        (
            with(
                "none",
                "- `a`: A\n  - approved: 7c1e at 2026-12-11T04:12:09Z\n",
            ),
            9,
            "git tree",
        ),
    ];

    for (text, line, why) in files {
        let fault = parse(&text).unwrap_err();

        assert_eq!(fault.line, line, "{text}: {fault:?}");
        assert!(fault.why.contains(why), "{text}: {fault:?}");
    }
}

#[test]
fn parse_approved_takes_only_a_tree_and_a_utc_time() {
    let tree = "7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3";
    let long = "a".repeat(64);
    let time = "2026-12-11T04:12:09Z";

    let is_read = |tree: &str, at: &str| parse_approved(&format!("{tree} at {at}")).is_some();

    assert!(is_read(tree, time));
    assert!(is_read(&long, time));
    assert!(!is_read(&tree.to_uppercase(), time));
    assert!(!is_read(&tree[1..], time));
    assert!(!is_read(tree, "2026-12-11 04:12:09Z"));
    assert!(!is_read(tree, "2026-12-11T04:12:09Z0"));
    assert!(!is_read(tree, "2026-12-11T0x:12:09Z"));
}

#[test]
fn check_id_takes_kebab_case_of_64_characters_and_never_none() {
    let longest = "a".repeat(64);
    let too_long = "a".repeat(65);

    for id in ["a", "7", "anchor-move-2", longest.as_str()] {
        assert_eq!(check_id(id), Ok(()));
    }
    for id in [
        "", "none", "-a", "a-", "a--b", "A", "a_b", "a b", "a`", "é", &too_long,
    ] {
        assert!(check_id(id).is_err(), "{id}");
    }
}

#[test]
fn check_text_refuses_what_would_not_read_back_as_one_line() {
    for text in [
        "",
        " ",
        " a",
        "a ",
        "a\nb",
        "a\rb",
        "a\tb",
        "a\u{1b}[31m",
        "a\u{2028}b",
    ] {
        assert!(check_text(text).is_err(), "{text:?}");
    }
    for text in ["- [DONE] `b`: B", "`a`", "# a", "next: a", "日本語"] {
        assert_eq!(check_text(text), Ok(()));
    }
}

proptest! {
    /// Any text that's let in reads back, wherever it goes, and makes no step of its own.
    #[test]
    fn a_text_reads_back_or_is_refused(
        text in "(- |  - |# |next: |\\[DONE\\] |`b`: |run: | at |\\n|\\PC|\\PC|\\PC){0,8}",
    ) {
        if check_text(&text).is_err() {
            return Ok(());
        }
        let route = Route {
            title: text.clone(),
            about: text.clone(),
            base: "main".to_string(),
            next: Some("a".to_string()),
            steps: vec![Step {
                done_when: Some(text.clone()),
                stage: Some(text.clone()),
                ..Step::new("a", &text)
            }],
        };

        let read = parse(&route.to_string());

        prop_assert_eq!(read, Ok(route));
    }
}
