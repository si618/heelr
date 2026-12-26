//! The new files a round holds back, and `--include`, which adds one.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::git::held_back::{LARGEST, Why};

/// A space, and a repository with a new file to review beside a new `.env` and a new file
/// over the limit.
fn with_files_to_hold_back() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let large = usize::try_from(LARGEST).unwrap() + 1;
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();
    fs::write(repo.path().join("dump.sql"), vec![b'x'; large]).unwrap();
    let space = space(&state);
    (state, repo, space)
}

fn held(held_back: &[HeldBack]) -> Vec<(&str, Why)> {
    held_back
        .iter()
        .map(|file| (file.path.as_str(), file.why))
        .collect()
}

#[test]
fn start_holds_back_a_secret_and_a_large_file_and_says_so() {
    let (_state, repo, space) = with_files_to_hold_back();

    let review = start(&space, "sp1", repo.path(), None, 7).unwrap();
    let shown = show(&space, "sp1", repo.path()).unwrap();

    let both = [(".env", Why::Secret), ("dump.sql", Why::Large)];
    assert_eq!(paths(&review.files), ["new.txt"]);
    assert_eq!(held(&review.held_back), both);
    assert_eq!(held(&review.round.as_ref().unwrap().held_back), both);
    assert_eq!(held(&shown.held_back), both);
    let note = "2 new files are held back: `.env` (named like a secret), `dump.sql` (1.0 MiB). \
                No reviewer reads them. To add a file, run \
                `heelr review start --include <path> --read` in the worktree.";
    assert_eq!(review.to_text().lines().nth(2), Some(note));
    assert_eq!(shown.to_text().lines().nth(2), Some(note));
}

#[test]
fn start_says_what_it_held_back_when_it_opens_no_round() {
    let (_state, repo, space) = with_files_to_hold_back();
    let first = repo.path().join("new.txt");
    let text = fs::read_to_string(&first).unwrap();
    fs::remove_file(&first).unwrap();

    let none = start(&space, "sp1", repo.path(), None, 7).unwrap();
    fs::write(&first, text).unwrap();
    start(&space, "sp1", repo.path(), None, 8).unwrap();
    fs::write(repo.path().join("id_rsa"), "key\n").unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 9).unwrap();

    assert_eq!(none.outcome, Outcome::NoChanges);
    assert_eq!(none.held_back.len(), 2);
    assert!(
        none.to_text().contains("\n2 new files are held back: "),
        "{}",
        none.to_text()
    );
    assert_eq!(unchanged.outcome, Outcome::Unchanged);
    assert_eq!(unchanged.held_back.len(), 3);
}

#[test]
fn an_included_file_stays_in_every_later_round() {
    let (_state, repo, space) = with_files_to_hold_back();
    let root = git::root(repo.path()).unwrap();
    let deep = repo.path().join("deep");
    fs::create_dir(&deep).unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();

    let include = [PathBuf::from("../dump.sql")];
    let second = start_with(&space, "sp1", &deep, None, &include, 8).unwrap();
    fs::write(repo.path().join("new.txt"), "changed\n").unwrap();
    let third = start(&space, "sp1", repo.path(), None, 9).unwrap();
    let fourth = again(&space, "sp1", &root, 10).unwrap().unwrap();

    assert_eq!(second.outcome, Outcome::Opened);
    assert_eq!(paths(&second.files), ["dump.sql", "new.txt"]);
    assert_eq!(paths(&third.files), ["dump.sql", "new.txt"]);
    assert_eq!(paths(&third.since_last.unwrap()), ["new.txt"]);
    assert_eq!(held(&third.held_back), [(".env", Why::Secret)]);
    assert_eq!(fourth.included, ["dump.sql"]);
    assert_eq!(held(&fourth.held_back), [(".env", Why::Secret)]);
}

#[test]
fn an_include_of_a_file_the_round_has_opens_no_round_and_keeps_it_in_once_it_grows() {
    let (_state, repo, space) = with_files_to_hold_back();
    let grown = fs::read(repo.path().join("dump.sql")).unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();

    let include = [PathBuf::from("new.txt")];
    let included = start_with(&space, "sp1", repo.path(), None, &include, 8).unwrap();
    fs::write(repo.path().join("new.txt"), grown).unwrap();
    let second = start(&space, "sp1", repo.path(), None, 9).unwrap();

    assert_eq!(included.outcome, Outcome::Unchanged);
    assert_eq!(included.round.unwrap().n, 1);
    assert_eq!(paths(&second.files), ["new.txt"]);
    assert_eq!(second.held_back.len(), 2);
    assert_eq!(second.round.unwrap().included, ["new.txt"]);
}

#[test]
fn again_has_a_file_that_an_include_named_without_opening_a_round() {
    let (_state, repo, space) = with_files_to_hold_back();
    let root = git::root(repo.path()).unwrap();
    let grown = fs::read(repo.path().join("dump.sql")).unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let include = [PathBuf::from("new.txt")];
    start_with(&space, "sp1", repo.path(), None, &include, 8).unwrap();
    fs::write(repo.path().join("new.txt"), grown).unwrap();

    let round = again(&space, "sp1", &root, 9).unwrap().unwrap();

    assert_eq!(round.included, ["new.txt"]);
    assert_eq!(round.held_back.len(), 2);
}

#[test]
fn an_include_of_a_committed_file_opens_no_round() {
    let (_state, repo, space) = with_files_to_hold_back();
    run(repo.path(), &["add", "dump.sql"]);
    run(repo.path(), &["commit", "--quiet", "--message", "dump"]);
    start(&space, "sp1", repo.path(), None, 7).unwrap();

    let include = [PathBuf::from("dump.sql")];
    let included = start_with(&space, "sp1", repo.path(), None, &include, 8).unwrap();

    assert_eq!(included.outcome, Outcome::Unchanged);
    assert_eq!(included.round.unwrap().n, 1);
}

#[test]
fn a_file_held_back_after_the_last_round_is_named_until_it_goes() {
    let (_state, repo, space) = with_files_to_hold_back();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let named = || {
        let shown = show(&space, "sp1", repo.path()).unwrap();
        let diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        let named = |text: Option<String>| text.is_some_and(|text| text.contains("`id_rsa`"));
        (
            shown.held_back.len(),
            named(Some(shown.to_text())),
            named(diff.held_back_note),
        )
    };

    let before = named();
    fs::write(repo.path().join("id_rsa"), "key\n").unwrap();
    start(&space, "sp1", repo.path(), None, 8).unwrap();
    let after = named();
    fs::remove_file(repo.path().join("id_rsa")).unwrap();
    start(&space, "sp1", repo.path(), None, 9).unwrap();
    let gone = named();

    assert_eq!(before, (2, false, false));
    assert_eq!(after, (3, true, true));
    assert_eq!(gone, (2, false, false));
}

#[test]
fn start_with_refuses_a_file_git_would_not_add_and_opens_no_round() {
    let (_state, repo, space) = with_files_to_hold_back();
    let root = git::root(repo.path()).unwrap();
    fs::write(repo.path().join(".gitignore"), "*.log\n").unwrap();
    fs::write(repo.path().join("run.log"), "ran\n").unwrap();
    fs::create_dir(repo.path().join("folder")).unwrap();
    fs::write(repo.path().join("folder/one.txt"), "one\n").unwrap();

    for path in ["gone.sql", "run.log", "folder"] {
        let include = [PathBuf::from(path)];
        let result = start_with(&space, "sp1", repo.path(), None, &include, 7);

        assert_matches!(error_of(&result), Some(Error::NotAddable { .. }), "{path}");
    }
    assert_eq!(rounds(&space, &worktree_name(&root), &root).unwrap(), []);
}

#[test]
fn a_round_from_before_heelr_held_files_back_still_reads() {
    let (_state, repo, space) = with_files_to_hold_back();
    let round = start(&space, "sp1", repo.path(), None, 7)
        .unwrap()
        .round
        .unwrap();
    let mut written = serde_json::to_value(&round).unwrap();
    written.as_object_mut().unwrap().remove("held_back");

    let read: Round = serde_json::from_value(written).unwrap();

    assert_eq!(
        read,
        Round {
            held_back: Vec::new(),
            ..round
        }
    );
}
