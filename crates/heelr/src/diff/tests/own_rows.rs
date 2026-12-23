//! The rows and threads of a round whose branch merged its base branch.

use std::path::PathBuf;

use super::*;
use crate::comments::{self, Said};
use crate::git::fixture::{commit_file, run_worktree};

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";

/// A run whose round 2 comes after a merge of `main`, which put a line at the top of
/// `both.txt` and added `merged.txt`. The run changed the last line of `both.txt`.
fn merged_round() -> (TempDir, TempDir, PathBuf, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    commit_file(repo.path(), "both.txt", TEN);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "both.txt", &TEN.replace("10", "ten"));
    review::start(&space, "sp1", &fix, None, 1).unwrap();
    commit_file(repo.path(), "merged.txt", "from main\n");
    commit_file(repo.path(), "both.txt", &format!("top\n{TEN}"));
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    review::start(&space, "sp1", &fix, None, 2).unwrap();
    (state, repo, fix, space)
}

fn changed(diff: &Diff) -> Vec<(&str, Option<u32>, Option<u32>, &str)> {
    let rows = diff.files.iter().flat_map(|file| {
        let path = file.change.path.as_str();
        file.rows.iter().map(move |row| (path, row))
    });
    rows.filter(|(_, row)| matches!(row.kind, Kind::Added | Kind::Removed))
        .map(|(path, row)| (path, row.old, row.new, row.text.as_str()))
        .collect()
}

#[test]
fn of_round_after_a_merge_has_only_the_runs_lines() {
    let (_state, repo, fix, space) = merged_round();
    let main = git::head(repo.path()).unwrap().unwrap();
    let own = [
        ("both.txt", Some(11), None, "10"),
        ("both.txt", None, Some(11), "ten"),
    ];

    let diff = of_round(&space, "sp1", &fix, None, &[]).unwrap();
    let whole = of_round(&space, "sp1", &fix, None, &["both.txt".to_string()]).unwrap();

    assert_eq!(diff.base, main);
    assert_eq!(diff.old_commit, Some(main));
    assert_eq!(diff.merged_note, None);
    assert_eq!(changed(&diff), own);
    assert_eq!(changed(&whole), own);
    assert_eq!(diff.files[0].lines, Some(11));
}

#[test]
fn of_round_puts_a_comment_on_the_old_side_on_the_line_it_shows() {
    let (_state, repo, fix, space) = merged_round();
    let main = git::head(repo.path()).unwrap().unwrap();
    let said = Said {
        file: Some("both.txt".to_string()),
        line: Some(11),
        side: Side::Old,
        body: "why?".to_string(),
        ..Said::default()
    };

    let commented = comments::add(&space, &fix, said.clone(), 3).unwrap();
    let past = comments::add(
        &space,
        &fix,
        Said {
            line: Some(12),
            ..said
        },
        3,
    );
    let diff = of_round(&space, "sp1", &fix, None, &[]).unwrap();

    assert_eq!(commented.comment.code.as_deref(), Some("10"));
    let row = diff.files[0].rows.iter().find(|row| row.old == Some(11));
    assert_eq!(row.unwrap().threads, ["C1"]);
    assert_eq!(
        commented.comment.to_line(),
        format!("C1 at both.txt:11 in `{}`: why?", &main[..10])
    );
    assert_eq!(
        comments::place(&commented.comment, 2),
        format!("`both.txt:11`, in the file as `{main}` has it, a commit your branch merged in")
    );
    let refused = format!("{:#}", past.unwrap_err());
    let holder = format!("has 11 lines in `{main}`, which round 2 is compared with");
    assert!(refused.contains(&holder), "{refused}");
}

#[test]
fn of_round_lists_a_thread_on_a_file_it_leaves_out() {
    let (_state, _repo, fix, space) = merged_round();
    let report = Report {
        file: "merged.txt".to_string(),
        line: 1,
        ..a_finding()
    };
    findings::record(&space, &fix, None, report, 3).unwrap();

    let diff = of_round(&space, "sp1", &fix, None, &[]).unwrap();

    assert_eq!(diff.threads.len(), 1);
    assert_eq!(diff.unplaced, ["F1"]);
    let text = diff.to_text();
    let (_, listed) = text.split_once("on a line the diff doesn't show").unwrap();
    assert!(listed.contains("at merged.txt:1"), "{text}");
}

#[test]
fn of_round_opens_a_round_written_before_heelr_recorded_what_it_compares_with() {
    let (_state, _repo, fix, space) = merged_round();
    let log = space.review("fix").path().to_path_buf();
    let written = fs::read_to_string(&log).unwrap();
    let before: Vec<String> = written
        .lines()
        .map(|line| {
            let mut round: serde_json::Value = serde_json::from_str(line).unwrap();
            round.as_object_mut().unwrap().remove("own_from");
            round.to_string() + "\n"
        })
        .collect();
    fs::write(&log, before.concat()).unwrap();

    let diff = of_round(&space, "sp1", &fix, None, &[]).unwrap();

    // Its old side's lines are still counted in the base, as its comments' are.
    let own = [
        ("both.txt", None, Some(1), "top"),
        ("both.txt", Some(10), None, "10"),
        ("both.txt", None, Some(11), "ten"),
        ("merged.txt", None, Some(1), "from main"),
    ];
    assert_eq!(changed(&diff), own);
    let note = "The branch merged `main`, so this list can hold merged work, and can leave out a file the run put back as it was.";
    assert_eq!(diff.merged_note.as_deref(), Some(note));
    assert_eq!(diff.old_commit, None);
    assert_eq!(diff.to_text().lines().nth(1), Some(note));
}

#[test]
fn of_round_after_a_merge_counts_a_rounds_size_as_the_files_it_shows() {
    let (_state, _repo, fix, space) = merged_round();
    fs::write(fix.join("both.txt"), format!("top\n{TEN}more\n")).unwrap();
    fs::write(fix.join("own.txt"), "one\ntwo\n").unwrap();
    review::start(&space, "sp1", &fix, None, 3).unwrap();

    let shown = [1, 2, 3].map(|n| {
        let diff = of_round(&space, "sp1", &fix, Some(n), &[]).unwrap();
        (diff.files.len(), changed(&diff).len())
    });
    let latest = of_round(&space, "sp1", &fix, None, &[]).unwrap();

    let listed: Vec<_> = latest.rounds.iter().map(|it| (it.files, it.grew)).collect();
    assert_eq!(shown, [(1, 2), (1, 2), (2, 3)]);
    assert_eq!(
        listed,
        [(Some(1), None), (Some(1), Some(0)), (Some(2), Some(1))]
    );
}
