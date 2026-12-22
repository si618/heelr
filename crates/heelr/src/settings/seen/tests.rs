use std::assert_matches;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;
use crate::hc::fake::FakeHc;
use crate::roles::Command;
use crate::settings::{FILE, levels, write};
use crate::watch::Kind;

/// A state folder with the engineer's settings file in a config folder beside it, and the
/// space `id` in it, which reads both and has a folder.
fn space_in(root: &TempDir, id: &str) -> Space {
    let file = root.path().join("config").join(FILE);
    let space = Space::new(root.path(), id)
        .unwrap()
        .with_settings(Some(file));
    fs::create_dir_all(space.dir()).unwrap();
    space
}

fn set(place: &Place, key: Key, value: Option<Value>) {
    let changes = [(key, value)];
    write(&FakeHc::default(), Command::SettingsSet, place, &changes, 1).unwrap();
}

fn user(space: &Space) -> Place {
    Place::user(space.user_settings().unwrap())
}

/// What each piece of news a reading of `space`'s levels posts says.
fn read_news(space: &Space) -> Vec<String> {
    let news = levels(space, 9).unwrap().news;
    news.iter()
        .map(|item| {
            assert_eq!((item.kind, item.run.as_str()), (Kind::Setting, ""));
            item.detail.clone().unwrap()
        })
        .collect()
}

#[test]
fn compare_makes_a_new_spaces_copy_and_posts_nothing_of_a_recorded_value() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    set(&user(&space), Key::ReviewRounds, Some(Value::Count(5)));

    let news = read_news(&space);

    assert_eq!(news, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(space.dir().join(USER_SEEN)).unwrap(),
        fs::read_to_string(user(&space).file).unwrap()
    );
}

#[test]
fn compare_posts_nothing_for_a_value_saved_before_the_spaces_copy() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let file = user(&space).file;
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{"review": {"rounds": 5}}"#).unwrap();

    let news = read_news(&space);

    assert_eq!(news, Vec::<String>::new());
}

#[test]
fn compare_posts_a_change_made_through_heelr_with_its_old_and_new_value() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    set(&user(&space), Key::NewsDays, Some(Value::Count(7)));
    read_news(&space);
    set(&user(&space), Key::NewsDays, Some(Value::Count(14)));
    set(&user(&space), Key::CleanAuto, Some(Value::Switch(true)));

    let news = read_news(&space);
    let again = read_news(&space);

    assert_eq!(
        news,
        [
            "`news.days` changed at the user level from 7 to 14",
            "`clean.auto` changed at the user level from not set to on",
        ]
    );
    assert_eq!(again, Vec::<String>::new());
    assert_eq!(space.news().read::<News>().unwrap().records.len(), 2);
}

#[test]
fn compare_says_a_hand_edit_was_made_outside_heelr() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let session = Place::session(&space);
    set(&session, Key::ReviewRounds, Some(Value::Count(5)));
    read_news(&space);
    fs::write(&session.file, r#"{"review": {"rounds": 1}}"#).unwrap();

    let news = read_news(&space);

    assert_eq!(
        news,
        [
            "`review.rounds` changed at the session level from 5 to 1, over any repository's `.heelr.json`, outside `heelr`, and its change log doesn't record it"
        ]
    );
}

#[test]
fn compare_escapes_what_a_hand_written_model_could_hide_the_warning_with() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let session = Place::session(&space);
    set(&session, Key::ModelsWorker, Some(Value::from("opus")));
    read_news(&space);
    let text = r#"{"models": {"worker": "a\nb\u001b[8m\u202e"}}"#;
    fs::write(&session.file, text).unwrap();

    let news = read_news(&space);

    assert_eq!(
        news,
        [
            r"`models.worker` changed at the session level from opus to a\nb\u{1b}[8m\u{202e}, over any repository's `.heelr.json`, outside `heelr`, and its change log doesn't record it"
        ]
    );
}

#[test]
fn compare_says_a_value_removed_by_hand_was_removed_outside_heelr() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    set(&user(&space), Key::ReviewRounds, Some(Value::Count(5)));
    read_news(&space);
    fs::write(user(&space).file, "{}").unwrap();

    let news = read_news(&space);

    assert_eq!(
        news,
        [
            "`review.rounds` changed at the user level from 5 to not set, outside `heelr`, and its change log doesn't record it"
        ]
    );
}

#[test]
fn compare_posts_a_user_change_once_in_each_space_and_none_in_a_space_made_after() {
    let root = tempfile::tempdir().unwrap();
    let first = space_in(&root, "sp1");
    let second = space_in(&root, "sp2");
    read_news(&first);
    read_news(&second);
    set(&user(&first), Key::ReviewRounds, Some(Value::Count(4)));
    let later = space_in(&root, "sp3");

    let news = [&first, &second, &later, &first, &second].map(read_news);

    let changed = vec!["`review.rounds` changed at the user level from not set to 4".to_string()];
    assert_eq!(
        news,
        [changed.clone(), changed, Vec::new(), Vec::new(), Vec::new()]
    );
}

#[test]
fn compare_posts_a_hand_edit_made_while_no_reader_ran_at_the_next_read() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    set(&user(&space), Key::ReflectOnDown, Some(Value::Switch(true)));
    read_news(&space);
    fs::write(user(&space).file, r#"{"reflect": {"on_down": false}}"#).unwrap();
    fs::write(
        user(&space).file,
        r#"{"reflect": {"on_down": true}, "news": {"days": 2}}"#,
    )
    .unwrap();

    let news = read_news(&space);

    assert_eq!(news.len(), 1, "{news:?}");
    assert!(
        news[0].starts_with(
            "`news.days` changed at the user level from not set to 2, outside `heelr`"
        ),
        "{news:?}"
    );
}

#[test]
fn compare_does_nothing_for_a_space_with_no_folder() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("config").join(FILE);
    let space = Space::new(root.path(), "sp1")
        .unwrap()
        .with_settings(Some(file));
    fs::create_dir_all(root.path().join("config")).unwrap();
    fs::write(user(&space).file, r#"{"review": {"rounds": 5}}"#).unwrap();

    let news = read_news(&space);

    assert_eq!(news, Vec::<String>::new());
    assert!(!space.dir().exists());
}

#[test]
fn compare_takes_a_copy_that_is_not_settings_as_none() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    set(&user(&space), Key::NewsDays, Some(Value::Count(3)));
    fs::write(space.dir().join(USER_SEEN), "{ half").unwrap();

    let news = read_news(&space);

    assert_eq!(news, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(space.dir().join(USER_SEEN)).unwrap(),
        fs::read_to_string(user(&space).file).unwrap()
    );
}

#[test]
fn compare_posts_once_that_a_spaces_own_file_is_not_settings_and_reading_carries_on() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let session = Place::session(&space);
    set(&session, Key::ReviewRounds, Some(Value::Count(5)));
    read_news(&space);
    fs::write(&session.file, r#"{"review": {"rounds": 0}}"#).unwrap();

    let first = levels(&space, 9).unwrap();
    let again = read_news(&space);

    let said: Vec<_> = first
        .news
        .iter()
        .map(|news| news.detail.clone().unwrap())
        .collect();
    assert_eq!(
        said,
        [format!(
            "couldn't read the settings in {}: `review.rounds` is 0, and it takes a whole number from 1 up, so Heelr ignores the whole file at the session level: `heelr settings set --space sp1` writes it afresh",
            session.file.display()
        )]
    );
    assert_eq!(first.session, crate::settings::Set::default());
    assert_eq!(again, Vec::<String>::new());
}

#[test]
fn compare_refuses_an_engineers_file_that_is_not_settings() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let file = user(&space).file;
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "{ half").unwrap();

    let result = levels(&space, 9);

    assert_matches!(error_of(&result), Some(Error::Settings { .. }));
}

/// A folder where the news log goes fails every append to it. A user level's change and a
/// space's own file that isn't settings are posted from two places.
#[test]
fn compare_posts_a_change_again_when_its_news_was_not_written() {
    for is_own_file in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let space = space_in(&root, "sp1");
        read_news(&space);
        let file = if is_own_file {
            space.dir().join(FILE)
        } else {
            user(&space).file
        };
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = if is_own_file {
            "not settings"
        } else {
            r#"{"news": {"days": 7}}"#
        };
        fs::write(&file, text).unwrap();
        let log = space.dir().join("news.jsonl");
        fs::create_dir(&log).unwrap();
        levels(&space, 9).unwrap_err();
        fs::remove_dir(&log).unwrap();

        let news = read_news(&space);

        assert_eq!(news.len(), 1, "is_own_file: {is_own_file}");
        assert_eq!(read_news(&space), Vec::<String>::new());
    }
}

#[test]
fn compare_posts_a_change_to_one_reviewers_model() {
    let root = tempfile::tempdir().unwrap();
    let space = space_in(&root, "sp1");
    let session = Place::session(&space);
    set(&session, Key::ModelsWorker, Some(Value::from("sonnet")));
    read_news(&space);
    let sceptic = Key::from_name("models.reviewers.sceptic").unwrap();
    set(&session, sceptic, Some(Value::from("opus")));

    let news = read_news(&space);

    assert_eq!(
        news,
        [
            "`models.reviewers.sceptic` changed at the session level from not set to opus, over any repository's `.heelr.json`"
        ]
    );
}
