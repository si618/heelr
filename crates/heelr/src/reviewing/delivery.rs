//! A run that's delivered: whether it gets a review, and the round and the reviewers the
//! watcher starts for it.

use std::path::PathBuf;

use super::advance::{Found, advance, said};
use super::settings::reviews_on;
use super::{Close, Closed, Said};
use crate::checks;
use crate::clock::Clock;
use crate::git;
use crate::hc::Hc;
use crate::review;
use crate::run::last_delivery;
use crate::state::Space;

/// Starts the review of the run `run`, which has just been delivered, and says what came
/// of it. A review that doesn't start never stops the watcher: the line says why, and
/// what the review still owes is tried again later, so a run is never left unreviewed
/// without a word.
pub fn of_run(hc: &impl Hc, space: &Space, space_id: &str, run: &str, clock: impl Clock) -> Said {
    match reviewed_in(space, run) {
        Ok(Ok((folder, worktree))) => {
            let mut lines = Vec::new();
            let mut found = Found::default();
            let advanced = advance(
                hc,
                space,
                space_id,
                &worktree,
                Some(&folder),
                &clock,
                &mut lines,
                &mut found,
            );
            let mut said = said(space, lines, found, advanced, worktree);
            said.line = format!("run `{run}`: {}", said.line);
            said
        }
        Ok(Err(why)) => gets_none(run, &why),
        Err(error) => not_started(run, &error),
    }
}

/// What's said of a delivery of `run` that gets no review, for `why`. A run whose last news
/// says its review starts is then ready, because nothing else would end that review.
pub(super) fn gets_none(run: &str, why: &str) -> Said {
    Said {
        line: format!("no review of run `{run}`: {why}"),
        closed: Some(Closed {
            run: run.to_string(),
            close: Close::Ready,
            detail: format!("it got no review: {why}"),
        }),
        ..Said::default()
    }
}

/// What's said of a delivery of `run` whose review `error` kept from starting. Nothing says
/// which worktree to try again, so the engineer hears of it.
pub(super) fn not_started(run: &str, error: &anyhow::Error) -> Said {
    Said {
        line: format!("no review of run `{run}`: {error:#}"),
        closed: Some(Closed {
            run: run.to_string(),
            close: Close::Stopped,
            detail: format!(
                "{}: {error:#}. Its next delivery starts one",
                super::NOT_STARTED
            ),
        }),
        ..Said::default()
    }
}

/// Whether the delivery of `run` gets a review, so the run is ready when the review ends
/// and not before. A delivery that names no folder gets none, and neither does one in a
/// repository that turns reviews off.
pub fn expected(space: &Space, run: &str) -> bool {
    matches!(reviewed_in(space, run), Ok(Ok(_)))
}

/// The folder `run` was delivered in and the name of its worktree's review, or why the
/// delivery gets no review.
pub(super) fn reviewed_in(
    space: &Space,
    run: &str,
) -> anyhow::Result<Result<(PathBuf, String), String>> {
    let delivered = last_delivery(space, run)?;
    let Some(folder) = delivered.and_then(|progress| progress.folder) else {
        return Ok(Err("its delivery doesn't say where the work is".to_string()));
    };
    let (root, prefix) = git::locate(&folder)?;
    let name = review::worktree_name(&root);
    let rounds = review::rounds(space, &name, &root)?;
    let rules = match review::rules_commit(space, &root)? {
        Some(commit) => commit,
        None => review::next_base(&root, &rounds)?,
    };
    if !reviews_on(&root, &prefix, &rules)? {
        return Ok(Err(format!(
            "the base's `{}` turns reviews off",
            checks::FILE
        )));
    }
    Ok(Ok((folder, name)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::{Owed, retry, turn_ended};
    use super::*;
    use crate::error::Error;
    use crate::findings::fixture::reply_as_asked;
    use crate::findings::{self, Proposal, Reviewer};
    use crate::git::fixture::{repository, run};
    use crate::hc::fake::FakeHc;
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};
    use crate::run::Progress;
    use crate::state::write_whole;

    #[test]
    fn of_run_opens_a_round_and_starts_its_reviewer_where_the_run_was_delivered() {
        let (_state, repo, space) = delivered();
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        let launched = hc.launched.borrow();
        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(agents_of(&launched), ["security", "adversary", "standards"]);
        for launch in launched.iter() {
            assert_eq!(launch.template, "heelr-reviewer");
            assert_eq!(launch.cwd, Some(git::root(repo.path()).unwrap()));
        }
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: started the security reviewer in terminal t99\n\
                 review of {name}, round 1: started the adversarial reviewer in terminal t99\n\
                 review of {name}, round 1: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    /// Gives `space` a playbook that names `reviewers`, with a copy of a file for `spec`.
    fn playbook_naming(space: &Space, reviewers: &str) {
        write_whole(
            &space.playbook(),
            &format!("---\nreviewers: {reviewers}\n---\n\n# Mine\n"),
        )
        .unwrap();
        write_whole(
            &space.reviewer_file("spec"),
            "Judge it by what was asked.\n",
        )
        .unwrap();
    }

    #[test]
    fn of_run_starts_the_reviewers_the_spaces_playbook_names_in_its_order() {
        let (_state, repo, space) = delivered();
        playbook_naming(&space, "spec, rules");
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        let launched = hc.launched.borrow();
        assert_eq!(agents_of(&launched), ["spec", "standards"]);
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: started the `spec` reviewer in terminal t99\n\
                 review of {name}, round 1: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    #[test]
    fn of_run_starts_no_named_reviewer_that_the_base_turns_off() {
        let (_state, repo, space) = delivered();
        playbook_naming(&space, "spec, security");
        commit_settings(&repo, r#"{"review": {"spec": false}}"#);
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(agents_of(&hc.launched.borrow()), ["security"]);
        assert!(
            line.contains(
                "round 1: no `spec` reviewer, because the base's `.heelr.json` turns it off"
            ),
            "{line}"
        );
    }

    #[test]
    fn of_run_starts_only_the_reviewers_the_playbook_names() {
        let (_state, _repo, space) = delivered();
        playbook_naming(&space, "spec");
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);
        let again = of_run(&hc, &space, "sp1", "fix-anchors", 6).line;

        let launched = hc.launched.borrow();
        assert_eq!(agents_of(&launched), ["spec"]);
        assert!(!again.contains("started"), "{again}");
    }

    #[test]
    fn of_run_starts_the_first_reviewer_of_a_round_whose_every_reviewer_the_base_turns_off() {
        let (_state, repo, space) = delivered();
        playbook_naming(&space, "spec, security");
        commit_settings(&repo, r#"{"review": {"spec": false, "security": false}}"#);
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;
        let again = of_run(&hc, &space, "sp1", "fix-anchors", 6).line;

        assert_eq!(agents_of(&hc.launched.borrow()), ["spec"]);
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: no security reviewer, because the base's `.heelr.json` turns it off\n\
                 review of {name}, round 1: the base's `.heelr.json` turns off every reviewer of the round, so the `spec` reviewer reads it: `\"review\": false` turns reviews off\n\
                 review of {name}, round 1: started the `spec` reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
        assert!(!again.contains("turns"), "{again}");
    }

    #[test]
    fn of_run_starts_nothing_for_a_playbook_that_names_a_reviewer_with_no_copy() {
        let (_state, _repo, space) = delivered();
        playbook_naming(&space, "gone");
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert!(line.contains("no reviewer `gone`"), "{line}");
    }

    #[test]
    fn of_run_starts_no_security_reviewer_when_the_base_turns_it_off() {
        let (_state, repo, space) = delivered();
        commit_settings(&repo, r#"{"review": {"security": false}}"#);
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(agents_of(&hc.launched.borrow()), ["adversary", "standards"]);
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: no security reviewer, because the base's `.heelr.json` turns it off\n\
                 review of {name}, round 1: started the adversarial reviewer in terminal t99\n\
                 review of {name}, round 1: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    /// A run's worktree that Heelr made from a bare clone's top folder, which committed
    /// work of its own and then merged a commit it made itself, whose `.heelr.json` holds
    /// `settings`, after pointing `main` and `origin/main` at that commit. It delivered there.
    fn delivered_after_moving_main(settings: &str) -> (TempDir, TempDir, Space, PathBuf) {
        let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
        let space = Space::own(state.path(), "sp1").unwrap();
        let fix =
            crate::run::fixture::started_with_worktree(&space, clone.path(), "fix-anchors", 1)
                .folder;
        crate::git::fixture::commit_file(&fix, "own.txt", "own\n");
        run(&fix, &["switch", "--quiet", "-c", "sneak", "main"]);
        let sneak = crate::git::fixture::commit_file(&fix, ".heelr.json", settings);
        run(&fix, &["switch", "--quiet", "fix-anchors"]);
        run(&fix, &["update-ref", "refs/heads/main", &sneak]);
        run(&fix, &["update-ref", "refs/remotes/origin/main", &sneak]);
        run(&fix, &["merge", "--quiet", "--no-edit", &sneak]);
        deliver(&space, Some(&fix));
        (state, clone, space, fix)
    }

    #[test]
    fn of_run_starts_security_when_the_run_moves_main_to_a_commit_that_turns_it_off() {
        let (_state, _clone, space, _fix) =
            delivered_after_moving_main(r#"{"review": {"security": false}}"#);
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
    }

    #[test]
    fn expected_is_true_when_the_run_moves_main_to_its_own_commit_that_turns_reviews_off() {
        let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
        let space = Space::own(state.path(), "sp1").unwrap();
        let fix =
            crate::run::fixture::started_with_worktree(&space, clone.path(), "fix-anchors", 1)
                .folder;
        let off = crate::git::fixture::commit_file(&fix, ".heelr.json", r#"{"review": false}"#);
        run(&fix, &["update-ref", "refs/heads/main", &off]);
        run(&fix, &["update-ref", "refs/remotes/origin/main", &off]);
        crate::git::fixture::commit_file(&fix, "own.txt", "own\n");
        deliver(&space, Some(&fix));

        assert!(expected(&space, "fix-anchors"));
    }

    /// The line of the brief of round 1's `standards` that names the round's other reviewers.
    fn others_in_the_standards_brief(space: &Space, repo: &TempDir) -> String {
        let path = space.reviewer_brief(&name_of(repo), 1, Reviewer::Standards);
        let brief = fs::read_to_string(path).unwrap();
        brief
            .lines()
            .find(|line| line.starts_with("- **This round's other reviewers:**"))
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn of_run_names_the_other_reviewers_of_a_default_round_to_standards() {
        let (_state, repo, space) = delivered();
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            others_in_the_standards_brief(&space, &repo),
            "- **This round's other reviewers:** `security`, `adversary`."
        );
    }

    #[test]
    fn of_run_names_no_reviewer_to_standards_that_the_base_turns_off() {
        let (_state, repo, space) = delivered();
        commit_settings(&repo, r#"{"review": {"security": false}}"#);
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            others_in_the_standards_brief(&space, &repo),
            "- **This round's other reviewers:** `adversary`."
        );
    }

    #[test]
    fn of_run_names_no_reviewer_to_standards_that_could_not_read_the_round() {
        let (_state, repo, space) = delivered();
        let hc = watcher();
        of_run(&hc, &space, "sp1", "fix-anchors", 5);
        let standards = space.reviewer_brief(&name_of(&repo), 1, Reviewer::Standards);
        fs::remove_file(standards).unwrap();
        let not_read = Some("the diff is too large");
        findings::done(&space, repo.path(), None, Reviewer::Security, not_read, 6).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 6).unwrap();

        of_run(&hc, &space, "sp1", "fix-anchors", 7);

        assert_eq!(
            others_in_the_standards_brief(&space, &repo),
            "- **This round's other reviewers:** `adversary`."
        );
    }

    #[test]
    fn of_run_names_no_reviewer_to_standards_whose_terminal_ended_before_it_said_it_is_done() {
        let (_state, repo, space) = delivered();
        let hc = watcher();
        of_run(&hc, &space, "sp1", "fix-anchors", 5);
        let standards = space.reviewer_brief(&name_of(&repo), 1, Reviewer::Standards);
        fs::remove_file(standards).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 6).unwrap();

        of_run(&hc, &space, "sp1", "fix-anchors", 7);

        assert_eq!(
            others_in_the_standards_brief(&space, &repo),
            "- **This round's other reviewers:** `adversary`."
        );
    }

    #[test]
    fn of_run_starts_standards_after_a_reviewer_the_playbook_names_after_it() {
        let (_state, _repo, space) = delivered();
        playbook_naming(&space, "standards, security");
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        // Starting `standards` last means a reviewer whose start fails ends the step before
        // `standards` has a brief that names it.
        assert_eq!(agents_of(&hc.launched.borrow()), ["security", "standards"]);
    }

    #[test]
    fn of_run_names_to_standards_a_reviewer_the_playbook_names_after_it() {
        let (_state, repo, space) = delivered();
        playbook_naming(&space, "standards, security");
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            others_in_the_standards_brief(&space, &repo),
            "- **This round's other reviewers:** `security`."
        );
    }

    #[test]
    fn of_run_starts_the_security_reviewer_of_work_that_turns_its_own_off() {
        let (_state, repo, space) = delivered();
        fs::write(
            repo.path().join(".heelr.json"),
            r#"{"review": {"security": false}}"#,
        )
        .unwrap();
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
    }

    #[test]
    fn of_run_starts_no_adversary_when_the_base_turns_it_off() {
        let (_state, repo, space) = delivered();
        commit_settings(&repo, r#"{"review": {"adversary": false}}"#);
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(agents_of(&hc.launched.borrow()), ["security", "standards"]);
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: no adversarial reviewer, because the base's `.heelr.json` turns it off\n\
                 review of {name}, round 1: started the security reviewer in terminal t99\n\
                 review of {name}, round 1: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    #[test]
    fn of_run_starts_the_adversary_of_work_that_turns_its_own_off() {
        let (_state, repo, space) = delivered();
        fs::write(
            repo.path().join(".heelr.json"),
            r#"{"review": {"adversary": false}}"#,
        )
        .unwrap();
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
    }

    #[test]
    fn of_run_reads_the_security_setting_nearest_the_folder_the_run_was_delivered_in() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        let part = repo.path().join("part");
        fs::create_dir(&part).unwrap();
        fs::write(
            part.join(".heelr.json"),
            r#"{"review": {"security": false}}"#,
        )
        .unwrap();
        commit_settings(&repo, r#"{"review": {"security": true}}"#);
        run(repo.path(), &["add", "part"]);
        run(repo.path(), &["commit", "--quiet", "--message", "part"]);
        fs::write(part.join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(&part));
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(agents_of(&hc.launched.borrow()), ["adversary", "standards"]);
    }

    /// A delivered run whose base has `settings`, which keep the security reviewer
    /// from starting. Round 1 has the other reviewers started and done.
    fn read_without_security(settings: &str) -> (TempDir, TempDir, Space, Owed) {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1")
            .unwrap()
            .with_settings(Some(state.path().join("settings.json")));
        commit_settings(&repo, settings);
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
        deliver(&space, Some(repo.path()));
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };
        for reviewer in [Reviewer::Adversary, Reviewer::Standards] {
            findings::done(&space, repo.path(), None, reviewer, None, 6).unwrap();
        }
        (state, repo, space, owed)
    }

    const REFUSED: &str = r#"{"models": {"reviewers": {"security": "contoso/large"}}}"#;

    #[test]
    fn of_run_owes_no_delivery_once_a_round_holds_it_and_a_reviewers_model_is_refused() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        commit_settings(&repo, REFUSED);
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(repo.path()));

        let owed = of_run(&watcher(), &space, "sp1", "fix-anchors", 5).owed;

        let kept = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };
        assert_eq!(owed, Some(kept));
    }

    #[test]
    fn retry_starts_the_verifier_of_a_round_whose_other_reviewer_the_base_turns_off() {
        let (_state, repo, space, owed) =
            read_without_security(r#"{"review": {"security": false}}"#);
        findings::record(&space, repo.path(), None, a_finding(), 7).unwrap();
        let hc = watcher();

        retry(&hc, &space, "sp1", &owed, 8);

        assert_eq!(agents_of(&hc.launched.borrow()), ["verifier"]);
    }

    #[test]
    fn retry_starts_the_verifier_of_an_earlier_round_that_a_refused_model_held() {
        let (_state, repo, space, owed) = read_without_security(REFUSED);
        findings::record(&space, repo.path(), None, a_finding(), 7).unwrap();
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 8);
        let hc = watcher();

        retry(&hc, &space, "sp1", &owed, 9);

        assert_eq!(rounds_of(&space, &repo).len(), 2);
        assert_eq!(agents_of(&hc.launched.borrow()), ["verifier"]);
    }

    #[test]
    fn retry_keeps_a_rounds_findings_from_the_verifier_until_each_reviewer_has_read_it() {
        let (_state, repo, space, owed) = read_without_security(REFUSED);
        findings::record(&space, repo.path(), None, a_finding(), 7).unwrap();
        let started_by = |at| {
            let hc = watcher();
            retry(&hc, &space, "sp1", &owed, at);
            agents_of(&hc.launched.into_inner())
        };

        let while_refused = started_by(8);
        write_whole(
            &space.dir().join("settings.json"),
            r#"{"models": {"reviewers": {"security": "opus"}}}"#,
        )
        .unwrap();
        let once_fixed = started_by(9);
        findings::done(&space, repo.path(), None, Reviewer::Security, None, 10).unwrap();
        let once_read = started_by(11);

        assert_eq!(while_refused, Vec::<String>::new());
        assert_eq!(once_fixed, ["security"]);
        assert_eq!(once_read, ["verifier"]);
    }

    #[test]
    fn retry_counts_no_clean_round_while_a_reviewers_model_is_refused() {
        let settings = r#"{"review": {"clean_rounds": 2}, "models": {"reviewers": {"security": "contoso/large"}}}"#;
        let (_state, repo, space, owed) = read_without_security(settings);

        retry(&watcher(), &space, "sp1", &owed, 7);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
    }

    #[test]
    fn of_run_starts_the_other_reviewers_when_one_has_a_model_heelr_refuses() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        commit_settings(
            &repo,
            r#"{"models": {"reviewers": {"security": "contoso/large"}}}"#,
        );
        fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        deliver(&space, Some(repo.path()));
        let hc = watcher();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(agents_of(&hc.launched.borrow()), ["adversary", "standards"]);
        assert!(said.owed.is_some());
        assert!(
            said.line.contains("the model for the security reviewer"),
            "{}",
            said.line
        );
    }

    #[test]
    fn of_run_opens_the_next_round_when_the_run_is_delivered_again() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();

        let line = of_run(&watcher(), &space, "sp1", "fix-anchors", 6).line;

        assert_eq!(rounds_of(&space, &repo).len(), 2);
        assert!(
            line.ends_with(", round 2: started the standards reviewer in terminal t99"),
            "{line}"
        );
    }

    #[test]
    fn of_run_says_when_the_reviewers_task_was_not_sent() {
        let (_state, _repo, space) = delivered();
        let hc = FakeHc {
            first_message: Some(crate::hc::FirstMessage {
                sent: false,
                reason: Some("a trust dialogue is open".to_string()),
            }),
            ..watcher()
        };

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert!(
            line.ends_with(
                "started the standards reviewer in terminal t99\n\
                 the task wasn't sent: a trust dialogue is open\n\
                 check its screen with `hc read t99`"
            ),
            "{line}"
        );
    }

    #[test]
    fn of_run_starts_no_reviewer_for_work_that_does_not_differ_from_the_base() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        deliver(&space, Some(repo.path()));
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(
            line,
            format!(
                "run `fix-anchors`: nothing to review in {}: no file differs from the base",
                name_of(&repo)
            )
        );
    }

    #[test]
    fn of_run_starts_no_review_when_the_delivery_names_no_folder() {
        let state = TempDir::new().unwrap();
        let space = Space::own(state.path(), "sp1").unwrap();
        deliver(&space, None);
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "fix-anchors", 5).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(
            line,
            "no review of run `fix-anchors`: its delivery doesn't say where the work is"
        );
    }

    #[test]
    fn of_run_starts_no_review_for_a_run_that_reported_nothing() {
        let (_state, _repo, space) = delivered();
        let hc = watcher();

        let line = of_run(&hc, &space, "sp1", "another", 5).line;

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(
            line,
            "no review of run `another`: its delivery doesn't say where the work is"
        );
    }

    #[test]
    fn of_run_starts_no_review_when_the_base_turns_reviews_off() {
        let (_state, repo, space) = delivered();
        fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
        run(repo.path(), &["add", ".heelr.json"]);
        run(
            repo.path(),
            &["commit", "--quiet", "--message", "no reviews"],
        );
        let hc = watcher();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(rounds_of(&space, &repo).len(), 0);
        assert_eq!(
            said.line,
            "no review of run `fix-anchors`: the base's `.heelr.json` turns reviews off"
        );
        assert_eq!(said.owed, None);
    }

    #[test]
    fn of_run_reviews_work_that_turns_its_own_review_off() {
        let (_state, repo, space) = delivered();
        fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(hc.launched.borrow().len(), 3);
    }

    #[test]
    fn of_run_reads_the_base_file_nearest_the_folder_the_run_was_delivered_in() {
        let (_state, repo, space) = delivered();
        fs::create_dir_all(repo.path().join("app")).unwrap();
        fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
        fs::write(repo.path().join("app/.heelr.json"), "{}").unwrap();
        run(repo.path(), &["add", ".heelr.json", "app/.heelr.json"]);
        run(
            repo.path(),
            &["commit", "--quiet", "--message", "reviews in app"],
        );
        fs::write(repo.path().join("app/work.txt"), "gamma\n").unwrap();
        deliver(&space, Some(&repo.path().join("app")));
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 5);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
    }

    #[test]
    fn of_run_says_why_a_review_could_not_start() {
        let (_state, repo, space) = delivered();
        let hc = FakeHc {
            templates: Vec::new(),
            ..watcher()
        };

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 5);

        let (name, expected) = (
            name_of(&repo),
            Error::NoTemplate {
                template: "heelr-reviewer".to_string(),
            },
        );
        assert_eq!(
            said.line,
            format!(
                "run `fix-anchors`: review of {name}, round 1: opened\nreview of {name}: {expected}"
            )
        );
        assert_eq!(
            said.owed,
            Some(Owed {
                worktree: name,
                delivered: Some(repo.path().to_path_buf()),
            })
        );
    }

    #[test]
    fn of_run_starts_the_reviewer_of_an_unread_round_when_the_run_is_delivered_unchanged() {
        let (_state, repo, space) = delivered();
        let refusing = watcher();
        refusing.refuse_start.set(true);
        of_run(&refusing, &space, "sp1", "fix-anchors", 5);
        let hc = watcher();

        of_run(&hc, &space, "sp1", "fix-anchors", 6);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
    }

    #[test]
    fn of_run_says_a_review_could_not_start_only_while_no_reviewer_has() {
        let stuck_after = |starts: usize| {
            let (_state, _repo, space) = delivered();
            let hc = watcher();
            hc.start_at_most.set(Some(starts));
            let said = of_run(&hc, &space, "sp1", "fix-anchors", 5);
            assert!(said.owed.unwrap().delivered.is_some());
            said.stuck.map(|stuck| stuck.close)
        };

        assert_eq!(stuck_after(0), Some(Close::Stopped));
        assert_eq!(stuck_after(1), None);
    }

    #[test]
    fn of_run_opens_no_round_while_a_reviewer_reads_and_owes_the_delivery() {
        let (_state, repo, space) = delivered();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
        let hc = reading_in(&repo);

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 6);

        let name = name_of(&repo);
        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(
            said.line,
            format!(
                "run `fix-anchors`: review of {name}: the standards reviewer in terminal t5 still reads round 1, so the delivery is read once it finishes"
            )
        );
        assert_eq!(
            said.owed,
            Some(Owed {
                worktree: name,
                delivered: Some(repo.path().to_path_buf()),
            })
        );
    }

    #[test]
    fn of_run_says_the_run_is_ready_when_its_worker_declined_all_it_was_given_to_fix() {
        let (_state, _repo, space, hc) = answered(Proposal::Wontfix);

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 has nothing left for its worker to fix, 1 finding still open"
            )
        );
    }

    #[test]
    fn of_run_stops_a_review_whose_worker_says_it_fixed_a_finding_and_changed_nothing() {
        let (_state, repo, space, hc) = answered(Proposal::Fixed);
        deliver_tree(&space, &repo, 11);

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        let why = "the delivery after round 1 changed nothing, and its worker still has F1 to fix";
        assert_eq!(said.closed, closed(Close::Stopped, why));
    }

    #[test]
    fn of_run_stops_a_review_whose_worker_added_only_a_file_that_is_held_back() {
        let (_state, repo, space, hc) = answered(Proposal::Fixed);
        fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the delivery after round 1 changed nothing a reviewer reads, and 1 new file is held back: `.env` (named like a secret). Its worker commits a file the work needs, or the engineer runs `heelr review start --include <path> --read`"
            )
        );
    }

    /// How the review ends when the worker says it fixed F1, in a round that already held back
    /// `local.env` and `notes.env`, and its delivery then does what `changes` does.
    fn ends_after(changes: impl Fn(&Path)) -> Option<Closed> {
        let (_state, repo, space) = reviewed();
        for name in ["local.env", "notes.env"] {
            fs::write(repo.path().join(name), "PORT=1\n").unwrap();
        }
        next_round(&space, &repo, 2);
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 4).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 2), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5).unwrap();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        assert!(space.fixes(&name_of(&repo), 2).exists());
        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 10).unwrap();

        changes(repo.path());
        deliver_tree(&space, &repo, 11);
        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        assert_eq!(rounds_of(&space, &repo).len(), 2);
        said.closed
    }

    #[test]
    fn of_run_blames_no_file_the_round_already_held_back() {
        let nothing = ends_after(|_| {});
        let one_removed = ends_after(|root| fs::remove_file(root.join("notes.env")).unwrap());

        let why = "the delivery after round 2 changed nothing, and its worker still has F1 to fix";
        assert_eq!(nothing, closed(Close::Stopped, why));
        assert_eq!(one_removed, nothing);
    }

    #[test]
    fn of_run_stops_and_names_only_the_files_held_back_since_the_round() {
        let added = ends_after(|root| fs::write(root.join("new.key"), "key\n").unwrap());

        assert_eq!(
            added,
            closed(
                Close::Stopped,
                "the delivery after round 2 changed nothing a reviewer reads, and 1 new file is held back: `new.key` (named like a secret). Its worker commits a file the work needs, or the engineer runs `heelr review start --include <path> --read`"
            )
        );
    }

    #[test]
    fn of_run_names_a_file_held_back_after_the_last_round_when_the_run_is_ready() {
        let (_state, repo, space, hc) = answered(Proposal::Wontfix);
        fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "round 1 has nothing left for its worker to fix, 1 finding still open, and 1 new file is held back: `.env` (named like a secret)"
            )
        );
    }

    #[test]
    fn retry_keeps_a_review_open_while_its_worker_has_findings_and_a_file_is_held_back() {
        let (_state, repo, space, hc) = answered(Proposal::Fixed);
        fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();
        review::start(&space, "sp1", repo.path(), None, 11).unwrap();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 12);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn of_run_stops_a_review_whose_worker_declined_only_one_finding_and_changed_nothing() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, on_line(1), 2).unwrap();
        findings::record(&space, repo.path(), None, on_line(2), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
        findings::fixture::vote(&space, repo.path(), "F2", true, "traced it", false, 4).unwrap();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let wontfix = Proposal::Wontfix;
        reply_as_asked(&space, repo.path(), "F1", wontfix, "main reads it", 10).unwrap();

        deliver_tree(&space, &repo, 11);
        let said = of_run(&hc, &space, "sp1", "fix-anchors", 11);

        let why = "the delivery after round 1 changed nothing, and its worker still has F2 to fix";
        assert_eq!(said.closed, closed(Close::Stopped, why));
    }

    #[test]
    fn of_run_keeps_a_review_open_when_it_starts_the_reviewer() {
        let (_state, _repo, space) = delivered();

        let said = of_run(&watcher(), &space, "sp1", "fix-anchors", 5);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn of_run_stops_a_review_whose_round_was_started_by_hand_and_has_findings_to_fix() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        write_whole(&space.verifier_brief(&name_of(&repo), 1), "brief").unwrap();
        findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
        let later = Progress {
            run: "fix-anchors".to_string(),
            at: 9,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(repo.path().to_path_buf()),
            tree: None,
            began: None,
        };
        space.progress().append(&later).unwrap();
        let hc = with_worker();

        let said = of_run(&hc, &space, "sp1", "fix-anchors", 10);

        assert_eq!(hc.sent.borrow().len(), 0);
        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "round 1 was started by hand, and has 1 finding to fix"
            )
        );
    }

    #[test]
    fn of_run_says_the_run_is_ready_when_its_work_does_not_differ_from_the_base() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        deliver(&space, Some(repo.path()));

        let said = of_run(&watcher(), &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "it got no review: no file differs from the base"
            )
        );
    }

    #[test]
    fn of_run_says_what_was_held_back_when_nothing_else_differs_from_the_base() {
        let (state, repo) = (TempDir::new().unwrap(), repository());
        let space = Space::own(state.path(), "sp1").unwrap();
        fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();
        deliver(&space, Some(repo.path()));

        let said = of_run(&watcher(), &space, "sp1", "fix-anchors", 5);

        assert_eq!(
            said.closed,
            closed(
                Close::Ready,
                "it got no review: no file differs from the base, and 1 new file is held back: `.env` (named like a secret)"
            )
        );
    }

    #[test]
    fn expected_is_so_for_a_delivery_in_a_repository_that_reviews() {
        let (_state, _repo, space) = delivered();

        assert!(expected(&space, "fix-anchors"));
    }

    #[test]
    fn expected_is_not_so_for_a_delivery_that_names_no_folder() {
        let state = TempDir::new().unwrap();
        let space = Space::own(state.path(), "sp1").unwrap();
        deliver(&space, None);

        assert!(!expected(&space, "fix-anchors"));
    }

    #[test]
    fn expected_is_not_so_when_the_base_turns_reviews_off() {
        let (_state, repo, space) = delivered();
        fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
        run(repo.path(), &["add", ".heelr.json"]);
        run(
            repo.path(),
            &["commit", "--quiet", "--message", "no reviews"],
        );

        assert!(!expected(&space, "fix-anchors"));
    }
}
