//! `heelr run start --brief -`: the text it takes, and what's kept when a start is refused.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::run::brief::from_stdin;

/// A brief with what a shell or a text mode would change: quotes, a CRLF, and white space at each end.
const TEXT: &str = "\n# Café\r\n\r\nIt's `$HOME` \\ \"here\"\n\n  done  ";

fn start_from_stdin(
    hc: &FakeHc,
    root: &Path,
    run: &str,
    worktree_from: Option<&Path>,
) -> anyhow::Result<Started> {
    start(
        hc,
        root,
        None,
        run,
        Brief::Stdin(TEXT),
        worktree_from,
        7,
        None,
    )
}

/// The file that the report of a refused start says to pass to `--brief`.
fn kept_file(result: anyhow::Result<Started>) -> PathBuf {
    let report = format!("{:?}", result.unwrap_err());
    let (_, rest) = report.split_once("kept its brief: ").expect(&report);
    PathBuf::from(rest.lines().next().unwrap())
}

fn briefs_of(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(Space::new(root, "sp1").unwrap().briefs())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn from_stdin_gives_the_text_byte_for_byte() {
    let text = from_stdin(TEXT.as_bytes(), false).unwrap();

    assert_eq!(text, TEXT);
}

#[test]
fn from_stdin_refuses_what_holds_no_brief_and_says_what_to_do() {
    let cases: [(&[u8], bool, &str, &str); 4] = [
        (b"", false, "it's empty", "--brief <file>"),
        (b" \r\n", false, "it's empty", "--brief <file>"),
        (b"caf\xe9", false, "it isn't UTF-8", "again as UTF-8"),
        (b"text", true, "it's a terminal", "--brief <file>"),
    ];

    for (input, is_terminal, expected, advice) in cases {
        let result = from_stdin(input, is_terminal);

        assert_matches!(error_of(&result), Some(Error::BriefInput { why }) if *why == expected);
        let said = result.unwrap_err().to_string();
        assert!(said.contains(advice), "{said}");
    }
}

#[test]
fn start_gives_the_worker_the_text_from_stdin_as_its_only_brief() {
    let root = tempfile::tempdir().unwrap();

    let started = start_from_stdin(&drover(), root.path(), "fix-anchors", None).unwrap();

    assert_eq!(fs::read(&started.brief).unwrap(), TEXT.as_bytes());
    assert_eq!(briefs_of(root.path()), [started.brief]);
}

#[test]
fn start_keeps_the_text_from_stdin_when_it_refuses_before_the_copy() {
    let clone = crate::git::fixture::bare_clone();
    let no_template = FakeHc {
        templates: Vec::new(),
        ..drover()
    };
    let cases = [
        ("no template", no_template, "fix-anchors", None),
        ("bad name", drover(), "../Fix", None),
        ("taken worktree", drover(), "main", Some(clone.path())),
    ];

    for (case, hc, run, worktree_from) in cases {
        let root = tempfile::Builder::new().prefix("it's ").tempdir().unwrap();

        let result = start_from_stdin(&hc, root.path(), run, worktree_from);

        let kept = kept_file(result);
        assert_eq!(fs::read(&kept).unwrap(), TEXT.as_bytes(), "{case}");
        assert_eq!(briefs_of(root.path()), [kept], "{case}");
    }
}

#[test]
fn start_keeps_the_text_from_stdin_in_a_paused_space() {
    let root = tempfile::tempdir().unwrap();
    crate::pause::fixture::pause(root.path(), "sp1", 1);

    let result = start_from_stdin(&drover(), root.path(), "fix-anchors", None);

    assert_matches!(error_of(&result), Some(Error::Paused { .. }));
    assert_eq!(fs::read(kept_file(result)).unwrap(), TEXT.as_bytes());
}

#[test]
fn start_keeps_the_text_from_stdin_beside_the_brief_of_a_live_run() {
    let root = tempfile::tempdir().unwrap();
    let live = Space::new(root.path(), "sp1").unwrap().brief("fix-anchors");
    write_whole(&live, "The live run's.\n").unwrap();
    let mut hc = drover();
    hc.terminals.extend(worker().terminals);

    let result = start_from_stdin(&hc, root.path(), "fix-anchors", None);

    assert_matches!(error_of(&result), Some(Error::RunExists { .. }));
    let kept = kept_file(result);
    assert_eq!(fs::read(&kept).unwrap(), TEXT.as_bytes());
    assert_eq!(fs::read_to_string(&live).unwrap(), "The live run's.\n");
    let space = Space::new(root.path(), "sp1").unwrap();
    assert_eq!(crate::run::brief::runs(&space).unwrap(), ["fix-anchors"]);
}

#[test]
fn start_names_the_runs_own_copy_when_hc_cannot_start_the_worker() {
    let root = tempfile::tempdir().unwrap();
    let hc = drover();
    hc.refuse_start.set(true);

    let result = start_from_stdin(&hc, root.path(), "fix-anchors", None);

    assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
    let kept = kept_file(result);
    assert_eq!(fs::read(&kept).unwrap(), TEXT.as_bytes());
    assert_eq!(briefs_of(root.path()), [kept]);
}

#[test]
fn start_says_when_no_space_can_keep_the_text_from_stdin() {
    let root = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        own_address: None,
        ..drover()
    };

    let result = start_from_stdin(&hc, root.path(), "fix-anchors", None);

    let said = result.unwrap_err().to_string();
    assert!(said.starts_with("the brief wasn't kept: "), "{said}");
}
