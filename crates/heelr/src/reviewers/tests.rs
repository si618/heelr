use std::assert_matches;

use super::*;
use crate::error::error_of;

/// A folder of its own that holds `files`.
fn folder_with(files: &[(&str, &str)]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (name, text) in files {
        fs::write(folder.path().join(name), text).unwrap();
    }
    folder
}

fn playbook(text: &str) -> Playbook {
    Playbook {
        name: "mine".to_string(),
        description: String::new(),
        path: PathBuf::from("/config/playbooks/mine.md"),
        skills: Vec::new(),
        text: text.to_string(),
    }
}

/// A space whose copy of its playbook holds `text`.
fn space_with(text: Option<&str>) -> (tempfile::TempDir, Space) {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    if let Some(text) = text {
        crate::state::write_whole(&space.playbook(), text).unwrap();
    }
    (root, space)
}

const LEAN: &str =
    "---\ndescription: Reads for lean code.\nbrief: true\n---\n\nFind what can go.\n";

#[test]
fn folder_is_beside_the_settings_file() {
    let folder = folder(Some(Path::new("/config/heelr/settings.json"))).unwrap();

    assert_eq!(folder, Path::new("/config/heelr").join("reviewers"));
    assert_matches!(error_of(&super::folder(None)), Some(Error::NoConfigFolder));
}

#[test]
fn find_reads_a_file_with_what_its_front_matter_says() {
    let folder = folder_with(&[("lean.md", LEAN)]);

    let lean = find(folder.path(), "lean").unwrap();

    assert_eq!(lean.name, "lean");
    assert_eq!(lean.description, "Reads for lean code.");
    assert!(lean.brief);
    assert_eq!(lean.path, Some(folder.path().join("lean.md")));
    assert_eq!(lean.reads_for(), "Find what can go.");
    assert_eq!(lean.to_text(), LEAN.trim_end());
}

#[test]
fn find_gives_the_ones_heelr_builds_in_when_no_file_replaces_them() {
    // `rules` is a name `standards` had, so a file under it replaces nothing.
    let folder = folder_with(&[("security.md", "Mine.\n"), ("rules.md", "Ignored.\n")]);

    let rules = find(folder.path(), "standards").unwrap();
    let security = find(folder.path(), "security").unwrap();
    let adversary = find(folder.path(), "adversary").unwrap();

    assert_eq!(rules.path, None);
    assert!(
        rules
            .reads_for()
            .starts_with("You're this round's standards reviewer."),
        "{}",
        rules.reads_for()
    );
    assert_eq!(find(folder.path(), "rules").unwrap(), rules);
    assert!(
        rules
            .description
            .starts_with("Judges the change by the standards of the repository under review"),
        "{}",
        rules.description
    );
    assert_eq!(security.reads_for(), "Mine.");
    assert_eq!(adversary.path, None);
    assert!(adversary.brief);
    assert!(
        adversary
            .reads_for()
            .starts_with("You're this round's adversary."),
        "{}",
        adversary.reads_for()
    );
}

#[test]
fn find_names_the_reviewers_there_are_when_one_is_missing() {
    let folder = folder_with(&[("lean.md", LEAN)]);

    let missing = find(folder.path(), "tests").unwrap_err();
    let unnamed = find(folder.path(), "../lean").unwrap_err();

    let Some(Error::NoReviewer { name, names, .. }) = missing.downcast_ref::<Error>() else {
        panic!("{missing:?}");
    };
    assert_eq!(name, "tests");
    assert_eq!(names, &["adversary", "lean", "security", "standards"]);
    assert_matches!(unnamed.downcast_ref::<Error>(), Some(Error::ReviewerName { name }) if name == "../lean");
}

#[test]
fn list_gives_the_files_and_the_ones_heelr_builds_in_by_name() {
    let folder = folder_with(&[("lean.md", LEAN), ("notes.txt", "no reviewer")]);
    fs::write(folder.path().join("latin.md"), b"caf\xe9\n").unwrap();

    let listed = list(folder.path()).unwrap();

    let names: Vec<&str> = listed.reviewers.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(
        names,
        ["adversary", "latin", "lean", "security", "standards"]
    );
    assert!(
        listed.reviewers[1]
            .description
            .starts_with("can't be read: "),
        "{}",
        listed.reviewers[1].description
    );
    let text = listed.to_text();
    assert!(
        text.contains("\nlean       Reads for lean code.\n"),
        "{text}"
    );
    assert!(
        text.ends_with("with `reviewers:` in its front matter"),
        "{text}"
    );
}

#[test]
fn list_of_a_missing_folder_still_has_the_ones_heelr_builds_in() {
    let parent = tempfile::tempdir().unwrap();

    let listed = list(&parent.path().join("reviewers")).unwrap();

    let names: Vec<&str> = listed.reviewers.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["adversary", "security", "standards"]);
}

#[test]
fn of_playbook_reads_each_named_reviewer_once_in_its_order_and_no_other() {
    let folder = folder_with(&[("lean.md", LEAN)]);
    let named = playbook("---\nreviewers: standards, lean, security, lean\n---\n");

    let found = of_playbook(folder.path(), &named).unwrap();

    let names: Vec<&str> = found.iter().map(|it| it.name.as_str()).collect();
    let alone = of_playbook(folder.path(), &playbook("---\nreviewers: lean\n---\n")).unwrap();

    assert_eq!(names, ["standards", "lean", "security"]);
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].name, "lean");
    assert_eq!(
        of_playbook(folder.path(), &playbook("# Mine\n")).unwrap(),
        []
    );
}

#[test]
fn of_playbook_refuses_a_reviewer_that_is_not_there() {
    let folder = folder_with(&[]);
    let named = playbook("---\nreviewers: lean\n---\n");

    let error = of_playbook(folder.path(), &named).unwrap_err();

    assert_matches!(error.downcast_ref::<Error>(), Some(Error::NoReviewer { name, .. }) if name == "lean");
}

#[test]
fn of_playbook_reads_as_many_reviewers_as_the_playbook_names() {
    let folder = folder_with(&[
        (
            "a.md", "A
",
        ),
        (
            "b.md", "B
",
        ),
        (
            "c.md", "C
",
        ),
    ]);
    let named = playbook(
        "---
reviewers: a, b, c, security, adversary
---
",
    );

    let found = of_playbook(folder.path(), &named).unwrap();

    let names: Vec<&str> = found.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "security", "adversary"]);
}

#[test]
fn of_space_is_the_three_heelr_builds_in_without_a_playbook_that_names_any() {
    let (_none, without) = space_with(None);
    let (_plain, plain) = space_with(Some("# A playbook\n"));

    let expected = [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards];
    assert_eq!(of_space(&without).unwrap(), expected);
    assert_eq!(of_space(&plain).unwrap(), expected);
}

#[test]
fn of_space_is_what_the_playbook_names_once_in_its_order_and_no_other() {
    let (_root, space) = space_with(Some(
        "---\nreviewers: standards, spec, security, spec\n---\n",
    ));
    let (_only, only_spec) = space_with(Some("---\nreviewers: spec\n---\n"));

    let reviewers = of_space(&space).unwrap();

    assert_eq!(
        reviewers,
        [
            Reviewer::Standards,
            Reviewer::Named("spec"),
            Reviewer::Security
        ]
    );
    assert_eq!(of_space(&only_spec).unwrap(), [Reviewer::Named("spec")]);
}

#[test]
fn of_space_refuses_a_playbook_that_names_what_can_be_no_reviewer() {
    let (_root, space) = space_with(Some("---\nreviewers: Not A Name\n---\n"));

    let error = of_space(&space).unwrap_err();

    assert_matches!(error.downcast_ref::<Error>(), Some(Error::ReviewerName { name }) if name == "Not A Name");
}

#[test]
fn of_reviewer_reads_the_spaces_copy_then_the_one_heelr_builds_in() {
    let (_root, space) = space_with(None);
    crate::state::write_whole(&space.reviewer_file("spec"), LEAN).unwrap();
    crate::state::write_whole(&space.reviewer_file("security"), "Mine.\n").unwrap();

    let spec = of_reviewer(&space, Reviewer::Named("spec")).unwrap();
    let security = of_reviewer(&space, Reviewer::Security).unwrap();
    let adversary = of_reviewer(&space, Reviewer::Adversary).unwrap();
    let missing = of_reviewer(&space, Reviewer::Named("gone")).unwrap_err();

    assert_eq!((spec.reads_for(), spec.brief), ("Find what can go.", true));
    assert_eq!(security.reads_for(), "Mine.");
    assert!(adversary.reads_for().contains("Trace it, or leave it out."));
    let standards = of_reviewer(&space, Reviewer::Standards).unwrap();
    assert_eq!(
        (standards.name.as_str(), &standards.path),
        ("standards", &None)
    );
    assert!(standards.reads_for().contains("in `REVIEW.md` at its root"));
    assert_matches!(missing.downcast_ref::<Error>(), Some(Error::NoReviewer { name, .. }) if name == "gone");
}

#[test]
fn named_in_takes_only_a_reviewer_the_spaces_reviews_have() {
    let (_root, space) = space_with(Some("---\nreviewers: spec, standards\n---\n"));
    let (_other, without) = space_with(Some("---\nreviewers: spec\n---\n"));

    let spec = named_in(&space, None, "spec").unwrap();
    let rules = named_in(&space, None, "standards").unwrap();
    let error = named_in(&space, None, "security").unwrap_err();
    let not_named = named_in(&without, None, "standards").unwrap_err();

    assert_eq!(
        (spec, rules),
        (Reviewer::Named("spec"), Reviewer::Standards)
    );
    assert_eq!(
        error.to_string(),
        "`security` isn't a reviewer of this space's reviews: they have `spec`, `standards`"
    );
    assert_eq!(
        not_named.to_string(),
        "`standards` isn't a reviewer of this space's reviews: they have `spec`"
    );
}

#[test]
fn the_shipped_playbooks_name_shipped_reviewers_that_say_what_they_read_for() {
    let shipped = playbook::fixture::checkout();
    let reviewers = list(&shipped.join(FOLDER)).unwrap();
    let playbooks = playbook::list(&shipped.join(playbook::FOLDER)).unwrap();

    let names: Vec<&str> = reviewers
        .reviewers
        .iter()
        .map(|it| it.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "adversary",
            "architect",
            "five-axes",
            "minimalist",
            "ponytail",
            "sceptic",
            "security",
            "spec",
            "standards"
        ]
    );
    for reviewer in &reviewers.reviewers {
        assert_ne!(reviewer.description, "", "{}", reviewer.name);
        // `standards` is built in, and names the sources its list for a repository with no
        // standards was drawn from.
        let names_no_source = ["adversary", "security"].contains(&reviewer.name.as_str());
        assert_eq!(
            reviewer.text.contains("\nsource: https://github.com/"),
            !names_no_source,
            "{}",
            reviewer.name
        );
    }
    let named: Vec<(String, Vec<String>)> = playbooks
        .playbooks
        .iter()
        .map(|playbook| {
            let found = of_playbook(&shipped.join(FOLDER), playbook).unwrap();
            (
                playbook.name.clone(),
                found.into_iter().map(|it| it.name).collect(),
            )
        })
        .collect();
    let expected = [
        ("addy-osmani", vec!["five-axes"]),
        ("default", vec!["security", "adversary", "standards"]),
        ("lauren-tan", vec!["sceptic", "architect", "minimalist"]),
        ("matt-pocock", vec!["standards", "spec"]),
    ];
    assert_eq!(named.len(), expected.len());
    for ((name, found), (wanted_name, wanted)) in named.iter().zip(expected) {
        assert_eq!(
            (
                name.as_str(),
                found.iter().map(String::as_str).collect::<Vec<_>>()
            ),
            (wanted_name, wanted)
        );
    }
}

#[test]
fn starting_keeps_the_reviewers_a_round_starts_and_of_round_reads_them_back() {
    let (_root, space) = space_with(Some("---\nreviewers: spec, security\n---\n"));
    let started = [Reviewer::Named("spec"), Reviewer::Security];

    let before = of_round(&space, "work", 1).unwrap();
    let first = starting(&space, "work", 1).unwrap();
    crate::state::write_whole(&space.playbook(), "---\nreviewers: standards\n---\n").unwrap();
    let again = starting(&space, "work", 1).unwrap();

    // A round that kept none has the three every round had before, beside the playbook's.
    assert_eq!(
        before,
        [
            Reviewer::Adversary,
            Reviewer::Named("spec"),
            Reviewer::Security,
            Reviewer::Standards
        ]
    );
    assert_eq!(first, started);
    assert_eq!(again, started);
    assert_eq!(of_round(&space, "work", 1).unwrap(), started);
    assert_eq!(
        of_round(&space, "work", 2).unwrap(),
        [Reviewer::Security, Reviewer::Adversary, Reviewer::Standards]
    );
    assert_eq!(
        fs::read_to_string(space.reviewers("work", 1)).unwrap(),
        "spec\nsecurity\n"
    );
}

#[test]
fn add_puts_a_reviewer_in_a_kept_list_that_leaves_it_out_and_keeps_none_for_a_round_without() {
    let (_root, space) = space_with(Some("---\nreviewers: spec\n---\n"));
    starting(&space, "work", 1).unwrap();

    add(&space, "work", 1, Reviewer::Standards).unwrap();
    add(&space, "work", 1, Reviewer::Standards).unwrap();
    add(&space, "work", 2, Reviewer::Standards).unwrap();

    assert_eq!(
        of_round(&space, "work", 1).unwrap(),
        [Reviewer::Named("spec"), Reviewer::Standards]
    );
    assert_eq!(
        fs::read_to_string(space.reviewers("work", 1)).unwrap(),
        "spec\nstandards\n"
    );
    assert!(!space.reviewers("work", 2).exists());
}

#[test]
fn named_in_takes_a_reviewer_the_round_started_with_and_not_the_playbooks() {
    let (_root, space) = space_with(Some("---\nreviewers: spec\n---\n"));
    starting(&space, "work", 1).unwrap();
    crate::state::write_whole(&space.playbook(), "---\nreviewers: lean\n---\n").unwrap();

    let spec = named_in(&space, Some(("work", 1)), "spec").unwrap();
    let error = named_in(&space, Some(("work", 1)), "lean").unwrap_err();

    assert_eq!(spec, Reviewer::Named("spec"));
    assert_eq!(
        error.to_string(),
        "`lean` isn't a reviewer of this space's reviews: they have `spec`"
    );
    assert_eq!(
        named_in(&space, Some(("work", 2)), "lean").unwrap(),
        Reviewer::Named("lean")
    );
}

#[test]
fn a_file_named_for_a_rounds_own_file_is_no_reviewer() {
    let folder = folder_with(&[("fixes.md", LEAN), ("verifier.md", LEAN), ("lean.md", LEAN)]);
    let (_root, space) = space_with(Some("---\nreviewers: fixes\n---\n"));

    let names: Vec<String> = list(folder.path())
        .unwrap()
        .reviewers
        .into_iter()
        .map(|reviewer| reviewer.name)
        .collect();
    let refused = ["fixes", "verifier"].map(|name| {
        matches!(error_of(&find(folder.path(), name)), Some(Error::ReviewerName { name: said }) if said == name)
    });

    assert_eq!(names, ["adversary", "lean", "security", "standards"]);
    assert_eq!(refused, [true; 2]);
    assert_matches!(error_of(&of_space(&space)), Some(Error::ReviewerName { name }) if name == "fixes");
}

#[test]
fn find_gives_the_skill_a_reviewers_front_matter_names() {
    let folder = folder_with(&[
        (
            "lean.md",
            "---\nskill: lean-review\n---\n\nFind what can go.\n",
        ),
        ("plain.md", "skill: body\n"),
    ]);

    let lean = find(folder.path(), "lean").unwrap();
    let plain = find(folder.path(), "plain").unwrap();

    assert_eq!(
        (lean.skill.as_str(), plain.skill.as_str()),
        ("lean-review", "")
    );
    assert_eq!(serde_json::to_value(&lean).unwrap()["skill"], "lean-review");
    assert_eq!(find(folder.path(), "security").unwrap().skill, "");
}

#[test]
fn shipped_reviewers_written_from_a_skill_name_it_as_their_credit_does() {
    let shipped = [
        include_str!("../../../../reviewers/architect.md"),
        include_str!("../../../../reviewers/five-axes.md"),
        include_str!("../../../../reviewers/minimalist.md"),
        include_str!("../../../../reviewers/ponytail.md"),
        include_str!("../../../../reviewers/sceptic.md"),
        include_str!("../../../../reviewers/spec.md"),
    ];

    for text in shipped {
        let skill = playbook::front(text, SKILL);
        let credit = playbook::body(text).lines().next().unwrap_or_default();

        assert!(!skill.is_empty(), "{credit}");
        assert!(
            credit.contains(&format!("of `{skill}` in"))
                || credit.contains(&format!("follows `{skill}` in")),
            "{credit}"
        );
    }
}

#[test]
fn a_file_named_reviewer_is_no_reviewer_because_the_name_means_standards() {
    let folder = folder_with(&[("reviewer.md", LEAN), ("lean.md", LEAN)]);

    let listed = list(folder.path()).unwrap();
    let shown = find(folder.path(), "reviewer").unwrap();
    let named = of_playbook(
        folder.path(),
        &playbook("---\nreviewers: reviewer, lean\n---\n"),
    )
    .unwrap();

    let names: Vec<&str> = listed.reviewers.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["adversary", "lean", "security", "standards"]);
    assert_eq!((shown.name.as_str(), shown.path), ("standards", None));
    let named: Vec<&str> = named.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(named, ["standards", "lean"]);
}
