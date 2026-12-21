//! Agent profiles: what Heelr knows of each agent it starts, and how it fills a profile's
//! arguments. Claude Code's is the one profile, and it's built into the binary. PLAN.md:
//! "Agent profiles" lists the fields a later agent adds.

use std::fmt;

use crate::hc::{AGENT_LABEL, Role};

/// Everything Heelr knows of one agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    /// The `app` word the agent's status reports, which also names it in `sessions.jsonl`.
    pub name: &'static str,
    /// The program the agent runs as.
    pub program: &'static str,
    /// The arguments that start a new session, with `{id}`.
    pub session_new: &'static [&'static str],
    /// The arguments that take up a session again, with `{id}`.
    pub session_resume: &'static [&'static str],
    /// The arguments that give the session its title, with `{title}`. Empty for an agent
    /// that takes no title.
    pub title: &'static [&'static str],
    /// The arguments that limit what each role can do, which follow the session's.
    pub limits: Limits,
    /// What the drover's task tells it to do so that it's woken for news it hasn't read.
    /// `None` for an agent that a background command can't wake.
    pub news_wait: Option<&'static str>,
}

/// The arguments that limit an agent, for each role that runs one. PLAN.md: "Steps before a
/// second agent" step 3 replaces them with allow and deny lists that each profile renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub drover: &'static [&'static str],
    pub worker: &'static [&'static str],
    pub reviewer: &'static [&'static str],
    pub verifier: &'static [&'static str],
    pub reflector: &'static [&'static str],
}

impl Limits {
    /// The arguments for `role`. `None` for a role that runs no agent, so nothing starts one
    /// there without limits.
    pub const fn of(&self, role: &Role) -> Option<&'static [&'static str]> {
        match role {
            Role::Drover => Some(self.drover),
            Role::Worker => Some(self.worker),
            Role::Reviewer => Some(self.reviewer),
            Role::Verifier => Some(self.verifier),
            Role::Reflector => Some(self.reflector),
            Role::Watch | Role::Other(_) => None,
        }
    }
}

/// Claude Code's `--settings` for the drover, a verifier, and a reflector: they can't edit
/// Heelr's settings files, on any platform.
const CLAUDE_CODE_SETTINGS: &str = r#"{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)"]}}"#;

/// [`CLAUDE_CODE_SETTINGS`], with Reavr's folders denied too, for a worker and a reviewer.
const CLAUDE_CODE_SETTINGS_AND_REAVR: &str = r#"{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)","Edit(~/.local/state/reavr/**)","Edit(~/.config/reavr/**)","Edit(~/Library/Application Support/reavr/**)","Edit(~/AppData/Local/reavr/**)","Edit(~/AppData/Roaming/reavr/**)"]}}"#;

/// Claude Code.
pub const CLAUDE_CODE: Profile = Profile {
    name: "claude-code",
    program: "claude",
    session_new: &["--session-id", "{id}"],
    session_resume: &["--resume", "{id}"],
    title: &["-n", "{title}"],
    limits: Limits {
        drover: &["--settings", CLAUDE_CODE_SETTINGS],
        worker: &["--settings", CLAUDE_CODE_SETTINGS_AND_REAVR],
        reviewer: &[
            "--settings",
            CLAUDE_CODE_SETTINGS_AND_REAVR,
            "--permission-mode",
            "dontAsk",
            "--tools",
            "Bash,Read,Grep,Glob",
            "--allowedTools",
            "Read",
            "Grep",
            "Glob",
            "Bash(heelr review finding:*)",
            "Bash(heelr review done:*)",
            "Bash(heelr learn:*)",
            "Bash(git diff:*)",
            "Bash(git show:*)",
            "Bash(git log:*)",
            "Bash(git blame:*)",
            "Bash(git grep:*)",
            "Bash(git ls-tree:*)",
            "Bash(git ls-files:*)",
            "Bash(git cat-file:*)",
            "Bash(git rev-parse:*)",
        ],
        verifier: &[
            "--settings",
            CLAUDE_CODE_SETTINGS,
            "--permission-mode",
            "dontAsk",
            "--tools",
            "Bash,Read,Grep,Glob",
            "--allowedTools",
            "Read",
            "Grep",
            "Glob",
            "Bash(heelr review vote:*)",
            "Bash(heelr learn:*)",
            "Bash(git diff:*)",
            "Bash(git show:*)",
            "Bash(git log:*)",
            "Bash(git blame:*)",
            "Bash(git grep:*)",
            "Bash(git ls-tree:*)",
            "Bash(git ls-files:*)",
            "Bash(git cat-file:*)",
            "Bash(git rev-parse:*)",
        ],
        reflector: &[
            "--settings",
            CLAUDE_CODE_SETTINGS,
            "--permission-mode",
            "dontAsk",
            "--tools",
            "Bash,Read,Grep,Glob",
            "--allowedTools",
            "Read",
            "Grep",
            "Glob",
            "Bash(heelr reflect suggest:*)",
            "Bash(heelr reflect done:*)",
        ],
    },
    news_wait: Some(
        "Keep `heelr news wait --held 60` running in the background with the longest timeout, for news you haven't read. When it ends, act on what it printed, skip any id you've handled, and start it again, without telling the engineer if it printed nothing. Start it too when `heelr inbox` shows `not told`.",
    ),
};

/// The profiles built into the binary.
const BUILT_IN: [Profile; 1] = [CLAUDE_CODE];

/// The agent a terminal runs when nothing names one.
pub const DEFAULT: &str = CLAUDE_CODE.name;

/// The profile of the agent called `name`, such as `claude-code`.
pub fn named(name: &str) -> Option<&'static Profile> {
    BUILT_IN.iter().find(|profile| profile.name == name)
}

/// The names of the profiles, for an error that says which agents Heelr knows.
pub(crate) fn names() -> Vec<&'static str> {
    BUILT_IN.iter().map(|profile| profile.name).collect()
}

/// The `heelr.agent` label of a terminal that runs `agent`. `None` when `fake` says the
/// terminal runs `heelr-fake-agent`, which has no profile.
pub(crate) fn label(fake: bool, agent: &str) -> Option<(String, String)> {
    (!fake).then(|| (AGENT_LABEL.to_string(), agent.to_string()))
}

/// A field of a profile that holds arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    SessionNew,
    SessionResume,
    Title,
}

impl Field {
    /// The field's name, as PLAN.md: "What a profile holds" gives it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::SessionNew => "session.new",
            Self::SessionResume => "session.resume",
            Self::Title => "title",
        }
    }

    /// The placeholders the field can hold.
    const fn allows(self) -> &'static [Placeholder] {
        match self {
            Self::SessionNew | Self::SessionResume => &[Placeholder::Id],
            Self::Title => &[Placeholder::Title],
        }
    }
}

/// A value Heelr puts into a profile's argument, written `{id}` or `{title}` there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeholder {
    /// A session, which [`is_session_id`] checks.
    Id,
    /// A terminal's title, which [`is_title`] checks.
    Title,
}

impl Placeholder {
    const ALL: [Self; 2] = [Self::Id, Self::Title];

    /// The name between the braces.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Title => "title",
        }
    }

    /// Whether `value` can go into an argument in place of this placeholder.
    fn accepts(self, value: &str) -> bool {
        match self {
            Self::Id => is_session_id(value),
            Self::Title => is_title(value),
        }
    }
}

/// Why a profile's field couldn't be filled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfilled {
    /// The field holds `{name}`, which isn't a placeholder, or a `{` with no `}` after it.
    Unknown { text: String },
    /// The field holds a placeholder that it can't.
    NotAllowed { placeholder: Placeholder },
    /// No value was given for a placeholder the field holds.
    Missing { placeholder: Placeholder },
    /// The value given for a placeholder fails its check.
    Refused {
        placeholder: Placeholder,
        value: String,
    },
}

impl fmt::Display for Unfilled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { text } => write!(f, "`{text}` isn't a placeholder Heelr knows"),
            Self::NotAllowed { placeholder } => {
                write!(f, "it can't hold `{{{}}}`", placeholder.name())
            }
            Self::Missing { placeholder } => {
                write!(f, "Heelr has no value for `{{{}}}`", placeholder.name())
            }
            Self::Refused { placeholder, value } => write!(
                f,
                "`{value:?}` can't go into an argument as `{{{}}}`",
                placeholder.name()
            ),
        }
    }
}

impl Profile {
    /// Fills `field`'s arguments from `values`, checking each placeholder and its value.
    ///
    /// # Errors
    ///
    /// Returns [`Unfilled::Unknown`] for text in braces that isn't a placeholder, and
    /// [`Unfilled::NotAllowed`] for a placeholder `field` can't hold. Returns [`Unfilled::Missing`]
    /// when `values` has no value for a placeholder, and [`Unfilled::Refused`] when a value fails
    /// its check.
    pub fn fill(
        &self,
        field: Field,
        values: &[(Placeholder, &str)],
    ) -> Result<Vec<String>, Unfilled> {
        let template = match field {
            Field::SessionNew => self.session_new,
            Field::SessionResume => self.session_resume,
            Field::Title => self.title,
        };
        template
            .iter()
            .map(|word| fill_word(word, field, values))
            .collect()
    }
}

/// `word` with each placeholder in it replaced, for [`Profile::fill`].
fn fill_word(word: &str, field: Field, values: &[(Placeholder, &str)]) -> Result<String, Unfilled> {
    let mut filled = String::new();
    let mut rest = word;
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        let unknown = || Unfilled::Unknown {
            text: rest[open..].to_string(),
        };
        let close = rest[open..].find('}').ok_or_else(unknown)? + open;
        let name = &rest[open + 1..close];
        let placeholder = Placeholder::ALL
            .into_iter()
            .find(|placeholder| placeholder.name() == name)
            .ok_or_else(|| Unfilled::Unknown {
                text: rest[open..=close].to_string(),
            })?;
        if !field.allows().contains(&placeholder) {
            return Err(Unfilled::NotAllowed { placeholder });
        }
        let value = values
            .iter()
            .find(|(given, _)| *given == placeholder)
            .map(|(_, value)| *value)
            .ok_or(Unfilled::Missing { placeholder })?;
        if !placeholder.accepts(value) {
            return Err(Unfilled::Refused {
                placeholder,
                value: value.to_string(),
            });
        }
        filled.push_str(value);
        rest = &rest[close + 1..];
    }
    filled.push_str(rest);
    Ok(filled)
}

/// Whether `session` has the form of a UUID's text. A session goes into a template's
/// command line, so nothing else is let through.
pub(crate) fn is_session_id(session: &str) -> bool {
    session.len() == 36
        && session.char_indices().all(|(at, c)| match at {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// Whether `c` can go into a title. In a template installed before `heelr start`, the shell
/// splits what `heelr session` prints into words and expands a `*` or a `?` in it, so a
/// no-break space joins a title's words.
pub(crate) fn is_title_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/')
}

/// Whether `title` can go into a template's command line whole: words of
/// [`is_title_char`] joined by no-break spaces, starting with a letter or a digit, because
/// an agent reads an argument that starts with `-` as an option.
fn is_title(title: &str) -> bool {
    title.starts_with(|c: char| c.is_ascii_alphanumeric())
        && title.chars().all(|c| is_title_char(c) || c == '\u{a0}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";

    /// A profile whose `title` is `title`, for a test of what [`Profile::fill`] refuses.
    fn titled(title: &'static [&'static str]) -> Profile {
        Profile {
            title,
            ..CLAUDE_CODE
        }
    }

    #[test]
    fn named_finds_claude_code_by_the_word_its_status_reports() {
        let profile = named("claude-code");

        assert_eq!(profile, Some(&CLAUDE_CODE));
    }

    #[test]
    fn named_finds_no_profile_for_an_agent_heelr_does_not_know() {
        let profile = named("claude");

        assert_eq!(profile, None);
    }

    #[test]
    fn default_names_a_built_in_profile() {
        let profile = named(DEFAULT);

        assert_eq!(profile.map(|profile| profile.name), Some("claude-code"));
    }

    #[test]
    fn fill_gives_claude_code_a_new_session() {
        let arguments = CLAUDE_CODE.fill(Field::SessionNew, &[(Placeholder::Id, SESSION)]);

        assert_eq!(arguments.unwrap(), ["--session-id", SESSION]);
    }

    #[test]
    fn fill_gives_claude_code_a_session_to_resume() {
        let arguments = CLAUDE_CODE.fill(Field::SessionResume, &[(Placeholder::Id, SESSION)]);

        assert_eq!(arguments.unwrap(), ["--resume", SESSION]);
    }

    #[test]
    fn fill_gives_claude_code_a_title_of_words_joined_by_no_break_spaces() {
        let arguments = CLAUDE_CODE.fill(
            Field::Title,
            &[(Placeholder::Title, "fix-anchors\u{a0}security")],
        );

        assert_eq!(arguments.unwrap(), ["-n", "fix-anchors\u{a0}security"]);
    }

    #[test]
    fn fill_puts_a_value_inside_a_word() {
        let profile = titled(&["--name={title}!"]);

        let arguments = profile.fill(Field::Title, &[(Placeholder::Title, "fix")]);

        assert_eq!(arguments.unwrap(), ["--name=fix!"]);
    }

    #[test]
    fn fill_refuses_a_session_that_is_not_a_uuid() {
        let arguments = CLAUDE_CODE.fill(Field::SessionNew, &[(Placeholder::Id, "--help")]);

        assert_eq!(
            arguments,
            Err(Unfilled::Refused {
                placeholder: Placeholder::Id,
                value: "--help".to_string(),
            })
        );
    }

    #[test]
    fn fill_refuses_a_title_a_command_line_would_not_keep_whole() {
        let refused = ["", "fix anchors", "fix*", "-fix", "$(fix)", "\u{a0}fix"];

        for title in refused {
            let arguments = CLAUDE_CODE.fill(Field::Title, &[(Placeholder::Title, title)]);
            assert_eq!(
                arguments,
                Err(Unfilled::Refused {
                    placeholder: Placeholder::Title,
                    value: title.to_string(),
                }),
                "{title:?}"
            );
        }
    }

    #[test]
    fn fill_refuses_a_placeholder_its_field_cannot_hold() {
        let profile = titled(&["-n", "{id}"]);

        let arguments = profile.fill(
            Field::Title,
            &[(Placeholder::Id, SESSION), (Placeholder::Title, "fix")],
        );

        assert_eq!(
            arguments,
            Err(Unfilled::NotAllowed {
                placeholder: Placeholder::Id
            })
        );
    }

    #[test]
    fn fill_refuses_a_placeholder_with_no_value() {
        let arguments = CLAUDE_CODE.fill(Field::Title, &[(Placeholder::Id, SESSION)]);

        assert_eq!(
            arguments,
            Err(Unfilled::Missing {
                placeholder: Placeholder::Title
            })
        );
    }

    #[test]
    fn fill_refuses_a_name_that_is_not_a_placeholder() {
        let profile = titled(&["-n", "{model}"]);

        let arguments = profile.fill(Field::Title, &[(Placeholder::Title, "fix")]);

        assert_eq!(
            arguments,
            Err(Unfilled::Unknown {
                text: "{model}".to_string()
            })
        );
    }

    #[test]
    fn fill_refuses_a_brace_that_is_never_closed() {
        let profile = titled(&["-n", "{title"]);

        let arguments = profile.fill(Field::Title, &[(Placeholder::Title, "fix")]);

        assert_eq!(
            arguments,
            Err(Unfilled::Unknown {
                text: "{title".to_string()
            })
        );
    }

    #[test]
    fn fill_gives_nothing_for_a_field_the_profile_leaves_empty() {
        let profile = titled(&[]);

        let arguments = profile.fill(Field::Title, &[]);

        assert_eq!(arguments, Ok(Vec::new()));
    }

    #[test]
    fn is_session_id_accepts_only_the_text_of_a_uuid() {
        let refused = [
            "",
            "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b6",
            "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b600",
            "0b9f6a52 7c1e-4d38-9a41-5e2c8f7d3b60",
            "0b9f6a527-c1e-4d38-9a41-5e2c8f7d3b60",
            "0b9f6a5;-7c1e-4d38-9a41-5e2c8f7d3b60",
        ];

        assert!(is_session_id(SESSION));
        for session in refused {
            assert!(!is_session_id(session), "{session:?} was accepted");
        }
    }
}
