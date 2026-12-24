use std::collections::HashSet;

use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::diff::{self, Diff};
use crate::finish;
use crate::git::fixture::{commit_file, repository, run as git_run};
use crate::hc::fake::{FakeHc, terminal};
use crate::text::is_unseen;

/// GitHub's stand-in, a folder the `fake` provider reads, with a clone whose remote names
/// GitHub, a folder where the pull request's author works, and both state folders.
struct Site {
    folder: TempDir,
    clone: TempDir,
    link: Link,
}

impl Site {
    /// Pull request 1 of `contoso/site`, which adds `new.txt` to `main` from the branch `fix`.
    fn new() -> Self {
        let clone = repository();
        let folder = TempDir::new().unwrap();
        let bare = folder.path().join("contoso").join("site.git");
        let copy = |args: &[&str], to: &Path| {
            let from = clone.path().to_str().unwrap();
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
            clone,
        };
        git_run(&site.author(), &["config", "core.autocrlf", "false"]);
        let remote = "https://github.com/contoso/site.git";
        git_run(site.clone.path(), &["remote", "add", "origin", remote]);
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
        let repo = json!({"full_name": "contoso/site", "private": false, "visibility": "public"});
        let main = git::commit(&self.bare(), "main").unwrap().unwrap();
        let mut answer = json!({
            "title": "Fix the header", "user": {"login": "ada"},
            "base": {"ref": "main", "sha": main, "repo": repo},
            "head": {"ref": "fix", "sha": "b".repeat(40), "repo": repo},
        });
        change(&mut answer);
        let folder = self.folder.path().join("contoso").join("site");
        state::write_whole(&folder.join("1.json"), &answer.to_string()).unwrap();
    }

    fn open_in(&self, clones: &[(String, PathBuf)]) -> anyhow::Result<Opened> {
        let provider = Provider::Fake(self.folder.path().to_path_buf());
        let (heelr, reavr) = (self.folder.path().join("heelr"), self.reavr());
        open(&heelr, &reavr, &provider, &self.link, None, clones, 7)
    }

    fn open(&self) -> Opened {
        let clone = ("sp1".to_string(), self.clone.path().to_path_buf());
        self.open_in(&[clone]).unwrap()
    }

    fn reavr(&self) -> PathBuf {
        self.folder.path().join("reavr")
    }

    fn space(&self) -> Space {
        Space::new(&self.folder.path().join("heelr"), "sp1").unwrap()
    }

    fn diff(&self, opened: &Opened) -> Diff {
        diff::of_round(&self.space(), "sp1", &opened.record.folder, None, &[]).unwrap()
    }
}

/// Each file of `diff`, with the digest a viewed mark is kept by.
fn files(diff: &Diff) -> Vec<(&str, &str)> {
    diff.files
        .iter()
        .map(|file| (file.change.path.as_str(), file.digest.as_str()))
        .collect()
}

fn note(site: &Site, opened: &Opened) -> String {
    let said = Said {
        file: Some("new.txt".to_string()),
        line: Some(1),
        body: "Why one?".to_string(),
        ..Said::default()
    };
    comments::add(&site.space(), &opened.record.folder, said, 8)
        .unwrap()
        .to_text()
}

#[test]
fn open_shows_the_pull_requests_own_change_and_who_made_it() {
    let site = Site::new();

    let opened = site.open();

    let diff = site.diff(&opened);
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
    let refs = git_run(site.clone.path(), &["for-each-ref", "--format=%(refname)"]);
    let others: Vec<&str> = refs
        .lines()
        .filter(|it| !it.starts_with("refs/heelr/sp1/pr-"))
        .collect();
    assert_eq!(others, ["refs/heads/main"]);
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
    note(&site, &first);
    fs::remove_dir_all(&first.record.folder).unwrap();

    let again = site.open();

    assert_eq!(again.record.key, first.record.key);
    assert_eq!(site.diff(&again).threads[0].claim, "Why one?");
}

#[test]
fn open_starts_a_new_review_in_a_clone_that_lacks_the_earlier_rounds() {
    let site = Site::new();
    let first = site.open();
    fs::remove_dir_all(&first.record.folder).unwrap();
    git_run(
        &site.author(),
        &["commit", "--quiet", "--amend", "-m", "again"],
    );
    site.push();
    let clone = site.folder.path().join("new-clone");
    let (from, to) = (site.bare(), clone.to_str().unwrap());
    // Without this, git copies every commit of a repository on the same disk.
    let whole = "--no-local";
    let args = ["clone", "--quiet", whole, from.to_str().unwrap(), to];
    git_run(site.folder.path(), &args);
    let clones = [("sp1".to_string(), clone)];

    let second = site.open_in(&clones).unwrap();
    let third = site.open_in(&clones).unwrap();

    assert_ne!(second.record.key, first.record.key);
    assert_eq!((second.round, second.new_round), (1, true));
    assert_eq!(files(&site.diff(&second))[0].0, "new.txt");
    assert_eq!(third.record.key, second.record.key);
}

#[test]
fn open_goes_on_in_a_new_clone_that_holds_the_rounds_and_keeps_their_commits() {
    let site = Site::new();
    let bare = site.bare();
    // The pull request's branch is in the repository itself, so a clone fetches it.
    git_run(&bare, &["update-ref", "refs/heads/fix", "refs/pull/1/head"]);
    let first = site.open();
    fs::remove_dir_all(&first.record.folder).unwrap();
    let clone = site.folder.path().join("new-clone");
    let (from, to) = (bare.to_str().unwrap(), clone.to_str().unwrap());
    git_run(
        site.folder.path(),
        &["clone", "--quiet", "--no-local", from, to],
    );

    let again = site.open_in(&[("sp1".to_string(), clone.clone())]).unwrap();

    assert_eq!(again.record.key, first.record.key);
    let round = format!("refs/heelr/sp1/{}/round-1", first.record.key);
    let head = git::commit(&bare, "refs/pull/1/head").unwrap();
    assert_eq!(git::commit(&clone, &round).unwrap(), head);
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
    let before = site.diff(&first);
    let noted = note(&site, &first);
    commit_file(&site.author(), "more.txt", "two\n");
    site.push();

    let second = site.open();

    let after = site.diff(&second);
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
fn a_force_push_onto_a_later_base_is_a_round_with_a_base_of_its_own() {
    let site = Site::new();
    let first = site.open();
    let before = site.diff(&first);
    note(&site, &first);
    git_run(&site.author(), &["checkout", "--quiet", "main"]);
    let main = commit_file(&site.author(), "base.txt", "base\n");
    git_run(&site.author(), &["checkout", "--quiet", "fix"]);
    git_run(&site.author(), &["rebase", "--quiet", "main"]);
    site.push();

    let second = site.open();

    let after = site.diff(&second);
    assert_eq!((second.round, second.new_round), (2, true));
    assert_eq!(after.base, main);
    assert_ne!(before.base, main);
    assert_eq!(files(&after), files(&before));
    assert_eq!(after.threads[0].claim, "Why one?");
    assert!(second.record.folder.join("base.txt").exists());
    let earlier = diff::of_round(&site.space(), "sp1", &first.record.folder, Some(1), &[]);
    assert_eq!(files(&earlier.unwrap()), files(&before));
}

#[test]
fn open_reads_a_fork_whose_branch_is_deleted() {
    let site = Site::new();
    site.says(|it| it["head"]["repo"] = serde_json::Value::Null);

    let opened = site.open();

    assert!(opened.record.pull.fork);
    assert!(opened.to_text().contains("into `main`, from a fork"));
    assert_eq!(files(&site.diff(&opened)).len(), 1);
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

    let text = site.diff(&site.open()).to_text();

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

    assert_eq!(files(&site.diff(&opened))[0].0, "new.txt");
}

#[test]
fn open_refuses_a_private_repository_and_writes_nothing() {
    let site = Site::new();
    site.says(|it| it["base"]["repo"]["private"] = json!(true));

    let refused = site.open_in(&[("sp1".to_string(), site.clone.path().to_path_buf())]);

    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("contoso/site is private")
    );
    assert!(!site.reavr().exists());
}

#[test]
fn open_names_git_clone_when_no_space_works_in_a_clone() {
    let site = Site::new();

    let refused = site.open_in(&[]).unwrap_err();

    let text = format!("{refused:#}");
    assert!(
        text.contains("git clone https://github.com/contoso/site.git"),
        "{text}"
    );
    assert!(
        text.contains("no open space works in a clone of contoso/site"),
        "{text}"
    );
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
fn open_runs_no_hook_of_the_clone_or_the_pull_request() {
    let site = Site::new();
    let clone = site.clone.path();
    let ran = site.folder.path().join("ran");
    for name in [
        "post-checkout",
        "reference-transaction",
        "post-index-change",
    ] {
        hook(&clone.join(".git").join("hooks"), name, &ran);
        hook(&site.author().join("hooks"), name, &ran);
    }
    git_run(&site.author(), &["add", "--chmod=+x", "hooks"]);
    git_run(&site.author(), &["commit", "--quiet", "--message", "hooks"]);
    site.push();

    site.open();
    // A relative folder is the checkout's own, as a repository that keeps its hooks sets it.
    git_run(clone, &["config", "core.hooksPath", "hooks"]);
    site.open();

    assert!(!ran.exists(), "{}", fs::read_to_string(&ran).unwrap());
    git_run(clone, &["config", "--unset", "core.hooksPath"]);
    git_run(clone, &["branch", "seen"]);
    assert!(
        ran.exists(),
        "git ran no hook here, so the check above proves nothing"
    );
}

#[test]
fn fetch_uses_the_address_as_given_and_takes_no_tag() {
    let site = Site::new();
    let clone = site.clone.path();
    let address = Provider::Fake(site.folder.path().to_path_buf()).address(&site.link);
    git_run(clone, &["config", "url./nowhere/.insteadOf", &address[..5]]);
    git_run(&site.bare(), &["tag", "v1", "refs/pull/1/head"]);

    let opened = site.open();

    assert_eq!(opened.round, 1);
    assert_eq!(git_run(clone, &["tag"]), "");
}

#[test]
fn finishing_a_pull_request_lists_your_notes_and_sends_nothing() {
    let site = Site::new();
    let opened = site.open();
    note(&site, &opened);

    let list = finish::of(&site.space(), &opened.record.folder).unwrap();

    let titles: Vec<&str> = list
        .groups
        .iter()
        .map(|group| group.title.as_str())
        .collect();
    assert_eq!(titles, ["Your notes"]);
    assert_eq!(list.groups[0].items[0].what, "Only you see it");
    assert_eq!(
        (list.button, list.outcome.as_str()),
        (None, "Nothing is posted yet")
    );
    for text in [site.diff(&opened).to_text(), format!("{:?}", list.groups)] {
        assert!(!text.contains("worker"), "{text}");
    }
}

#[test]
fn clones_prefers_this_terminals_space_and_then_the_newest() {
    let site = Site::new();
    let other = repository();
    let at = |address: &str, space: &str, created| crate::hc::Detail {
        created_ms: Some(created),
        ..terminal(address, &[(SPACE_LABEL, space)])
    };
    let clone = site.clone.path().to_string_lossy().into_owned();
    let hc = FakeHc {
        terminals: vec![
            at("t1", "a-old", 1),
            at("t2", "b-new", 3),
            at("t3", "own", 2),
            at("t4", "other", 9),
        ],
        folders: [("t1", &clone), ("t2", &clone), ("t3", &clone)]
            .map(|(address, folder)| (address.to_string(), folder.clone()))
            .into(),
        ..FakeHc::default()
    };

    let spaces = |named: Option<&str>, folder: &Path| -> Vec<String> {
        let found = clones(&hc, &site.link, named, Some("own"), folder).unwrap();
        found.into_iter().map(|(space, _)| space).collect()
    };

    assert_eq!(spaces(None, other.path()), ["own", "b-new", "a-old"]);
    // The space that's named is the only one, wherever this runs, and has to work in a clone.
    assert_eq!(spaces(Some("a-old"), site.clone.path()), ["a-old"]);
    assert_eq!(spaces(Some("typo"), site.clone.path()), [""; 0]);
    assert_eq!(spaces(Some("other"), site.clone.path()), [""; 0]);
}

#[test]
fn review_opens_in_the_space_it_names_and_refuses_one_that_works_elsewhere() {
    let site = Site::new();
    let clone = |space: &str| (space.to_string(), site.clone.path().to_path_buf());
    let first = site.open_in(&[clone("a")]).unwrap();
    let provider = Provider::Fake(site.folder.path().to_path_buf());
    let heelr = site.folder.path().join("heelr");
    let open_named = |space: &str, clones: &[(String, PathBuf)]| {
        open(
            &heelr,
            &site.reavr(),
            &provider,
            &site.link,
            Some(space),
            clones,
            8,
        )
    };

    let unnamed = site.open_in(&[clone("b"), clone("a")]).unwrap();
    let named = open_named("b", &[clone("b")]).unwrap();
    let refused = format!("{:#}", open_named("typo", &[]).unwrap_err());

    assert_eq!(unnamed.record.key, first.record.key);
    assert_eq!((named.record.space.as_str(), named.round), ("b", 1));
    assert!(refused.contains("space `typo` isn't open"), "{refused}");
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

    let diff = site.diff(&opened);
    assert_eq!(diff.base, base);
    assert_eq!(files(&diff)[0].0, "new.txt");
}

#[test]
fn open_refuses_a_shallow_clone_that_would_give_an_older_base() {
    let site = Site::new();
    let author = site.author();
    // `fix` leaves `main` at `left`, and `side`, from an older commit, is merged after the clone.
    git_run(&author, &["checkout", "--quiet", "main"]);
    git_run(&author, &["branch", "side"]);
    let left = commit_file(&author, "left.txt", "left\n");
    git_run(&author, &["checkout", "--quiet", "fix"]);
    git_run(&author, &["rebase", "--quiet", "main"]);
    git_run(&author, &["checkout", "--quiet", "main"]);
    commit_file(&author, "later.txt", "later\n");
    git_run(&author, &["checkout", "--quiet", "fix"]);
    site.push();
    let shallow = site.folder.path().join("shallow");
    let bare = site.bare().to_string_lossy().replace('\\', "/");
    let from = format!("file:///{}", bare.trim_start_matches('/'));
    let to = shallow.to_str().unwrap();
    let depth = ["clone", "--quiet", "--depth", "1", "--branch", "main"];
    git_run(site.folder.path(), &[&depth[..], &[&from, to]].concat());
    git_run(&author, &["checkout", "--quiet", "side"]);
    commit_file(&author, "side.txt", "side\n");
    git_run(&author, &["checkout", "--quiet", "main"]);
    let merge = ["merge", "--quiet", "--no-ff", "-m", "merge", "side"];
    git_run(&author, &merge);
    git_run(&author, &["checkout", "--quiet", "fix"]);
    site.push();
    site.says(|_| {});
    let clone = [("sp1".to_string(), shallow.clone())];

    let refused = site.open_in(&clone).map(|opened| site.diff(&opened).base);
    git_run(&shallow, &["fetch", "--quiet", "--unshallow"]);
    let opened = site.open_in(&clone).unwrap();

    let refused = format!("{:#}", refused.unwrap_err());
    assert!(refused.contains("git fetch --unshallow"), "{refused}");
    assert_eq!(site.diff(&opened).base, left);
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

    for (space, id) in [(site.space(), "sp1"), (other, "sp2")] {
        let refused = review::start(&space, id, folder, None, 9).unwrap_err();

        let refused = format!("{refused:#}");
        assert!(refused.contains("heelr pr review <url>"), "{id}: {refused}");
    }
    assert_eq!(site.diff(&opened).round, 1);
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
fn only_this_module_uses_reavr_and_reavr_uses_nothing_of_heelr() {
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

    let own = [heelr.join("src/pr.rs"), heelr.join("src/pr/tests.rs")];
    assert!(users.iter().all(|path| own.contains(path)), "{users:?}");
    assert!(users.contains(&own[0]));
    assert!(!manifest.contains("heelr."), "{manifest}");
}
