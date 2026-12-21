use super::*;

const SHA: &str = "d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90";

fn stamp(dirty: bool) -> Stamp {
    Stamp {
        commit: SHA.to_string(),
        dirty,
    }
}

#[test]
fn parse_reads_a_clean_commit() {
    let parsed = Stamp::parse(SHA);

    assert_eq!(parsed, Some(stamp(false)));
}

#[test]
fn parse_reads_a_dirty_commit() {
    let parsed = Stamp::parse(&format!("{SHA}-dirty\n"));

    assert_eq!(parsed, Some(stamp(true)));
}

#[test]
fn parse_refuses_text_that_is_not_a_commit() {
    let refused = ["", "unknown", "d5ce81", "D5CE8154", &format!("{SHA}0")];

    let parsed: Vec<Option<Stamp>> = refused.iter().map(|text| Stamp::parse(text)).collect();

    assert_eq!(parsed, vec![None; refused.len()]);
}

#[test]
fn version_text_names_a_clean_commit() {
    let text = version_text("0.0.0", Some(&stamp(false)));

    assert_eq!(text, "0.0.0 (d5ce815)");
}

#[test]
fn version_text_names_a_dirty_commit() {
    let text = version_text("0.0.0", Some(&stamp(true)));

    assert_eq!(text, "0.0.0 (d5ce815, dirty)");
}

#[test]
fn version_text_says_unknown_without_a_stamp() {
    let text = version_text("0.0.0", None);

    assert_eq!(text, "0.0.0 (unknown)");
}

#[test]
fn version_is_the_text_for_this_builds_stamp() {
    let shown = version();

    assert_eq!(
        shown,
        version_text(env!("CARGO_PKG_VERSION"), own().as_ref())
    );
}

#[test]
fn checkout_of_reads_the_file_beside_the_program() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(CHECKOUT_FILE), "/src/heelr/main\n").unwrap();

    let checkout = checkout_of(&folder.path().join("heelr"));

    assert_eq!(checkout, Some(PathBuf::from("/src/heelr/main")));
}

#[test]
fn checkout_of_is_none_without_the_file() {
    let folder = tempfile::tempdir().unwrap();

    let checkout = checkout_of(&folder.path().join("heelr"));

    assert_eq!(checkout, None);
}

#[test]
fn of_template_reads_the_key_from_the_front_matter() {
    let text = format!(
        "---\r\ndescription: A worker.\r\ncommand: claude\r\n{TEMPLATE_KEY}: {SHA}-dirty\r\n---\r\nBody.\r\n"
    );

    let read = of_template(&text);

    assert_eq!(read, Some(stamp(true)));
}

#[test]
fn of_template_ignores_the_key_in_the_body() {
    let text = format!("---\ncommand: claude\n---\n{TEMPLATE_KEY}: {SHA}\n");

    let read = of_template(&text);

    assert_eq!(read, None);
}

#[test]
fn of_template_reads_empty_front_matter_as_holding_no_stamp() {
    let text = format!("---\n---\n{TEMPLATE_KEY}: {SHA}\n---\n");

    let read = of_template(&text);

    assert_eq!(read, None);
}

#[test]
fn templates_folder_prefers_xdg_config_home_on_every_platform() {
    let var = |name: &str| (name == "XDG_CONFIG_HOME").then(|| OsString::from("/xdg"));

    let folder = templates_folder(Platform::Windows, var);

    assert_eq!(
        folder,
        Some(Path::new("/xdg").join("herdr-core").join("templates"))
    );
}

#[test]
fn templates_folder_is_under_appdata_on_windows() {
    let var = |name: &str| match name {
        "APPDATA" => Some(OsString::from("/roaming")),
        "HOME" => Some(OsString::from("/home/me")),
        _ => None,
    };

    let folder = templates_folder(Platform::Windows, var);

    assert_eq!(
        folder,
        Some(Path::new("/roaming").join("herdr-core").join("templates"))
    );
}

#[test]
fn templates_folder_is_under_dot_config_on_macos() {
    let var = |name: &str| (name == "HOME").then(|| OsString::from("/home/me"));

    let folder = templates_folder(Platform::MacOs, var);

    assert_eq!(
        folder,
        Some(
            Path::new("/home/me")
                .join(".config")
                .join("herdr-core")
                .join("templates")
        )
    );
}

#[test]
fn templates_in_reads_only_the_templates_heelr_starts_and_names_the_rest_missing() {
    let folder = tempfile::tempdir().unwrap();
    let stamped = format!("---\ncommand: claude\n{TEMPLATE_KEY}: {SHA}\n---\n");
    fs::write(folder.path().join("heelr-worker.md"), &stamped).unwrap();
    fs::write(
        folder.path().join("heelr-drover.md"),
        "---\ncommand: c\n---\n",
    )
    .unwrap();
    fs::write(folder.path().join("reviewer.md"), &stamped).unwrap();
    fs::write(
        folder.path().join("heelr-retired.md"),
        "---\ncommand: c\n---\n",
    )
    .unwrap();

    let templates = templates_in(folder.path()).unwrap();

    assert_eq!(
        templates.found,
        [
            ("heelr-drover".to_string(), None),
            ("heelr-worker".to_string(), Some(stamp(false))),
        ]
    );
    assert_eq!(
        templates.missing,
        [
            "heelr-fake-drover",
            "heelr-fake-reflector",
            "heelr-fake-reviewer",
            "heelr-fake-verifier",
            "heelr-fake-worker",
            "heelr-reflector",
            "heelr-reviewer",
            "heelr-verifier",
        ]
    );
}

#[test]
fn templates_in_names_every_template_missing_from_a_folder_that_is_not_there() {
    let folder = tempfile::tempdir().unwrap();

    let templates = templates_in(&folder.path().join("templates")).unwrap();

    assert_eq!(templates.found, []);
    assert_eq!(templates.missing.len(), TEMPLATES.len());
}

#[test]
fn label_round_trips_a_dirty_stamp_through_parse() {
    let dirty = stamp(true);

    let label = dirty.label();
    let read = Stamp::parse(&label);

    // Fails if `label` and `parse` agree with each other but not with `HEELR_COMMIT`.
    assert_eq!(label, format!("{}-dirty", dirty.commit));
    assert_eq!(read, Some(dirty));
}

#[test]
fn label_of_a_clean_stamp_is_its_full_commit() {
    let clean = stamp(false);

    assert_eq!(clean.label(), clean.commit);
}

proptest::proptest! {
    #[test]
    fn parse_reads_back_the_label_of_any_stamp(
        commit in "[0-9a-f]{7,40}",
        dirty: bool,
    ) {
        let stamp = Stamp { commit, dirty };

        let read = Stamp::parse(&stamp.label());

        proptest::prop_assert_eq!(read, Some(stamp));
    }
}
