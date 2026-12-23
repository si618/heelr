use std::assert_matches;
use std::fs;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;
use crate::findings::Reviewer;
use crate::git::fixture::{commit_file, repository};
use crate::settings::{Key, parse, show_new};
use crate::state::{Demo, write_whole};

const FILE_IN_REPOSITORY: &str = ".heelr.json";

/// A state folder, and the space `sp1` in it, which reads `user` as the engineer's settings
/// and `session` as its own.
fn space_with(user: &str, session: &str) -> (TempDir, Space) {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("config").join(FILE);
    write_whole(&file, user).unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    write_whole(&space.dir().join(FILE), session).unwrap();
    (root, space.with_settings(Some(file)))
}

/// What the role of `key` runs in `space`, with `project` as the repository's `.heelr.json`.
fn of(space: &Space, key: Key, project: &str) -> anyhow::Result<Runs> {
    let file = (project.to_string(), PathBuf::from(".heelr.json"));
    runs(space, key, || Ok(Some(file)))
}

fn model(space: &Space, key: Key, project: &str) -> Option<String> {
    of(space, key, project).unwrap().model
}

const SCEPTIC: Key = Key::ModelsNamed(Reviewer::Named("sceptic"));

const ROLES: [Key; 5] = [
    Key::ModelsDrover,
    Key::ModelsWorker,
    Key::ModelsReviewer,
    SCEPTIC,
    Key::ModelsVerifier,
];

#[test]
fn runs_gives_a_role_with_no_value_what_its_fallback_has() {
    let models = |user| {
        let (_root, space) = space_with(user, "{}");
        ROLES.map(|key| model(&space, key, "{}"))
    };
    let some = |text: &str| Some(text.to_string());

    let none = models("{}");
    let drover = models(r#"{"models": {"drover": "opus"}}"#);
    let worker = models(r#"{"models": {"worker": "sonnet"}}"#);
    let reviewer = models(r#"{"models": {"worker": "sonnet", "reviewer": "opus"}}"#);
    let each = models(
        r#"{"models": {"reviewer": "opus", "reviewers": {"sceptic": "haiku"}, "verifier": "fable"}}"#,
    );

    assert_eq!(none, [None, None, None, None, None]);
    assert_eq!(drover, [some("opus"), None, None, None, None]);
    let sonnet = some("sonnet");
    assert_eq!(
        worker,
        [
            None,
            sonnet.clone(),
            sonnet.clone(),
            sonnet.clone(),
            sonnet.clone()
        ]
    );
    let opus = some("opus");
    assert_eq!(
        reviewer,
        [None, sonnet, opus.clone(), opus.clone(), opus.clone()]
    );
    assert_eq!(each, [None, None, opus, some("haiku"), some("fable")]);
}

#[test]
fn runs_takes_the_session_then_the_repository_then_the_user() {
    let user = r#"{"models": {"worker": "user"}}"#;
    let project = r#"{"models": {"worker": "project"}}"#;
    let (_all, all) = space_with(user, r#"{"models": {"worker": "session"}}"#);
    let (_two, two) = space_with(user, "{}");

    let taken = [
        model(&all, Key::ModelsWorker, project),
        model(&two, Key::ModelsWorker, project),
        model(&two, Key::ModelsWorker, "{}"),
    ];

    assert_eq!(
        taken.map(Option::unwrap),
        ["session", "project", "user"].map(String::from)
    );
}

#[test]
fn runs_takes_a_roles_own_value_over_its_fallbacks_from_a_place_that_wins() {
    let (_root, space) = space_with(
        r#"{"models": {"reviewer": "opus"}}"#,
        r#"{"models": {"worker": "sonnet"}}"#,
    );

    let reviewer = model(&space, SCEPTIC, "{}");

    assert_eq!(reviewer.as_deref(), Some("opus"));
}

#[test]
fn runs_names_the_role_the_key_and_the_file_of_a_value_it_refuses() {
    let (root, space) = space_with(r#"{"models": {"worker": "contoso/large"}}"#, "{}");
    let file = root.path().join("config").join(FILE);

    let from_user = of(&space, SCEPTIC, "{}").unwrap_err();
    let from_project = of(&space, SCEPTIC, r#"{"models": {"reviewer": "a b"}}"#).unwrap_err();

    assert_eq!(
        from_user.to_string(),
        format!(
            "couldn't read the settings in {}: `models.worker` is `contoso/large`, which is the model for the `sceptic` reviewer: it names the agent `contoso`, which this `heelr` has no profile for: it has `claude-code`",
            file.display()
        )
    );
    assert!(
        from_project.to_string().starts_with(
            "couldn't read the settings in .heelr.json: `models.reviewer` is `a b`, which is the model for the `sceptic` reviewer: it takes a model"
        ),
        "{from_project}"
    );
}

#[test]
fn a_model_heelr_refuses_stops_no_other_role_and_no_other_setting() {
    let text =
        r#"{"models": {"worker": {"model": "opus"}, "reviewer": "opus"}, "review": {"rounds": 5}}"#;
    let (_root, space) = space_with(text, "{}");

    let worker = of(&space, Key::ModelsWorker, "{}");
    let drover = model(&space, Key::ModelsDrover, "{}");
    let reviewer = model(&space, Key::ModelsReviewer, "{}");
    let set = parse(text, Path::new(FILE)).unwrap();

    assert_matches!(error_of(&worker), Some(Error::Settings { .. }));
    assert_eq!(drover, None);
    assert_eq!(reviewer.as_deref(), Some("opus"));
    assert_eq!(set.review_rounds, Some(5));
}

#[test]
fn runs_ignores_a_count_that_a_repository_gives_a_wrong_value() {
    let (_root, space) = space_with("{}", "{}");

    let worker = model(
        &space,
        Key::ModelsWorker,
        r#"{"review": {"rounds": 0}, "models": {"worker": "sonnet"}}"#,
    );

    assert_eq!(worker.as_deref(), Some("sonnet"));
}

#[test]
fn runs_in_reads_the_nearest_heelr_json_above_the_folder() {
    let (_root, space) = space_with("{}", "{}");
    let repo = tempfile::tempdir().unwrap();
    let inner = repo.path().join("src");
    fs::create_dir_all(&inner).unwrap();
    fs::create_dir(repo.path().join(".git")).unwrap();
    fs::write(
        repo.path().join(".heelr.json"),
        r#"{"models": {"worker": "haiku"}}"#,
    )
    .unwrap();

    let found = runs_in(&space, Key::ModelsWorker, Some(&inner), &Levels::default()).unwrap();

    assert_eq!(found.model.as_deref(), Some("haiku"));
}

#[test]
fn a_broken_heelr_json_stops_what_reads_that_copy_and_show_new() {
    let (_root, space) = space_with("{}", "{}");
    let levels = Levels::default();
    let refused = |committed: &str, on_disk: &str| {
        let repo = repository();
        commit_file(repo.path(), FILE_IN_REPOSITORY, committed);
        fs::write(repo.path().join(FILE_IN_REPOSITORY), on_disk).unwrap();
        [
            runs_in(&space, Key::ModelsDrover, Some(repo.path()), &levels).is_err(),
            runs_at_head(&space, Key::ModelsWorker, repo.path(), &levels).is_err(),
            show_new(space.settings_file(), repo.path()).is_err(),
        ]
    };

    let on_disk = refused("{}", "{");
    let at_head = refused("{", "{}");
    let neither = refused("{}", "{}");

    assert_eq!(on_disk, [true, false, true]);
    assert_eq!(at_head, [false, true, true]);
    assert_eq!(neither, [false, false, false]);
}

#[test]
fn a_demo_reads_the_engineers_models_alone_and_one_with_fake_agents_reads_none() {
    let of_demo = |fake: bool| {
        let root = tempfile::tempdir().unwrap();
        let demo = Demo {
            space: "sp1".to_string(),
            folder: root.path().join("demo"),
            at: 7,
            fake,
        };
        let own = Space::own(root.path(), "sp1").unwrap();
        write_whole(&own.demo_pointer(), &serde_json::to_string(&demo).unwrap()).unwrap();
        let file = root.path().join(FILE);
        fs::write(
            &file,
            r#"{"review": {"rounds": 5}, "models": {"worker": "sonnet"}}"#,
        )
        .unwrap();
        let space = Space::new(root.path(), "sp1")
            .unwrap()
            .with_settings(Some(file));
        let project = r#"{"models": {"drover": "opus"}}"#;
        (
            levels_with_models(&space).unwrap().user.review_rounds,
            model(&space, Key::ModelsWorker, "{}"),
            model(&space, Key::ModelsDrover, project),
        )
    };

    let real = of_demo(false);
    let fake = of_demo(true);

    assert_eq!(
        real,
        (None, Some("sonnet".to_string()), Some("opus".to_string()))
    );
    assert_eq!(fake, (None, None, None));
}
