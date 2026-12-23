use std::assert_matches;
use std::fs;

use tempfile::TempDir;

use super::*;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{ROLE_LABEL, SPACE_LABEL};
use crate::state::{Demo, demo_folder, write_whole};

/// A state folder, with the engineer's settings file in a config folder beside it, and the
/// space `sp1` that reads both.
fn space() -> (TempDir, Space) {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("config").join(FILE);
    let space = Space::new(root.path(), "sp1")
        .unwrap()
        .with_settings(Some(file));
    (root, space)
}

fn user(space: &Space) -> Place {
    Place::user(space.user_settings().unwrap())
}

/// The engineer's own terminal, which carries no role.
fn engineer() -> FakeHc {
    FakeHc::default()
}

/// A worker's terminal in `sp1`.
fn worker() -> FakeHc {
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal(
            "t2",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "worker")],
        )],
        ..FakeHc::default()
    }
}

fn set(place: &Place, key: Key, value: Option<Value>, at: u64) -> Written {
    write(
        &engineer(),
        Command::SettingsSet,
        place,
        &[(key, value)],
        at,
    )
    .unwrap()
}

fn rounds(count: u32) -> Set {
    Set {
        review_rounds: Some(count),
        ..Set::default()
    }
}

#[test]
fn resolve_takes_the_flag_then_the_session_then_the_repository_then_the_user() {
    let days = |count| Set {
        news_days: Some(count),
        review_rounds: Some(count),
        ..Set::default()
    };
    let all = Levels {
        session: days(2),
        user: days(4),
        ..Levels::default()
    };
    let no_session = Levels {
        user: days(4),
        ..Levels::default()
    };

    let flag = count(Key::NewsDays, Some(1), &days(3), &all);
    let session = count(Key::ReviewRounds, None, &days(3), &all);
    let repository = count(Key::ReviewRounds, None, &days(3), &no_session);
    let user = count(Key::ReviewRounds, None, &Set::default(), &no_session);
    let default = count(Key::ReviewRounds, None, &Set::default(), &Levels::default());

    assert_eq!([flag, session, repository, user, default], [1, 2, 3, 4, 3]);
}

#[test]
fn resolve_skips_the_places_a_key_does_not_take() {
    let project = Set {
        news_days: Some(30),
        clean_auto: Some(true),
        ..Set::default()
    };

    let days = count(Key::NewsDays, None, &project, &Levels::default());
    let rounds = count(
        Key::ReviewRounds,
        Some(9),
        &Set::default(),
        &Levels::default(),
    );
    let auto = switch(Key::CleanAuto, &project, &Levels::default());

    assert_eq!(days, 7, "no repository sets `news.days`");
    assert_eq!(rounds, 3, "no flag sets `review.rounds`");
    assert!(!auto, "no repository sets `clean.auto`");
}

#[test]
fn write_records_each_change_with_its_old_and_new_value() {
    let (_root, space) = space();
    let place = Place::session(&space);

    set(&place, Key::ReviewRounds, Some(Value::Count(5)), 10);
    set(&place, Key::ReviewRounds, None, 20);

    let log = place.log().read::<Change>().unwrap().records;
    assert_eq!(
        place.log().path(),
        space.dir().join("settings-changes.jsonl")
    );
    assert_eq!(
        log,
        [
            Change {
                at: 10,
                key: "review.rounds".to_string(),
                old: None,
                new: Some(Value::Count(5)),
                level: Level::Session,
            },
            Change {
                at: 20,
                key: "review.rounds".to_string(),
                old: Some(Value::Count(5)),
                new: None,
                level: Level::Session,
            },
        ]
    );
    assert_eq!(read(Some(&place.file)).unwrap(), Set::default());
}

#[test]
fn write_keeps_the_user_levels_log_beside_its_settings_file() {
    let (root, space) = space();

    set(&user(&space), Key::NewsDays, Some(Value::Count(2)), 1);

    let log = root.path().join("config").join("settings-changes.jsonl");
    let line = fs::read_to_string(log).unwrap();
    assert_eq!(
        line,
        "{\"at\":1,\"key\":\"news.days\",\"old\":null,\"new\":2,\"level\":\"user\"}\n"
    );
}

#[test]
fn write_refuses_a_terminal_that_carries_a_role_at_either_level_and_writes_nothing() {
    let (_root, space) = space();

    for by in [
        Command::SettingsSet,
        Command::SettingsUnset,
        Command::UpSet,
        Command::DemoSet,
    ] {
        for place in [user(&space), Place::session(&space)] {
            let change = [(Key::ReviewRounds, Some(Value::Count(1)))];

            let refused = write(&worker(), by, &place, &change, 1).unwrap_err();

            assert_eq!(
                refused.to_string(),
                format!(
                    "`{}` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `worker`",
                    by.name()
                )
            );
            assert!(
                !place.file.exists(),
                "{by:?} wrote {}",
                place.file.display()
            );
            assert!(!place.log().path().exists());
        }
    }
}

#[test]
fn write_changes_no_file_when_its_change_log_cannot_be_opened() {
    let (_root, space) = space();
    let place = Place::session(&space);
    set(&place, Key::ReviewRounds, Some(Value::Count(2)), 1);
    let before = fs::read_to_string(&place.file).unwrap();
    // A log that's a folder can't take a line.
    fs::remove_file(place.log().path()).unwrap();
    fs::create_dir(place.log().path()).unwrap();

    let result = write(
        &engineer(),
        Command::SettingsSet,
        &place,
        &[(Key::ReviewRounds, Some(Value::Count(9)))],
        2,
    );

    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&place.file).unwrap(), before);
}

#[test]
fn read_counts_a_value_written_by_hand_that_its_change_log_does_not_record() {
    let (_root, space) = space();
    let place = Place::session(&space);
    set(&place, Key::ReviewRounds, Some(Value::Count(5)), 1);
    fs::write(
        &place.file,
        r#"{"review": {"rounds": 1}, "clean": {"auto": true}}"#,
    )
    .unwrap();

    let read = place.read().unwrap();

    assert_eq!(
        read,
        Set {
            review_rounds: Some(1),
            clean_auto: Some(true),
            ..Set::default()
        }
    );
}

#[test]
fn read_counts_a_value_saved_before_the_change_log_existed() {
    let (_root, space) = space();
    let place = user(&space);
    fs::create_dir_all(place.file.parent().unwrap()).unwrap();
    fs::write(&place.file, r#"{"review": {"rounds": 5}}"#).unwrap();

    let read = place.read().unwrap();

    assert_eq!(read, rounds(5));
}

#[test]
fn levels_reads_both_levels() {
    let (_root, space) = space();
    set(
        &Place::session(&space),
        Key::ReviewRounds,
        Some(Value::Count(5)),
        1,
    );
    set(&user(&space), Key::ReviewRounds, Some(Value::Count(4)), 1);

    let levels = levels(&space, 3).unwrap();

    assert_eq!((levels.session, levels.user), (rounds(5), rounds(4)));
}

#[test]
fn levels_gives_a_demo_with_real_agents_its_own_level_alone() {
    let (root, space) = space();
    let user = space.user_settings().unwrap().to_path_buf();
    set(&Place::user(&user), Key::NewsDays, Some(Value::Count(9)), 1);
    let demo = Demo {
        space: "sp1".to_string(),
        folder: demo_folder(root.path()),
        at: 7,
        fake: false,
    };
    let pointer = Space::own(root.path(), "sp1").unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    let demo = Space::new(root.path(), "sp1")
        .unwrap()
        .with_settings(Some(user));
    set(
        &Place::session(&demo),
        Key::ReviewRounds,
        Some(Value::Count(5)),
        1,
    );

    let read = levels(&demo, 2).unwrap();
    let text = r#"{"review": {"rounds": 9, "layout": "split", "colours": "blue-orange"}, "news": {"days": 1}, "clean": {"auto": true}, "reflect": {"on_down": false}}"#;
    fs::write(demo.dir().join(FILE), text).unwrap();
    let by_hand = levels(&demo, 3).unwrap();

    assert_eq!((read.session, read.user), (rounds(5), Set::default()));
    assert_eq!(read.news, []);
    // An agent that writes the file itself is news to the engineer.
    // A change to a key the demo ignores is no news.
    assert_eq!(by_hand.news.len(), 1);
    assert_eq!(by_hand.session, rounds(9));
    assert!(
        by_hand
            .news
            .iter()
            .all(|news| news.to_text().contains("outside `heelr`")),
        "{by_hand:?}"
    );
}

#[test]
fn named_is_the_level_a_demo_with_real_agents_reads_and_its_news_names_that_space() {
    let root = tempfile::tempdir().unwrap();
    let place_in = |space: &str, fake: bool| {
        let demo = Demo {
            space: space.to_string(),
            folder: demo_folder(root.path()),
            at: 7,
            fake,
        };
        let pointer = Space::own(root.path(), space).unwrap().demo_pointer();
        write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
        Place::named(root.path(), space, Some(Key::ReviewRounds)).unwrap()
    };
    let real = place_in("heelr-demo", false);
    let fake = place_in("heelr-demo-fake", true);
    let demo = Space::new(root.path(), "heelr-demo").unwrap();
    set(&real, Key::ReviewRounds, Some(Value::Count(5)), 1);
    let start = levels(&demo, 1).unwrap();
    let refused = Place::named(root.path(), "heelr-demo", Some(Key::CleanAuto)).unwrap_err();
    let removes = Place::named(root.path(), "heelr-demo", None).unwrap();
    fs::write(&real.file, "{ half").unwrap();

    let broken = levels(&demo, 2).unwrap();
    set(&real, Key::ReviewVerifiers, Some(Value::Count(2)), 3);
    let fixed = levels(&demo, 4).unwrap();

    assert_eq!(real.file, root.path().join("demo/state").join(FILE));
    let own = root.path().join("spaces/heelr-demo-fake").join(FILE);
    assert_eq!(fake.file, own);
    assert_eq!(start.session, rounds(5));
    assert_eq!(
        refused.to_string(),
        "this demo can't take `clean.auto`: `clean.auto` isn't `models.*`, `review.rounds`, `review.clean_rounds`, or `review.verifiers`, which are all a demo reads"
    );
    assert_eq!(removes, real);
    let told = broken.news[0].to_text();
    assert!(
        told.contains("`heelr settings set --space heelr-demo` writes it afresh"),
        "{told}"
    );
    assert_eq!(fixed.session.review_verifiers, Some(2));
    // The value the broken file dropped is news, with the command that sets it again.
    let news = fs::read_to_string(demo.news().path()).unwrap();
    assert!(
        news.contains("--space heelr-demo review.rounds 5"),
        "{news}"
    );
}

#[test]
fn levels_reads_none_for_a_space_that_was_given_no_settings_or_runs_a_demo_with_fake_agents() {
    let (root, space) = space();
    set(
        &Place::session(&space),
        Key::ReviewRounds,
        Some(Value::Count(5)),
        1,
    );
    let plain = Space::new(root.path(), "sp1").unwrap();
    let demo = Demo {
        space: "sp1".to_string(),
        folder: demo_folder(root.path()),
        at: 7,
        fake: true,
    };
    let pointer = Space::own(root.path(), "sp1").unwrap().demo_pointer();
    write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
    let demo = Space::new(root.path(), "sp1")
        .unwrap()
        .with_settings(space.user_settings().map(Path::to_path_buf));
    let own = Place::session(&demo);
    set(&own, Key::ReviewRounds, Some(Value::Count(5)), 1);

    assert_eq!(levels(&plain, 2).unwrap(), Levels::default());
    assert_eq!(levels(&demo, 2).unwrap(), Levels::default());
}

#[test]
fn a_space_set_to_five_rounds_stops_after_five_while_another_stops_after_three() {
    let (root, first) = space();
    let second = Space::new(root.path(), "sp2")
        .unwrap()
        .with_settings(first.user_settings().map(Path::to_path_buf));
    set(
        &Place::session(&first),
        Key::ReviewRounds,
        Some(Value::Count(5)),
        1,
    );
    let repository = Set::default();

    let first = count(
        Key::ReviewRounds,
        None,
        &repository,
        &levels(&first, 2).unwrap(),
    );
    let second = count(
        Key::ReviewRounds,
        None,
        &repository,
        &levels(&second, 2).unwrap(),
    );

    assert_eq!((first, second), (5, 3));
}

#[test]
fn write_writes_a_spaces_own_file_that_is_not_settings_afresh_and_refuses_the_engineers() {
    let (_root, space) = space();
    let session = Place::session(&space);
    let user = user(&space);
    for place in [&session, &user] {
        fs::create_dir_all(place.file.parent().unwrap()).unwrap();
        fs::write(&place.file, r#"{"review": {"rounds": 0}}"#).unwrap();
    }

    let made = set(&session, Key::ReviewRounds, Some(Value::Count(5)), 1);
    let refused = write(
        &engineer(),
        Command::SettingsSet,
        &user,
        &[(Key::ReviewRounds, Some(Value::Count(5)))],
        1,
    );

    assert_eq!(made.changes[0].old, None);
    assert_eq!(session.read().unwrap(), rounds(5));
    assert_matches!(error_of(&refused), Some(Error::Settings { .. }));
    assert_eq!(
        fs::read_to_string(&user.file).unwrap(),
        r#"{"review": {"rounds": 0}}"#
    );
}

/// The space's own file with `review.rounds` 5, `news.days` 14, and `review.clean_rounds`
/// 1, each recorded, and `review.verifiers` set then removed, then broken by a hand-written
/// zero.
fn broken_after_three_values(space: &Space) -> Place {
    let session = Place::session(space);
    set(&session, Key::ReviewRounds, Some(Value::Count(5)), 1);
    set(&session, Key::NewsDays, Some(Value::Count(14)), 2);
    set(&session, Key::ReviewCleanRounds, Some(Value::Count(1)), 3);
    set(&session, Key::ReviewVerifiers, Some(Value::Count(2)), 4);
    set(&session, Key::ReviewVerifiers, None, 5);
    fs::write(
        &session.file,
        r#"{"review": {"rounds": 0, "clean_rounds": 1}, "news": {"days": 14}}"#,
    )
    .unwrap();
    session
}

/// Sets `review.rounds` to 6 in the broken file, which writes it afresh.
fn set_six_rounds(session: &Place) -> Written {
    set(session, Key::ReviewRounds, Some(Value::Count(6)), 6)
}

fn removed(key: Key, old: u32) -> Change {
    Change {
        at: 6,
        key: key.name().to_string(),
        old: Some(Value::Count(old)),
        new: None,
        level: Level::Session,
    }
}

#[test]
fn write_records_each_value_a_fresh_write_drops_as_removed() {
    let (_root, space) = space();
    let session = broken_after_three_values(&space);

    let made = set_six_rounds(&session);

    let dropped = [
        removed(Key::NewsDays, 14),
        removed(Key::ReviewCleanRounds, 1),
    ];
    assert_eq!(made.dropped, dropped);
    let records = session.log().read::<Change>().unwrap().records;
    assert_eq!(records[6..], dropped);
    assert_eq!(session.read().unwrap(), rounds(6));
}

#[test]
fn write_posts_news_naming_each_value_a_fresh_write_drops_and_how_to_set_it_again() {
    let (_root, space) = space();
    let session = broken_after_three_values(&space);

    set_six_rounds(&session);

    let details: Vec<String> = space
        .news()
        .read::<News>()
        .unwrap()
        .records
        .into_iter()
        .filter_map(|news| news.detail)
        .collect();
    assert_eq!(
        details,
        [
            "`news.days` was 14 at the session level, and writing its file afresh dropped it, so Heelr no longer counts it: set it again with `heelr settings set --space sp1 news.days 14`",
            "`review.clean_rounds` was 1 at the session level, and writing its file afresh dropped it, so Heelr no longer counts it: set it again with `heelr settings set --space sp1 review.clean_rounds 1`",
        ]
    );
}

#[test]
fn write_returns_the_change_it_was_given_apart_from_the_values_it_dropped() {
    let (_root, space) = space();
    let session = broken_after_three_values(&space);

    let made = set_six_rounds(&session);

    let six = Change {
        at: 6,
        key: Key::ReviewRounds.name().to_string(),
        old: None,
        new: Some(Value::Count(6)),
        level: Level::Session,
    };
    assert_eq!(made.changes, [six]);
}

#[test]
fn write_drops_no_key_that_a_later_change_in_the_same_call_sets() {
    let (_root, space) = space();
    let session = broken_after_three_values(&space);

    let made = write(
        &engineer(),
        Command::UpSet,
        &session,
        &[
            (Key::ReviewRounds, Some(Value::Count(6))),
            (Key::NewsDays, Some(Value::Count(7))),
        ],
        6,
    )
    .unwrap();

    assert_eq!(made.dropped, [removed(Key::ReviewCleanRounds, 1)]);
    let news = space.news().read::<News>().unwrap().records;
    assert_eq!(news.len(), 1, "{news:?}");
    let records = session.log().read::<Change>().unwrap().records;
    assert!(
        !records[5..]
            .iter()
            .any(|change| change.key == "news.days" && change.new.is_none()),
        "{records:?}"
    );
}
