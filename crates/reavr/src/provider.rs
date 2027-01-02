//! What GitHub says of a pull request, through the engineer's own `gh`, so no token is held
//! here. The `fake` provider reads the same answer from a folder, for the tests and a trial.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{io, thread};

use serde::{Deserialize, Serialize};

use crate::error::Repr;
use crate::{Checks, Error, Link, checks};

/// The variable that names the `fake` provider's folder, and uses it in place of `gh`.
pub const FAKE_VARIABLE: &str = "REAVR_FAKE";

/// Where pull requests are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provider {
    /// GitHub, through `gh`.
    Gh,
    /// A folder with the bare repository `<owner>/<repository>.git`, and GitHub's answers in
    /// `<number>.json` and `checks/<commit>.json` under `<owner>/<repository>/`.
    Fake(PathBuf),
}

/// How long `gh` may take to answer. Heelr's check for a push makes two requests within a minute.
const ANSWERS_WITHIN: Duration = Duration::from_secs(25);

/// The most characters of a description that are kept, which is the most GitHub takes.
const DESCRIPTION_MOST: usize = 65_536;

/// How a pull request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Over {
    Merged,
    Closed,
}

/// What a provider says of a pull request. Each text but the description is one plain line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    /// The link, with the repository's name in the letter case GitHub gives it.
    pub link: Link,
    pub title: String,
    /// Its Markdown as the author wrote it, hidden characters included, with each line end as
    /// `\n`. Empty when there's none, and cut with a `…` when it's too long.
    pub description: String,
    pub author: String,
    /// The branch it merges into, which is a name git allows.
    pub base: String,
    /// The commit of the base branch that GitHub compares it with.
    pub base_commit: String,
    /// The branch it comes from, which might be deleted.
    pub head: String,
    /// Its latest commit, when the provider gives a whole id.
    pub head_commit: Option<String>,
    /// How many commits it has that its base branch lacks.
    pub commits: Option<u32>,
    /// How it ended. `None` while it's open.
    pub over: Option<Over>,
    /// Whether it comes from another repository, or from one that's gone.
    pub fork: bool,
}

/// The parts of GitHub's answer that Reavr reads.
#[derive(Deserialize)]
struct Answer {
    title: String,
    /// `None` for an empty description.
    body: Option<String>,
    /// `None` for a person whose account is gone.
    user: Option<User>,
    base: Side,
    head: Side,
    commits: Option<u32>,
    state: Option<String>,
    merged_at: Option<String>,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

#[derive(Deserialize)]
struct Side {
    #[serde(rename = "ref")]
    branch: String,
    sha: String,
    /// `None` for a fork that was deleted.
    repo: Option<Repository>,
}

#[derive(Deserialize)]
struct Repository {
    full_name: String,
    private: bool,
    visibility: Option<String>,
}

/// Whether `c` hides or turns the text around it: the set that Heelr's `text.rs` marks in a
/// diff, which this crate can't use.
const fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// `text` as one line that a terminal and a pane show as it reads: no control character,
/// and none that's unseen or turns the text around it.
pub(crate) fn plain(text: &str) -> String {
    let shown: String = text
        .chars()
        .map(|c| match c {
            '\u{2028}' | '\u{2029}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .filter(|c| !is_unseen(*c))
        .collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` up to its first `most` characters, with a `…` after them when there are more.
pub(crate) fn cut(mut text: String, most: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
        text.push('…');
    }
    text
}

/// The description in `body`, with one kind of line end, cut to [`DESCRIPTION_MOST`].
fn description(body: &str) -> String {
    let text = body.replace("\r\n", "\n").replace('\r', "\n");
    cut(text, DESCRIPTION_MOST)
}

/// Whether git allows `name` for a branch, by the rules of `git check-ref-format`, and it
/// reads as it is. A name that passes can't add a second part to a refspec.
fn is_branch(name: &str) -> bool {
    let part = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock");
    let refused = |c: char| c.is_control() || is_unseen(c) || " ~^:?*[\\".contains(c);
    name.split('/').all(part)
        && !name.contains(refused)
        && !name.contains("..")
        && !name.contains("@{")
        && !name.starts_with('-')
        && !name.ends_with('.')
}

/// Whether `text` is a commit's whole id.
fn is_commit(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Provider {
    /// The provider to use: `fake` when `var` gives [`FAKE_VARIABLE`], and `gh` otherwise.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>) -> Self {
        match var(FAKE_VARIABLE).filter(|folder| !folder.is_empty()) {
            Some(folder) => Self::Fake(folder.into()),
            None => Self::Gh,
        }
    }

    /// The address to fetch the pull request's commits from, which needs no sign-in.
    #[must_use]
    pub fn address(&self, link: &Link) -> String {
        match self {
            Self::Gh => format!("https://github.com/{}.git", link.repository()),
            Self::Fake(folder) => {
                let (owner, repository) = link.parts();
                let bare = folder.join(owner).join(format!("{repository}.git"));
                bare.to_string_lossy().into_owned()
            }
        }
    }

    /// How long a trial waits between two checks for a push, in milliseconds: what the file `wait`
    /// in the `fake` provider's folder holds. `None` for `gh`, whatever is set.
    #[must_use]
    pub fn trial_wait(&self) -> Option<u64> {
        match self {
            Self::Gh => None,
            Self::Fake(folder) => {
                let text = fs::read_to_string(folder.join("wait")).ok()?;
                text.trim().parse().ok()
            }
        }
    }

    /// What the provider says of the pull request `link` names.
    ///
    /// # Errors
    ///
    /// The error's [`kind`](Error::kind) is `NotStarted` when `gh` can't start, `Gone` when
    /// the provider has no such pull request, and `Refused` when it gives none for another reason,
    /// or `gh` takes over 25 seconds. It's `Private` for a repository that isn't public, and
    /// `Answer` or `Branch` for an answer that can't be used.
    pub fn pull_request(&self, link: &Link) -> Result<PullRequest, Error> {
        read(link, &self.answer(link)?)
    }

    fn answer(&self, link: &Link) -> Result<Vec<u8>, Error> {
        let (repository, number) = (link.repository(), link.number());
        if let Self::Fake(folder) = self {
            let (owner, name) = link.parts();
            let file = folder.join(owner).join(name).join(format!("{number}.json"));
            let pull = format!("{repository}#{number}");
            return Ok(fs::read(file).map_err(|source| Repr::Fake(pull, source))?);
        }
        let asked = [
            "--method",
            "GET",
            &format!("repos/{repository}/pulls/{number}"),
        ];
        Ok(ask_gh(&asked, refusal)?)
    }

    /// How the checks of `commit` stand, in the repository of the pull request `link` names.
    ///
    /// # Errors
    ///
    /// The error's [`kind`](Error::kind) is `NotStarted` when `gh` can't start, `Refused` when
    /// GitHub gives no checks or `gh` takes over 25 seconds, `Private` for a repository that isn't
    /// public, and `Answer` for an answer that can't be used.
    pub fn checks(&self, link: &Link, commit: &str) -> Result<Checks, Error> {
        let (owner, name) = link.parts();
        let answer = if let Self::Fake(folder) = self {
            let kept = folder.join(owner).join(name).join("checks");
            match fs::read(kept.join(format!("{commit}.json"))) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(Checks::default());
                }
                read => read.map_err(|source| Repr::Fake(link.repository(), source))?,
            }
        } else {
            let query = format!("query={}", checks::QUERY);
            let (owner, name) = (format!("owner={owner}"), format!("name={name}"));
            let commit = format!("commit={commit}");
            // `-f` sends each value as text, so none is read as a file or a number.
            let asked = ["graphql", "--method", "POST", "-f", &query, "-f", &owner];
            let asked = [&asked[..], &["-f", &name, "-f", &commit]].concat();
            ask_gh(&asked, |why| Repr::NoChecks { why })?
        };
        checks::read(link.repository(), &answer)
    }
}

/// What `gh api` prints for `asked`, or what `refused` makes of its error.
fn ask_gh(asked: &[&str], refused: impl FnOnce(String) -> Repr) -> Result<Vec<u8>, Repr> {
    let mut gh = Command::new("gh");
    gh.args(["api", "--hostname", "github.com"])
        .args(asked)
        .env("NO_COLOR", "1")
        // The engineer didn't run this, so `gh` sends GitHub no usage data for it.
        .env("GH_TELEMETRY", "false")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("GH_FORCE_TTY");
    let output = output_within(&mut gh, ANSWERS_WITHIN)
        .map_err(|source| Repr::NotStarted { source })?
        .ok_or(Repr::Late)?;
    if !output.status.success() {
        return Err(refused(plain(&String::from_utf8_lossy(&output.stderr))));
    }
    Ok(output.stdout)
}

/// What `command` prints, or `None` when it took longer than `limit` and was ended.
fn output_within(command: &mut Command, limit: Duration) -> io::Result<Option<Output>> {
    let started = Instant::now();
    let pipes = command.stdin(Stdio::null()).stdout(Stdio::piped());
    let mut child = pipes.stderr(Stdio::piped()).spawn()?;
    // Both pipes are read at once, because a program stops while one is full.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut text = Vec::new();
            let read = pipe.map_or(Ok(0), |mut pipe| pipe.read_to_end(&mut text));
            let _ = sender.send(read.map(|_| text));
        });
        receiver
    };
    let stdout = read(child.stdout.take().map(|pipe| Box::new(pipe) as _));
    let stderr = read(child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let text = |from: mpsc::Receiver<io::Result<Vec<u8>>>| {
        let left = limit.saturating_sub(started.elapsed());
        from.recv_timeout(left).ok().transpose()
    };
    if let (Some(stdout), Some(stderr)) = (text(stdout)?, text(stderr)?) {
        // A program can close its output and go on, so the limit is on its end too.
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(Output {
                    status,
                    stdout,
                    stderr,
                }));
            }
            if started.elapsed() >= limit {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    let _ = child.kill();
    child.wait()?;
    Ok(None)
}

/// Why `gh` gave no pull request, from what it printed. It ends GitHub's message with the status:
/// 404 for one that's private too, 410 for one that was deleted, and 451 for one taken down.
fn refusal(why: String) -> Repr {
    let gone = ["404", "410", "451"]
        .iter()
        .any(|status| why.contains(&format!("(HTTP {status})")));
    if gone {
        Repr::Gone { why }
    } else {
        Repr::Refused { why }
    }
}

/// Reads GitHub's `answer`, and refuses one of a repository it doesn't report as public.
fn read(link: &Link, answer: &[u8]) -> Result<PullRequest, Error> {
    let Answer {
        title,
        body,
        user,
        base,
        head,
        commits,
        state,
        merged_at,
    } = serde_json::from_slice(answer).map_err(|source| Repr::Answer { source })?;
    let public = base.repo.as_ref().is_some_and(|repo| {
        !repo.private && repo.visibility.as_deref().is_none_or(|it| it == "public")
    });
    if !public {
        return Err(Repr::Private {
            repository: link.repository(),
        }
        .into());
    }
    if !is_branch(&base.branch) || !is_commit(&base.sha) {
        return Err(Repr::Branch.into());
    }
    let name = |side: &Side| side.repo.as_ref().map(|repo| repo.full_name.clone());
    let over = match (merged_at, state.as_deref()) {
        (Some(_), _) => Some(Over::Merged),
        (None, Some("closed")) => Some(Over::Closed),
        (None, _) => None,
    };
    Ok(PullRequest {
        head_commit: Some(head.sha.clone()).filter(|sha| is_commit(sha)),
        commits,
        over,
        link: name(&base).map_or_else(|| link.clone(), |name| link.written_as(&name)),
        title: plain(&title),
        description: description(&body.unwrap_or_default()),
        author: plain(&user.map_or_else(|| "ghost".to_string(), |user| user.login)),
        fork: name(&head) != name(&base),
        base: base.branch,
        base_commit: base.sha,
        head: plain(&head.branch),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use serde_json::{Value, json};

    use super::*;
    use crate::ErrorKind;

    fn link() -> Link {
        "https://github.com/contoso/site/pull/1".parse().unwrap()
    }

    fn kind(read: &Result<PullRequest, Error>) -> ErrorKind {
        read.as_ref().unwrap_err().kind()
    }

    /// GitHub's answer for a pull request from a branch of the repository itself.
    fn answer() -> Value {
        let repo = json!({"full_name": "contoso/site", "private": false, "visibility": "public"});
        json!({
            "title": "Fix the header", "body": null, "user": {"login": "ada"},
            "base": {"ref": "main", "sha": "a".repeat(40), "repo": repo},
            "head": {"ref": "fix", "sha": "b".repeat(40), "repo": repo},
        })
    }

    fn read_changed(change: impl FnOnce(&mut Value)) -> Result<PullRequest, Error> {
        let mut answer = answer();
        change(&mut answer);
        read(&link(), answer.to_string().as_bytes())
    }

    #[test]
    fn read_gives_what_the_header_shows() {
        let pull = read_changed(|_| {}).unwrap();

        assert_eq!(pull.title, "Fix the header");
        assert_eq!((pull.author.as_str(), pull.fork), ("ada", false));
        assert_eq!((pull.base.as_str(), pull.head.as_str()), ("main", "fix"));
    }

    #[test]
    fn read_keeps_the_description_as_written_with_one_kind_of_line_end() {
        let none = read_changed(|_| {}).unwrap();
        let some = read_changed(|it| it["body"] = json!("# Why\r\n\tone\rtwo\n\u{202e}")).unwrap();

        assert_eq!(none.description, "");
        assert_eq!(some.description, "# Why\n\tone\ntwo\n\u{202e}");
    }

    #[test]
    fn read_cuts_a_description_longer_than_github_takes() {
        let of = |length: usize| {
            let body = "é".repeat(length);
            read_changed(|it| it["body"] = json!(body))
                .unwrap()
                .description
        };

        assert_eq!(of(65_536), "é".repeat(65_536));
        assert_eq!(of(65_537), format!("{}…", "é".repeat(65_536)));
    }

    #[test]
    fn read_says_a_fork_is_one_when_its_repository_is_gone_too() {
        let of_another =
            read_changed(|it| it["head"]["repo"]["full_name"] = json!("fabrikam/site"));
        let gone = read_changed(|it| it["head"]["repo"] = Value::Null);

        assert!(of_another.unwrap().fork);
        assert!(gone.unwrap().fork);
    }

    #[test]
    fn read_refuses_a_repository_that_is_not_public() {
        let private = read_changed(|it| it["base"]["repo"]["private"] = json!(true));
        let internal = read_changed(|it| it["base"]["repo"]["visibility"] = json!("internal"));

        assert_eq!(kind(&private), ErrorKind::Private);
        assert_eq!(kind(&internal), ErrorKind::Private);
        assert_eq!(
            private.unwrap_err().to_string(),
            "contoso/site is private, and Heelr reviews pull requests of public repositories only"
        );
    }

    #[test]
    fn read_names_the_repository_as_github_writes_it_unless_it_was_renamed() {
        let named = |name: &str| read_changed(|it| it["base"]["repo"]["full_name"] = json!(name));

        let written = named("Contoso/Site").unwrap().link;
        let renamed = named("contoso/shop").unwrap().link;

        assert_eq!(written.url(), "https://github.com/Contoso/Site/pull/1");
        assert_eq!(renamed, link());
    }

    #[test]
    fn read_says_how_a_pull_request_ended() {
        let over = |state: &str, merged_at: Value| {
            let read = read_changed(|it| {
                it["state"] = json!(state);
                it["merged_at"] = merged_at;
            });
            read.unwrap().over
        };

        assert_eq!(over("open", Value::Null), None);
        assert_eq!(over("closed", Value::Null), Some(Over::Closed));
        assert_eq!(
            over("closed", json!("2027-01-01T00:00:00Z")),
            Some(Over::Merged)
        );
    }

    #[test]
    fn read_gives_the_latest_commit_and_the_count_when_they_can_be_used() {
        let counted = read_changed(|it| it["commits"] = json!(3)).unwrap();
        let bad = read_changed(|it| it["head"]["sha"] = json!("--all")).unwrap();

        assert_eq!(counted.head_commit, Some("b".repeat(40)));
        assert_eq!(counted.commits, Some(3));
        assert_eq!((bad.head_commit, bad.commits), (None, None));
    }

    /// Each text is one that `gh` prints, and only a page that's missing ends the checks.
    #[test]
    fn refusal_tells_a_pull_request_that_is_gone_from_one_to_ask_for_again() {
        let kind = |why: &str| Error::from(refusal(why.to_string())).kind();

        for gone in [
            "gh: Not Found (HTTP 404)",
            "gh: This was deleted (HTTP 410)",
            "gh: Repository access blocked (HTTP 451)",
        ] {
            assert_eq!(kind(gone), ErrorKind::Gone, "{gone}");
        }
        for again in [
            "gh: API rate limit exceeded for 192.0.2.1. (HTTP 403)",
            "gh: Server Error (HTTP 500)",
            "To get started with GitHub CLI, please run: gh auth login",
        ] {
            assert_eq!(kind(again), ErrorKind::Refused, "{again}");
        }
    }

    #[test]
    fn trial_wait_is_the_stand_ins_alone() {
        let folder = tempfile::tempdir().unwrap();
        let fake = Provider::Fake(folder.path().into());

        let unset = fake.trial_wait();
        fs::write(folder.path().join("wait"), "3000\n").unwrap();

        assert_eq!(unset, None);
        assert_eq!(fake.trial_wait(), Some(3000));
        assert_eq!(Provider::Gh.trial_wait(), None);
    }

    #[test]
    fn read_leaves_a_space_for_each_line_separator() {
        let pull = read_changed(|it| it["title"] = json!("Fix\u{2028}the\u{2029}header"));

        assert_eq!(pull.unwrap().title, "Fix the header");
    }

    #[test]
    fn read_leaves_no_escape_or_turned_text_in_what_a_stranger_wrote() {
        let pull = read_changed(|it| {
            it["title"] = json!("Fix\u{1b}[31m\nthe \u{202e}hea\u{200d}der\u{e0041}");
            it["user"]["login"] = json!("a\u{7}da");
            it["head"]["ref"] = json!("fix\u{9b}2J");
        })
        .unwrap();

        assert_eq!(pull.title, "Fix [31m the header");
        assert_eq!(
            (pull.author.as_str(), pull.head.as_str()),
            ("a da", "fix 2J")
        );
    }

    #[test]
    fn read_refuses_a_base_branch_that_could_change_the_fetch_or_hide_text() {
        for name in [
            "",
            "main\u{202e}gnp",
            "ma\u{200d}in",
            "main:refs/heads/main",
            "../x",
            "a..b",
            "-x",
            "*",
            "a b",
            "x.lock",
            "x.lock/y",
            "fix.",
        ] {
            let pull = read_changed(|it| it["base"]["ref"] = json!(name));

            assert_eq!(kind(&pull), ErrorKind::Branch, "{name}");
        }
    }

    #[test]
    fn read_takes_a_base_branch_with_a_dot_at_the_end_of_a_part() {
        let pull = read_changed(|it| it["base"]["ref"] = json!("release./fix"));

        assert_eq!(pull.unwrap().base, "release./fix");
    }

    #[test]
    fn read_keeps_the_reason_an_answer_cant_be_read_as_its_source() {
        let pull = read(&link(), b"{");

        let error = pull.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Answer);
        assert_eq!(error.to_string(), "can't read GitHub's answer");
        assert!(std::error::Error::source(&error).is_some_and(|it| it.is::<serde_json::Error>()));
    }

    #[test]
    fn pull_request_says_when_the_stand_in_has_none_or_cant_be_read() {
        let folder = tempfile::tempdir().unwrap();
        let fake = Provider::Fake(folder.path().into());

        let missing = fake.pull_request(&link()).unwrap_err();
        fs::create_dir_all(folder.path().join("contoso/site/1.json")).unwrap();
        let unread = fake.pull_request(&link()).unwrap_err();

        assert_eq!(missing.kind(), ErrorKind::Gone);
        assert_eq!(unread.kind(), ErrorKind::Refused);
        assert_eq!(
            missing.to_string(),
            "the stand-in for GitHub that `REAVR_FAKE` names has no pull request contoso/site#1"
        );
        assert!(std::error::Error::source(&missing).is_none());
        assert_eq!(
            unread.to_string(),
            "can't read pull request contoso/site#1 from the stand-in for GitHub that `REAVR_FAKE` names"
        );
        assert!(std::error::Error::source(&unread).is_some());
    }

    #[test]
    fn checks_says_when_the_stand_ins_answer_cant_be_read_and_gives_none_without_one() {
        let folder = tempfile::tempdir().unwrap();
        let fake = Provider::Fake(folder.path().into());
        let kept = folder.path().join("contoso").join("site").join("checks");
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("b.json"), "{").unwrap();

        let none = fake.checks(&link(), "a").unwrap();
        let unread = fake.checks(&link(), "b").unwrap_err();

        assert_eq!(none, Checks::default());
        assert_eq!(unread.kind(), ErrorKind::Answer);
        // The same words serve the pull request's answer, so they name neither.
        assert_eq!(unread.to_string(), "can't read GitHub's answer");
    }

    /// This test program, to run the helper `name` of this module alone.
    fn helper(name: &str) -> Command {
        let (_, module) = module_path!().split_once("::").unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--ignored", "--exact", &format!("{module}::{name}")]);
        command
    }

    /// Not a test of its own: another test starts this as a child that outlasts it.
    #[test]
    #[ignore = "a helper that only sleeps"]
    fn sleeps_as_the_child_of_another_test() {
        thread::sleep(Duration::from_secs(20));
    }

    /// Not a test of its own: a program that closes its output and goes on.
    #[cfg(unix)]
    #[test]
    #[ignore = "a helper that gives its place to one that sleeps"]
    fn sleeps_without_output_as_the_child_of_another_test() {
        let mut sleeper = helper("sleeps_as_the_child_of_another_test");
        let silent = sleeper.stdout(Stdio::null()).stderr(Stdio::null());
        panic!("{}", std::os::unix::process::CommandExt::exec(silent));
    }

    #[cfg(unix)]
    #[test]
    fn output_within_ends_a_program_that_closed_its_output_and_goes_on() {
        let mut silent = helper("sleeps_without_output_as_the_child_of_another_test");

        let late = output_within(&mut silent, Duration::from_secs(1)).unwrap();

        assert!(late.is_none());
    }

    /// Not a test of its own: a program that fills both pipes, then fails.
    #[test]
    #[ignore = "a helper that prints a lot and ends with an exit code"]
    fn prints_a_lot_as_the_child_of_another_test() {
        let long = vec![b'a'; 300_000];
        io::stderr().write_all(&long).unwrap();
        io::stdout().write_all(&long).unwrap();
        std::process::exit(3);
    }

    #[test]
    fn output_within_ends_a_program_that_is_late_and_reads_one_that_prints_a_lot() {
        let started = Instant::now();
        let mut sleeper = helper("sleeps_as_the_child_of_another_test");
        let late = output_within(&mut sleeper, Duration::from_millis(50)).unwrap();
        let took = started.elapsed();

        let mut printer = helper("prints_a_lot_as_the_child_of_another_test");
        let printed = output_within(&mut printer, Duration::from_secs(20)).unwrap();

        assert!(late.is_none());
        assert!(took < Duration::from_secs(10), "{took:?}");
        let printed = printed.unwrap();
        // The test program prints lines of its own first.
        let whole = [printed.stdout, printed.stderr].map(|it| it.len() >= 300_000);
        assert_eq!((whole, printed.status.code()), ([true, true], Some(3)));
    }

    #[test]
    fn from_env_uses_gh_unless_a_fake_folder_is_named() {
        let fake = Provider::from_env(|name| (name == FAKE_VARIABLE).then(|| "fakes".into()));

        assert_eq!(fake, Provider::Fake("fakes".into()));
        assert_eq!(Provider::from_env(|_| Some(OsString::new())), Provider::Gh);
    }
}
