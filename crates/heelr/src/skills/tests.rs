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
        fs::create_dir_all(home.repo().join(".git")).unwrap();
        fs::create_dir_all(home.start()).unwrap();
        home
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join(".claude")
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
            start: self.start(),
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
fn check_skips_when_the_drovers_template_isnt_installed() {
    let home = Home::new();

    let skills = check(&names(&["tdd"]), None, &home.places());

    assert!(
        matches!(&skills, Skills::Skipped { reason } if reason.contains("isn't installed")),
        "{skills:?}"
    );
}

#[test]
fn check_finds_a_personal_skill_and_one_in_a_folder_up_to_the_repositorys_root() {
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
fn check_says_a_skill_isnt_installed_when_no_folder_holds_its_skill_md() {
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
fn check_passes_over_a_settings_file_that_isnt_json() {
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
