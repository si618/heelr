//! The checks a repository declares in `.heelr.json`. `heelr run deliver` runs them before a
//! run counts as ready, so the engineer never reviews work that fails the repository's own
//! checks.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use serde::Deserialize;

use crate::error::Error;
use crate::git;

/// The file that declares a repository's checks, at the repository's root or in a folder
/// under it.
pub const FILE: &str = ".heelr.json";

/// What `.heelr.json` holds. A key this version doesn't know is ignored, so a later
/// version can add one.
#[derive(Deserialize)]
struct Declared {
    #[serde(default)]
    checks: Vec<Vec<String>>,
    /// `false` turns reviews off. Anything else leaves them on: an object of settings
    /// this version doesn't read yet, or no key at all.
    #[serde(default)]
    review: Option<serde_json::Value>,
}

/// The checks one `.heelr.json` declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    /// The folder the file is in, which each check runs in.
    pub folder: PathBuf,
    /// Each check is a program and its arguments. No shell reads it.
    pub commands: Vec<Vec<String>>,
    /// Whether a run that's delivered is reviewed. `"review": false` turns it off.
    pub review: bool,
}

/// A check as a person types it, for a message.
pub fn shown(command: &[String]) -> String {
    command.join(" ")
}

/// Finds the checks for work in `from`: the `.heelr.json` in that folder, or in the nearest
/// folder above it. The search stops at the repository's root, which is the first folder
/// that holds `.git`, so a file outside the repository never applies. A folder outside any
/// repository has no checks, whatever the folders above it hold.
///
/// # Errors
///
/// Returns [`Error::Checks`] when a `.heelr.json` can't be read, isn't valid JSON, or declares a
/// check that names no program.
pub fn find(from: &Path) -> anyhow::Result<Option<Checks>> {
    let Some((text, path)) = nearest(from)? else {
        return Ok(None);
    };
    let folder = path.parent().unwrap_or(from);
    parse(&text, &path, folder).map(Some)
}

/// The text and the path of the `.heelr.json` that [`find`] reads.
pub(crate) fn nearest(from: &Path) -> Result<Option<(String, PathBuf)>, Error> {
    let Some(root) = from.ancestors().find(|folder| folder.join(".git").exists()) else {
        return Ok(None);
    };
    for folder in from.ancestors() {
        let path = folder.join(FILE);
        match fs::read_to_string(&path) {
            Ok(text) => return Ok(Some((text, path))),
            Err(source) if source.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(Error::Checks {
                    path,
                    reason: source.to_string(),
                });
            }
        }
        if folder == root {
            break;
        }
    }
    Ok(None)
}

/// A `.heelr.json`'s text, with the name an error gives it. `None` where there's no such file.
type Nearest = Option<(String, PathBuf)>;

/// What [`nearest_in`] read, by the commit's full id and the prefix. An answer holds for every
/// repository and for as long as the watcher runs, because the reads pass over `git replace`.
static READ: Mutex<BTreeMap<(String, String), Nearest>> = Mutex::new(BTreeMap::new());

/// The text of the `.heelr.json` nearest the folder at `prefix` in the commit `commit`, with
/// the name an error gives it.
pub(crate) fn nearest_in(root: &Path, prefix: &str, commit: &str) -> anyhow::Result<Nearest> {
    let key = (commit.to_string(), prefix.to_string());
    let read = || {
        READ.lock()
            .expect("no thread should panic while it holds what was read")
    };
    if let Some(read) = read().get(&key) {
        return Ok(read.clone());
    }
    let Some(found) = read_nearest_in(root, prefix, commit)? else {
        return Ok(None);
    };
    // A name such as `HEAD` can move to another commit.
    if git::is_full_id(commit) {
        read().insert(key, found.clone());
    }
    Ok(found)
}

/// What [`nearest_in`] gives, from git. `None` when git can't read the commit or the file, which
/// says nothing of what the commit holds.
fn read_nearest_in(root: &Path, prefix: &str, commit: &str) -> anyhow::Result<Option<Nearest>> {
    let mut folder = String::new();
    let mut paths = vec![FILE.to_string()];
    for part in prefix.split('/').filter(|part| !part.is_empty()) {
        folder.push_str(part);
        folder.push('/');
        paths.push(format!("{folder}{FILE}"));
    }
    let Some(files) = git::files_at(root, commit, &paths)? else {
        return Ok(None);
    };
    let nearest = paths.iter().rev();
    let Some((path, id)) = nearest.filter_map(|path| files.get_key_value(path)).next() else {
        return Ok(Some(None));
    };
    let text = git::text_of(root, id)?;
    Ok(text.map(|text| {
        let lines: Vec<&str> = text.lines().collect();
        let shown = PathBuf::from(format!("{commit}:{path}"));
        Some((lines.join("\n"), shown))
    }))
}

/// The `.heelr.json` nearest `folder` in the commit at `HEAD`, which a run's new worktree
/// starts from, as [`nearest_in`] gives it. A bare clone's top folder reads the one at the top.
/// A folder outside a repository has none, and nor does a repository with no commit.
pub(crate) fn nearest_at_head(folder: &Path) -> anyhow::Result<Option<(String, PathBuf)>> {
    let prefix = git::locate(folder).map_or_else(|_| String::new(), |(_, prefix)| prefix);
    nearest_in(folder, &prefix, "HEAD")
}

/// Whether the `.heelr.json` text read from `path` leaves reviews on.
///
/// # Errors
///
/// Returns [`Error::Checks`] when the text isn't valid JSON of the right shape, or declares a check
/// that names no program.
pub fn reviews_on(text: &str, path: &Path) -> anyhow::Result<bool> {
    parse(text, path, path).map(|declared| declared.review)
}

/// Whether the `.heelr.json` text read from `path` leaves on the reviewer of a review that
/// `key` names, such as `security`, `adversary`, or a reviewer a playbook named. Only
/// `false` at that key under `review` turns the reviewer off.
///
/// # Errors
///
/// Returns [`Error::Checks`] when the text isn't valid JSON of the right shape.
pub fn reviewer_on(text: &str, path: &Path, key: &str) -> anyhow::Result<bool> {
    let declared: Declared = serde_json::from_str(text).map_err(|source| Error::Checks {
        path: path.to_path_buf(),
        reason: source.to_string(),
    })?;
    let setting = declared.review.as_ref().and_then(|review| review.get(key));
    Ok(setting != Some(&serde_json::Value::Bool(false)))
}

fn parse(text: &str, path: &Path, folder: &Path) -> anyhow::Result<Checks> {
    let refused = |reason: String| Error::Checks {
        path: path.to_path_buf(),
        reason,
    };
    let declared: Declared =
        serde_json::from_str(text).map_err(|source| refused(source.to_string()))?;
    if let Some(at) = declared.checks.iter().position(Vec::is_empty) {
        return Err(refused(format!("check {} names no program", at + 1)).into());
    }
    Ok(Checks {
        folder: folder.to_path_buf(),
        commands: declared.checks,
        review: declared.review != Some(serde_json::Value::Bool(false)),
    })
}

/// Runs each check in order with `run`, which returns the check's exit code, or `None`
/// when a signal ended it. It stops at the first check that fails or can't start. It
/// returns how many checks passed.
///
/// # Errors
///
/// Returns [`Error::CheckFailed`] for the first check that exits with a code other than 0, or that
/// a signal ends. Returns [`Error::CheckNotStarted`] when `run` can't start a check.
pub fn run_all(
    checks: &Checks,
    mut run: impl FnMut(&Path, &[String]) -> io::Result<Option<i32>>,
) -> anyhow::Result<usize> {
    for command in &checks.commands {
        match run(&checks.folder, command) {
            Ok(Some(0)) => {}
            Ok(code) => {
                return Err(Error::CheckFailed {
                    command: shown(command),
                    folder: checks.folder.clone(),
                    code,
                }
                .advise("fix what the check reports, then run `heelr run deliver` again"));
            }
            Err(source) => {
                return Err(Error::CheckNotStarted {
                    command: shown(command),
                    folder: checks.folder.clone(),
                    source,
                }
                .into());
            }
        }
    }
    Ok(checks.commands.len())
}

/// Runs one check in `folder` and waits for it. What the check prints goes to this
/// command's standard error, so the worker reads it, and `--json` output stays clean.
///
/// # Errors
///
/// Returns an I/O error when the check names no program, or its program can't start.
pub fn run_one(folder: &Path, command: &[String]) -> io::Result<Option<i32>> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| io::Error::other("the check names no program"))?;
    let status = in_folder(program, folder)
        .args(args)
        .stdin(Stdio::null())
        .stdout(io::stderr())
        .status()?;
    Ok(status.code())
}

/// The variables git sets to say which repository a command works on, as `git rev-parse
/// --local-env-vars` lists them. Git sets some of them for a hook.
pub(crate) const GIT_REPOSITORY_VARIABLES: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

/// `program`, set to run in `folder` and to work on the repository `folder` is in. Under
/// a git hook, `GIT_DIR` names the repository the hook runs for, and a `git` that inherits
/// it works on that repository whatever folder it runs in. On 2026-11-19 a demo started
/// under a pre-push hook committed its README to the branch being pushed.
pub(crate) fn in_folder(program: impl AsRef<OsStr>, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder);
    for variable in GIT_REPOSITORY_VARIABLES {
        command.env_remove(variable);
    }
    command
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::git::fixture::{commit_file, repository as made, run};

    #[test]
    fn in_folder_runs_in_the_folder_without_the_variables_that_name_a_repository() {
        let folder = Path::new("some/folder");

        let command = in_folder("git", folder);

        assert_eq!(command.get_current_dir(), Some(folder));
        let removed: Vec<&OsStr> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name)
            .collect();
        assert_eq!(removed.len(), GIT_REPOSITORY_VARIABLES.len());
        for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            assert!(removed.contains(&OsStr::new(variable)), "{variable}");
        }
    }

    fn command(words: &[&str]) -> Vec<String> {
        words.iter().map(ToString::to_string).collect()
    }

    /// A folder that is a repository's root.
    fn repository() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join(".git")).unwrap();
        folder
    }

    fn checks(folder: &Path, commands: &[&[&str]]) -> Checks {
        Checks {
            folder: folder.to_path_buf(),
            commands: commands.iter().map(|words| command(words)).collect(),
            review: true,
        }
    }

    #[test]
    fn find_reads_the_checks_in_the_folder_it_starts_from() {
        let folder = repository();
        fs::write(
            folder.path().join(".heelr.json"),
            r#"{"checks": [["just", "check"], ["cargo", "test", "--locked"]]}"#,
        )
        .unwrap();

        let found = find(folder.path()).unwrap();

        assert_eq!(
            found,
            Some(checks(
                folder.path(),
                &[&["just", "check"], &["cargo", "test", "--locked"]]
            ))
        );
    }

    #[test]
    fn find_reads_the_nearest_file_above_and_runs_its_checks_there() {
        let folder = repository();
        let inner = folder.path().join("crates").join("heelr");
        fs::create_dir_all(&inner).unwrap();
        fs::write(folder.path().join(".heelr.json"), r#"{"checks": [["a"]]}"#).unwrap();
        fs::write(
            folder.path().join("crates").join(".heelr.json"),
            r#"{"checks": [["b"]]}"#,
        )
        .unwrap();

        let found = find(&inner).unwrap();

        assert_eq!(
            found,
            Some(checks(&folder.path().join("crates"), &[&["b"]]))
        );
    }

    #[test]
    fn find_stops_at_the_root_of_the_repository() {
        let folder = tempfile::tempdir().unwrap();
        let repo = folder.path().join("repo");
        let inner = repo.join("src");
        fs::create_dir_all(&inner).unwrap();
        fs::write(repo.join(".git"), "a worktree keeps a file here\n").unwrap();
        fs::write(folder.path().join(".heelr.json"), r#"{"checks": [["a"]]}"#).unwrap();

        let found = find(&inner).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn find_applies_no_checks_outside_a_repository() {
        let folder = tempfile::tempdir().unwrap();
        let inner = folder.path().join("notes");
        fs::create_dir_all(&inner).unwrap();
        fs::write(folder.path().join(".heelr.json"), r#"{"checks": [["a"]]}"#).unwrap();
        fs::write(inner.join(".heelr.json"), "not Heelr's file").unwrap();

        let found = find(&inner).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn find_reads_the_file_at_the_root_of_the_repository() {
        let folder = tempfile::tempdir().unwrap();
        let inner = folder.path().join("src");
        fs::create_dir_all(&inner).unwrap();
        fs::create_dir(folder.path().join(".git")).unwrap();
        fs::write(folder.path().join(".heelr.json"), r#"{"checks": [["a"]]}"#).unwrap();

        let found = find(&inner).unwrap();

        assert_eq!(found, Some(checks(folder.path(), &[&["a"]])));
    }

    #[test]
    fn find_takes_a_file_with_no_checks_as_none_to_run() {
        let folder = repository();
        fs::write(folder.path().join(".heelr.json"), r#"{"later": true}"#).unwrap();

        let found = find(folder.path()).unwrap();

        assert_eq!(found, Some(checks(folder.path(), &[])));
    }

    #[test]
    fn find_reads_that_the_repository_turns_reviews_off() {
        let folder = repository();
        fs::write(folder.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();

        let found = find(folder.path()).unwrap();

        assert_eq!(
            found,
            Some(Checks {
                review: false,
                ..checks(folder.path(), &[])
            })
        );
    }

    #[test]
    fn find_leaves_reviews_on_when_the_file_holds_review_settings() {
        let folder = repository();
        fs::write(
            folder.path().join(".heelr.json"),
            r#"{"review": {"rounds": 3}}"#,
        )
        .unwrap();

        let found = find(folder.path()).unwrap();

        assert_eq!(found, Some(checks(folder.path(), &[])));
    }

    #[test]
    fn nearest_in_reads_the_file_nearest_the_folder_in_the_commit() {
        let repo = made();
        fs::create_dir_all(repo.path().join("a/b/c")).unwrap();
        commit_file(repo.path(), ".heelr.json", "top");
        let commit = commit_file(repo.path(), "a/b/.heelr.json", "one\r\ntwo\n");
        fs::write(repo.path().join("a/b/c/.heelr.json"), "on disk alone").unwrap();

        let of = |prefix| nearest_in(repo.path(), prefix, &commit).unwrap();

        let named = |path: &str| PathBuf::from(format!("{commit}:{path}"));
        let nested = Some(("one\ntwo".to_string(), named("a/b/.heelr.json")));
        let top = Some(("top".to_string(), named(".heelr.json")));
        assert_eq!([of("a/b/c/"), of("a/b/")], [nested.clone(), nested]);
        assert_eq!([of("a/"), of("")], [top.clone(), top]);
    }

    #[test]
    fn nearest_in_reads_a_commit_once() {
        let repo = made();
        let none = commit_file(repo.path(), "read-once.txt", "none");
        let some = commit_file(repo.path(), ".heelr.json", "read once");
        let read = || [&none, &some].map(|commit| nearest_in(repo.path(), "", commit).unwrap());

        let first = read();
        // Git can't answer from here on.
        fs::remove_dir_all(repo.path().join(".git")).unwrap();
        let second = read();

        assert!(first[0].is_none() && first[1].is_some(), "{first:?}");
        assert_eq!(second, first);
    }

    #[test]
    fn nearest_in_gives_what_a_fresh_read_does_once_git_replaces_the_commit() {
        let repo = made();
        let commit = commit_file(repo.path(), ".heelr.json", "as made");
        let other = commit_file(repo.path(), ".heelr.json", "in its place");

        let before = nearest_in(repo.path(), "", &commit).unwrap();
        let [made, theirs] = [&commit, &other].map(|commit| format!("{commit}:.heelr.json"));
        run(repo.path(), &["replace", &made, &theirs]);
        run(repo.path(), &["replace", &commit, &other]);
        let after = nearest_in(repo.path(), "", &commit).unwrap();
        let fresh = read_nearest_in(repo.path(), "", &commit).unwrap();

        assert_eq!(before.as_ref().unwrap().0, "as made");
        assert_eq!(after, before);
        assert_eq!(fresh, Some(after));
    }

    #[test]
    fn nearest_in_reads_a_name_again_once_it_moves() {
        let repo = made();

        let before = nearest_in(repo.path(), "", "HEAD").unwrap();
        commit_file(repo.path(), ".heelr.json", "moved");
        let after = nearest_in(repo.path(), "", "HEAD").unwrap();

        assert_eq!(before, None);
        assert_eq!(after.map(|(text, _)| text).as_deref(), Some("moved"));
    }

    #[test]
    fn nearest_in_asks_again_for_a_commit_the_repository_did_not_hold() {
        let (repo, other) = (made(), made());
        let commit = commit_file(other.path(), ".heelr.json", "fetched later");

        let before = nearest_in(repo.path(), "", &commit).unwrap();
        let from = other.path().to_str().unwrap();
        run(repo.path(), &["fetch", "--quiet", from, "main"]);
        let after = nearest_in(repo.path(), "", &commit).unwrap();

        assert_eq!(before, None);
        assert_eq!(
            after.map(|(text, _)| text).as_deref(),
            Some("fetched later")
        );
    }

    #[test]
    fn reviewer_on_is_off_only_when_review_says_the_reviewer_is_false() {
        let path = Path::new(".heelr.json");
        let texts = [
            r#"{}"#,
            r#"{"review": {"rounds": 3}}"#,
            r#"{"review": {"security": true}}"#,
            r#"{"review": {"security": {"rules": ["docs/security.md"]}}}"#,
            r#"{"review": {"security": false}}"#,
            r#"{"security": false}"#,
        ];

        let on: Vec<bool> = texts
            .iter()
            .map(|text| reviewer_on(text, path, "security").unwrap())
            .collect();

        assert_eq!(on, [true, true, true, true, false, true]);
    }

    #[test]
    fn reviewer_on_reads_only_the_key_it_is_given() {
        let path = Path::new(".heelr.json");
        let text = r#"{"review": {"security": false, "adversary": true}}"#;

        let on = ["security", "adversary"].map(|key| reviewer_on(text, path, key).unwrap());
        let off = reviewer_on(r#"{"review": {"adversary": false}}"#, path, "adversary").unwrap();

        assert_eq!((on, off), ([false, true], false));
    }

    #[test]
    fn reviewer_on_refuses_a_file_that_is_not_json() {
        let result = reviewer_on("{", Path::new("base:.heelr.json"), "security");

        assert_matches!(error_of(&result), Some(Error::Checks { path, .. }) if path == Path::new("base:.heelr.json"));
    }

    #[test]
    fn find_refuses_a_file_that_is_not_json() {
        let folder = repository();
        let path = folder.path().join(".heelr.json");
        fs::write(&path, r#"{"checks": "just check"}"#).unwrap();

        let result = find(folder.path());

        assert_matches!(error_of(&result), Some(Error::Checks { path: refused, .. }) if *refused == path);
    }

    #[test]
    fn find_refuses_a_check_that_names_no_program() {
        let folder = repository();
        fs::write(
            folder.path().join(".heelr.json"),
            r#"{"checks": [["a"], []]}"#,
        )
        .unwrap();

        let result = find(folder.path());

        assert_matches!(error_of(&result), Some(Error::Checks { reason, .. }) if reason == "check 2 names no program");
    }

    #[test]
    fn run_all_runs_each_check_in_order_in_the_files_folder() {
        let checks = checks(Path::new("repo"), &[&["just", "check"], &["cargo", "test"]]);
        let mut ran = Vec::new();

        let passed = run_all(&checks, |folder, command| {
            ran.push((folder.to_path_buf(), shown(command)));
            Ok(Some(0))
        })
        .unwrap();

        assert_eq!(passed, 2);
        assert_eq!(
            ran,
            [
                (PathBuf::from("repo"), "just check".to_string()),
                (PathBuf::from("repo"), "cargo test".to_string()),
            ]
        );
    }

    #[test]
    fn run_all_stops_at_the_first_check_that_fails() {
        let checks = checks(Path::new("repo"), &[&["a"], &["b", "--all"], &["c"]]);
        let mut ran = Vec::new();

        let result = run_all(&checks, |_, command| {
            ran.push(shown(command));
            Ok(Some(if command[0] == "b" { 3 } else { 0 }))
        });

        assert_eq!(ran, ["a", "b --all"]);
        assert_matches!(error_of(&result), Some(Error::CheckFailed { command, folder, code: Some(3) })
                    if command == "b --all" && folder == Path::new("repo"));
    }

    #[test]
    fn run_all_fails_a_check_that_a_signal_ended() {
        let checks = checks(Path::new("repo"), &[&["a"]]);

        let result = run_all(&checks, |_, _| Ok(None));

        assert_matches!(
            error_of(&result),
            Some(Error::CheckFailed { code: None, .. })
        );
    }

    #[test]
    fn run_all_reports_a_check_that_could_not_start() {
        let checks = checks(Path::new("repo"), &[&["missing"], &["b"]]);
        let mut ran = 0;

        let result = run_all(&checks, |_, _| {
            ran += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        });

        assert_eq!(ran, 1);
        assert_matches!(error_of(&result), Some(Error::CheckNotStarted { command, .. }) if command == "missing");
    }

    #[test]
    fn run_one_returns_the_programs_exit_code() {
        let folder = tempfile::tempdir().unwrap();

        let passed = run_one(folder.path(), &command(&["git", "--version"])).unwrap();
        let failed = run_one(folder.path(), &command(&["git", "no-such-command"])).unwrap();

        assert_eq!(passed, Some(0));
        assert_eq!(failed, Some(1));
    }

    #[test]
    fn run_one_runs_the_program_in_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a"), "same\n").unwrap();
        fs::write(folder.path().join("b"), "same\n").unwrap();
        // The files are named from the folder, so git finds them only when it runs there.
        // `--no-index` compares two files outside any repository.
        let compare = command(&["git", "diff", "--no-index", "--quiet", "a", "b"]);

        let code = run_one(folder.path(), &compare).unwrap();

        assert_eq!(code, Some(0));
    }
}
