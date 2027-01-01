use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::diff::{self, Diff};
use crate::finish;
use crate::git::fixture::{commit_file, repository, run as git_run};
use crate::hc::fake::{FakeHc, terminal};
use crate::text::is_unseen;

mod checks;

/// GitHub's stand-in, a folder the `fake` provider reads, with a folder where the pull
/// request's author works, and Reavr's state folder.
struct Site {
    folder: TempDir,
    link: Link,
    /// The time of the next command, which is later than the one before.
    now: AtomicU64,
}

impl Site {
    /// Pull request 1 of `contoso/site`, which adds `new.txt` to `main` from the branch `fix`.
    fn new() -> Self {
        let first = repository();
        let folder = TempDir::new().unwrap();
        let bare = folder.path().join("contoso").join("site.git");
        let copy = |args: &[&str], to: &Path| {
            let from = first.path().to_str().unwrap();
            let to = to.to_str().unwrap();
            git_run(
                folder.path(),
                &[&["clone", "--quiet"], args, &[from, to]].concat(),
            );
        };
        copy(&["--bare"], &bare);
        copy(&[], &folder.path().join("author"));
        let site = Self {
            link: "https://github.com/contoso/site/pull/1".parse().unwrap(),
            folder,
            now: AtomicU64::new(7),
        };
        git_run(&site.author(), &["config", "core.autocrlf", "false"]);
        git_run(&site.author(), &["checkout", "--quiet", "-b", "fix"]);
        commit_file(&site.author(), "new.txt", "one\n");
        site.push();
        site.says(|_| {});
        site
    }

    fn author(&self) -> PathBuf {
        self.folder.path().join("author")
    }

    fn bare(&self) -> PathBuf {
        self.folder.path().join("contoso").join("site.git")
    }

    /// Pushes the author's `main`, and their `HEAD` as the pull request's.
    fn push(&self) {
        let bare = self.bare();
        let refs = ["+HEAD:refs/pull/1/head", "+main:refs/heads/main"];
        git_run(
            &self.author(),
            &[&["push", "--quiet", bare.to_str().unwrap()], &refs[..]].concat(),
        );
    }

    /// Writes GitHub's answer, changed by `change`.
    fn says(&self, change: impl FnOnce(&mut serde_json::Value)) {
        self.says_of(1, change);
    }

    fn says_of(&self, number: u32, change: impl FnOnce(&mut serde_json::Value)) {
        let repo = json!({"full_name": "contoso/site", "private": false, "visibility": "public"});
        let main = git::commit(&self.bare(), "main").unwrap().unwrap();
        let pushed = format!("refs/pull/{number}/head");
        let head = git::commit(&self.bare(), &pushed).unwrap();
        let mut answer = json!({
            "title": "Fix the header", "user": {"login": "ada"},
            "base": {"ref": "main", "sha": main, "repo": repo},
            "head": {"ref": "fix", "sha": head, "repo": repo},
            "state": "open", "merged_at": null,
        });
        change(&mut answer);
        let folder = self.folder.path().join("contoso").join("site");
        state::write_whole(&folder.join(format!("{number}.json")), &answer.to_string()).unwrap();
    }

    fn try_open(&self, link: &Link) -> anyhow::Result<Opened> {
        self.open_with(link, |_, _| false)
    }

    /// Opens `link` from `folder`, with a live terminal in each of `places`.
    fn open_from(&self, folder: &Path, places: &[&Path]) -> Opened {
        let named: Vec<(String, &Path)> = places
            .iter()
            .enumerate()
            .map(|(n, cwd)| (format!("t{n}"), *cwd))
            .collect();
        let hc = FakeHc {
            terminals: named.iter().map(|(id, _)| terminal(id, &[])).collect(),
            folders: named
                .iter()
                .map(|(id, cwd)| (id.clone(), cwd.to_string_lossy().into_owned()))
                .collect(),
            ..FakeHc::default()
        };
        self.open_with(&self.link, |said, clone| {
            lend(&hc, Some(folder), said, clone)
        })
        .unwrap()
    }

    /// A clone the engineer has, whose remote is GitHub, with a commit that was never pushed.
    /// It gives that commit too.
    fn engineers(&self) -> (PathBuf, String) {
        let clone = self.folder.path().join("engineers");
        let (from, to) = (self.bare(), clone.to_str().unwrap());
        let from = from.to_str().unwrap();
        let args = ["clone", "--quiet", "--origin", "origin", from, to];
        git_run(self.folder.path(), &args);
        // The longest match wins, so a rewrite of GitHub's address in the machine's config loses.
        for owner in ["Contoso", "contoso", "fabrikam"] {
            let own = format!("https://github.com/{owner}/");
            git_run(&clone, &["config", &format!("url.{own}.insteadOf"), &own]);
        }
        let github = "https://github.com/Contoso/site.git";
        git_run(&clone, &["remote", "set-url", "origin", github]);
        let unpushed = commit_file(&clone, "mine.txt", "mine\n");
        (clone, unpushed)
    }

    fn open_with(
        &self,
        link: &Link,
        lend: impl FnOnce(&PullRequest, &Path) -> bool,
    ) -> anyhow::Result<Opened> {
        let provider = Provider::Fake(self.folder.path().to_path_buf());
        let now = self.now.fetch_add(1, Ordering::Relaxed);
        open(&self.reavr(), &provider, link, now, lend)
    }

    fn open(&self) -> Opened {
        self.try_open(&self.link).unwrap()
    }

    fn reavr(&self) -> PathBuf {
        self.folder.path().join("reavr")
    }

    /// The one clone Reavr made.
    fn clone(&self) -> PathBuf {
        let repos = self.reavr().join("repos");
        let keys = state::names(&repos).unwrap();
        assert_eq!(keys.len(), 1, "{keys:?}");
        repos.join(&keys[0]).join("clone")
    }
}

/// Where the review of `opened` is kept, found from its folder as `heelr review` finds it.
fn kept(opened: &Opened) -> Space {
    state_of(&opened.record.folder).unwrap().unwrap()
}

fn diff_of(opened: &Opened) -> Diff {
    diff::of_round(&kept(opened), SPACE_ID, &opened.record.folder, None, &[]).unwrap()
}

/// Each file of `diff`, with the digest a viewed mark is kept by.
fn files(diff: &Diff) -> Vec<(&str, &str)> {
    diff.files
        .iter()
        .map(|file| (file.change.path.as_str(), file.digest.as_str()))
        .collect()
}

fn note(opened: &Opened) -> String {
    let said = Said {
        file: Some("new.txt".to_string()),
        line: Some(1),
        body: "Why one?".to_string(),
        ..Said::default()
    };
    comments::add(&kept(opened), &opened.record.folder, said, 8)
        .unwrap()
        .to_text()
}

#[test]
fn open_shows_the_pull_requests_own_change_and_who_made_it() {
    let site = Site::new();

    let opened = site.open();

    let diff = diff_of(&opened);
    assert_eq!((opened.round, opened.new_round), (1, true));
    assert_eq!(files(&diff).len(), 1);
    assert_eq!(files(&diff)[0].0, "new.txt");
    let pull = diff.pull.unwrap();
    assert_eq!(
        (pull.title.as_str(), pull.author.as_str()),
        ("Fix the header", "ada")
    );
    assert_eq!((pull.base.as_str(), pull.fork), ("main", false));
}

#[test]
fn open_checks_out_the_base_and_writes_no_file_of_the_pull_request() {
    let site = Site::new();

    let folder = site.open().record.folder;

    assert!(folder.join("kept.txt").exists());
    assert!(!folder.join("new.txt").exists());
    assert_eq!(git_run(&folder, &["branch", "--show-current"]), "");
    let refs = git_run(&site.clone(), &["for-each-ref", "--format=%(refname)"]);
    let others: Vec<&str> = refs
        .lines()
        .filter(|it| !it.starts_with("refs/heelr/reavr/pr-"))
        .collect();
    assert_eq!(others, [""; 0]);
}

#[test]
fn open_makes_no_round_when_nothing_was_pushed() {
    let site = Site::new();
    let first = site.open();

    let again = site.open();

    assert_eq!((again.round, again.new_round), (1, false));
    assert_eq!(again.record.key, first.record.key);
}

#[test]
fn open_keeps_the_review_when_only_its_checkout_is_deleted() {
    let site = Site::new();
    let first = site.open();
    note(&first);
    fs::remove_dir_all(&first.record.folder).unwrap();

    let again = site.open();

    assert_eq!(again.record.key, first.record.key);
    assert_eq!(diff_of(&again).threads[0].claim, "Why one?");
}

#[test]
fn open_starts_a_new_review_when_a_new_clone_lacks_the_earlier_rounds() {
    let site = Site::new();
    let first = site.open();
    git_run(
        &site.author(),
        &["commit", "--quiet", "--amend", "-m", "again"],
    );
    site.push();
    fs::remove_dir_all(site.clone()).unwrap();

    let second = site.open();
    let third = site.open();

    assert_ne!(second.record.key, first.record.key);
    assert_eq!((second.round, second.new_round), (1, true));
    assert_eq!(files(&diff_of(&second))[0].0, "new.txt");
    assert_eq!(third.record.key, second.record.key);
}

#[test]
fn open_goes_on_in_a_new_clone_that_holds_the_rounds_and_keeps_their_commits() {
    let site = Site::new();
    let first = site.open();
    note(&first);
    let head = git::commit(&site.bare(), "refs/pull/1/head").unwrap();
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();
    fs::remove_dir_all(site.clone()).unwrap();

    let again = site.open();

    assert_eq!(again.record.key, first.record.key);
    assert_eq!((again.round, again.new_round), (2, true));
    assert_eq!(diff_of(&again).threads[0].claim, "Why one?");
    let round = format!("refs/heelr/reavr/{}/round-1", first.record.key);
    assert_eq!(git::commit(&site.clone(), &round).unwrap(), head);
}

#[test]
fn open_replaces_a_checkout_that_git_did_not_finish() {
    let site = Site::new();
    let first = site.open();
    let checkout = &first.record.folder;
    fs::remove_file(checkout.join(".git")).unwrap();
    fs::remove_file(checkout.join("kept.txt")).unwrap();

    let again = site.open();

    assert_eq!(again.record.key, first.record.key);
    assert!(checkout.join("kept.txt").exists());
    assert_eq!(files(&diff_of(&again))[0].0, "new.txt");
}

/// Pull request 2 of `site`, in the letter case it's typed in here, with its link.
fn second_pull(site: &Site) -> Link {
    git_run(
        &site.author(),
        &["checkout", "--quiet", "-b", "two", "main"],
    );
    commit_file(&site.author(), "other.txt", "two\n");
    let bare = site.bare();
    let to = ["push", "--quiet", bare.to_str().unwrap()];
    git_run(
        &site.author(),
        &[&to[..], &["HEAD:refs/pull/2/head"]].concat(),
    );
    site.says_of(2, |_| {});
    "https://github.com/contoso/site/pull/2".parse().unwrap()
}

#[test]
fn a_second_pull_request_of_a_repository_shares_its_clone() {
    let site = Site::new();
    let first = site.open();
    let clone = site.clone();
    let two = second_pull(&site);
    // GitHub's own spelling can change its letter case between the two.
    site.says_of(2, |it| {
        it["base"]["repo"]["full_name"] = json!("Contoso/Site");
    });

    let second = site.try_open(&two).unwrap();

    assert_eq!(site.clone(), clone);
    assert_ne!(second.record.key, first.record.key);
    assert_eq!(files(&diff_of(&first))[0].0, "new.txt");
    assert_eq!(files(&diff_of(&second))[0].0, "other.txt");
}

#[test]
fn another_repository_has_a_clone_of_its_own() {
    let site = Site::new();

    let folder = |name| repository_folder(&site.reavr(), name).unwrap();
    let (one, other) = (folder("contoso/site"), folder("fabrikam/site"));

    assert_ne!(one, other);
    assert_eq!(folder("Contoso/SITE"), one);
    assert_eq!(folder("fabrikam/site"), other);
    // A path names nothing of the work.
    assert!(
        !other
            .strip_prefix(site.reavr())
            .unwrap()
            .to_string_lossy()
            .contains("fabrikam")
    );
}

#[test]
fn open_starts_from_the_clone_of_a_live_terminal_and_takes_none_of_its_refs() {
    let site = Site::new();
    let (engineers, unpushed) = site.engineers();
    let before = git_run(&engineers, &["for-each-ref"]);

    let opened = site.open_from(site.folder.path(), &[&site.author(), &engineers]);

    // Only a clone that began from the engineer's holds this commit, and no ref reaches it.
    let clone = site.clone();
    assert!(git::commit(&clone, &unpushed).unwrap().is_some());
    let reached = git_run(&clone, &["rev-list", "--all"]);
    assert!(!reached.contains(&unpushed), "{reached}");
    let refs = git_run(&clone, &["for-each-ref", "--format=%(refname)"]);
    assert!(
        refs.lines().all(|it| it.starts_with("refs/heelr/reavr/")),
        "{refs}"
    );
    assert_eq!(git_run(&engineers, &["for-each-ref"]), before);
    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
    fs::remove_dir_all(&engineers).unwrap();
    git_run(&clone, &["fsck", "--full", "--no-dangling"]);
    assert_eq!(files(&diff_of(&site.open()))[0].0, "new.txt");
}

#[test]
fn open_starts_from_the_clone_it_runs_in() {
    let site = Site::new();
    let (engineers, unpushed) = site.engineers();

    site.open_from(&engineers, &[]);

    assert!(git::commit(&site.clone(), &unpushed).unwrap().is_some());
}

#[test]
fn open_starts_at_the_remotes_own_branch_in_a_clone_older_than_the_base() {
    let site = Site::new();
    let (engineers, _) = site.engineers();
    // A fork beside the repository is another remote, and says nothing of this one's branch.
    let fork = "https://github.com/fabrikam/site.git";
    git_run(&engineers, &["remote", "add", "fork", fork]);
    let fetched = git::commit(&engineers, "refs/remotes/origin/main").unwrap();
    git_run(&site.author(), &["checkout", "--quiet", "main"]);
    let base = commit_file(&site.author(), "base.txt", "base\n");
    git_run(&site.author(), &["checkout", "--quiet", "fix"]);
    site.push();
    site.says(|_| {});

    let opened = site.open_from(&engineers, &[]);

    assert_eq!(git::commit(&engineers, &base).unwrap(), None);
    let lent = git::commit(&site.clone(), "refs/heelr/reavr/lent").unwrap();
    assert!(lent.is_some());
    assert_eq!(lent, fetched);
    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
}

#[test]
fn open_starts_at_the_commit_github_names_when_a_remote_is_elsewhere_too() {
    let github = "https://github.com/contoso/site.git";
    let other = "https://example.com/contoso/site.git";
    // A fetch from a mirror, and a push to a fork, each move the remote's base branch.
    for (fetches, pushes) in [(other, github), (github, other)] {
        let site = Site::new();
        let (engineers, unpushed) = site.engineers();
        git_run(&engineers, &["remote", "set-url", "origin", fetches]);
        git_run(
            &engineers,
            &["remote", "set-url", "--push", "origin", pushes],
        );
        git_run(
            &engineers,
            &["update-ref", "refs/remotes/origin/main", &unpushed],
        );

        site.open_from(&engineers, &[]);

        let lent = git::commit(&site.clone(), "refs/heelr/reavr/lent").unwrap();
        let base = git_run(&site.bare(), &["rev-parse", "refs/heads/main"]);
        assert_eq!(lent.as_deref(), Some(base.trim()), "fetches from {fetches}");
    }
}

#[test]
fn open_starts_from_a_clone_after_a_first_download_that_failed() {
    let site = Site::new();
    let (engineers, unpushed) = site.engineers();
    let away = site.bare().with_file_name("away.git");
    fs::rename(site.bare(), &away).unwrap();
    site.try_open(&site.link).unwrap_err();
    fs::rename(&away, site.bare()).unwrap();

    let opened = site.open_from(&engineers, &[]);

    assert!(git::commit(&site.clone(), &unpushed).unwrap().is_some());
    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
}

#[test]
fn open_keeps_a_clone_that_holds_a_review() {
    let site = Site::new();
    let first = site.open();
    let (engineers, unpushed) = site.engineers();

    let again = site.open_from(&engineers, &[]);

    assert_eq!(git::commit(&site.clone(), &unpushed).unwrap(), None);
    assert_eq!(again.record.key, first.record.key);
    assert!(!again.new_round);
}

#[test]
fn open_downloads_when_a_clone_lends_nothing() {
    let site = Site::new();
    let (engineers, unpushed) = site.engineers();
    let other = "https://github.com/fabrikam/site.git";
    git_run(&engineers, &["remote", "set-url", "origin", other]);

    let opened = site.open_from(&engineers, &[]);

    assert_eq!(git::commit(&site.clone(), &unpushed).unwrap(), None);
    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
}

/// Git refuses to clone a repository on the disk whose objects hold a link.
#[cfg(unix)]
#[test]
fn open_downloads_when_the_local_clone_fails_part_way() {
    let site = Site::new();
    let (engineers, unpushed) = site.engineers();
    let link = engineers.join(".git").join("objects").join("link");
    std::os::unix::fs::symlink("/nowhere", link).unwrap();

    let opened = site.open_from(&engineers, &[]);

    let clone = site.clone();
    assert_eq!(git::commit(&clone, &unpushed).unwrap(), None);
    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
    let kept = state::names(clone.parent().unwrap()).unwrap();
    assert_eq!(kept, ["clone", "lock", "repo.json"]);
}

#[test]
fn a_stray_file_beside_the_folders_stops_neither_an_open_nor_the_list() {
    let site = Site::new();
    let first = site.open();
    for folder in ["repos", "prs"] {
        fs::write(site.reavr().join(folder).join(".DS_Store"), "x").unwrap();
    }

    let kept = repository_folder(&site.reavr(), "contoso/site").map(|it| it.join("clone").exists());
    let listed = records(&site.reavr()).map(|it| it.len());

    assert!(kept.unwrap());
    assert_eq!(listed.unwrap(), 1);
    assert_eq!(site.open().record.key, first.record.key);
}

#[test]
fn a_record_that_cannot_be_read_is_an_error() {
    let site = Site::new();
    let first = site.open();
    let repository = site.clone().with_file_name("repo.json");
    let pull = first.record.folder.with_file_name("pr.json");

    fs::write(&pull, "{").unwrap();
    let listed = records(&site.reavr()).unwrap_err();
    fs::write(&repository, "{").unwrap();
    let opened = site.try_open(&site.link).unwrap_err();

    assert!(listed.to_string().contains("pr.json"), "{listed}");
    assert!(opened.to_string().contains("repo.json"), "{opened}");
}

#[test]
fn two_commands_at_once_share_one_clone_and_leave_it_whole() {
    let site = Site::new();
    let two = second_pull(&site);
    let links = [&site.link, &two, &site.link, &two];

    let opened: Vec<Opened> = std::thread::scope(|scope| {
        let started = links.map(|link| scope.spawn(|| site.try_open(link).unwrap()));
        started.into_iter().map(|it| it.join().unwrap()).collect()
    });

    git_run(&site.clone(), &["fsck", "--strict", "--no-dangling"]);
    let new = opened.iter().filter(|opened| opened.new_round).count();
    assert_eq!((new, records(&site.reavr()).unwrap().len()), (2, 2));
    for (opened, file) in opened.iter().zip(["new.txt", "other.txt"].iter().cycle()) {
        assert_eq!(files(&diff_of(opened))[0].0, *file);
    }
}

#[test]
fn state_of_finds_a_review_from_any_folder_of_its_checkout_and_no_other() {
    let site = Site::new();
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();
    let opened = site.open();
    let inside = opened.record.folder.join("sub");
    fs::create_dir(&inside).unwrap();

    let found = state_of(&inside).unwrap().unwrap();

    let own = site.reavr().join("prs").join(&opened.record.key);
    assert_eq!(found.dir(), own.canonicalize().unwrap());
    assert_eq!(state_of(&site.author()).unwrap(), None);
    assert_eq!(state_of(&own).unwrap(), None);
    assert_eq!(state_of(&site.reavr().join("gone")).unwrap(), None);
}

#[test]
fn a_link_in_another_letter_case_opens_the_same_review() {
    let mut site = Site::new();
    let first = site.open();
    let typed = "https://github.com/Contoso/Site/pull/1";
    // The record as it was kept before GitHub's own spelling was, and the link as typed.
    let kept = site
        .reavr()
        .join("prs")
        .join(&first.record.key)
        .join("pr.json");
    let text = fs::read_to_string(&kept).unwrap();
    fs::write(&kept, text.replace(&site.link.url(), typed)).unwrap();

    let again = site.open();
    site.link = "https://github.com/CONTOSO/site/pull/1".parse().unwrap();
    fs::rename(
        site.folder.path().join("contoso"),
        site.folder.path().join("CONTOSO"),
    )
    .unwrap();
    let shouted = site.open();

    assert_eq!(again.record.key, first.record.key);
    assert_eq!(shouted.record.key, first.record.key);
    assert_eq!(shouted.record.pull.repository, "contoso/site");
}

#[test]
fn a_push_is_a_round_that_keeps_notes_and_viewed_marks() {
    let site = Site::new();
    let first = site.open();
    let before = diff_of(&first);
    let noted = note(&first);
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();

    let second = site.open();

    let after = diff_of(&second);
    assert_eq!((second.round, second.new_round), (2, true));
    assert_eq!(
        noted,
        "kept, and only you see it: C1 at new.txt:1: Why one?"
    );
    assert_eq!(after.threads[0].claim, "Why one?");
    assert_eq!(after.threads[0].state, "only you see it");
    assert_eq!(files(&after).len(), 2);
    assert!(files(&after).contains(&files(&before)[0]));
}

#[test]
fn each_round_keeps_the_description_it_was_last_opened_with() {
    let site = Site::new();
    let describe = |text: &str| site.says(|it| it["body"] = json!(text));
    let of = |opened: &Opened, n| {
        let folder = &opened.record.folder;
        let diff = diff::of_round(&kept(opened), SPACE_ID, folder, Some(n), &[]).unwrap();
        diff.description
    };
    describe("first");
    let first = site.open();
    let at_first = of(&first, 1);
    describe("edited, with no push");
    site.open();
    let edited = of(&first, 1);
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();
    describe("after a push");

    let second = site.open();

    assert_eq!(at_first.as_deref(), Some("first"));
    assert_eq!(edited.as_deref(), Some("edited, with no push"));
    assert_eq!(second.record.key, first.record.key);
    assert_eq!(of(&second, 1).as_deref(), Some("edited, with no push"));
    assert_eq!(of(&second, 2).as_deref(), Some("after a push"));
}

#[test]
fn a_review_from_before_descriptions_has_none_until_its_link_is_opened_again() {
    let site = Site::new();
    let opened = site.open();
    let folder = opened.record.folder.parent().unwrap();
    fs::remove_dir_all(folder.join("descriptions")).unwrap();

    let before = diff_of(&opened).description;
    site.open();
    let after = diff_of(&opened).description;

    assert_eq!(before, None);
    assert_eq!(after.as_deref(), Some(""));
}

#[test]
fn a_force_push_onto_a_later_base_is_a_round_with_a_base_of_its_own() {
    let site = Site::new();
    let first = site.open();
    let before = diff_of(&first);
    note(&first);
    git_run(&site.author(), &["checkout", "--quiet", "main"]);
    let main = commit_file(&site.author(), "base.txt", "base\n");
    git_run(&site.author(), &["checkout", "--quiet", "fix"]);
    git_run(&site.author(), &["rebase", "--quiet", "main"]);
    site.push();

    let second = site.open();

    let after = diff_of(&second);
    assert_eq!((second.round, second.new_round), (2, true));
    assert_eq!(after.base, main);
    assert_ne!(before.base, main);
    assert_eq!(files(&after), files(&before));
    assert_eq!(after.threads[0].claim, "Why one?");
    assert!(second.record.folder.join("base.txt").exists());
    let earlier = diff::of_round(&kept(&first), SPACE_ID, &first.record.folder, Some(1), &[]);
    assert_eq!(files(&earlier.unwrap()), files(&before));
}

#[test]
fn a_rounds_commits_are_the_pull_requests_own_after_a_merge_and_a_force_push() {
    let site = Site::new();
    site.open();
    git_run(&site.author(), &["checkout", "--quiet", "main"]);
    commit_file(&site.author(), "base.txt", "base\n");
    git_run(&site.author(), &["checkout", "--quiet", "fix"]);
    git_run(
        &site.author(),
        &["merge", "--quiet", "--message", "merge", "main"],
    );
    site.push();
    site.open();
    git_run(&site.author(), &["rebase", "--quiet", "main"]);
    site.push();

    let third = diff_of(&site.open());

    let commits = third.rounds.iter().map(|it| it.commits.as_ref().unwrap());
    let each: Vec<_> = commits
        .map(|it| {
            let messages = it.listed.iter().map(|it| it.message.as_str());
            (it.rewritten, it.uncommitted, messages.collect::<Vec<_>>())
        })
        .collect();
    assert_eq!(
        each,
        [
            (false, false, vec!["new.txt"]),
            (false, false, vec!["merge"]),
            (true, false, vec!["new.txt"]),
        ]
    );
}

#[test]
fn open_reads_a_fork_whose_branch_is_deleted() {
    let site = Site::new();
    site.says(|it| it["head"]["repo"] = serde_json::Value::Null);

    let opened = site.open();

    assert!(opened.record.pull.fork);
    assert!(opened.to_text().contains("into `main`, from a fork"));
    assert_eq!(files(&diff_of(&opened)).len(), 1);
}

#[test]
fn a_hostile_line_or_path_prints_no_escape() {
    let site = Site::new();
    commit_file(&site.author(), "new.txt", "\u{1b}[2J\u{1b}[1;1H gone\n");
    site.push();
    let path = git::Change {
        path: "a\n+forged\u{1b}[31m.txt".to_string(),
        old_path: None,
        added: Some(1),
        deleted: Some(0),
    };

    let text = diff_of(&site.open()).to_text();

    assert!(text.contains("\u{fffd}[2J\u{fffd}[1;1H gone"), "{text}");
    assert!(!text.contains('\u{1b}'), "{text}");
    assert_eq!(
        review::line(&path),
        "a\u{fffd}+forged\u{fffd}[31m.txt +1 -0"
    );
}

#[test]
fn open_shows_the_change_of_a_pull_request_that_was_merged() {
    let site = Site::new();
    git_run(&site.author(), &["checkout", "--quiet", "main"]);
    git_run(
        &site.author(),
        &["merge", "--quiet", "--no-ff", "-m", "merge", "fix"],
    );
    git_run(
        &site.author(),
        &["push", "--quiet", site.bare().to_str().unwrap(), "main"],
    );

    let opened = site.open();

    assert_eq!(files(&diff_of(&opened))[0].0, "new.txt");
}

#[test]
fn open_refuses_a_private_repository_and_writes_nothing() {
    let site = Site::new();
    site.says(|it| it["base"]["repo"]["private"] = json!(true));

    let refused = site.try_open(&site.link);

    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("contoso/site is private")
    );
    assert!(!site.reavr().exists());
}

/// Makes `name` a hook in `folder` that leaves a file at `ran`. Git for Windows runs it
/// through its own `sh`, and needs no mode.
fn hook(folder: &Path, name: &str, ran: &Path) {
    fs::create_dir_all(folder).unwrap();
    let ran = ran.to_string_lossy().replace('\\', "/");
    fs::write(
        folder.join(name),
        format!("#!/bin/sh\necho {name} >> '{ran}'\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(folder.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn open_runs_no_hook_of_the_engineers_or_the_pull_request() {
    let site = Site::new();
    let ran = site.folder.path().join("ran");
    let shared = site.folder.path().join("shared-hooks");
    for name in [
        "post-checkout",
        "reference-transaction",
        "post-index-change",
    ] {
        hook(&shared, name, &ran);
        hook(&site.author().join("hooks"), name, &ran);
    }
    git_run(&site.author(), &["add", "--chmod=+x", "hooks"]);
    git_run(&site.author(), &["commit", "--quiet", "--message", "hooks"]);
    site.push();

    site.open();
    let clone = site.clone();
    // A relative folder is the checkout's own, as a repository that keeps its hooks sets it.
    for (n, hooks) in ["hooks", shared.to_str().unwrap()].iter().enumerate() {
        git_run(&clone, &["config", "core.hooksPath", hooks]);
        commit_file(&site.author(), "more.txt", &format!("{n}\n"));
        site.push();
        site.open();
    }

    assert!(!ran.exists(), "{}", fs::read_to_string(&ran).unwrap());
    // The template a machine gives a new repository can hold hooks, and none was used.
    assert!(!clone.join(".git").join("hooks").exists());
    let head = git::commit(&site.bare(), "main").unwrap().unwrap();
    git_run(&clone, &["update-ref", "refs/heads/seen", &head]);
    assert!(
        ran.exists(),
        "git ran no hook here, so the check above proves nothing"
    );
}

#[test]
fn fetch_uses_the_address_as_given_and_takes_no_tag() {
    let site = Site::new();
    site.open();
    let clone = site.clone();
    let address = Provider::Fake(site.folder.path().to_path_buf()).address(&site.link);
    git_run(
        &clone,
        &["config", "url./nowhere/.insteadOf", &address[..5]],
    );
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();
    git_run(&site.bare(), &["tag", "v1", "refs/pull/1/head"]);

    let opened = site.open();

    assert_eq!(opened.round, 2);
    assert_eq!(git_run(&clone, &["tag"]), "");
}

#[test]
fn finishing_a_pull_request_lists_your_notes_and_sends_nothing() {
    let site = Site::new();
    let opened = site.open();
    note(&opened);

    let list = finish::of(&kept(&opened), &opened.record.folder).unwrap();

    let titles: Vec<&str> = list
        .groups
        .iter()
        .map(|group| group.title.as_str())
        .collect();
    assert_eq!(titles, ["Your comments"]);
    assert_eq!(list.groups[0].items[0].what, "Only you see it");
    assert_eq!(
        (list.button, list.outcome.as_str()),
        (None, "Nothing is posted yet")
    );
    for text in [diff_of(&opened).to_text(), format!("{:?}", list.groups)] {
        assert!(!text.contains("worker"), "{text}");
    }
}

#[test]
fn open_reads_a_merged_pull_request_whose_base_branch_is_deleted() {
    let site = Site::new();
    let bare = site.bare();
    let base = git::commit(&bare, "main").unwrap().unwrap();
    git_run(&bare, &["update-ref", "refs/heads/later", &base]);
    git_run(&bare, &["symbolic-ref", "HEAD", "refs/heads/later"]);
    git_run(&bare, &["update-ref", "-d", "refs/heads/main"]);

    let opened = site.open();

    let diff = diff_of(&opened);
    assert_eq!(diff.base, base);
    assert_eq!(files(&diff)[0].0, "new.txt");
}

#[test]
fn at_reads_no_file_beside_another_worktree() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("pr.json"), "[]").unwrap();

    assert_eq!(at(&folder.path().join("fix")).unwrap(), None);
}

#[test]
fn a_round_of_the_checkout_is_refused_because_it_holds_the_base() {
    let site = Site::new();
    let opened = site.open();
    let folder = &opened.record.folder;

    let other = Space::new(&site.folder.path().join("heelr"), "sp2").unwrap();

    for (space, id) in [(kept(&opened), SPACE_ID), (other, "sp2")] {
        let refused = review::start(&space, id, folder, None, 9).unwrap_err();

        let refused = format!("{refused:#}");
        assert!(refused.contains("heelr pr review <url>"), "{id}: {refused}");
    }
    assert_eq!(diff_of(&opened).round, 1);
}

#[test]
fn list_gives_each_pull_request_with_where_to_read_it() {
    let site = Site::new();
    let opened = site.open();

    let listed = Listed {
        schema: SCHEMA,
        pulls: records(&site.reavr()).unwrap(),
    };

    assert_eq!(listed.pulls, std::slice::from_ref(&opened.record));
    let text = listed.to_text();
    assert!(text.starts_with(
        "Fix the header by ada, into `main`\n  https://github.com/contoso/site/pull/1\n"
    ));
    assert!(text.ends_with(&opened.record.folder.display().to_string()));
}

#[test]
fn root_is_beside_heelr_unless_the_variable_names_another() {
    let home = |name: &str| (name == "HOME").then(|| "/home/ada".into());
    let named = |name: &str| (name == STATE_VARIABLE).then(|| "/elsewhere".into());

    let beside = Path::new("/home/ada")
        .join(".local")
        .join("state")
        .join("reavr");
    assert_eq!(root(Platform::Linux, home).unwrap(), beside);
    assert_eq!(
        root(Platform::Linux, named).unwrap(),
        Path::new("/elsewhere")
    );
}

#[test]
fn reavr_and_heelr_agree_on_which_characters_are_unseen() {
    let site = Site::new();
    let provider = Provider::Fake(site.folder.path().to_path_buf());
    let (spaces, others): (Vec<char>, Vec<char>) = ('\0'..=char::MAX)
        .filter(|c| !c.is_control() && *c != ' ')
        .partition(|c| c.is_whitespace());

    // A title loses each unseen character. It loses any space too, so a branch's name tells
    // those apart, which is refused for an unseen one.
    site.says(|it| it["title"] = json!(others.iter().collect::<String>()));
    let title = provider.pull_request(&site.link).unwrap().title;
    let kept: HashSet<char> = title.chars().collect();
    let refused = |c: char| {
        site.says(|it| it["base"]["ref"] = json!(format!("a{c}b")));
        provider.pull_request(&site.link).is_err()
    };
    let mut differ = others;
    differ.retain(|c| kept.contains(c) == is_unseen(*c));
    differ.extend(spaces.into_iter().filter(|c| refused(*c) != is_unseen(*c)));

    assert_eq!(differ, []);
}

#[test]
fn pick_takes_upstream_then_origin_then_the_only_other_one() {
    let contoso = "https://github.com/contoso/site.git";
    let (ada, own_case) = ("git@github.com:ada/site", "git@github.com:Contoso/Site");
    let other = "https://ada:s3cret@example.com/site";
    for (remotes, repository) in [
        (
            &[("origin", ada), ("upstream", contoso)][..],
            Some("contoso/site"),
        ),
        (&[("fork", ada), ("origin", contoso)], Some("contoso/site")),
        (&[("origin", ada), ("upstream", other)], Some("ada/site")),
        (&[("a", contoso), ("b", own_case)], Some("contoso/site")),
        (&[("a", contoso), ("b", ada)], None),
        (&[("origin", other)], None),
        (&[], None),
    ] {
        let named: Vec<_> = remotes
            .iter()
            .map(|(name, at)| (name.to_string(), at.to_string()))
            .collect();

        let picked = pick(&named);

        assert_eq!(picked.as_deref(), repository, "{remotes:?}");
    }
}

#[test]
fn which_reads_a_number_in_the_clone_and_refuses_it_elsewhere() {
    let site = Site::new();
    let (clone, _) = site.engineers();
    let gone = site.folder.path().join("gone");
    let url = |folder: Option<&Path>, typed| which(folder, Some(typed)).map(|it| it.url);

    let untyped = which(Some(&clone), None).unwrap();

    assert_eq!(untyped.repository.as_deref(), Some("Contoso/site"));
    assert_eq!(untyped.url, None);
    let page = "https://github.com/Contoso/site/pull/271";
    assert_eq!(url(Some(&clone), "#271").unwrap().as_deref(), Some(page));
    let needs = |typed| which(Some(&clone), Some(typed)).unwrap().needs_repository;
    assert_eq!(["b#1", "a/b#1", page].map(needs), [true, false, false]);
    for nowhere in [None, Some(gone.as_path()), Some(site.folder.path())] {
        let refused = url(nowhere, "271").unwrap_err().to_string();
        assert!(
            refused.contains("<owner>/<repository>#271"),
            "{nowhere:?}: {refused}"
        );
    }
}

/// Each Rust file under `folder`.
fn sources(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| {
            if path.is_dir() {
                sources(&path)
            } else {
                vec![path]
            }
        })
        .filter(|path| path.extension().is_some_and(|it| it == "rs"))
        .collect()
}

#[test]
fn only_pr_and_its_pushes_use_reavr_and_reavr_uses_nothing_of_heelr() {
    let heelr = Path::new(env!("CARGO_MANIFEST_DIR"));
    let uses = |path: &PathBuf| {
        let text = fs::read_to_string(path).unwrap();
        text.contains("use reavr") || text.contains("reavr::")
    };

    let users: Vec<PathBuf> = sources(&heelr.join("src"))
        .into_iter()
        .filter(uses)
        .collect();
    let manifest = fs::read_to_string(heelr.join("../reavr/Cargo.toml")).unwrap();

    let [module, pushes, tests, checks] =
        ["pr.rs", "pr/pushes.rs", "pr/tests.rs", "pr/tests/checks.rs"]
            .map(|path| heelr.join("src").join(path));
    let own = [&module, &pushes, &tests, &checks];
    assert!(users.iter().all(|path| own.contains(&path)), "{users:?}");
    assert!(users.contains(&module) && users.contains(&pushes));
    assert!(!manifest.contains("heelr."), "{manifest}");
}
