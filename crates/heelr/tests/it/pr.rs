//! Runs the built `heelr` on a pull request of a local repository, on a machine with no `hc`,
//! no space, and no clone.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{HEELR, Herd, SPACE};

const LINK: &str = "https://github.com/contoso/site/pull/1";

/// A command with nothing of the machine's `hc`, state, or settings.
fn command(home: &Path, program: &str, folder: &Path) -> Command {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("HC_") || text.starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
        .env("HEELR_HC", home.join("no-hc"))
        .env("HEELR_STATE", home.join("heelr"))
        .env("HEELR_CONFIG", home.join("config"))
        .env("REAVR_STATE", home.join("reavr"))
        .env("REAVR_FAKE", home.join("github"))
        .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
        .current_dir(folder);
    command
}

fn heelr(home: &Path, folder: &Path, args: &[&str]) -> Output {
    command(home, HEELR, folder).args(args).output().unwrap()
}

fn json(home: &Path, folder: &Path, args: &[&str]) -> Value {
    let output = heelr(home, folder, &[args, &["--json"]].concat());
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// GitHub's stand-in under `home`: pull request 1 of `contoso/site`, which adds `new.txt`.
fn pull_request(home: &Path) {
    let owner = home.join("github").join("contoso");
    let bare = owner.join("site.git");
    fs::create_dir_all(&bare).unwrap();
    let identity = "[user]\n name = Test\n email = test@localhost\n";
    fs::write(home.join("gitconfig"), identity).unwrap();
    let git = |args: &[&str]| {
        let output = command(home, "git", &bare).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    };
    git(&["init", "--quiet", "--bare", "--initial-branch", "main"]);
    let base = git(&["commit-tree", "-m", "first", &git(&["mktree"])]);
    git(&["update-ref", "refs/heads/main", &base]);
    fs::write(home.join("new.txt"), "one\n").unwrap();
    let file = home.join("new.txt");
    let blob = git(&["hash-object", "-w", file.to_str().unwrap()]);
    git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("100644,{blob},new.txt"),
    ]);
    let head = git(&[
        "commit-tree",
        "-p",
        &base,
        "-m",
        "new",
        &git(&["write-tree"]),
    ]);
    git(&["update-ref", "refs/pull/1/head", &head]);
    let repo = json!({"full_name": "contoso/site", "private": false, "visibility": "public"});
    let answer = json!({
        "title": "Fix the header", "body": "It was too tall.", "user": {"login": "ada"},
        "base": {"ref": "main", "sha": base, "repo": repo},
        "head": {"ref": "fix", "sha": head, "repo": repo},
    });
    fs::create_dir_all(owner.join("site")).unwrap();
    fs::write(owner.join("site").join("1.json"), answer.to_string()).unwrap();
}

/// Opens the pull request in a home of its own, and gives the home and the checkout.
fn opened() -> (TempDir, PathBuf) {
    let home = TempDir::new().unwrap();
    pull_request(home.path());
    let opened = json(home.path(), home.path(), &["pr", "review", LINK]);
    assert_eq!(
        (&opened["round"], &opened["new_round"]),
        (&json!(1), &json!(true))
    );
    assert_eq!(opened.get("space"), None);
    let folder = PathBuf::from(opened["folder"].as_str().unwrap());
    (home, folder)
}

#[test]
fn a_pull_request_is_read_and_noted_from_its_folder_with_no_space() {
    let (home, folder) = opened();
    let here = |args: &[&str]| json(home.path(), &folder, args);

    let diff = here(&["review", "diff"]);
    let shown = here(&["review", "show"]);
    here(&[
        "review", "comment", "--file", "new.txt", "--line", "1", "--body", "Why one?",
    ]);
    here(&[
        "review",
        "comment",
        "--edit",
        "C1",
        "--body",
        "Why not two?",
    ]);
    here(&["review", "open", "C1"]);
    let noted = here(&["review", "finish"]);
    here(&["review", "comment", "--remove", "C1"]);
    let after = here(&["review", "diff"]);

    assert_eq!(diff["files"][0]["path"], "new.txt");
    assert_eq!(diff["description"], "It was too tall.");
    let listed = json(home.path(), home.path(), &["pr", "list"]);
    assert!(!listed.to_string().contains("too tall"), "{listed}");
    assert_eq!(shown["round"]["n"], 1);
    assert!(noted.to_string().contains("Why not two?"), "{noted}");
    assert_eq!(after["threads"], json!([]));
    // Nothing of it is in Heelr's own state.
    assert!(!home.path().join("heelr").exists());
}

#[test]
fn a_pull_request_is_read_from_elsewhere_by_its_folder_whatever_space_is_named() {
    let (home, folder) = opened();
    let folder = folder.to_str().unwrap();

    let diff = json(
        home.path(),
        home.path(),
        &["review", "diff", "--folder", folder, "--space", "sp1"],
    );
    let elsewhere = heelr(home.path(), home.path(), &["review", "diff"]);

    assert_eq!(diff["pull"]["title"], "Fix the header");
    let refused = String::from_utf8(elsewhere.stderr).unwrap();
    assert!(refused.contains("--space"), "{refused}");
}

#[test]
fn what_needs_a_worker_or_an_agent_is_refused_in_a_pull_requests_folder() {
    let (home, folder) = opened();
    json(
        home.path(),
        &folder,
        &["review", "comment", "--body", "Why one?"],
    );
    let stamp = json(home.path(), &folder, &["review", "finish"])["stamp"].clone();
    let stamp = stamp.as_str().unwrap();

    for (args, why) in [
        (&["review", "start"][..], "heelr pr review <url>"),
        (&["review", "start", "--read"], "heelr pr review <url>"),
        (&["review", "ask", "--body", "Why?"], "nobody to ask"),
        (
            &["review", "decide", "C1", "--leave"],
            "C1 is your own comment",
        ),
        (&["review", "send", "--seen", stamp], "nothing was sent"),
        (&["review", "approve", "--seen", stamp], "nothing was sent"),
    ] {
        let output = heelr(home.path(), &folder, args);

        let refused = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(refused.contains(why), "{args:?}: {refused}");
    }
}

#[test]
fn a_drover_records_no_decision_in_a_pull_requests_review() {
    let herd = Herd::start();
    let home = herd.home.path();
    pull_request(home);
    let opened = json(home, home, &["pr", "review", LINK]);
    let folder = PathBuf::from(opened["folder"].as_str().unwrap());
    json(home, &folder, &["review", "comment", "--body", "Why one?"]);
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);
    let named = ["--folder", folder.to_str().unwrap(), "--space", SPACE];

    for (from, more) in [(folder.as_path(), &[][..]), (home, &named)] {
        let decide = ["review", "decide", "C1", "--leave", "--note", "y"];
        let output = herd
            .command(HEELR)
            .env("REAVR_STATE", home.join("reavr"))
            .env("REAVR_FAKE", home.join("github"))
            .env("HC_TERMINAL_ID", &drover)
            .current_dir(from)
            .args([&decide[..], more].concat())
            .output()
            .unwrap();

        let refused = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{more:?}");
        let why = "a pull request's review is in no space, so only the engineer decides in it";
        assert!(refused.contains(why), "{more:?}: {refused}");
    }
}

/// A stand-in for `gh` under `home` that notes its arguments, a line for each call, and then
/// runs `script`. It gives the folder to put first in `PATH`.
fn gh(home: &Path, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join("gh");
    let calls = home.join("calls");
    let text = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\n{script}\n",
        calls.display()
    );
    fs::write(&path, text).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// `heelr pr pushed` for `folder`, which asks `gh` in `bin` and no stand-in's folder.
fn pushed(home: &Path, folder: &Path, bin: &Path) -> Command {
    let own = std::env::var_os("PATH").unwrap();
    let paths = [bin.to_path_buf()]
        .into_iter()
        .chain(std::env::split_paths(&own));
    let mut command = command(home, HEELR, home);
    command
        .env_remove("REAVR_FAKE")
        .env("PATH", std::env::join_paths(paths).unwrap())
        .args(["pr", "pushed", "--folder", folder.to_str().unwrap()]);
    command
}

/// Makes a check of the pull request due, as for a review from before Heelr kept any.
fn make_due(folder: &Path) {
    fs::remove_file(folder.with_file_name("pushes.json")).unwrap();
}

#[test]
fn a_check_makes_two_requests_however_many_ask_at_once() {
    let (home, folder) = opened();
    let answer = home.path().join("github/contoso/site/1.json");
    let bin = gh(
        home.path(),
        &format!(
            "case \"$*\" in *graphql*) echo 'gh: Something went wrong' >&2; exit 1;; esac
            sleep 0.3; cat '{}'",
            answer.display()
        ),
    );
    let check = || pushed(home.path(), &folder, &bin);
    let asked = |output: &Output| -> bool {
        assert!(output.status.success(), "{output:?}");
        let said: Value = serde_json::from_slice(&output.stdout).unwrap();
        said["asked"].as_bool().unwrap()
    };

    let early = check().output().unwrap();
    make_due(&folder);
    let all: Vec<_> = (0..6)
        .map(|_| {
            check()
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let all: Vec<Output> = all
        .into_iter()
        .map(|it| it.wait_with_output().unwrap())
        .collect();
    let late = check().output().unwrap();

    assert!(!asked(&early));
    assert_eq!(all.iter().filter(|it| asked(it)).count(), 1);
    assert!(!asked(&late));
    let calls = fs::read_to_string(home.path().join("calls")).unwrap();
    let (first, second) = calls.split_once('\n').unwrap();
    let get = "api --hostname github.com --method GET repos/contoso/site/pulls/1";
    assert_eq!(first, get);
    let post = "api --hostname github.com graphql --method POST -f query=query(";
    assert!(second.starts_with(post), "{second}");
    let diff = json(home.path(), &folder, &["review", "diff"]);
    let commit = diff["snapshot"].as_str().unwrap();
    let named = format!("}} -f owner=contoso -f name=site -f commit={commit}\n");
    assert!(second.ends_with(&named), "{second}");
    let why = "GitHub gave none: gh: Something went wrong";
    assert_eq!(diff["pushes"]["checks_why"], why);
    assert_eq!(diff["pushes"]["answered"], Value::Null);
    assert_eq!(calls.matches("api --hostname").count(), 2);
}

#[test]
fn a_refresh_asks_before_a_check_is_due() {
    let (home, folder) = opened();
    let bin = gh(home.path(), "exit 1");
    let file = folder.with_file_name("pushes.json");
    let mut kept: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    kept["answered"] = json!(0);
    fs::write(&file, kept.to_string()).unwrap();

    let due = pushed(home.path(), &folder, &bin).output().unwrap();
    let mut refresh = pushed(home.path(), &folder, &bin);
    let now = refresh.arg("--now").output().unwrap();

    let asked = |output: Output| serde_json::from_slice::<Value>(&output.stdout).unwrap();
    assert_eq!(asked(due)["asked"], false);
    assert_eq!(asked(now)["asked"], true);
}

#[test]
fn a_check_of_a_pull_request_that_is_gone_says_so_and_is_the_last() {
    let (home, folder) = opened();
    let bin = gh(home.path(), "echo 'gh: Not Found (HTTP 404)' >&2; exit 1");
    make_due(&folder);

    let output = pushed(home.path(), &folder, &bin).output().unwrap();

    assert!(output.status.success(), "{output:?}");
    let pushes = json(home.path(), &folder, &["review", "diff"])["pushes"].clone();
    assert_eq!(pushes["next"], Value::Null);
    let why = pushes["why"].as_str().unwrap();
    assert!(why.ends_with("private: gh: Not Found (HTTP 404)"), "{why}");
}

#[test]
fn a_check_is_refused_in_an_agents_terminal_and_asks_nothing() {
    let herd = Herd::start();
    let home = herd.home.path();
    pull_request(home);
    let opened = json(home, home, &["pr", "review", LINK]);
    let folder = PathBuf::from(opened["folder"].as_str().unwrap());
    make_due(&folder);

    for (role, more) in [("drover", &[][..]), ("worker", &[]), ("drover", &["--now"])] {
        let agent = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", role)]);
        let output = herd
            .command(HEELR)
            .env("REAVR_STATE", home.join("reavr"))
            .env("REAVR_FAKE", home.join("github"))
            .env("HC_TERMINAL_ID", &agent)
            .args(["pr", "pushed", "--folder", folder.to_str().unwrap()])
            .args(more)
            .output()
            .unwrap();

        let refused = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{role}");
        assert!(refused.contains("`heelr pr pushed`"), "{role}: {refused}");
    }
    assert!(!folder.with_file_name("pushes.json").exists());
}

/// A clone under `home` of a fork of `contoso/site`, whose `upstream` has a password in it.
fn fork(home: &Path) -> PathBuf {
    let clone = home.join("clone");
    fs::create_dir(&clone).unwrap();
    let upstream = "https://ada:s3cret!@github.com/contoso/site";
    for args in [
        &["init", "--quiet"][..],
        &["remote", "add", "origin", "git@github.com:ada/site.git"],
        &["remote", "add", "upstream", upstream],
    ] {
        let output = command(home, "git", &clone).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    clone
}

#[test]
fn a_number_opens_what_its_link_does_in_a_clone() {
    let (home, folder) = opened();
    let clone = fork(home.path());

    let by_number = json(home.path(), &clone, &["pr", "review", "1"]);

    assert_eq!(by_number["folder"], folder.to_str().unwrap());
    assert_eq!(by_number["new_round"], false);
}

#[test]
fn a_number_is_refused_outside_a_clone() {
    let home = TempDir::new().unwrap();

    let output = heelr(home.path(), home.path(), &["pr", "review", "1"]);

    let refused = String::from_utf8(output.stderr).unwrap();
    assert!(refused.contains("<owner>/<repository>#1"), "{refused}");
}

#[test]
fn a_number_with_a_dash_is_refused_as_an_option() {
    let home = TempDir::new().unwrap();

    let output = heelr(home.path(), home.path(), &["pr", "review", "-5"]);

    let refused = String::from_utf8(output.stderr).unwrap();
    assert!(refused.contains("unexpected argument '-5'"), "{refused}");
}

#[test]
fn which_names_the_repository_and_not_the_password_in_its_address() {
    let home = TempDir::new().unwrap();
    let clone = fork(home.path());
    let which = ["pr", "which", "--folder", clone.to_str().unwrap()];

    let output = heelr(home.path(), home.path(), &which);

    let said: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(said["repository"], "contoso/site");
    assert!(!said.to_string().contains("ada"), "{said}");
}

/// On Linux alone, whose `/proc` gives a way into a folder that was removed. On Windows, a
/// program's own folder can't be removed.
#[cfg(target_os = "linux")]
#[test]
fn a_pull_request_opens_from_a_folder_that_was_removed() {
    use std::os::fd::AsRawFd as _;
    let home = TempDir::new().unwrap();
    pull_request(home.path());
    let gone = home.path().join("gone");
    fs::create_dir(&gone).unwrap();
    let held = fs::File::open(&gone).unwrap();
    fs::remove_dir(&gone).unwrap();
    let (own, fd) = (std::process::id(), held.as_raw_fd());
    let removed = PathBuf::from(format!("/proc/{own}/fd/{fd}"));

    let refused = heelr(home.path(), &removed, &["review", "diff"]);
    let output = heelr(home.path(), &removed, &["pr", "review", LINK]);

    // A command that needs its folder says it was removed, so the one below ran without one.
    let refused = String::from_utf8(refused.stderr).unwrap();
    assert!(refused.contains("might have been removed"), "{refused}");
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn a_pull_request_is_removed_by_its_number_only_with_yes() {
    let (home, folder) = opened();
    json(
        home.path(),
        &folder,
        &["review", "comment", "--body", "Why one?"],
    );
    let clone = fork(home.path());
    let listed = || json(home.path(), home.path(), &["pr", "list"])["pulls"].clone();
    let before = listed();

    let asked = json(home.path(), &clone, &["pr", "remove", "1"]);
    let between = listed();
    let removed = json(home.path(), &clone, &["pr", "remove", "1", "--yes"]);

    assert_eq!(before[0]["comments"], 1);
    assert_eq!(
        (&asked["removed"], &asked["comments"]),
        (&json!(false), &json!(1))
    );
    assert_eq!(between, before);
    assert_eq!(removed["removed"], true);
    assert_eq!(listed(), json!([]));
    assert!(!folder.exists());
}
