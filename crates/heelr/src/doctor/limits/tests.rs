use tempfile::TempDir;

use super::*;
#[cfg(unix)]
use crate::limits::fixture::located;
use crate::limits::fixture::{folders, windows_config};
use crate::state::Platform;

/// A folder with the template of each role, whose command is `commands`' for its name, or
/// what `just install-templates` writes.
fn templates(commands: &[(&str, &str)]) -> TempDir {
    let folder = TempDir::new().unwrap();
    for (_, name) in &ROLES {
        let command = commands.iter().find(|(other, _)| other == name).map_or(
            "export PATH='/bin':\"$PATH\"; exec heelr start",
            |(_, command)| command,
        );
        fs::write(
            folder.path().join(format!("{name}.md")),
            format!("---\ncommand: {command}\n---\nBody.\n"),
        )
        .unwrap();
    }
    folder
}

/// The folders of a machine whose Heelr config folder is `config`.
fn configured(config: &Path) -> Folders {
    folders(
        Platform::current(),
        &[("HEELR_CONFIG", config.to_str().unwrap())],
    )
}

fn checked(templates: &TempDir, folders: &Folders) -> Check {
    with_limits(Report::empty(), Some(templates.path()), folders)
        .checks
        .remove(0)
}

#[test]
fn with_limits_passes_an_install_whose_agents_all_get_them() {
    let config = TempDir::new().unwrap();

    let check = checked(&templates(&[]), &configured(config.path()));

    assert_eq!(
        check,
        Check {
            id: "limits",
            outcome: Outcome::Ok,
            summary: "only the drover may push or open pull requests, and no agent may change Heelr's settings".to_string(),
            fix: None,
        }
    );
}

#[test]
fn with_limits_warns_of_a_template_that_starts_its_agent_itself() {
    let config = TempDir::new().unwrap();
    let templates = templates(&[("heelr-worker", "claude $(heelr session)")]);

    let check = checked(&templates, &configured(config.path()));

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        "Heelr's limits don't reach an agent started from heelr-worker, whose command isn't `heelr start`"
    );
    assert_eq!(check.fix.as_deref(), Some("just install-templates"));
}

#[test]
fn with_limits_leaves_a_missing_template_to_the_templates_check() {
    let config = TempDir::new().unwrap();

    let check = checked(&TempDir::new().unwrap(), &configured(config.path()));

    assert_eq!(check.outcome, Outcome::Ok);
}

/// Heelr's config folder is the one the check opens, so it's local: a network path there makes
/// Windows ask the network.
#[test]
fn with_limits_warns_of_a_folder_no_rule_can_name() {
    let config = TempDir::new().unwrap();
    let folders = folders(
        Platform::Windows,
        &[
            ("USERPROFILE", r"C:\Users\ada"),
            ("HEELR_CONFIG", config.path().to_str().unwrap()),
            ("HEELR_STATE", r"\\contoso\ada\state"),
            ("APPDATA", r"\\contoso\ada"),
        ],
    );

    let check = checked(&templates(&[]), &folders);

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        "no rule of `claude-code` can name //contoso/ada/reavr, //contoso/ada/state, so no agent is denied writes there"
    );
}

#[test]
fn with_limits_says_a_profile_file_has_no_effect() {
    let config = TempDir::new().unwrap();
    fs::create_dir(config.path().join(PROFILES)).unwrap();
    fs::write(config.path().join(PROFILES).join("pi.toml"), "").unwrap();

    let check = checked(&templates(&[]), &configured(config.path()));

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        "this heelr reads no profile file, so pi.toml in agents/ in its config folder changes no agent"
    );
}

#[test]
fn with_limits_names_every_fault_and_fix_at_once() {
    let config = TempDir::new().unwrap();
    fs::write(config.path().join(PROFILES), "a file where the folder goes").unwrap();
    let templates = templates(&[("heelr-drover", "claude"), ("heelr-worker", "claude")]);

    let check = checked(&templates, &configured(config.path()));

    assert!(
        check.summary.contains("heelr-drover, heelr-worker"),
        "{}",
        check.summary
    );
    assert!(
        check.summary.contains("; the profile files weren't read"),
        "{}",
        check.summary
    );
    assert_eq!(
        check.fix.as_deref(),
        Some("just install-templates; make agents/ in Heelr's config folder readable")
    );
}

/// `Z:` is a mapped drive in the first, and the second is a usual folder that's a junction.
#[test]
fn with_limits_passes_a_folder_when_a_rule_can_name_one_of_its_paths() {
    for path in [r"Z:\heelr", r"C:\Users\ada\AppData\Roaming\heelr"] {
        let folders = windows_config(path, r"\\?\UNC\contoso\heelr");

        let check = checked(&templates(&[]), &folders);

        assert_eq!(check.outcome, Outcome::Ok, "{}", check.summary);
    }
}

/// `PASSED`, which the line starts with, is fixed text, so this fails when the lists stop
/// saying the same. The test below covers the links that follow it.
#[test]
fn the_line_of_a_passing_check_says_what_the_lists_deny() {
    let config = TempDir::new().unwrap();
    let folders = configured(config.path());

    for (role, _) in &ROLES {
        let limits = crate::limits::of(role, &folders).unwrap();

        let may_push = !["git push", "gh pr", "az repos pr"]
            .iter()
            .all(|command| limits.deny.contains(command));
        assert_eq!(may_push, *role == Role::Drover, "{role:?}");
        let writes = format!("{:?}", limits.deny_writes);
        for file in [".config/heelr/settings.json", "spaces/*/settings.json"] {
            assert!(writes.contains(file), "{role:?} may write {file}: {writes}");
        }
    }
}

#[cfg(unix)]
#[test]
fn with_limits_names_where_each_link_leads() {
    let root = TempDir::new().unwrap();
    let top = root.path().canonicalize().unwrap();
    fs::create_dir(top.join("far")).unwrap();
    fs::write(top.join("far/settings.json"), "").unwrap();
    std::os::unix::fs::symlink("far", top.join("agents")).unwrap();
    std::os::unix::fs::symlink("far/settings.json", top.join("settings.json")).unwrap();

    let check = checked(
        &templates(&[]),
        &located(&[("HEELR_CONFIG", top.to_str().unwrap())]),
    );

    assert_eq!(check.outcome, Outcome::Ok);
    let said = format!(
        "{PASSED}. {0}/settings.json is a link to {0}/far/settings.json. {0}/agents is a link to {0}/far",
        top.display()
    );
    assert_eq!(check.summary, said);
}
