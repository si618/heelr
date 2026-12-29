use std::assert_matches;

use super::*;

use tempfile::TempDir;

const CLAUDE_TEMPLATE: &str = "---\r\ndescription: The drover.\r\ncommand: claude $(heelr session) --settings '{}'\r\n---\r\n\r\nYou're the drover.\r\n";

/// A home with Claude Code's config folder, and a repository whose worktree the drover
/// starts in.
struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        let home = Self {
            dir: TempDir::new().unwrap(),
        };
        fs::create_dir_all(home.config()).unwrap();
        home.write(
            &home.plugins().join("installed_plugins.json"),
            r#"{"version": 2, "plugins": {}}"#,
        );
        fs::create_dir_all(home.repo().join(".git")).unwrap();
        fs::create_dir_all(home.start()).unwrap();
        home
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join(".claude")
    }

    fn plugins(&self) -> PathBuf {
        self.config().join("plugins")
    }

    /// Installs the plugin `key` with `skills` in its `skills/` folder, and records it as a
    /// `user` install.
    fn install_plugin(&self, key: &str, skills: &[&str]) -> PathBuf {
        self.install_plugin_as(key, skills, serde_json::json!({"scope": "user"}))
    }

    /// Installs the plugin `key` with `skills`, and records it with the fields `scope`.
    fn install_plugin_as(&self, key: &str, skills: &[&str], scope: serde_json::Value) -> PathBuf {
        let install = self.plugins().join("cache").join(key.replace('@', "-"));
        for skill in skills {
            self.install(&install.join("skills"), skill);
        }
        let record = self.plugins().join("installed_plugins.json");
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
        let mut entry = serde_json::json!({"installPath": install, "version": "1.0.0"});
        for (field, value) in scope.as_object().unwrap() {
            entry[field] = value.clone();
        }
        match json["plugins"][key].as_array_mut() {
            Some(installs) => installs.push(entry),
            None => json["plugins"][key] = serde_json::json!([entry]),
        }
        fs::write(&record, json.to_string()).unwrap();
        install
    }

    fn repo(&self) -> PathBuf {
        self.dir.path().join("code").join("repo")
    }

    fn start(&self) -> PathBuf {
        self.repo().join("crates")
    }

    fn places(&self) -> Places {
        Places {
            config: Some(self.config()),
            plugins: Some(self.plugins()),
            start: self.start(),
            home: None,
            windows: false,
        }
    }

    fn install(&self, skills: &Path, name: &str) {
        let folder = skills.join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("SKILL.md"), format!("---\nname: {name}\n---\n")).unwrap();
    }

    fn write(&self, file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

fn unavailable(skills: &Skills) -> Vec<(&str, &Why)> {
    match skills {
        Skills::Checked { unavailable, .. } => unavailable
            .iter()
            .map(|skill| (skill.skill.as_str(), &skill.why))
            .collect(),
        Skills::Skipped { reason } => panic!("skipped: {reason}"),
    }
}

#[test]
fn program_is_the_word_after_exec_or_else_the_first_word_of_the_command() {
    let fake = "---\ncommand: heelr-fake-agent\n---\n";
    let installed = "---\ncommand: export PATH='/home/ada/.local/bin':\"$PATH\"; exec /home/ada/.local/bin/claude $(heelr session)\n---\n";

    assert_eq!(program(CLAUDE_TEMPLATE).as_deref(), Some("claude"));
    assert_eq!(
        program(installed).as_deref(),
        Some("/home/ada/.local/bin/claude")
    );
    assert_eq!(program(fake).as_deref(), Some("heelr-fake-agent"));
    assert_eq!(program("---\ndescription: none\n---\n"), None);
}

#[test]
fn is_claude_takes_its_name_or_a_path_to_it() {
    assert!(is_claude("claude"));
    assert!(is_claude("/usr/local/bin/claude"));
    assert!(is_claude(r"C:\Users\ada\.local\bin\claude.exe"));
    assert!(!is_claude("claude-code"));
    assert!(!is_claude("pi"));
}

#[test]
fn check_reads_heelr_start_as_the_default_agent() {
    let home = Home::new();
    let shipped = "---\ncommand: heelr start\n---\n";
    let installed = "---\ncommand: export PATH='/usr/bin':\"$PATH\"; exec heelr start\n---\n";

    for template in [shipped, installed] {
        let skills = check(&names(&["tdd"]), Some(template), &home.places());

        assert_eq!(unavailable(&skills), [("tdd", &Why::NotInstalled)]);
    }
}

#[test]
fn check_skips_a_drover_that_runs_another_agent() {
    let home = Home::new();

    let skills = check(
        &names(&["tdd"]),
        Some("---\ncommand: pi --model x\n---\n"),
        &home.places(),
    );

    assert_eq!(
        skills,
        Skills::Skipped {
            reason: "the drover runs `pi`, and Heelr checks skills for Claude Code alone"
                .to_string()
        }
    );
    assert!(!skills.warns());
    assert_eq!(skills.fix(None), None);
}

#[test]
fn check_skips_without_the_drovers_template() {
    let home = Home::new();

    let skills = check(&names(&["tdd"]), None, &home.places());

    assert_matches!(&skills, Skills::Skipped { reason } if reason.contains("isn't installed"));
}

#[test]
fn check_finds_a_personal_skill_and_one_in_a_folder_up_to_the_repository_root() {
    let home = Home::new();
    home.install(&home.config().join("skills"), "tdd");
    home.install(&home.repo().join(".claude").join("skills"), "to-spec");
    home.install(&home.start().join(".claude").join("skills"), "grill-me");

    let skills = check(
        &names(&["tdd", "to-spec", "grill-me"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(unavailable(&skills), []);
    assert!(!skills.warns());
    assert_eq!(
        skills.summary(),
        "Claude Code can load the 3 skills the space's playbook names"
    );
}

#[test]
fn check_says_a_skill_is_not_installed_when_no_folder_holds_its_skill_md() {
    let home = Home::new();
    // A folder without `SKILL.md` isn't a skill.
    fs::create_dir_all(home.config().join("skills").join("tdd")).unwrap();
    // A folder above the repository's root isn't looked in.
    home.install(
        &home.dir.path().join("code").join(".claude").join("skills"),
        "to-spec",
    );

    let skills = check(
        &names(&["tdd", "to-spec"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(
        unavailable(&skills),
        [("tdd", &Why::NotInstalled), ("to-spec", &Why::NotInstalled)]
    );
    assert!(skills.warns());
}

#[test]
fn check_looks_for_no_name_that_holds_a_path() {
    let home = Home::new();
    home.install(&home.config().join("skills"), "tdd");
    home.install(&home.config(), "outside");

    let skills = check(
        &names(&["../outside", "tdd/..", "deploy:tdd"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(
        unavailable(&skills),
        [
            ("../outside", &Why::NotInstalled),
            ("tdd/..", &Why::NotInstalled),
            ("deploy:tdd", &Why::NotInstalled)
        ]
    );
}

#[test]
fn check_says_a_skill_is_turned_off_when_skill_overrides_hides_it() {
    let home = Home::new();
    for name in ["tdd", "to-spec", "grill-me", "caveman"] {
        home.install(&home.config().join("skills"), name);
    }
    let user = home.config().join("settings.json");
    home.write(
        &user,
        r#"{"skillOverrides": {"tdd": "off", "to-spec": "user-invocable-only", "grill-me": "name-only", "caveman": "on"}}"#,
    );

    let skills = check(
        &names(&["tdd", "to-spec", "grill-me", "caveman"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(
        unavailable(&skills),
        [
            (
                "tdd",
                &Why::TurnedOff {
                    file: user.clone(),
                    value: "off".to_string()
                }
            ),
            (
                "to-spec",
                &Why::TurnedOff {
                    file: user,
                    value: "user-invocable-only".to_string()
                }
            )
        ]
    );
}

#[test]
fn check_takes_a_skills_switch_from_the_highest_settings_file_that_sets_it() {
    let home = Home::new();
    for name in ["tdd", "to-spec", "grill-me"] {
        home.install(&home.config().join("skills"), name);
    }
    let project = home.start().join(".claude");
    home.write(
        &home.config().join("settings.json"),
        r#"{"skillOverrides": {"tdd": "off", "to-spec": "off", "grill-me": "on"}}"#,
    );
    home.write(
        &project.join("settings.json"),
        r#"{"skillOverrides": {"tdd": "off", "to-spec": "on", "grill-me": "off"}}"#,
    );
    home.write(
        &project.join("settings.local.json"),
        r#"{"skillOverrides": {"tdd": "on"}}"#,
    );

    let skills = check(
        &names(&["tdd", "to-spec", "grill-me"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(
        unavailable(&skills),
        [(
            "grill-me",
            &Why::TurnedOff {
                file: project.join("settings.json"),
                value: "off".to_string()
            }
        )]
    );
}

#[test]
fn check_passes_over_a_settings_file_that_is_not_json() {
    let home = Home::new();
    home.install(&home.config().join("skills"), "tdd");
    let user = home.config().join("settings.json");
    home.write(&user, r#"{"skillOverrides": {"tdd": "off"}}"#);
    home.write(
        &home.start().join(".claude").join("settings.json"),
        "{not json",
    );

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(
        unavailable(&skills),
        [(
            "tdd",
            &Why::TurnedOff {
                file: user,
                value: "off".to_string()
            }
        )]
    );
}

#[test]
fn summary_and_fix_name_each_skill_and_what_brings_it_back() {
    let config = PathBuf::from("home").join(".claude");
    let user = config.join("settings.json");
    let skills = Skills::Checked {
        named: names(&["tdd", "to-spec", "grill-me"]),
        unavailable: vec![
            Unavailable {
                skill: "tdd".to_string(),
                why: Why::NotInstalled,
            },
            Unavailable {
                skill: "to-spec".to_string(),
                why: Why::TurnedOff {
                    file: user.clone(),
                    value: "off".to_string(),
                },
            },
        ],
    };

    assert_eq!(
        skills.summary(),
        format!(
            "Claude Code can't load 2 of the 3 skills the space's playbook names, so the drover works from the playbook's summary for them: `tdd` isn't installed; `to-spec` is turned off, set to `off` in `skillOverrides` in {}",
            user.display()
        )
    );
    assert_eq!(
        skills.fix(Some(&config)),
        Some(format!(
            "install `tdd` as <name>/SKILL.md in {}; remove `to-spec` from `skillOverrides` in {}, or set it to `on`",
            config.join("skills").display(),
            user.display()
        ))
    );
}

#[test]
fn checked_serialises_each_skill_with_why() {
    let skills = Skills::Checked {
        named: names(&["tdd"]),
        unavailable: vec![Unavailable {
            skill: "tdd".to_string(),
            why: Why::NotInstalled,
        }],
    };

    let json = serde_json::to_value(&skills).unwrap();

    assert_eq!(
        json,
        serde_json::json!({
            "outcome": "checked",
            "named": ["tdd"],
            "unavailable": [{"skill": "tdd", "why": "not-installed"}]
        })
    );
}

#[test]
fn of_space_checks_the_skills_the_spaces_copy_of_its_playbook_names() {
    let home = Home::new();
    let root = home.dir.path().join("state");
    let space = Space::own(&root, "sp1").unwrap();
    let templates = home.dir.path().join("templates");
    home.write(&templates.join(drover_template_file()), CLAUDE_TEMPLATE);

    let none = of_space(&space, Some(&templates), &home.places());
    home.write(&space.playbook(), "---\nreviewers: standards\n---\n");
    let no_skills = of_space(&space, Some(&templates), &home.places());
    home.write(&space.playbook(), "---\nskills: tdd\n---\n\n## 1. Build\n");
    let named = of_space(&space, Some(&templates), &home.places());

    assert_eq!(none, None);
    assert_eq!(no_skills, None);
    assert_eq!(
        named.as_ref().map(unavailable),
        Some(vec![("tdd", &Why::NotInstalled)])
    );
}

#[test]
fn check_finds_a_skill_an_installed_plugin_provides_whatever_skill_overrides_says() {
    let home = Home::new();
    home.install_plugin("agent-skills@addy", &["tdd"]);
    home.write(
        &home.config().join("settings.json"),
        r#"{"skillOverrides": {"tdd": "off"}}"#,
    );

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(unavailable(&skills), []);
}

#[test]
fn check_finds_a_skill_in_a_folder_a_plugins_manifest_adds() {
    let home = Home::new();
    let install = home.install_plugin("tools@team", &[]);
    home.install(&install.join("more"), "to-spec");
    home.write(&install.join("grill-me").join("SKILL.md"), "---\n---\n");
    home.install(&home.dir.path().join("outside"), "caveman");
    home.write(
        &install.join(".claude-plugin").join("plugin.json"),
        r#"{"name": "tools", "skills": ["./more", "grill-me", "../../../../outside"]}"#,
    );

    let skills = check(
        &names(&["to-spec", "grill-me", "caveman"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(unavailable(&skills), [("caveman", &Why::NotInstalled)]);
}

#[test]
fn check_says_a_plugin_is_turned_off_by_the_highest_file_that_sets_it() {
    let home = Home::new();
    home.install_plugin("one@team", &["tdd"]);
    home.install_plugin("two@team", &["to-spec"]);
    let user = home.config().join("settings.json");
    home.write(
        &user,
        r#"{"enabledPlugins": {"one@team": false, "two@team": false}}"#,
    );
    home.write(
        &home.start().join(".claude").join("settings.json"),
        r#"{"enabledPlugins": {"two@team": true}}"#,
    );

    let skills = check(
        &names(&["tdd", "to-spec"]),
        Some(CLAUDE_TEMPLATE),
        &home.places(),
    );

    assert_eq!(
        unavailable(&skills),
        [(
            "tdd",
            &Why::PluginOff {
                plugin: "one@team".to_string(),
                file: user
            }
        )]
    );
}

#[test]
fn check_says_a_plugin_might_provide_a_skill_when_the_record_cant_be_read() {
    let home = Home::new();
    let record = home.plugins().join("installed_plugins.json");
    fs::write(&record, "{not json").unwrap();

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(
        unavailable(&skills),
        [(
            "tdd",
            &Why::NotFound {
                record: record.clone()
            }
        )]
    );
    assert_eq!(
        skills.fix(Some(&home.config())),
        Some(
            "see in Claude Code's `/plugin` whether a plugin provides `tdd` before you install it"
                .to_string()
        )
    );
    assert!(
        skills.summary().contains("so a plugin might provide it"),
        "{}",
        skills.summary()
    );
}

#[test]
fn drover_folder_is_the_live_drovers_folder() {
    let entry = |role: &str, cwd: &str| Entry {
        review_news: None,
        review_line: None,
        address: "t1".to_string(),
        agent: None,
        model: None,
        status: None,
        message: None,
        kind: None,
        cwd: Some(cwd.to_string()),
        role: Some(Role::from(role)),
        reviewer: None,
        reviewer_title: None,
        run: None,
        reviews: None,
        works_on: None,
        progress: None,
        delivery: None,
        own: false,
        turns: 0,
        space_name: None,
    };

    let found = drover_folder(&[entry("worker", "/work/fix"), entry("drover", "/work/main")]);
    let none = drover_folder(&[entry("worker", "/work/fix")]);

    assert_eq!(found, Some(PathBuf::from("/work/main")));
    assert_eq!(none, None);
}

#[test]
fn check_reads_project_skills_and_settings_from_the_drovers_folder() {
    let home = Home::new();
    home.install(&home.start().join(".claude").join("skills"), "tdd");
    let elsewhere = home.dir.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let here = Places {
        start: elsewhere,
        ..home.places()
    };

    let from_drover = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());
    let from_here = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &here);

    assert_eq!(unavailable(&from_drover), []);
    assert_eq!(unavailable(&from_here), [("tdd", &Why::NotInstalled)]);
}

#[test]
fn plugins_root_is_the_variable_else_plugins_in_the_config_folder() {
    let config = PathBuf::from("home").join(".claude");

    let named = plugins_root(Some(&config), |_| Some("cache".into()));
    let empty = plugins_root(Some(&config), |_| Some("".into()));
    let none = plugins_root(None, |_| None);

    assert_eq!(named, Some(PathBuf::from("cache")));
    assert_eq!(empty, Some(config.join("plugins")));
    assert_eq!(none, None);
}

#[test]
fn check_counts_a_project_install_for_a_folder_below_its_path() {
    let home = Home::new();
    home.install_plugin_as(
        "mine@team",
        &["tdd"],
        serde_json::json!({"scope": "project", "projectPath": home.repo()}),
    );

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(unavailable(&skills), []);
}

#[test]
fn check_counts_a_project_install_by_repository_so_another_worktree_counts() {
    let home = Home::new();
    let clone = crate::git::fixture::bare_clone();
    let fix = crate::git::fixture::run_worktree(clone.path());
    let other = crate::git::fixture::repository();
    let scoped = |path: PathBuf| serde_json::json!({"scope": "project", "projectPath": path});
    // Another repository's comes first, so the drover's folder's answer can't be its.
    home.install_plugin_as(
        "theirs@team",
        &["to-spec"],
        scoped(other.path().to_path_buf()),
    );
    home.install_plugin_as("mine@team", &["tdd"], scoped(clone.path().join("main")));
    home.install_plugin_as(
        "gone@team",
        &["grill-me"],
        scoped(home.dir.path().join("gone")),
    );
    let places = Places {
        start: fix,
        ..home.places()
    };

    let skills = check(
        // Another repository's skill first, so its answer is the one asked for first.
        &names(&["to-spec", "tdd", "grill-me"]),
        Some(CLAUDE_TEMPLATE),
        &places,
    );

    assert_eq!(
        unavailable(&skills),
        [
            ("to-spec", &Why::NotInstalled),
            (
                "grill-me",
                &Why::PluginScope {
                    plugin: "gone@team".to_string()
                }
            )
        ]
    );
}

#[test]
fn check_says_a_plugin_might_provide_a_skill_when_its_install_names_no_repository() {
    let home = Home::new();
    home.install_plugin_as("mine@team", &["tdd"], serde_json::json!({"scope": "local"}));

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(
        unavailable(&skills),
        [(
            "tdd",
            &Why::PluginScope {
                plugin: "mine@team".to_string()
            }
        )]
    );
    assert_eq!(
        skills.fix(None),
        Some(
            "see in Claude Code's `/plugin` whether `mine@team` is installed for this repository"
                .to_string()
        )
    );
}

#[test]
fn check_says_a_skill_is_not_installed_when_no_plugin_was_ever_installed() {
    let home = Home::new();
    fs::remove_file(home.plugins().join("installed_plugins.json")).unwrap();

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(unavailable(&skills), [("tdd", &Why::NotInstalled)]);
    assert!(
        skills
            .fix(Some(&home.config()))
            .unwrap()
            .starts_with("install `tdd`"),
        "{:?}",
        skills.fix(Some(&home.config()))
    );
}

#[test]
fn check_counts_a_plugin_when_any_of_its_installs_is_for_the_drovers_folder() {
    let home = Home::new();
    home.install_plugin_as(
        "mine@team",
        &["tdd"],
        serde_json::json!({"scope": "project", "projectPath": home.dir.path().join("other")}),
    );
    home.install_plugin_as("mine@team", &["tdd"], serde_json::json!({"scope": "user"}));

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &home.places());

    assert_eq!(unavailable(&skills), []);
}

/// A repository with the skill `tdd` installed for every project, and a drover that
/// starts in its folder `crates/`.
fn repository_with_tdd(home: &Home) -> (TempDir, Places) {
    let repo = crate::git::fixture::repository();
    let start = repo.path().join("crates");
    fs::create_dir_all(&start).unwrap();
    home.install(&home.config().join("skills"), "tdd");
    let places = Places {
        start,
        ..home.places()
    };
    (repo, places)
}

/// What `check` finds of a skill the root's local file turns off, on this platform. On
/// Windows Claude Code doesn't read that file, so nothing. Elsewhere the file is named as
/// `local_root` builds its path, from the common directory git gives for `start`, which
/// can differ from a temporary folder's own form, as a short name on Windows does.
fn turned_off_at_the_root(start: &Path) -> Vec<(String, Why)> {
    if cfg!(windows) {
        return Vec::new();
    }
    let common = crate::git::common_dir(start).unwrap();
    let file = common
        .parent()
        .unwrap()
        .join(".claude")
        .join("settings.local.json");
    vec![(
        "tdd".to_string(),
        Why::TurnedOff {
            file,
            value: "off".to_string(),
        },
    )]
}

fn owned(skills: &Skills) -> Vec<(String, Why)> {
    unavailable(skills)
        .into_iter()
        .map(|(skill, why)| (skill.to_string(), why.clone()))
        .collect()
}

#[test]
fn check_reads_local_settings_at_the_repository_root_for_a_drover_in_a_folder_below_it() {
    let home = Home::new();
    let (repo, places) = repository_with_tdd(&home);
    let places = Places {
        windows: cfg!(windows),
        ..places
    };
    let local = repo.path().join(".claude").join("settings.local.json");
    home.write(&local, r#"{"skillOverrides": {"tdd": "off"}}"#);
    // The shared file is read in the start folder alone.
    home.write(
        &repo.path().join(".claude").join("settings.json"),
        r#"{"skillOverrides": {"tdd": "on"}}"#,
    );

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &places);

    assert_eq!(owned(&skills), turned_off_at_the_root(&places.start));
}

#[test]
fn check_takes_the_roots_local_settings_over_the_start_folders() {
    let home = Home::new();
    let (repo, places) = repository_with_tdd(&home);
    home.write(
        &repo.path().join(".claude").join("settings.local.json"),
        r#"{"skillOverrides": {"tdd": "on"}}"#,
    );
    home.write(
        &places.start.join(".claude").join("settings.local.json"),
        r#"{"skillOverrides": {"tdd": "off"}}"#,
    );

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &places);

    assert_eq!(unavailable(&skills), []);
}

#[test]
fn check_reads_a_worktrees_local_settings_at_its_main_checkouts_root() {
    let home = Home::new();
    let (repo, places) = repository_with_tdd(&home);
    let fix = crate::git::fixture::run_worktree(repo.path());
    let local = repo.path().join(".claude").join("settings.local.json");
    home.write(&local, r#"{"skillOverrides": {"tdd": "off"}}"#);
    let in_worktree = Places {
        start: fix,
        windows: cfg!(windows),
        ..places
    };

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &in_worktree);

    assert_eq!(owned(&skills), turned_off_at_the_root(&in_worktree.start));
}

#[test]
fn check_reads_no_local_settings_at_the_root_on_windows_or_when_the_root_is_home() {
    let home = Home::new();
    let (repo, places) = repository_with_tdd(&home);
    home.write(
        &repo.path().join(".claude").join("settings.local.json"),
        r#"{"skillOverrides": {"tdd": "off"}}"#,
    );
    let on_windows = Places {
        windows: true,
        ..places.clone()
    };
    let at_home = Places {
        home: Some(repo.path().to_path_buf()),
        ..places
    };

    let windows = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &on_windows);
    let home_root = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &at_home);

    assert_eq!(unavailable(&windows), []);
    assert_eq!(unavailable(&home_root), []);
}

#[test]
fn check_reads_a_bare_repository_worktree_local_settings_in_the_start_folder_alone() {
    let home = Home::new();
    home.install(&home.config().join("skills"), "tdd");
    let clone = crate::git::fixture::bare_clone();
    let worktree = clone.path().join("main");
    let start = worktree.join("crates");
    fs::create_dir_all(&start).unwrap();
    let off = r#"{"skillOverrides": {"tdd": "off"}}"#;
    home.write(&worktree.join(".claude").join("settings.local.json"), off);
    home.write(
        &clone.path().join(".claude").join("settings.local.json"),
        off,
    );
    let places = Places {
        start,
        ..home.places()
    };

    let skills = check(&names(&["tdd"]), Some(CLAUDE_TEMPLATE), &places);

    assert_eq!(unavailable(&skills), []);
}
