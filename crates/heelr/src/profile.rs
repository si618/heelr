//! Agent profiles: what Heelr knows of each agent it starts, and how it fills a profile's
//! arguments. Claude Code's is the one profile, and it's built into the binary. PLAN.md:
//! "Agent profiles" lists the fields a later agent adds.

use std::fmt;
use std::str::FromStr;

use crate::hc::{AGENT_LABEL, MODEL_LABEL};
use crate::limits::{Folders, Limits, Pattern};

mod claude_code;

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
    /// The arguments that give the agent its model, with `{model}`.
    pub model: &'static [&'static str],
    /// How the agent takes the limits [`crate::limits`] gives each role.
    pub syntax: Syntax,
    /// What the drover's task tells it to do so that it's woken for news it hasn't read.
    /// `None` for an agent that a background command can't wake.
    pub news_wait: Option<&'static str>,
}

/// How an agent takes a role's limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// Claude Code's permission rules.
    ClaudeCode,
}

impl Syntax {
    /// The arguments that give the agent `limits`, which can follow any other argument and
    /// come before any other.
    pub fn arguments(self, limits: &Limits) -> Vec<String> {
        match self {
            Self::ClaudeCode => claude_code::arguments(limits),
        }
    }

    /// The paths of each of `folders` that no rule of the agent's can name by any of its
    /// paths, so nothing denies writes there.
    pub(crate) fn unnamed(self, folders: &Folders) -> Vec<String> {
        folders
            .every_place()
            .into_iter()
            .filter(|places| places.iter().all(|place| self.path(place).is_none()))
            .flatten()
            .map(|place| match place {
                Pattern::Home(path) | Pattern::Absolute(path) => path,
            })
            .collect()
    }

    fn path(self, pattern: &Pattern) -> Option<String> {
        match self {
            Self::ClaudeCode => claude_code::path(pattern),
        }
    }
}

/// Claude Code.
pub const CLAUDE_CODE: Profile = Profile {
    name: "claude-code",
    program: "claude",
    session_new: &["--session-id", "{id}"],
    session_resume: &["--resume", "{id}"],
    title: &["-n", "{title}"],
    model: &["--model", "{model}"],
    syntax: Syntax::ClaudeCode,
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

/// What a terminal runs: an agent, and the model that agent asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runs {
    /// The name of the agent's profile.
    pub agent: String,
    /// The model as the agent takes it. `None` is the agent's own default.
    pub model: Option<String>,
}

impl Default for Runs {
    fn default() -> Self {
        Self {
            agent: DEFAULT.to_string(),
            model: None,
        }
    }
}

impl FromStr for Runs {
    type Err = String;

    /// Reads a value of the `models` settings: a model of [`DEFAULT`]'s, or an agent and a
    /// model with a `/` between them. A model can hold a `/` of its own.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (agent, model) = value.split_once('/').unwrap_or((DEFAULT, value));
        if !is_model(model) || !agent.chars().all(is_model_char) {
            return Err(
                "it takes a model, such as `opus`, which starts with a letter or a digit and holds only those and `.`, `-`, `_`, `:`, `/`, `[`, and `]`"
                    .to_string(),
            );
        }
        if named(agent).is_none() {
            return Err(format!(
                "it names the agent `{agent}`, which this `heelr` has no profile for: it has `{}`",
                names().join("`, `")
            ));
        }
        Ok(Self {
            agent: agent.to_string(),
            model: Some(model.to_string()),
        })
    }
}

impl Runs {
    /// The `heelr.agent` and `heelr.model` labels of a terminal that runs this. None when
    /// `fake` says the terminal runs `heelr-fake-agent`, which has no profile.
    pub(crate) fn labels(&self, fake: bool) -> Vec<(String, String)> {
        if fake {
            return Vec::new();
        }
        let model = self.model.iter().map(|model| (MODEL_LABEL, model));
        [(AGENT_LABEL, &self.agent)]
            .into_iter()
            .chain(model)
            .map(|(label, value)| (label.to_string(), value.clone()))
            .collect()
    }
}

/// A field of a profile that holds arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    SessionNew,
    SessionResume,
    Title,
    Model,
}

impl Field {
    /// The field's name, as PLAN.md: "What a profile holds" gives it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::SessionNew => "session.new",
            Self::SessionResume => "session.resume",
            Self::Title => "title",
            Self::Model => "model",
        }
    }

    /// The placeholders the field can hold.
    const fn allows(self) -> &'static [Placeholder] {
        match self {
            Self::SessionNew | Self::SessionResume => &[Placeholder::Id],
            Self::Title => &[Placeholder::Title],
            Self::Model => &[Placeholder::Model],
        }
    }
}

/// A value Heelr puts into a profile's argument, written as its name in braces, such as `{id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeholder {
    /// A session, which [`is_session_id`] checks.
    Id,
    /// A terminal's title, which [`is_title`] checks.
    Title,
    /// A model, which [`is_model`] checks.
    Model,
}

impl Placeholder {
    const ALL: [Self; 3] = [Self::Id, Self::Title, Self::Model];

    /// The name between the braces.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Title => "title",
            Self::Model => "model",
        }
    }

    /// Whether `value` can go into an argument in place of this placeholder.
    fn accepts(self, value: &str) -> bool {
        match self {
            Self::Id => is_session_id(value),
            Self::Title => is_title(value),
            Self::Model => is_model(value),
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
            Field::Model => self.model,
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

/// Whether `model` can go into an agent's command line. An agent reads an argument that starts
/// with `-` as an option.
fn is_model(model: &str) -> bool {
    model.starts_with(|c: char| c.is_ascii_alphanumeric()) && model.chars().all(is_model_char)
}

fn is_model_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '/' | '[' | ']')
}

/// Whether `c` can go into a title. The shell that runs `claude $(heelr session)` splits what
/// `heelr session` prints into words and expands a `*` or a `?` in it, so a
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
        let profile = titled(&["-n", "{effort}"]);

        let arguments = profile.fill(Field::Title, &[(Placeholder::Title, "fix")]);

        assert_eq!(
            arguments,
            Err(Unfilled::Unknown {
                text: "{effort}".to_string()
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
    fn runs_reads_a_model_or_an_agent_and_a_model() {
        let read = |value: &str| {
            let runs: Runs = value.parse().unwrap();
            (runs.agent, runs.model.unwrap())
        };
        let claude = |model: &str| ("claude-code".to_string(), model.to_string());

        assert_eq!(read("opus[1m]"), claude("opus[1m]"));
        assert_eq!(read("claude-code/opus"), claude("opus"));
        assert_eq!(read("claude-code/a:b/c_d.e"), claude("a:b/c_d.e"));
    }

    #[test]
    fn runs_refuses_an_agent_it_does_not_know_and_a_model_a_command_line_would_misread() {
        let refused = |value: &str| value.parse::<Runs>().unwrap_err();

        assert!(refused("pi/openai-codex/gpt").starts_with("it names the agent `pi`"));
        for value in [
            "",
            "-p",
            "claude-code/",
            "claude-code/--help",
            "a b",
            "$(a)",
            "a\nb",
        ] {
            assert!(refused(value).starts_with("it takes a model"), "{value:?}");
        }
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
