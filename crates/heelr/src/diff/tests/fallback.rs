//! What a diff shows when Heelr refuses a settings file.

use std::assert_matches;

use super::*;
use crate::git::fixture::commit_file;
use crate::state::write_whole;
use crate::threads::Group;

/// Three rounds, with F1 in round 1, and F2 in round 3, which only a limit of 3 keeps for the
/// engineer. `project` is the base's `.heelr.json`, and `engineer` the engineer's settings.
fn three_rounds(project: &str, engineer: &str) -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let file = state.path().join("settings.json");
    fs::write(&file, engineer).unwrap();
    let space = Space::own(state.path(), "sp1")
        .unwrap()
        .with_settings(Some(file));
    commit_file(repo.path(), ".heelr.json", project);
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
    for (n, fixes) in [(1, "### F1: must\n"), (2, "fixes"), (3, "### F2: must\n")] {
        fs::write(repo.path().join("more.txt"), format!("round {n}\n")).unwrap();
        review::start(&space, "sp1", repo.path(), None, n.into()).unwrap();
        if n != 2 {
            let line = if n == 1 { 2 } else { 1 };
            let finding = Report {
                line,
                ..a_finding()
            };
            findings::record(&space, repo.path(), None, finding, n.into()).unwrap();
        }
        write_whole(&space.fixes(&name_of(&repo), n), fixes).unwrap();
    }
    (state, repo, space)
}

fn groups(diff: &Diff) -> Vec<(&str, Group)> {
    diff.threads
        .iter()
        .map(|thread| (thread.id.as_str(), thread.group))
        .collect()
}

/// Checks that the diff counts 3 rounds, and says `reason` about `file`.
fn assert_default_rounds(diff: &Diff, file: &str, reason: &str) {
    assert_eq!(
        groups(diff),
        [("F1", Group::Waiting), ("F2", Group::Decide)]
    );
    let line = format!(
        "couldn't read the settings in {file}: {reason}. This review uses the default of 3 rounds, so a finding's state can be wrong."
    );
    assert_eq!(diff.settings_error.as_ref(), Some(&line));
    assert_eq!(diff.to_text().lines().nth(1), Some(line.as_str()));
}

#[test]
fn of_round_uses_settings_it_can_read_and_reports_no_error() {
    let (_state, repo, space) = three_rounds(
        "{}",
        r#"{"review": {"rounds": 5, "layout": "split", "colours": "blue-orange"}}"#,
    );

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.layout, "split");
    assert_eq!(diff.colours, "blue-orange");
    assert_eq!(
        groups(&diff),
        [("F1", Group::Waiting), ("F2", Group::Waiting)]
    );
    assert_eq!(diff.settings_error, None);
}

#[test]
fn of_round_uses_the_defaults_when_heelr_refuses_the_engineers_settings() {
    for (engineer, reason) in [
        (
            r#"{"review": {"rounds": 5, "layout": "wide"}}"#,
            "`review.layout` is \"wide\", and it takes `unified`, `split`, or `auto`",
        ),
        (
            r#"{"news": {"days": 0}, "review": {"rounds": 5, "layout": "split", "colours": "blue-orange"}}"#,
            "`news.days` is 0, and it takes a whole number from 1 up",
        ),
        (
            r#"{"review": {"rounds": 5, "layout": "split", "colours": "blue-orange"},}"#,
            "trailing comma at line 1 column 71",
        ),
    ] {
        let (state, repo, space) = three_rounds("{}", engineer);

        let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

        let file = state.path().join("settings.json");
        assert_eq!(diff.layout, "unified");
        assert_eq!(diff.colours, "green-red");
        assert_default_rounds(&diff, &file.display().to_string(), reason);
    }
}

#[test]
fn of_round_keeps_the_engineers_layout_when_heelr_refuses_a_heelr_json() {
    let (_state, repo, space) = three_rounds(
        r#"{"review": {"rounds": 0}}"#,
        r#"{"review": {"rounds": 5, "layout": "split", "colours": "blue-orange"}}"#,
    );

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.layout, "split");
    assert_eq!(diff.colours, "blue-orange");
    assert_default_rounds(
        &diff,
        &format!("{}:.heelr.json", diff.base),
        "`review.rounds` is 0, and it takes a whole number from 1 up",
    );
}

#[test]
fn of_round_fails_when_a_reviews_file_cannot_be_read_beside_refused_settings() {
    let (_state, repo, space) = three_rounds("{}", "{,}");
    let fixes = space.fixes(&name_of(&repo), 1);
    fs::remove_file(&fixes).unwrap();
    fs::create_dir(&fixes).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]);

    assert_matches!(error_of(&diff), Some(Error::State { path, .. }) if *path == fixes);
}

#[test]
fn of_round_says_no_round_found_nothing_when_heelr_cannot_read_who_reads_it() {
    let (_state, repo, space) = three_rounds("{,}", "{}");
    fs::write(repo.path().join("more.txt"), "round 4\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();
    // The security reviewer never started, and the refused file might turn it off.
    write_whole(
        &space.reviewers(&name_of(&repo), 4),
        "security\nstandards\n",
    )
    .unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 5).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let found: Vec<_> = diff.rounds.iter().map(|it| it.found_nothing).collect();
    assert_eq!(found, [false; 4]);
}
