use tempfile::TempDir;

use super::*;
use crate::settings::FILE;
use crate::watch::Kind;

/// A space with a folder, whose config folder is `config` under `root`.
fn space_in(root: &TempDir, id: &str) -> Space {
    let space = Space::new(root.path(), id)
        .unwrap()
        .with_settings(Some(root.path().join("config").join(FILE)));
    fs::create_dir_all(space.dir()).unwrap();
    space
}

/// Writes `text` to `name` in the config folder's `agents/`.
fn write(root: &TempDir, name: &str, text: &str) {
    let folder = root.path().join("config").join(PROFILES);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name), text).unwrap();
}

/// What each piece of news a comparison in `space` posts says.
fn compared(space: &Space) -> Vec<String> {
    compare_profiles(space, 9)
        .unwrap()
        .news
        .into_iter()
        .map(|news| {
            assert_eq!((news.at, news.kind), (9, Kind::Setting));
            news.detail.unwrap()
        })
        .collect()
}

#[test]
fn compare_profiles_makes_a_new_spaces_copy_and_posts_nothing() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "pi.toml", "name = 'pi'");

    let news = compared(&space);

    assert_eq!(news, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(space.dir().join(PROFILES_SEEN)).unwrap(),
        r#"{"pi.toml":"name = 'pi'"}"#
    );
}

#[test]
fn compare_profiles_posts_each_file_added_changed_or_removed_once() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "agy.toml", "1");
    write(&root, "codex.toml", "1");
    write(&root, "kept.toml", "1");
    compared(&space);
    write(&root, "agy.toml", "2");
    fs::remove_file(root.path().join("config/agents/codex.toml")).unwrap();
    write(&root, "pi.toml", "1");

    let news = compared(&space);
    let again = compared(&space);

    assert_eq!(
        news,
        [
            "`agents/agy.toml` changed in Heelr's config folder. This `heelr` reads no profile file, so no agent starts differently",
            "`agents/codex.toml` was removed from Heelr's config folder. This `heelr` reads no profile file, so no agent starts differently",
            "`agents/pi.toml` was added to Heelr's config folder. This `heelr` reads no profile file, so no agent starts differently",
        ]
    );
    assert_eq!(again, Vec::<String>::new());
    assert_eq!(space.news().read::<News>().unwrap().records.len(), 3);
}

#[test]
fn compare_profiles_posts_the_first_file_of_a_folder_made_since_the_copy() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    compared(&space);
    write(&root, "pi.toml", "1");

    assert_eq!(compared(&space).len(), 1);
}

#[test]
fn compare_profiles_posts_a_change_in_each_space() {
    let root = tempfile::tempdir().unwrap();
    let spaces = ["sp1", "sp2"].map(|id| space_in(&root, id));
    spaces.iter().for_each(|space| drop(compared(space)));
    write(&root, "pi.toml", "1");

    let news = spaces.each_ref().map(|space| compared(space).len());

    assert_eq!(news, [1, 1]);
}

#[test]
fn compare_profiles_passes_over_a_file_that_is_no_profile() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    compared(&space);
    write(&root, "pi.toml.swp", "1");
    write(&root, "README.md", "1");

    assert_eq!(compared(&space), Vec::<String>::new());
}

#[test]
fn compare_profiles_compares_nothing_in_a_space_that_reads_no_settings() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let demo = Space::new(root.path(), "sp1").unwrap();

    compare_profiles(&demo, 9).unwrap();

    assert!(!space.dir().join(PROFILES_SEEN).exists());
}

#[test]
fn compare_profiles_counts_a_copy_cut_short_as_none() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "pi.toml", "1");
    fs::write(space.dir().join(PROFILES_SEEN), r#"{"pi.t"#).unwrap();

    let news = compared(&space);

    assert_eq!(news, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(space.dir().join(PROFILES_SEEN)).unwrap(),
        r#"{"pi.toml":"1"}"#
    );
}

#[test]
fn compare_profiles_passes_over_a_folder_named_as_a_profile_file() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    compared(&space);
    write(&root, "pi.toml", "1");
    fs::create_dir(root.path().join("config/agents/x.toml")).unwrap();

    let found = compare_profiles(&space, 9).unwrap();

    assert_eq!(found.news.len(), 1);
    assert_eq!(not_compared(&Ok(found)), None);
}

/// A link to itself can't be read, whoever runs the test.
#[cfg(unix)]
#[test]
fn compare_profiles_compares_the_rest_when_a_file_cannot_be_read() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "agy.toml", "1");
    write(&root, "pi.toml", "1");
    compared(&space);
    let agy = root.path().join("config/agents/agy.toml");
    fs::remove_file(&agy).unwrap();
    std::os::unix::fs::symlink(&agy, &agy).unwrap();
    write(&root, "pi.toml", "2");

    let found = compare_profiles(&space, 9).unwrap();

    let details: Vec<String> = found.news.iter().filter_map(|n| n.detail.clone()).collect();
    assert_eq!(details.len(), 1, "{details:?}");
    assert!(details[0].starts_with("`agents/pi.toml` changed"));
    let said = not_compared(&Ok(found)).unwrap();
    assert!(
        said.starts_with("compared the profile files with this space's copy, apart from"),
        "{said}"
    );
    assert!(said.contains("agy.toml"), "{said}");
    assert_eq!(
        fs::read_to_string(space.dir().join(PROFILES_SEEN)).unwrap(),
        r#"{"agy.toml":"1","pi.toml":"2"}"#
    );
}

/// A folder where the news log goes fails every append to it.
#[test]
fn compare_profiles_posts_a_change_again_when_its_news_was_not_written() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    compared(&space);
    write(&root, "pi.toml", "1");
    let log = space.dir().join("news.jsonl");
    fs::create_dir(&log).unwrap();
    compare_profiles(&space, 9).unwrap_err();
    fs::remove_dir(&log).unwrap();

    let news = compared(&space);

    assert_eq!(news.len(), 1);
    assert_eq!(compared(&space), Vec::<String>::new());
}

/// Reading a named pipe waits for a writer, so the comparison runs in a thread that a
/// failure leaves behind.
#[cfg(unix)]
#[test]
fn compare_profiles_passes_over_a_named_pipe() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "pi.toml", "1");
    compared(&space);
    let made = std::process::Command::new("mkfifo")
        .arg(root.path().join("config/agents/x.toml"))
        .status()
        .unwrap();
    assert!(made.success());
    write(&root, "pi.toml", "2");
    let (done, waits) = std::sync::mpsc::channel();

    std::thread::spawn(move || done.send(compare_profiles(&space, 9).unwrap()));
    let found = waits.recv_timeout(std::time::Duration::from_secs(10));

    let found = found.expect("the comparison read the pipe");
    assert_eq!(found.news.len(), 1);
    assert_eq!(not_compared(&Ok(found)), None);
}

#[cfg(unix)]
#[test]
fn compare_profiles_compares_the_file_a_link_names() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    write(&root, "pi.txt", "1");
    let agents = root.path().join("config/agents");
    std::os::unix::fs::symlink(agents.join("pi.txt"), agents.join("pi.toml")).unwrap();
    compared(&space);
    write(&root, "pi.txt", "2");

    let news = compared(&space);

    assert_eq!(news.len(), 1);
    assert!(news[0].starts_with("`agents/pi.toml` changed"), "{news:?}");
}
