use tempfile::TempDir;

use super::*;
#[cfg(unix)]
use crate::limits::fixture::located;
use crate::limits::fixture::{folders, windows_config, windows_share_with_linked_settings};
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
            summary: "`heelr start` denies `git push`, `gh pr`, `az repos pr` to the worker, reviewer, verifier, reflector, and denies every role writes to Heelr's settings and profile files and Reavr's folders".to_string(),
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

#[test]
fn with_limits_warns_of_a_folder_no_rule_can_name() {
    let folders = folders(
        Platform::Windows,
        &[
            ("USERPROFILE", r"C:\Users\ada"),
            ("APPDATA", r"\\contoso\ada"),
        ],
    );

    let check = checked(&templates(&[]), &folders);

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        "no rule of `claude-code` can name //contoso/ada/heelr, //contoso/ada/reavr, so no agent is denied writes there"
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

#[cfg(unix)]
#[test]
fn with_limits_names_where_a_link_among_the_denied_paths_leads() {
    let root = TempDir::new().unwrap();
    let top = root.path().canonicalize().unwrap();
    fs::create_dir(top.join("far")).unwrap();
    std::os::unix::fs::symlink(top.join("far"), top.join("agents")).unwrap();

    let check = checked(
        &templates(&[]),
        &located(&[("HEELR_CONFIG", top.to_str().unwrap())]),
    );

    assert_eq!(check.outcome, Outcome::Ok);
    let said = format!(
        "and to where their links lead: {0}/agents to {0}/far. An agent started before",
        top.display()
    );
    assert!(check.summary.contains(&said), "{}", check.summary);
}

#[cfg(unix)]
#[test]
fn with_limits_warns_of_a_link_that_leads_to_nothing() {
    let root = TempDir::new().unwrap();
    std::os::unix::fs::symlink("missing.json", root.path().join("settings.json")).unwrap();

    let check = checked(
        &templates(&[]),
        &located(&[("HEELR_CONFIG", root.path().to_str().unwrap())]),
    );

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.summary,
        format!(
            "{}/settings.json leads to nothing, so no agent is denied writes to where that link points",
            root.path().display()
        )
    );
}

/// `Z:` is a mapped drive in the first, and the second is a usual folder that's a junction.
#[test]
fn with_limits_passes_a_folder_with_a_path_a_rule_can_name_and_says_which_has_none() {
    for (path, named) in [
        (r"Z:\heelr", "Z:/heelr"),
        (
            r"C:\Users\ada\AppData\Roaming\heelr",
            "C:/Users/ada/AppData/Roaming/heelr",
        ),
    ] {
        let folders = windows_config(path, r"\\?\UNC\contoso\heelr");

        let check = checked(&templates(&[]), &folders);

        assert_eq!(check.outcome, Outcome::Ok, "{}", check.summary);
        let said = format!(
            ". A write through {named} is denied, and one through //contoso/heelr isn't, because no rule can name it"
        );
        assert!(check.summary.ends_with(&said), "{}", check.summary);
    }
}

/// The home folder's rule names the link itself, though its whole path is a network path.
#[test]
fn with_limits_counts_a_link_in_a_usual_folder_on_a_share_as_named() {
    let check = |real| checked(&templates(&[]), &windows_share_with_linked_settings(real));

    let on_a_drive = check(r"C:\dotfiles\settings.json");
    let on_the_share = check(r"\\contoso\dotfiles\settings.json");

    assert_eq!(on_a_drive.outcome, Outcome::Ok);
    assert!(
        !on_a_drive.summary.contains("no rule can name"),
        "{}",
        on_a_drive.summary
    );
    assert_eq!(on_the_share.outcome, Outcome::Ok);
    assert!(
        on_the_share.summary.ends_with(
            ". A write through //contoso/ada/AppData/Roaming/heelr/settings.json is denied, and one through //contoso/dotfiles/settings.json isn't, because no rule can name it"
        ),
        "{}",
        on_the_share.summary
    );
}

/// `agents/` is denied whole, so a file that isn't there yet is too. A link that leads on
/// from there to somewhere else isn't.
#[cfg(unix)]
#[test]
fn with_limits_warns_of_a_link_to_nothing_only_when_it_points_outside_agents() {
    let root = TempDir::new().unwrap();
    let agents = root.path().join(PROFILES);
    fs::create_dir(&agents).unwrap();
    let folders = || located(&[("HEELR_CONFIG", root.path().to_str().unwrap())]);
    let link = |to: &str, name: &str| std::os::unix::fs::symlink(to, agents.join(name)).unwrap();
    link("agy.toml", "codex.toml");

    let inside = checked(&templates(&[]), &folders());
    link("../missing.toml", "on");
    link("on", "pi.toml");
    let outside = checked(&templates(&[]), &folders());
    fs::remove_file(agents.join("pi.toml")).unwrap();
    link("../missing", "sub");
    link("sub/x.toml", "pi.toml");
    let through_a_folder = checked(&templates(&[]), &folders());

    assert_eq!(inside.outcome, Outcome::Ok, "{}", inside.summary);
    let said = format!(
        "{}/pi.toml leads to nothing, so no agent is denied writes to where that link points",
        agents.display()
    );
    assert_eq!(outside.summary, said);
    assert_eq!(through_a_folder.summary, said);
}
