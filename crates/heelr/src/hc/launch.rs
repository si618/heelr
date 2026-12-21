//! Starting something in a new terminal: a template with its task, or a program alone.

use std::path::PathBuf;

use serde::Deserialize;

/// A program to start in a terminal of its own, with the labels for that terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub argv: Vec<String>,
    pub labels: Vec<(String, String)>,
    /// The terminal's name. `hc` allows one live terminal for each name, and refuses a
    /// second with `name_taken`, which [`is_name_taken`] reads.
    pub name: Option<String>,
    /// The folder the program starts in. `None` is the folder this program runs in.
    pub cwd: Option<PathBuf>,
}

impl Program {
    /// The arguments to `hc run`. `hc` types no notes about the program into any terminal.
    pub(super) fn args(&self) -> Vec<String> {
        let mut args = ["run", "--bg", "--json", "--no-parent", "--no-notify"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        if let Some(name) = &self.name {
            args.push("--name".to_string());
            args.push(name.clone());
        }
        if let Some(cwd) = &self.cwd {
            args.push("--cwd".to_string());
            args.push(cwd.to_string_lossy().into_owned());
        }
        for (key, value) in &self.labels {
            args.push("--label".to_string());
            args.push(format!("{key}={value}"));
        }
        args.push("--".to_string());
        args.extend(self.argv.iter().cloned());
        args
    }
}

/// A template to start, with its task and the labels for its terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub template: String,
    pub task: String,
    pub labels: Vec<(String, String)>,
    pub parent: Parent,
    /// The terminal's name, which the Herdr app lists it by in place of its template.
    /// `hc` allows one live terminal for each name, so [`Launch::without_name`] is what
    /// to start when the name is taken.
    pub name: Option<String>,
    /// The folder the agent starts in. `None` is the folder this program runs in.
    pub cwd: Option<PathBuf>,
}

/// Which terminal a new one belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parent {
    /// A child of the terminal this runs in, which keeps running when that terminal's
    /// program ends. `hc` types no notes about it into the parent, because the watcher
    /// records the news and nudges the drover to read it. A drover starts workers so.
    Outliving,
    /// A child of the terminal at this address, which it outlives in the same way. The
    /// watcher starts a review's reviewers so, under the drover, because the Herdr app lists
    /// an agent under its parent, and the watcher has no row there.
    Under(String),
    /// No parent, so nothing it was started from can end it. The drover starts so.
    None,
}

/// The name of the terminal of the agent with `role` that works on `subject`, a run or a
/// worktree: `security-alpha`. `hc` takes 1 to 32 of `a-z`, `0-9`, `-`, `_`, and `.`, so
/// any other character becomes `-`, and a long name is cut.
pub fn terminal_name(role: &str, subject: &str) -> String {
    format!("{role}-{subject}")
        .chars()
        .map(|c| match c.to_ascii_lowercase() {
            c @ ('a'..='z' | '0'..='9' | '-' | '_' | '.') => c,
            _ => '-',
        })
        .take(32)
        .collect()
}

/// Whether `error` is `hc` saying that a live terminal already has the name asked for.
pub fn is_name_taken(error: &crate::error::Error) -> bool {
    matches!(error, crate::error::Error::HcFailed { stderr, .. } if stderr.contains("\"name_taken\""))
}

impl Launch {
    /// The same launch with no name, for when `hc` says the name is taken.
    pub(super) fn without_name(&self) -> Self {
        Self {
            name: None,
            ..self.clone()
        }
    }

    /// The arguments to `hc run`. `--` ends the options, so a task can start with `-`.
    pub(super) fn args(&self) -> Vec<String> {
        let parent: &[&str] = match &self.parent {
            Parent::Outliving => &["--outlive-parent", "--no-notify"],
            Parent::Under(address) => &["--parent", address, "--outlive-parent", "--no-notify"],
            Parent::None => &["--no-parent"],
        };
        let mut args = ["run", "--bg", "--json"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        args.extend(parent.iter().map(ToString::to_string));
        if let Some(name) = &self.name {
            args.push("--name".to_string());
            args.push(name.clone());
        }
        if let Some(cwd) = &self.cwd {
            args.push("--cwd".to_string());
            args.push(cwd.to_string_lossy().into_owned());
        }
        for (key, value) in &self.labels {
            args.push("--label".to_string());
            args.push(format!("{key}={value}"));
        }
        args.extend(["--".to_string(), self.template.clone(), self.task.clone()]);
        args
    }
}

/// A terminal that `hc run` started, as its JSON describes it. It prints more fields
/// than these.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Started {
    pub address: String,
    /// Whether the template's opening message and the task reached the agent.
    #[serde(default)]
    pub first_message: Option<FirstMessage>,
}

impl Started {
    /// Whether the task reached the agent. When it didn't, the agent is still running,
    /// and its screen says what it's waiting for.
    pub fn task_sent(&self) -> bool {
        self.first_message.as_ref().is_some_and(|first| first.sent)
    }

    /// The terminal's address, whether the task reached the agent, and `hc`'s reason
    /// when it didn't.
    pub fn into_parts(self) -> (String, bool, Option<String>) {
        let sent = self.task_sent();
        let reason = self.first_message.and_then(|first| first.reason);
        (self.address, sent, reason)
    }
}

/// `hc` waits for the agent to say it's ready before it types the first message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FirstMessage {
    pub sent: bool,
    /// Why it wasn't sent, such as a trust dialogue waiting on the screen.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Reads the output of `hc run --json`.
///
/// # Errors
///
/// Returns the `serde_json` error when the text isn't the JSON of a started terminal.
pub fn parse_started(json: &str) -> Result<Started, serde_json::Error> {
    serde_json::from_str(json)
}

/// A line that `hc send` typed and submitted, as its JSON describes it. It prints more
/// fields than this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Typed {
    /// Whether the agent started a turn within a few seconds of the line: `hc` waits 5
    /// seconds for it to report `working`. `None` for a program that reports no status,
    /// and from an `hc` older than 0.1.22, which doesn't say.
    #[serde(default)]
    pub started: Option<bool>,
}

impl Typed {
    /// Whether the agent reported that it didn't start a turn on the line. The line might
    /// wait in its prompt, not submitted.
    pub const fn not_started(self) -> bool {
        matches!(self.started, Some(false))
    }
}

/// Reads the output of `hc send --json`.
///
/// # Errors
///
/// Returns the `serde_json` error when the text isn't the JSON of a typed line.
pub fn parse_typed(json: &str) -> Result<Typed, serde_json::Error> {
    serde_json::from_str(json)
}

#[derive(Deserialize)]
struct Templates {
    templates: Vec<Template>,
}

#[derive(Deserialize)]
struct Template {
    name: String,
}

/// The message `hc run` types into a template's agent first, from the template's file and
/// the task: the instructions after the frontmatter, a blank line, then the task, as
/// `parse` and `first_message` in herdr-core's `crates/herdr-core/src/templates.rs` make it,
/// read at `0a7e36a`. `None` for a file with no frontmatter.
pub fn first_message(template: &str, task: &str) -> Option<String> {
    let text = template.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    let body = &rest[end + 4..];
    let body = body.trim_prefix('\n').trim();
    Some(
        [body, task.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}

/// Reads the output of `hc templates --json`.
///
/// # Errors
///
/// Returns the `serde_json` error when the text isn't a JSON listing of templates.
pub fn parse_templates(json: &str) -> Result<Vec<String>, serde_json::Error> {
    serde_json::from_str::<Templates>(json)
        .map(|listing| listing.templates.into_iter().map(|t| t.name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL};

    #[test]
    fn first_message_is_the_instructions_then_the_task() {
        let template = "---\r\ndescription: A reviewer\r\ncommand: claude\r\n---\r\n\r\nRead the brief.\r\nRecord findings.\r\n";

        let message = first_message(template, " Review round 2. ");

        assert_eq!(
            message.as_deref(),
            Some("Read the brief.\nRecord findings.\n\nReview round 2.")
        );
    }

    #[test]
    fn first_message_of_a_template_with_no_instructions_is_the_task() {
        let message = first_message("---\ncommand: claude\n---\n", "Review round 2.");

        assert_eq!(message.as_deref(), Some("Review round 2."));
    }

    #[test]
    fn first_message_of_a_file_with_no_frontmatter_is_none() {
        assert_eq!(first_message("Read the brief.", "Review round 2."), None);
    }

    #[test]
    fn launch_args_name_the_terminal_when_the_launch_has_a_name() {
        let launch = Launch {
            template: "heelr-reviewer".to_string(),
            task: "go".to_string(),
            labels: vec![],
            parent: Parent::None,
            name: Some("security-alpha".to_string()),
            cwd: None,
        };

        let named = launch.args();
        let unnamed = launch.without_name().args();

        assert_eq!(
            named,
            [
                "run",
                "--bg",
                "--json",
                "--no-parent",
                "--name",
                "security-alpha",
                "--",
                "heelr-reviewer",
                "go",
            ]
        );
        assert_eq!(
            unnamed,
            [
                "run",
                "--bg",
                "--json",
                "--no-parent",
                "--",
                "heelr-reviewer",
                "go"
            ]
        );
    }

    #[test]
    fn terminal_name_joins_the_role_and_the_subject() {
        assert_eq!(terminal_name("security", "alpha"), "security-alpha");
    }

    #[test]
    fn terminal_name_replaces_what_hc_refuses_and_cuts_a_long_name() {
        let name = terminal_name(
            "reviewer",
            "Fix Anchors/v2.final_and-a-very-long-worktree-name",
        );

        assert_eq!(name, "reviewer-fix-anchors-v2.final_an");
        assert_eq!(name.len(), 32);
    }

    #[test]
    fn is_name_taken_reads_the_kind_of_the_error_hc_prints() {
        let failed = |stderr: &str| crate::error::Error::HcFailed {
            args: vec![],
            stderr: stderr.to_string(),
        };
        let taken = r#"{"error":{"hint":"pick another name, or kill the one holding it","kind":"name_taken","message":"a live terminal is already named \"x-a\""}}"#;
        let bad = r#"{"error":{"hint":"see `hc schema`","kind":"invalid_params","message":"bad name \"name_taken\""}}"#;

        assert!(is_name_taken(&failed(taken)));
        assert!(!is_name_taken(&failed(bad)));
        assert!(!is_name_taken(&crate::error::Error::NoSpace));
    }

    #[test]
    fn launch_args_name_the_parent_a_terminal_is_started_under() {
        let launch = Launch {
            template: "heelr-reviewer".to_string(),
            task: "go".to_string(),
            labels: vec![],
            parent: Parent::Under("t6d".to_string()),
            name: None,
            cwd: None,
        };

        let args = launch.args();

        assert_eq!(
            args,
            [
                "run",
                "--bg",
                "--json",
                "--parent",
                "t6d",
                "--outlive-parent",
                "--no-notify",
                "--",
                "heelr-reviewer",
                "go",
            ]
        );
    }

    #[test]
    fn launch_args_label_the_terminal_and_end_the_options_before_the_task() {
        let launch = Launch {
            template: "heelr-worker".to_string(),
            task: "--not-an-option".to_string(),
            labels: vec![
                (SPACE_LABEL.to_string(), "sp1".to_string()),
                (RUN_LABEL.to_string(), "fix-anchors".to_string()),
            ],
            parent: Parent::Outliving,
            name: None,
            cwd: None,
        };

        let args = launch.args();

        assert_eq!(
            args,
            [
                "run",
                "--bg",
                "--json",
                "--outlive-parent",
                "--no-notify",
                "--label",
                "herdr.space=sp1",
                "--label",
                "heelr.run=fix-anchors",
                "--",
                "heelr-worker",
                "--not-an-option",
            ]
        );
    }

    #[test]
    fn launch_args_name_the_folder_an_agent_starts_in() {
        let launch = Launch {
            template: "heelr-drover".to_string(),
            task: "go".to_string(),
            labels: vec![],
            parent: Parent::None,
            name: None,
            cwd: Some(PathBuf::from("/demo/repo")),
        };

        let args = launch.args();

        assert_eq!(
            args,
            [
                "run",
                "--bg",
                "--json",
                "--no-parent",
                "--cwd",
                "/demo/repo",
                "--",
                "heelr-drover",
                "go",
            ]
        );
    }

    #[test]
    fn launch_args_start_a_terminal_without_a_parent() {
        let launch = Launch {
            template: "heelr-drover".to_string(),
            task: "go".to_string(),
            labels: vec![],
            parent: Parent::None,
            name: None,
            cwd: None,
        };

        let args = launch.args();

        assert_eq!(
            args,
            [
                "run",
                "--bg",
                "--json",
                "--no-parent",
                "--",
                "heelr-drover",
                "go"
            ]
        );
    }

    #[test]
    fn parse_started_reads_the_address_and_whether_the_task_was_sent() {
        let json = r#"{"address":"t22","agent":"sh","cwd":"/work",
            "first_message":{"reason":"its output never went quiet; check its screen","sent":false},
            "parent":"t1x","state":"live","template":"heelr-probe","turn":0}"#;

        let started = parse_started(json).unwrap();

        assert_eq!(
            started,
            Started {
                address: "t22".to_string(),
                first_message: Some(FirstMessage {
                    sent: false,
                    reason: Some("its output never went quiet; check its screen".to_string()),
                }),
            }
        );
    }

    #[test]
    fn program_args_start_it_alone_and_without_notes() {
        let program = Program {
            argv: vec!["/bin/heelr".to_string(), "watch".to_string()],
            labels: vec![(ROLE_LABEL.to_string(), "watch".to_string())],
            name: Some("wsp1".to_string()),
            cwd: Some(PathBuf::from("/state/demo/repo")),
        };

        let args = program.args();

        assert_eq!(
            args,
            [
                "run",
                "--bg",
                "--json",
                "--no-parent",
                "--no-notify",
                "--name",
                "wsp1",
                "--cwd",
                "/state/demo/repo",
                "--label",
                "heelr.role=watch",
                "--",
                "/bin/heelr",
                "watch",
            ]
        );
    }

    #[test]
    fn parse_templates_reads_the_names() {
        let json = r#"{"templates":[{"command":"claude","description":"A worker","name":"heelr-worker"},
            {"command":"pi","name":"reviewer"}]}"#;

        let names = parse_templates(json).unwrap();

        assert_eq!(names, ["heelr-worker", "reviewer"]);
    }

    #[test]
    fn parse_typed_reads_whether_the_agent_started_a_turn() {
        let json = |started: &str| {
            format!(r#"{{"status":"done","turn":1,"started":{started},"wait":null}}"#)
        };

        let typed: Vec<Typed> = ["true", "false", "null"]
            .into_iter()
            .map(|started| parse_typed(&json(started)).unwrap())
            .collect();
        let older = parse_typed(r#"{"status":"done","turn":1}"#).unwrap();

        let started: Vec<Option<bool>> = typed.iter().map(|typed| typed.started).collect();
        assert_eq!(started, [Some(true), Some(false), None]);
        let not_started: Vec<bool> = typed.iter().map(|typed| typed.not_started()).collect();
        assert_eq!(not_started, [false, true, false]);
        assert_eq!(older, Typed { started: None });
    }
}
