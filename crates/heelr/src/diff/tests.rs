//! The tests of `heelr review diff`, sorted by what a diff holds.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::findings::Report;
use crate::git::fixture::{repository, run};
use crate::reviewer::fixture::{a_finding, name_of, reviewed};
use crate::settings::fixture::demo_in;

mod brief;
mod comment_rows;
mod expand;
mod fallback;
mod finding_rows;
mod held;
mod own_rows;
mod parse;

fn rows_of(patch: &str) -> Vec<(Kind, Option<u32>, Option<u32>, String)> {
    parse(patch)
        .into_iter()
        .flat_map(|section| section.rows)
        .map(|row| (row.kind, row.old, row.new, row.text))
        .collect()
}

#[test]
fn of_round_says_what_the_round_holds_back() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("work.txt"), "changed\n").unwrap();
    fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();

    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();
    let second = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let note = "1 new file is held back: `.env` (named like a secret). No reviewer reads it. \
                To add a file, run `heelr review start --include <path> --read` in the worktree.";
    assert_eq!(first.held_back_note, None);
    assert_eq!(second.held_back_note.as_deref(), Some(note));
    assert_eq!(second.to_text().lines().nth(1), Some(note));
}

const PATCH: &str = "\
diff --git a/work.txt b/work.txt
index 1111111..2222222 100644
--- a/work.txt
+++ b/work.txt
@@ -3,4 +3,5 @@ fn heading() {
 three
-four
+4
+four and a half
 five

";

fn file(path: &str, rows: Vec<Row>) -> File {
    File {
        change: Change {
            path: path.to_string(),
            old_path: None,
            added: Some(1),
            deleted: Some(0),
        },
        status: Status::Modified,
        binary: false,
        whole: false,
        held: false,
        too_large: false,
        digest: digest(&rows),
        lines: None,
        rows,
    }
}

/// A review with a second round, which adds `more.txt`.
fn two_rounds() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 3).unwrap();
    (state, repo, space)
}

#[test]
fn reading_takes_the_engineers_layout_and_colours_in_a_demo_with_real_agents_alone() {
    let state = tempfile::tempdir().unwrap();
    let file = state.path().join("settings.json");
    // Neither other setting is read, so a wrong one stops nothing.
    let text = r#"{"news": {"days": 0}, "review": {"rounds": 0, "layout": "split", "colours": "blue-orange"}}"#;
    fs::write(&file, text).unwrap();
    let demo = |fake| demo_in(state.path(), "sp1", fake).with_settings(Some(file.clone()));

    let real = reading(&demo(false)).unwrap();
    let fake = reading(&demo(true)).unwrap();
    fs::write(&file, text.replace("split", "wide")).unwrap();
    let wrong = configured(&demo(false), "sp1", &[]).unwrap();

    assert_eq!(real, ["split", "blue-orange"]);
    assert_eq!(fake, ["unified", "green-red"]);
    let said = wrong.settings_error.unwrap();
    assert!(
        said.ends_with("`auto`. This review uses the default layout and colours."),
        "{said}"
    );
}

#[test]
fn of_round_gives_the_layout_the_engineers_settings_name() {
    let (state, repo, space) = reviewed();
    let file = state.path().join("settings.json");
    crate::settings::fixture::recorded(&file, r#"{"review": {"layout": "split"}}"#);
    let space = space.with_settings(Some(file));

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.layout, "split");
}
