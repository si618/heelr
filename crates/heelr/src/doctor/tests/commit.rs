//! The checks that compare this build's stamp with `main` and with the templates.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::git::fixture::{repository, run};
use crate::hc::TEMPLATES;
use crate::stamp::{CHECKOUT_FILE, Stamp, TEMPLATE_KEY};

fn empty() -> Report {
    Report {
        schema: SCHEMA,
        ok: true,
        checks: Vec::new(),
    }
}

fn stamp(commit: &str, dirty: bool) -> Stamp {
    Stamp {
        commit: commit.to_string(),
        dirty,
    }
}

/// A folder holding a program, with the checkout file beside it naming `checkout`.
fn installed_from(checkout: &Path) -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    fs::write(
        folder.path().join(CHECKOUT_FILE),
        format!("{}\n", checkout.display()),
    )
    .unwrap();
    let program = folder.path().join("heelr");
    (folder, program)
}

fn head_of(repo: &TempDir) -> String {
    crate::git::head(repo.path()).unwrap().unwrap()
}

fn commit_check(own: Option<&Stamp>, program: Option<&Path>) -> Check {
    with_commit(empty(), own, program).checks.remove(0)
}

#[test]
fn with_commit_passes_a_build_from_main() {
    let repo = repository();
    let own = stamp(&head_of(&repo), false);
    let (_bin, program) = installed_from(repo.path());

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Ok);
    assert_eq!(
        checked.summary,
        format!(
            "this heelr is built from {}, and main in {} has no commit past it",
            own.short(),
            repo.path().display()
        )
    );
}

#[test]
fn with_commit_warns_of_a_build_behind_main_and_names_both_commits() {
    let repo = repository();
    let own = stamp(&head_of(&repo), false);
    run(
        repo.path(),
        &["commit", "--quiet", "--allow-empty", "-m", "2"],
    );
    run(
        repo.path(),
        &["commit", "--quiet", "--allow-empty", "-m", "3"],
    );
    let main = head_of(&repo);
    let (_bin, program) = installed_from(repo.path());

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "this heelr is built from {}, and main in {} is at {}, 2 commits past it",
            own.short(),
            repo.path().display(),
            &main[..7]
        )
    );
    assert_eq!(checked.fix.as_deref(), Some("run `just install-cli`"));
}

#[test]
fn with_commit_warns_of_a_build_with_no_stamp() {
    let checked = commit_check(None, None);

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        "this heelr has no stamp, because `just install-cli` didn't build it, so it isn't compared with main"
    );
}

#[test]
fn with_commit_warns_of_a_dirty_build_from_main() {
    let repo = repository();
    let own = stamp(&head_of(&repo), true);
    let (_bin, program) = installed_from(repo.path());

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.fix.as_deref(),
        Some("commit the changes, then run `just install-cli`")
    );
}

#[test]
fn with_commit_warns_when_no_file_names_the_checkout() {
    let bin = TempDir::new().unwrap();
    let own = stamp("d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90", false);

    let checked = commit_check(Some(&own), Some(&bin.path().join("heelr")));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        "this heelr is built from d5ce815, and no heelr.checkout beside it names the checkout it came from"
    );
}

#[test]
fn with_commit_warns_of_a_commit_the_checkout_does_not_hold() {
    let repo = repository();
    let own = stamp("d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90", false);
    let (_bin, program) = installed_from(repo.path());

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "this heelr is built from d5ce815, which {} doesn't hold, so it isn't compared with main there",
            repo.path().display()
        )
    );
}

#[test]
fn with_commit_warns_of_a_checkout_with_no_main() {
    let repo = repository();
    let own = stamp(&head_of(&repo), false);
    run(repo.path(), &["branch", "--move", "main", "trunk"]);
    let (_bin, program) = installed_from(repo.path());

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "this heelr is built from {}, and {} has no branch main",
            own.short(),
            repo.path().display()
        )
    );
}

#[test]
fn with_commit_warns_of_a_checkout_that_is_gone() {
    let repo = repository();
    let own = stamp(&head_of(&repo), false);
    let gone = repo.path().join("removed");
    let (_bin, program) = installed_from(&gone);

    let checked = commit_check(Some(&own), Some(&program));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "this heelr is built from {}, and the checkout {} that heelr.checkout names is gone",
            own.short(),
            gone.display()
        )
    );
    assert_eq!(
        checked.fix.as_deref(),
        Some("run `just install-cli` in a checkout that's still there")
    );
}

const SHA: &str = "d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90";
const OTHER: &str = "abc12345a1b2c3d4e5f60718293a4b5c6d7e8f90";

/// A templates folder with each template's name and the stamp text it holds.
fn templates(installed: &[(&str, Option<&str>)]) -> TempDir {
    let folder = TempDir::new().unwrap();
    for (name, stamp) in installed {
        let key = stamp.map_or_else(String::new, |stamp| format!("{TEMPLATE_KEY}: {stamp}\n"));
        fs::write(
            folder.path().join(format!("{name}.md")),
            format!("---\ncommand: claude\n{key}---\nBody.\n"),
        )
        .unwrap();
    }
    folder
}

/// A templates folder with every template this `heelr` starts, each holding `SHA` unless
/// `changed` gives it other stamp text, or none. A name in `changed` that isn't one of
/// them is left out.
fn every_template(changed: &[(&str, Option<&str>)]) -> TempDir {
    let installed: Vec<(&str, Option<&str>)> = TEMPLATES
        .iter()
        .map(|name| {
            changed
                .iter()
                .find(|(other, _)| other == name)
                .copied()
                .unwrap_or((name, Some(SHA)))
        })
        .collect();
    templates(&installed)
}

fn templates_check(own: Option<&Stamp>, folder: Option<&Path>) -> Check {
    with_templates(empty(), own, folder).checks.remove(0)
}

#[test]
fn with_templates_passes_templates_from_this_builds_commit() {
    let folder = every_template(&[]);

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Ok);
    assert_eq!(
        checked.summary,
        format!(
            "the 10 Heelr templates in {} are from d5ce815, as this heelr is",
            folder.path().display()
        )
    );
}

#[test]
fn with_templates_warns_of_each_template_from_another_commit_or_none() {
    let folder = every_template(&[
        ("heelr-worker", Some(OTHER)),
        ("heelr-drover", None),
        ("heelr-verifier", Some(OTHER)),
    ]);

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        "the template heelr-drover names no commit; the templates heelr-verifier, heelr-worker are from abc1234, and this heelr is from d5ce815"
    );
    assert_eq!(
        checked.fix.as_deref(),
        Some("run `just install-cli` and `just install-templates` from the same checkout")
    );
}

#[test]
fn with_templates_warns_of_a_dirty_template_from_a_clean_builds_commit() {
    let folder = templates(&[("heelr-worker", Some(&format!("{SHA}-dirty")))]);

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Warn);
}

#[test]
fn with_templates_warns_of_a_folder_with_no_heelr_template() {
    let folder = templates(&[("reviewer", Some(SHA))]);

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!("no Heelr template is in {}", folder.path().display())
    );
}

#[test]
fn with_templates_passes_a_build_with_no_stamp_and_says_so() {
    let folder = every_template(&[("heelr-worker", Some(OTHER))]);

    let checked = templates_check(None, Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Ok);
    assert_eq!(
        checked.summary,
        format!(
            "the 10 Heelr templates are in {}, and this heelr has no stamp, so they weren't compared with it",
            folder.path().display()
        )
    );
}

#[test]
fn with_templates_warns_of_each_template_the_folder_does_not_hold() {
    let folder = templates(&[
        ("heelr-fake-worker", Some(SHA)),
        ("heelr-fake-drover", Some(SHA)),
        ("heelr-fake-reviewer", Some(SHA)),
        ("heelr-fake-verifier", Some(SHA)),
    ]);

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "the templates heelr-drover, heelr-fake-reflector, heelr-reflector, heelr-reviewer, heelr-verifier, heelr-worker aren't in {}",
            folder.path().display()
        )
    );
    assert_eq!(checked.fix.as_deref(), Some("just install-templates"));
}

#[test]
fn with_templates_warns_of_a_missing_template_for_a_build_with_no_stamp() {
    let folder = every_template(&[]);
    fs::remove_file(folder.path().join("heelr-drover.md")).unwrap();

    let checked = templates_check(None, Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        format!(
            "the template heelr-drover isn't in {}",
            folder.path().display()
        )
    );
    assert_eq!(checked.fix.as_deref(), Some("just install-templates"));
}

#[test]
fn with_templates_names_a_missing_template_beside_one_from_another_commit() {
    let folder = every_template(&[("heelr-worker", Some(OTHER))]);
    fs::remove_file(folder.path().join("heelr-drover.md")).unwrap();

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(
        checked.summary,
        format!(
            "the template heelr-drover isn't in {}; the template heelr-worker is from abc1234, and this heelr is from d5ce815",
            folder.path().display()
        )
    );
    assert_eq!(
        checked.fix.as_deref(),
        Some("run `just install-cli` and `just install-templates` from the same checkout")
    );
}

#[test]
fn with_templates_leaves_out_a_heelr_template_this_heelr_does_not_start() {
    let folder = every_template(&[]);
    fs::write(
        folder.path().join("heelr-retired.md"),
        format!("---\ncommand: claude\n{TEMPLATE_KEY}: {OTHER}\n---\nBody.\n"),
    )
    .unwrap();

    let checked = templates_check(Some(&stamp(SHA, false)), Some(folder.path()));

    assert_eq!(checked.outcome, Outcome::Ok);
}
