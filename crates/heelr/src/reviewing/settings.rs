//! What the `.heelr.json` in a round's base says of its review: whether there is one,
//! which reviewers it has, and how many rounds it runs. The work under review can't change
//! its own review, so the file in the folder is never read, and nor is the round's copy. A
//! round reads the commit its rules come from, [`Round::rules_from`].

use std::path::{Path, PathBuf};

use crate::checks;
#[cfg(doc)]
use crate::error::Error;
use crate::findings::{self, Reviewer};
use crate::fixes;
use crate::git;
use crate::review::Round;
use crate::run;
use crate::settings::{self, Key, Set};
use crate::state::Space;

/// Whether reviews are on, by the `.heelr.json` nearest the folder at `prefix` in the
/// commit `base`. The work under review can't turn its own review off, so the file in the
/// folder isn't read.
pub(super) fn reviews_on(root: &Path, prefix: &str, base: &str) -> anyhow::Result<bool> {
    match nearest(root, prefix, base)? {
        Some((text, shown)) => checks::reviews_on(&text, &shown),
        None => Ok(true),
    }
}

/// The text of the `.heelr.json` nearest the folder at `prefix` in the commit `base`, with
/// the name an error gives it.
fn nearest(root: &Path, prefix: &str, base: &str) -> anyhow::Result<Option<(String, PathBuf)>> {
    let folders: Vec<&str> = prefix.split('/').filter(|part| !part.is_empty()).collect();
    for depth in (0..=folders.len()).rev() {
        let mut path = folders[..depth].join("/");
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(checks::FILE);
        if let Some(lines) = git::lines(root, base, &path)? {
            let shown = PathBuf::from(format!("{base}:{path}"));
            return Ok(Some((lines.join("\n"), shown)));
        }
    }
    Ok(None)
}

/// Whether `reviewer` reads `round`, by the
/// `.heelr.json` in the commit its rules come from that's nearest the folder the worktree's run was last
/// delivered in. A round no run was delivered for reads the file at the worktree's top.
/// The work under review can't turn one of its own reviewers off, so the file in the folder
/// isn't read.
pub(super) fn reviewer_on(
    space: &Space,
    round: &Round,
    reviewer: Reviewer,
) -> anyhow::Result<bool> {
    match of_round(space, round)? {
        Some((text, shown)) => checks::reviewer_on(&text, &shown, reviewer.name()),
        None => Ok(true),
    }
}

/// The value of the count `key` for the review that `round` is in, as
/// [`settings::resolve`] gives it: the space's own level, then the `.heelr.json` that
/// [`reviewer_on`] reads, then the engineer's level, then the default. No flag sets it,
/// because the watcher and `heelr review more` or `verify` would disagree.
fn count(space: &Space, round: &Round, key: Key) -> anyhow::Result<u32> {
    let levels = settings::levels(space, run::now())?;
    Ok(settings::count(key, None, &project(space, round)?, &levels))
}

/// How many rounds in a row hand findings back to a worker before the review that `round`
/// is in stops: `review.rounds`, 3 when nothing sets it.
pub(super) fn rounds(space: &Space, round: &Round) -> anyhow::Result<u32> {
    count(space, round, Key::ReviewRounds)
}

/// How many rounds in a row with nothing to fix end the review that `round` is in as
/// ready: `review.clean_rounds`, 1 when nothing sets it.
pub(super) fn clean_rounds(space: &Space, round: &Round) -> anyhow::Result<u32> {
    count(space, round, Key::ReviewCleanRounds)
}

/// How many verifiers vote on each finding of `round`: `review.verifiers`, 1 when nothing
/// sets it.
pub(super) fn verifiers(space: &Space, round: &Round) -> anyhow::Result<u32> {
    count(space, round, Key::ReviewVerifiers)
}

/// How many verifiers `heelr review verify` starts for the latest round of the review of
/// the worktree `folder` is in: what [`verifiers`] gives for that round. The watcher
/// starts as many, so the two agree.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when the worktree has no review, and [`Error::Settings`] when a
/// settings file or `.heelr.json` isn't valid. Returns [`Error::Git`] when git can't read the
/// round's `.heelr.json`, and [`Error::State`] when the space's logs can't be read.
///
/// # Panics
///
/// Panics if `findings::review_of` gives a review with no round. It never does, because it
/// refuses such a review.
pub fn verifiers_in(space: &Space, folder: &Path) -> anyhow::Result<u32> {
    let (_, rounds) = findings::review_of(space, folder)?;
    let latest = rounds
        .last()
        .expect("`review_of` should refuse a review with no round");
    verifiers(space, latest)
}

/// What the `.heelr.json` that [`reviewer_on`] reads for `round` sets.
fn project(space: &Space, round: &Round) -> anyhow::Result<Set> {
    match of_round(space, round)? {
        Some((text, shown)) => Ok(settings::parse(&text, &shown)?),
        None => Ok(Set::default()),
    }
}

/// The text of the `.heelr.json` that's nearest the folder the worktree's run was last
/// delivered in, in the commit the rules of `round` come from, with the name an error gives
/// it. That's the review's base, or a newer commit of a base branch the run merged in.
fn of_round(space: &Space, round: &Round) -> anyhow::Result<Option<(String, PathBuf)>> {
    let folder = fixes::last_folder(space, &round.root)?;
    let prefix = folder
        .and_then(|folder| git::locate(&folder).ok())
        .map_or_else(String::new, |(_, prefix)| prefix);
    nearest(&round.root, &prefix, &round.rules_from(space)?)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::error::Error;
    use crate::error::error_of;
    use crate::review;
    use crate::reviewing::fixture::{commit_settings, delivered, rounds_of};

    /// A delivered run whose round 1 opened after `project` was committed as the
    /// repository's `.heelr.json`, in a space that reads `engineer` as the engineer's
    /// settings. Either can be left out.
    fn round_with(project: Option<&str>, engineer: Option<&str>) -> (TempDir, TempDir, Space) {
        let (state, repo, space) = delivered();
        if let Some(project) = project {
            commit_settings(&repo, project);
        }
        review::start(&space, "sp1", repo.path(), None, 5).unwrap();
        let file = state.path().join("settings.json");
        if let Some(engineer) = engineer {
            crate::settings::fixture::recorded(&file, engineer);
        }
        (state, repo, space.with_settings(Some(file)))
    }

    fn rounds_in(space: &Space, repo: &TempDir) -> anyhow::Result<u32> {
        rounds(space, rounds_of(space, repo).last().unwrap())
    }

    #[test]
    fn rounds_is_three_when_nothing_sets_it() {
        let (_state, repo, space) = round_with(None, None);

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 3);
    }

    #[test]
    fn rounds_reads_the_engineers_settings() {
        let (_state, repo, space) = round_with(None, Some(r#"{"review": {"rounds": 5}}"#));

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 5);
    }

    #[test]
    fn rounds_takes_the_heelr_json_in_the_rounds_base_over_the_engineers() {
        let (_state, repo, space) = round_with(
            Some(r#"{"review": {"rounds": 2}}"#),
            Some(r#"{"review": {"rounds": 5}}"#),
        );

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 2);
    }

    #[test]
    fn clean_rounds_takes_the_base_then_the_engineers_then_one() {
        let (_state, repo, space) = round_with(
            Some(r#"{"review": {"clean_rounds": 2}}"#),
            Some(r#"{"review": {"clean_rounds": 4}}"#),
        );
        let (_state, engineers, theirs) =
            round_with(None, Some(r#"{"review": {"clean_rounds": 4}}"#));
        let (_state, plain, unset) = round_with(None, None);
        let of = |space: &Space, repo: &TempDir| {
            clean_rounds(space, rounds_of(space, repo).last().unwrap()).unwrap()
        };

        assert_eq!(of(&space, &repo), 2);
        assert_eq!(of(&theirs, &engineers), 4);
        assert_eq!(of(&unset, &plain), 1);
    }

    #[test]
    fn verifiers_takes_the_base_then_the_engineers_then_one() {
        let (_state, repo, space) = round_with(
            Some(r#"{"review": {"verifiers": 3}}"#),
            Some(r#"{"review": {"verifiers": 5}}"#),
        );
        let (_state, engineers, theirs) = round_with(None, Some(r#"{"review": {"verifiers": 5}}"#));
        let (_state, plain, unset) = round_with(None, None);
        let of = |space: &Space, repo: &TempDir| {
            verifiers(space, rounds_of(space, repo).last().unwrap()).unwrap()
        };

        assert_eq!(of(&space, &repo), 3);
        assert_eq!(of(&theirs, &engineers), 5);
        assert_eq!(of(&unset, &plain), 1);
    }

    #[test]
    fn verifiers_in_reads_the_latest_round_of_the_folders_review() {
        let (_state, repo, space) = round_with(Some(r#"{"review": {"verifiers": 3}}"#), None);
        let elsewhere = crate::git::fixture::repository();

        let asked = verifiers_in(&space, repo.path()).unwrap();
        let none = verifiers_in(&space, elsewhere.path());

        assert_eq!(asked, 3);
        assert_matches!(error_of(&none), Some(Error::NoReview { .. }));
    }

    #[test]
    fn rounds_takes_the_spaces_own_level_over_the_heelr_json_in_the_base() {
        let (_state, repo, space) = round_with(
            Some(r#"{"review": {"rounds": 2}}"#),
            Some(r#"{"review": {"rounds": 4}}"#),
        );
        let session = settings::Place::session(&space);
        let five = [(Key::ReviewRounds, Some(settings::Value::Count(5)))];
        let engineer = crate::hc::fake::FakeHc::default();
        settings::write(
            &engineer,
            crate::roles::Command::SettingsSet,
            &session,
            &five,
            1,
        )
        .unwrap();

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 5);
    }

    #[test]
    fn rounds_counts_a_session_value_written_by_hand() {
        let (_state, repo, space) = round_with(Some(r#"{"review": {"rounds": 2}}"#), None);
        fs::write(
            space.dir().join("settings.json"),
            r#"{"review": {"rounds": 1}}"#,
        )
        .unwrap();

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 1);
    }

    #[test]
    fn rounds_ignores_a_heelr_json_the_work_under_review_wrote() {
        let (_state, repo, space) = round_with(Some(r#"{"review": {"rounds": 2}}"#), None);
        fs::write(
            repo.path().join(".heelr.json"),
            r#"{"review": {"rounds": 9}}"#,
        )
        .unwrap();

        let rounds = rounds_in(&space, &repo).unwrap();

        assert_eq!(rounds, 2);
    }

    /// A space, a repository whose `main` holds `before` as its `.heelr.json`, and a run's
    /// worktree beside it, which `heelr run start --worktree` made, that writes `own` as its
    /// own. The run's review has had a round,
    /// and then the run merged `main` after `main` committed `after`, and the next round
    /// opened. Any of the three can be left out.
    fn merged_with(
        before: Option<&str>,
        own: Option<&str>,
        after: Option<&str>,
    ) -> (TempDir, TempDir, Space, Round) {
        use crate::git::fixture::{commit_file, run};
        let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        if let Some(before) = before {
            commit_settings(&repo, before);
        }
        let fix = crate::run::fixture::started_with_worktree(&space, repo.path(), "fix", 1).folder;
        commit_file(&fix, "own.txt", "own\n");
        crate::run::fixture::delivered(&space, "fix", &fix, 1);
        review::start(&space, "sp1", &fix, None, 1).unwrap();
        match after {
            Some(after) => commit_settings(&repo, after),
            None => {
                commit_file(repo.path(), "main.txt", "main\n");
            }
        }
        run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
        if let Some(own) = own {
            commit_file(&fix, ".heelr.json", own);
        }
        review::start(&space, "sp1", &fix, None, 2).unwrap();
        let root = crate::git::root(&fix).unwrap();
        let latest = review::rounds(&space, &review::worktree_name(&root), &root)
            .unwrap()
            .pop()
            .unwrap();
        (state, repo, space, latest)
    }

    #[test]
    fn rounds_ignores_a_heelr_json_the_run_committed() {
        let (_state, _repo, space, round) = merged_with(
            Some(r#"{"review": {"rounds": 2}}"#),
            Some(r#"{"review": {"rounds": 9}}"#),
            None,
        );

        let rounds = rounds(&space, &round).unwrap();

        assert_eq!(rounds, 2);
    }

    #[test]
    fn rounds_keeps_the_heelr_json_the_run_started_at_when_a_merge_brings_in_another() {
        let (_state, _repo, space, round) = merged_with(
            Some(r#"{"review": {"rounds": 2}}"#),
            None,
            Some(r#"{"review": {"rounds": 4}}"#),
        );

        let rounds = rounds(&space, &round).unwrap();

        assert_eq!(rounds, 2);
    }

    #[test]
    fn reviewer_on_keeps_a_reviewer_the_runs_own_heelr_json_turns_off() {
        let (_state, _repo, space, round) =
            merged_with(None, Some(r#"{"review": {"security": false}}"#), None);

        let on = reviewer_on(&space, &round, Reviewer::Security).unwrap();

        assert!(on);
    }

    #[test]
    fn reviewer_on_keeps_a_reviewer_a_merge_of_the_base_branch_turns_off() {
        let (_state, _repo, space, round) =
            merged_with(None, None, Some(r#"{"review": {"security": false}}"#));

        let on = reviewer_on(&space, &round, Reviewer::Security).unwrap();

        assert!(on);
    }

    #[test]
    fn rounds_names_the_commit_of_a_heelr_json_it_refuses() {
        let (_state, repo, space) = round_with(Some(r#"{"review": {"rounds": 0}}"#), None);
        let base = rounds_of(&space, &repo).last().unwrap().base.clone();

        let error = rounds_in(&space, &repo).unwrap_err();

        assert_eq!(
            error.to_string(),
            format!(
                "couldn't read the settings in {base}:.heelr.json: `review.rounds` is 0, and it takes a whole number from 1 up"
            )
        );
    }
}
