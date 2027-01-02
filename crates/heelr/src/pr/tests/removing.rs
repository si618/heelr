//! Taking a pull request off the machine: what goes, what stays, and what a second try finds.

use std::thread;
use std::time::Duration;

use super::*;
use crate::error::error_of;
use crate::pr::remove::remove_in;

/// Every path under `folder`, without following a link.
fn under(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| {
            let more = path.symlink_metadata().unwrap().is_dir();
            let inner = if more { under(&path) } else { Vec::new() };
            [vec![path], inner].concat()
        })
        .collect()
}

/// Opens pull request 2 of the same repository, which has the first one's commits.
fn open_second(site: &Site) -> Opened {
    let head = ["update-ref", "refs/pull/2/head", "refs/pull/1/head"];
    git_run(&site.bare(), &head);
    site.says_of(2, |_| {});
    let link = "https://github.com/contoso/site/pull/2".parse().unwrap();
    site.try_open(&link).unwrap()
}

#[test]
fn remove_without_yes_says_what_goes_and_deletes_nothing() {
    let site = Site::new();
    let opened = site.open();
    note(&opened);
    let before = under(&site.reavr());

    let removal = remove_in(&site.reavr(), &site.link, false).unwrap();

    assert_eq!(under(&site.reavr()), before);
    assert_eq!(
        removal.to_text(),
        "Fix the header by ada, into `main`\n  https://github.com/contoso/site/pull/1\nthis would delete, for good:\n  your 1 comment, and the viewed marks\n  Heelr's copy of the pull request\n  the clone of contoso/site, which no other pull request uses\nnothing was removed: to remove it, run `heelr pr remove https://github.com/contoso/site/pull/1 --yes`"
    );
}

#[test]
fn remove_leaves_nothing_of_the_only_pull_request_and_nothing_its_record_points_at() {
    let site = Site::new();
    let opened = site.open();
    note(&opened);
    let (engineers, _) = site.engineers();
    let record = Record {
        folder: engineers.clone(),
        ..opened.record.clone()
    };
    let path = kept(&opened).dir().join("pr.json");
    fs::write(path, serde_json::to_string(&record).unwrap()).unwrap();

    let removal = remove_in(&site.reavr(), &site.link, true).unwrap();

    assert_eq!(
        (removal.removed, removal.comments, removal.clone),
        (true, 1, true)
    );
    let reavr = site.reavr();
    let mut left = under(&reavr);
    left.sort();
    assert_eq!(
        left,
        ["prs", "repos", "repos.lock"].map(|name| reavr.join(name))
    );
    assert!(engineers.join("mine.txt").exists());
}

#[test]
fn remove_keeps_the_clone_and_the_review_of_another_pull_request() {
    let site = Site::new();
    let first = site.open();
    let second = open_second(&site);
    note(&second);

    let removal = remove_in(&site.reavr(), &site.link, true).unwrap();

    assert!(!removal.clone);
    assert_eq!(files(&diff_of(&second))[0].0, "new.txt");
    let listed = listed(&site.reavr()).unwrap().pulls;
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].record.pull.number, listed[0].comments), (2, 1));
    let key = &first.record.key;
    for args in [&["for-each-ref"][..], &["worktree", "list"]] {
        let printed = git_run(&site.clone(), args);
        assert!(!printed.contains(key), "{args:?}: {printed}");
        assert!(printed.contains(&second.record.key), "{args:?}: {printed}");
    }
}

#[test]
fn remove_takes_each_review_of_one_pull_request() {
    let site = Site::new();
    let opened = site.open();
    note(&opened);
    let older = site.reavr().join("prs").join("pr-older");
    let record = Record {
        key: "pr-older".to_string(),
        at: 1,
        ..opened.record.clone()
    };
    let text = serde_json::to_string(&record).unwrap();
    state::write_whole(&older.join("pr.json"), &text).unwrap();

    remove_in(&site.reavr(), &site.link, true).unwrap();

    assert_eq!(under(&site.reavr().join("prs")), Vec::<PathBuf>::new());
}

#[test]
fn remove_refuses_a_pull_request_that_was_never_opened_and_makes_nothing() {
    let site = Site::new();

    let refused = remove_in(&site.reavr(), &site.link, true);

    assert!(matches!(
        error_of(&refused),
        Some(Error::PullNotOpened { .. })
    ));
    assert!(!site.reavr().exists());
}

#[test]
fn remove_waits_for_a_command_that_works_in_the_clone() {
    let site = Site::new();
    site.open();
    let (repository, lock) = lock_repository(&site.reavr(), "contoso/site").unwrap();

    thread::scope(|scope| {
        let removed = scope.spawn(|| remove_in(&site.reavr(), &site.link, true).unwrap());
        thread::sleep(Duration::from_millis(100));

        assert!(!removed.is_finished());
        assert!(repository.join("clone").exists());
        drop(lock);
    });

    assert!(!repository.exists());
}

#[test]
fn a_review_that_waited_while_its_repository_was_removed_starts_it_again() {
    let site = Site::new();
    site.open();
    let (repository, lock) = lock_repository(&site.reavr(), "contoso/site").unwrap();

    let opened = thread::scope(|scope| {
        let opened = scope.spawn(|| open_second(&site));
        thread::sleep(Duration::from_millis(100));
        for name in ["clone", "repo.json", "lock"] {
            state::remove_all(&repository.join(name)).unwrap();
        }
        drop(lock);
        opened.join().unwrap()
    });

    assert_eq!(files(&diff_of(&opened)).len(), 1);
    let again = site.clone();
    assert!(again.with_file_name("repo.json").exists());
    assert!(!again.starts_with(&repository));
}

#[test]
fn a_review_clears_what_a_removal_left_of_a_repository_and_nothing_else() {
    let site = Site::new();
    site.open();
    let repository = site.clone().parent().unwrap().to_path_buf();
    for name in ["clone", "repo.json"] {
        state::remove_all(&repository.join(name)).unwrap();
    }
    let other = repository.with_file_name("repo-other");
    fs::create_dir_all(other.join("clone")).unwrap();

    open_second(&site);

    assert!(!repository.exists());
    assert!(other.join("clone").exists());
}

#[test]
fn remove_takes_the_repository_that_an_earlier_removal_left() {
    let site = Site::new();
    let opened = site.open();
    fs::remove_dir_all(kept(&opened).dir()).unwrap();

    let asked = remove_in(&site.reavr(), &site.link, false).unwrap();
    let before = site.clone().exists();
    remove_in(&site.reavr(), &site.link, true).unwrap();
    let again = remove_in(&site.reavr(), &site.link, true);

    let text = asked.to_text();
    assert!(
        text.contains("what's left of contoso/site, which no"),
        "{text}"
    );
    assert!(before);
    assert_eq!(under(&site.reavr().join("repos")), Vec::<PathBuf>::new());
    assert!(matches!(
        error_of(&again),
        Some(Error::PullNotOpened { .. })
    ));
}

#[test]
fn two_removals_at_once_leave_no_repository() {
    let site = Site::new();
    site.open();
    let (_, lock) = lock_repository(&site.reavr(), "contoso/site").unwrap();

    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| remove_in(&site.reavr(), &site.link, true).unwrap());
        }
        thread::sleep(Duration::from_millis(100));
        drop(lock);
    });

    assert_eq!(under(&site.reavr().join("repos")), Vec::<PathBuf>::new());
}

#[cfg(unix)]
mod links {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    use super::*;

    #[test]
    fn remove_deletes_a_link_and_not_what_it_leads_to() {
        let site = Site::new();
        let opened = site.open();
        let (engineers, _) = site.engineers();
        symlink(&engineers, kept(&opened).dir().join("reviews").join("out")).unwrap();
        symlink(&engineers, site.clone().join("out")).unwrap();

        remove_in(&site.reavr(), &site.link, true).unwrap();

        assert!(engineers.join("mine.txt").exists());
        assert_eq!(listed(&site.reavr()).unwrap().pulls.len(), 0);
    }

    #[test]
    fn remove_refuses_a_folder_that_a_link_puts_elsewhere() {
        for name in ["prs", "clone"] {
            let site = Site::new();
            site.open();
            open_second(&site);
            let (path, elsewhere) = match name {
                "prs" => (site.reavr().join("prs"), site.folder.path().join("away")),
                _ => (site.clone(), site.folder.path().join("away")),
            };
            fs::rename(&path, &elsewhere).unwrap();
            symlink(&elsewhere, &path).unwrap();
            let before = under(&elsewhere);

            let refused = remove_in(&site.reavr(), &site.link, true);

            let why = error_of(&refused);
            assert!(matches!(why, Some(Error::PullOutside { .. })), "{why:?}");
            assert_eq!(under(&elsewhere), before, "{name}");
        }
    }

    #[test]
    fn remove_again_finishes_one_that_failed_part_way() {
        let site = Site::new();
        let opened = site.open();
        note(&opened);
        let reviews = kept(&opened).dir().join("reviews");
        let allow = |mode| fs::set_permissions(&reviews, fs::Permissions::from_mode(mode));
        allow(0o500).unwrap();

        let failed = remove_in(&site.reavr(), &site.link, true);
        let still = listed(&site.reavr()).unwrap().pulls.len();
        let named = site.clone().with_file_name("repo.json").exists();
        allow(0o700).unwrap();
        remove_in(&site.reavr(), &site.link, true).unwrap();

        assert!(matches!(error_of(&failed), Some(Error::State { .. })));
        assert_eq!(still, 1);
        assert!(
            named,
            "a review that starts here has to wait for the removal"
        );
        assert_eq!(under(&site.reavr().join("prs")), Vec::<PathBuf>::new());
        assert_eq!(under(&site.reavr().join("repos")), Vec::<PathBuf>::new());
    }
}
