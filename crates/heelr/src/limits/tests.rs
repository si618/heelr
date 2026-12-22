use super::fixture::folders;
use super::*;

/// Every path denied on a machine with each folder where its platform puts it.
const USUAL: [&str; 14] = [
    ".config/heelr/settings.json",
    "Library/Application Support/heelr/settings.json",
    "AppData/Roaming/heelr/settings.json",
    ".local/state/heelr/spaces/*/settings.json",
    "Library/Application Support/heelr/spaces/*/settings.json",
    "AppData/Local/heelr/spaces/*/settings.json",
    ".config/heelr/agents/**",
    "Library/Application Support/heelr/agents/**",
    "AppData/Roaming/heelr/agents/**",
    ".local/state/reavr/**",
    "Library/Application Support/reavr/**",
    "AppData/Local/reavr/**",
    ".config/reavr/**",
    "AppData/Roaming/reavr/**",
];

fn usual() -> Vec<Pattern> {
    USUAL.map(|path| Pattern::Home(path.to_string())).to_vec()
}

/// The paths `folders` denies beside the usual ones.
fn moved(folders: &Folders) -> Vec<(String, &'static str)> {
    folders
        .denied_writes()
        .into_iter()
        .filter_map(|pattern| match pattern {
            Pattern::Absolute { folder, under } => Some((folder, under)),
            Pattern::Home(_) | Pattern::File(_) => None,
        })
        .collect()
}

fn owned(paths: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
    paths
        .iter()
        .map(|&(folder, under)| (folder.to_string(), under))
        .collect()
}

#[test]
fn of_denies_every_role_the_same_paths() {
    let folders = folders(Platform::Linux, &[("HOME", "/home/ada")]);

    for role in ["drover", "worker", "reviewer", "verifier", "reflector"] {
        let limits = of(&Role::from(role), &folders).unwrap();

        assert_eq!(limits.deny_writes, usual(), "{role}");
    }
}

#[test]
fn of_denies_the_push_and_pull_request_commands_to_every_role_but_the_drover() {
    let folders = folders(Platform::Linux, &[("HOME", "/home/ada")]);
    let denied: [(&str, &[&str]); 5] = [
        ("drover", &[]),
        ("worker", &["git push", "gh pr", "az repos pr"]),
        ("reviewer", &["git push", "gh pr", "az repos pr"]),
        ("verifier", &["git push", "gh pr", "az repos pr"]),
        ("reflector", &["git push", "gh pr", "az repos pr"]),
    ];

    for (role, denied) in denied {
        let limits = of(&Role::from(role), &folders).unwrap();

        assert_eq!(limits.deny, denied, "{role}");
    }
}

#[test]
fn of_limits_no_role_that_runs_no_agent() {
    let folders = folders(Platform::Linux, &[("HOME", "/home/ada")]);

    for role in ["watch", "scribe"] {
        assert_eq!(of(&Role::from(role), &folders), None, "{role}");
    }
}

#[test]
fn denied_writes_adds_nothing_for_folders_in_their_usual_places() {
    let machines = [
        folders(Platform::Linux, &[("HOME", "/home/ada/")]),
        folders(Platform::MacOs, &[("HOME", "/Users/ada")]),
    ];

    for folders in machines {
        assert_eq!(folders.denied_writes(), usual(), "{folders:?}");
    }
}

#[test]
fn denied_writes_adds_nothing_for_windows_folders_in_their_usual_places() {
    let folders = folders(
        Platform::Windows,
        &[
            ("USERPROFILE", r"C:\Users\ada"),
            ("APPDATA", r"c:\users\ada\AppData\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\ada\AppData\Local"),
        ],
    );

    assert_eq!(folders.denied_writes(), usual());
}

/// Only a Unix host can have a folder with `\` in its name.
#[cfg(unix)]
#[test]
fn denied_writes_keeps_a_backslash_in_the_name_of_a_unix_folder() {
    let folders = folders(
        Platform::Linux,
        &[("HOME", "/home/ada"), ("REAVR_STATE", r"/srv/a\b")],
    );

    assert_eq!(moved(&folders), owned(&[(r"/srv/a\b", "**")]));
}

#[test]
fn denied_writes_adds_each_folder_that_a_variable_moves() {
    let folders = folders(
        Platform::Linux,
        &[
            ("HOME", "/home/ada"),
            ("HEELR_CONFIG", "/srv/config"),
            ("HEELR_STATE", "/srv/state/"),
            ("REAVR_STATE", "/srv/reavr"),
        ],
    );

    assert_eq!(
        moved(&folders),
        owned(&[
            ("/srv/config", "settings.json"),
            ("/srv/state", "spaces/*/settings.json"),
            ("/srv/config", "agents/**"),
            ("/srv/reavr", "**"),
        ])
    );
    assert_eq!(folders.denied_writes().len(), USUAL.len() + 4);
}

#[test]
fn denied_writes_adds_the_folders_the_platforms_own_variables_move() {
    let linux = folders(
        Platform::Linux,
        &[
            ("HOME", "/home/ada"),
            ("XDG_CONFIG_HOME", "/xdg/config"),
            ("XDG_STATE_HOME", "/xdg/state"),
        ],
    );

    assert_eq!(
        moved(&linux),
        owned(&[
            ("/xdg/config/heelr", "settings.json"),
            ("/xdg/state/heelr", "spaces/*/settings.json"),
            ("/xdg/config/heelr", "agents/**"),
            ("/xdg/state/reavr", "**"),
            ("/xdg/config/reavr", "**"),
        ])
    );
}

#[test]
fn denied_writes_adds_the_windows_folders_that_appdata_moves() {
    let windows = folders(
        Platform::Windows,
        &[
            ("USERPROFILE", r"C:\Users\ada"),
            ("APPDATA", r"D:\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\ada\AppData\Local"),
        ],
    );

    assert_eq!(
        moved(&windows),
        owned(&[
            ("D:/Roaming/heelr", "settings.json"),
            ("D:/Roaming/heelr", "agents/**"),
            ("D:/Roaming/reavr", "**"),
        ])
    );
}

#[test]
fn denied_writes_keeps_the_usual_paths_when_no_variable_names_a_folder() {
    let folders = folders(Platform::Linux, &[]);

    assert_eq!(folders.denied_writes(), usual());
}

/// The folders of this machine when `HEELR_CONFIG` names `config`.
fn configured(config: &Path) -> Folders {
    fixture::located(&[("HEELR_CONFIG", config.to_str().unwrap())])
}

/// Where `folders` denies writes to `agents/`, beside the usual places.
fn agents(folders: &Folders) -> Vec<String> {
    moved(folders)
        .into_iter()
        .filter_map(|(folder, under)| (under == "agents/**").then_some(folder))
        .collect()
}

#[test]
fn located_takes_the_parent_folders_out_of_a_moved_path() {
    let root = tempfile::tempdir().unwrap();
    for name in ["x", "config"] {
        std::fs::create_dir(root.path().join(name)).unwrap();
    }

    let folders = configured(&root.path().join("x").join("..").join("config"));

    let denied = agents(&folders);
    let real = folders.text(&root.path().join("config").canonicalize().unwrap());
    assert!(denied.contains(&real), "{denied:?} has no {real}");
    assert!(
        denied.iter().all(|folder| !folder.contains("..")),
        "{denied:?}"
    );
}

#[test]
fn located_resolves_the_part_that_exists_of_a_folder_that_does_not() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("x")).unwrap();
    let config = ["x", "..", "new", "..", "later", "config"]
        .iter()
        .fold(root.path().to_path_buf(), |path, part| path.join(part));

    let folders = configured(&config);

    let denied = agents(&folders);
    let root = folders.text(&root.path().canonicalize().unwrap());
    let real = format!("{root}/later/config");
    assert!(denied.contains(&real), "{denied:?} has no {real}");
}

/// Taking `link/..` out of the text would name `<root>/config`, which isn't the folder.
#[cfg(unix)]
#[test]
fn located_follows_a_link_before_it_takes_its_parent() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("far/x")).unwrap();
    std::os::unix::fs::symlink(root.path().join("far/x"), root.path().join("link")).unwrap();

    let folders = configured(&root.path().join("link/../config"));

    let real = root.path().canonicalize().unwrap().join("far/config");
    assert_eq!(agents(&folders), [folders.text(&real)]);
}

#[cfg(unix)]
#[test]
fn located_denies_a_linked_folder_by_both_its_paths() {
    let root = tempfile::tempdir().unwrap();
    let top = root.path().canonicalize().unwrap();
    std::fs::create_dir(top.join("far")).unwrap();
    std::os::unix::fs::symlink(top.join("far"), top.join("link")).unwrap();

    let folders = configured(&top.join("link"));

    assert_eq!(
        agents(&folders),
        [
            folders.text(&top.join("link")),
            folders.text(&top.join("far")),
        ]
    );
}

#[cfg(unix)]
#[test]
fn located_denies_the_real_path_of_a_usual_folder_that_is_a_link() {
    let root = tempfile::tempdir().unwrap();
    let top = root.path().canonicalize().unwrap();
    std::fs::create_dir_all(top.join("far")).unwrap();
    std::fs::create_dir_all(top.join(".config")).unwrap();
    std::os::unix::fs::symlink(top.join("far"), top.join(".config/heelr")).unwrap();

    let folders = folders(Platform::Linux, &[("HOME", top.to_str().unwrap())]).located();

    assert_eq!(agents(&folders), [folders.text(&top.join("far"))]);
}

/// What `canonicalize` gives on Windows starts with `\\?\`.
#[test]
fn denied_writes_reads_a_real_windows_path_as_the_folder_it_names() {
    let at = |config| {
        agents(&folders(
            Platform::Windows,
            &[("USERPROFILE", r"C:\Users\ada"), ("HEELR_CONFIG", config)],
        ))
    };

    assert_eq!(
        at(r"\\?\C:\Users\ada\AppData\Roaming\heelr"),
        Vec::<String>::new()
    );
    assert_eq!(at(r"\\?\D:\heelr"), ["D:/heelr"]);
    assert_eq!(at(r"\\?\UNC\contoso\heelr"), ["//contoso/heelr"]);
}

/// A config folder `config` and a state folder `state` under a temporary folder, with files
/// in `far` for links to name.
#[cfg(unix)]
struct Linked {
    _root: tempfile::TempDir,
    top: PathBuf,
}

#[cfg(unix)]
impl Linked {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().canonicalize().unwrap();
        for folder in ["config", "state/spaces/sp1", "far/agents"] {
            std::fs::create_dir_all(top.join(folder)).unwrap();
        }
        for file in ["far/settings.json", "far/agents/pi.toml"] {
            std::fs::write(top.join(file), "").unwrap();
        }
        Self { _root: root, top }
    }

    /// Makes `link` lead to `to`.
    fn link(&self, link: &str, to: &str) {
        std::os::unix::fs::symlink(self.top.join(to), self.top.join(link)).unwrap();
    }

    /// The patterns that come after those of the folders themselves, without the temporary
    /// folder in front.
    fn denied(&self) -> Vec<Pattern> {
        let name = |folder| self.top.join(folder).to_str().unwrap().to_string();
        let (config, state) = (name("config"), name("state"));
        let folders = fixture::located(&[("HEELR_CONFIG", &config), ("HEELR_STATE", &state)]);
        let own = Folders {
            links: Vec::new(),
            ..folders.clone()
        }
        .denied_writes();
        let short = |path: String| path.replace(&format!("{}/", self.top.display()), "");
        folders
            .denied_writes()
            .split_off(own.len())
            .into_iter()
            .map(|pattern| match pattern {
                Pattern::File(path) => Pattern::File(short(path)),
                Pattern::Absolute { folder, under } => Pattern::Absolute {
                    folder: short(folder),
                    under,
                },
                home @ Pattern::Home(_) => home,
            })
            .collect()
    }
}

#[cfg(unix)]
#[test]
fn denied_writes_adds_the_file_a_linked_settings_file_leads_to() {
    for link in ["config/settings.json", "state/spaces/sp1/settings.json"] {
        let linked = Linked::new();
        linked.link(link, "far/settings.json");

        let file = Pattern::File("far/settings.json".to_string());
        assert_eq!(linked.denied(), [file], "{link}");
    }
}

#[cfg(unix)]
#[test]
fn denied_writes_adds_the_folder_a_linked_agents_folder_leads_to() {
    let linked = Linked::new();
    linked.link("config/agents", "far/agents");

    assert_eq!(
        linked.denied(),
        [Pattern::Absolute {
            folder: "far/agents".to_string(),
            under: "**",
        }]
    );
}

/// A link to another file in `agents/` adds nothing, because that file is denied already.
#[cfg(unix)]
#[test]
fn denied_writes_adds_the_file_each_linked_profile_leads_to_outside_agents() {
    let linked = Linked::new();
    std::fs::create_dir(linked.top.join("config/agents")).unwrap();
    std::fs::write(linked.top.join("config/agents/agy.toml"), "").unwrap();
    linked.link("config/agents/pi.toml", "far/agents/pi.toml");
    linked.link("config/agents/codex.toml", "config/agents/agy.toml");

    assert_eq!(
        linked.denied(),
        [Pattern::File("far/agents/pi.toml".to_string())]
    );
}

#[cfg(unix)]
#[test]
fn denied_writes_adds_nothing_for_files_that_are_not_links() {
    let linked = Linked::new();
    std::fs::create_dir(linked.top.join("config/agents")).unwrap();
    for file in ["config/settings.json", "config/agents/pi.toml"] {
        std::fs::write(linked.top.join(file), "").unwrap();
    }

    assert_eq!(linked.denied(), []);
}

#[cfg(unix)]
#[test]
fn located_reads_two_slashes_at_the_start_as_one() {
    let folders = fixture::located(&[("HEELR_CONFIG", "//srv/heelr")]);

    assert_eq!(agents(&folders), ["/srv/heelr"]);
}

#[cfg(unix)]
#[test]
fn located_denies_where_a_linked_folder_that_is_not_there_yet_will_be() {
    let root = tempfile::tempdir().unwrap();
    let top = root.path().canonicalize().unwrap();
    std::os::unix::fs::symlink("./later/config", top.join("link")).unwrap();

    let folders = configured(&top.join("link"));

    assert_eq!(
        agents(&folders),
        [
            folders.text(&top.join("link")),
            folders.text(&top.join("later/config")),
        ]
    );
}

#[cfg(unix)]
#[test]
fn real_gives_up_on_links_that_go_round_in_a_circle() {
    let root = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink("b", root.path().join("a")).unwrap();
    std::os::unix::fs::symlink("a", root.path().join("b")).unwrap();

    assert_eq!(real(&root.path().join("a/config")), None);
}
