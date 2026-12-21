use std::assert_matches;
use std::fs;

use super::*;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{AGENT_LABEL, ROLE_LABEL, SESSION_LABEL, SPACE_LABEL};
use crate::playbook;
use crate::session::Session;

const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";

/// Each role's template command at `8a49da1`, the last commit where the template held the
/// agent's arguments.
const BEFORE_HEELR_START: [(&str, &str); 5] = [
    (
        "drover",
        r#"claude $(heelr session) --settings '{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)"]}}'"#,
    ),
    (
        "worker",
        r#"claude $(heelr session) --settings '{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)","Edit(~/.local/state/reavr/**)","Edit(~/.config/reavr/**)","Edit(~/Library/Application Support/reavr/**)","Edit(~/AppData/Local/reavr/**)","Edit(~/AppData/Roaming/reavr/**)"]}}'"#,
    ),
    (
        "reviewer",
        r#"claude $(heelr session) --settings '{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)","Edit(~/.local/state/reavr/**)","Edit(~/.config/reavr/**)","Edit(~/Library/Application Support/reavr/**)","Edit(~/AppData/Local/reavr/**)","Edit(~/AppData/Roaming/reavr/**)"]}}' --permission-mode dontAsk --tools "Bash,Read,Grep,Glob" --allowedTools "Read" "Grep" "Glob" "Bash(heelr review finding:*)" "Bash(heelr review done:*)" "Bash(heelr learn:*)" "Bash(git diff:*)" "Bash(git show:*)" "Bash(git log:*)" "Bash(git blame:*)" "Bash(git grep:*)" "Bash(git ls-tree:*)" "Bash(git ls-files:*)" "Bash(git cat-file:*)" "Bash(git rev-parse:*)""#,
    ),
    (
        "verifier",
        r#"claude $(heelr session) --settings '{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)"]}}' --permission-mode dontAsk --tools "Bash,Read,Grep,Glob" --allowedTools "Read" "Grep" "Glob" "Bash(heelr review vote:*)" "Bash(heelr learn:*)" "Bash(git diff:*)" "Bash(git show:*)" "Bash(git log:*)" "Bash(git blame:*)" "Bash(git grep:*)" "Bash(git ls-tree:*)" "Bash(git ls-files:*)" "Bash(git cat-file:*)" "Bash(git rev-parse:*)""#,
    ),
    (
        "reflector",
        r#"claude $(heelr session) --settings '{"permissions":{"deny":["Edit(~/.config/heelr/settings.json)","Edit(~/Library/Application Support/heelr/settings.json)","Edit(~/AppData/Roaming/heelr/settings.json)","Edit(~/.local/state/heelr/spaces/*/settings.json)","Edit(~/Library/Application Support/heelr/spaces/*/settings.json)","Edit(~/AppData/Local/heelr/spaces/*/settings.json)"]}}' --permission-mode dontAsk --tools "Bash,Read,Grep,Glob" --allowedTools "Read" "Grep" "Glob" "Bash(heelr reflect suggest:*)" "Bash(heelr reflect done:*)""#,
    ),
];

/// This process runs in terminal `t2` of space `sp1`, which carries `labels` as well.
fn in_terminal(labels: &[(&str, &str)]) -> FakeHc {
    let labels: Vec<(&str, &str)> = [(SPACE_LABEL, "sp1")]
        .into_iter()
        .chain(labels.iter().copied())
        .collect();
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        ..FakeHc::default()
    }
}

/// What `heelr start` runs in `hc`'s terminal, and the sessions it recorded.
fn started(hc: &FakeHc) -> (anyhow::Result<Agent>, Vec<Session>) {
    let root = tempfile::tempdir().unwrap();
    let agent = agent(
        hc,
        root.path(),
        Path::new("/work"),
        || SESSION.to_string(),
        7,
        |_, _| None,
    );
    let space = Space::new(root.path(), "sp1").unwrap();
    let sessions = space.sessions().read::<Session>().unwrap().records;
    (agent, sessions)
}

/// The words a shell makes of `line`, which quotes a word with `'` or `"` and holds no
/// escape. A quote that doesn't close panics.
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = line.trim_start();
    while let Some(first) = rest.chars().next() {
        let (word, after) = match first {
            '\'' | '"' => rest[1..].split_once(first).unwrap(),
            _ => rest.split_once(' ').unwrap_or((rest, "")),
        };
        words.push(word.to_string());
        rest = after.trim_start();
    }
    words
}

#[test]
fn agent_gives_each_role_the_arguments_its_template_held_before() {
    for (role, command) in BEFORE_HEELR_START {
        let hc = in_terminal(&[(ROLE_LABEL, role), (AGENT_LABEL, "claude-code")]);
        let title = match role {
            "drover" => " -n space\u{a0}drover",
            "reflector" => " -n space\u{a0}reflector",
            _ => "",
        };
        let session = format!("--session-id {SESSION}{title}");

        let (agent, _) = started(&hc);

        let agent = agent.unwrap();
        let mut given = vec![agent.program.to_string()];
        given.extend(agent.arguments);
        assert_eq!(
            given,
            words(&command.replace("$(heelr session)", &session)),
            "{role}"
        );
    }
}

#[test]
fn agent_resumes_the_session_its_terminal_is_labelled_with() {
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (SESSION_LABEL, SESSION)]);

    let (agent, _) = started(&hc);

    assert_eq!(
        agent.unwrap().arguments[..3],
        ["--resume", SESSION, "--settings"]
    );
}

#[test]
fn agent_records_the_session_it_gives() {
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (AGENT_LABEL, "claude-code")]);

    let (_, sessions) = started(&hc);

    let recorded: Vec<(&str, Option<&str>)> = sessions
        .iter()
        .map(|session| (session.session.as_str(), session.agent.as_deref()))
        .collect();
    assert_eq!(recorded, [(SESSION, Some("claude-code"))]);
}

#[test]
fn agent_is_claude_code_in_a_terminal_an_older_heelr_started_with_no_label() {
    let hc = in_terminal(&[(ROLE_LABEL, "worker")]);

    let (agent, sessions) = started(&hc);

    assert_eq!(agent.unwrap().program, "claude");
    assert_eq!(sessions[0].agent.as_deref(), Some("claude-code"));
}

#[test]
fn agent_refuses_a_name_no_profile_has_and_records_nothing() {
    let hc = in_terminal(&[(ROLE_LABEL, "worker"), (AGENT_LABEL, "contoso")]);

    let (agent, sessions) = started(&hc);

    assert_matches!(error_of(&agent), Some(Error::UnknownAgent { name }) if name == "contoso");
    assert_eq!(
        format!("{:#}", agent.unwrap_err()),
        "this terminal's `heelr.agent` label names an agent this `heelr` has no profile for: it has `claude-code`: no profile for the agent `contoso`"
    );
    assert_eq!(sessions, []);
}

#[test]
fn agent_refuses_a_role_that_has_no_limits_and_records_nothing() {
    for role in ["watch", "scribe"] {
        let hc = in_terminal(&[(ROLE_LABEL, role)]);

        let (agent, sessions) = started(&hc);

        assert_matches!(error_of(&agent), Some(Error::WrongRole { .. }), "{role}");
        assert_eq!(sessions, [], "{role}");
    }
}

#[test]
fn not_started_names_the_program_and_the_reason() {
    let error = not_started("claude", std::io::Error::other("no such file"));

    let shown = format!("{error:?}");

    assert!(shown.contains("install `claude` in a folder"), "{shown}");
    assert!(shown.contains("couldn't start `claude`"), "{shown}");
    assert!(shown.contains("no such file"), "{shown}");
}

/// The text of the template `name` that the repository ships.
fn shipped(name: &str) -> String {
    let file = playbook::fixture::checkout()
        .join("templates")
        .join(format!("{name}.md"));
    fs::read_to_string(file).unwrap()
}

#[test]
fn each_template_of_a_real_agent_runs_heelr_start_and_names_no_agent() {
    for (role, _) in BEFORE_HEELR_START {
        let template = shipped(&format!("heelr-{role}"));

        assert_eq!(
            playbook::front(&template, "command:"),
            "heelr start",
            "{role}"
        );
        for word in ["Claude", "Read tool", "Artifact tool", "Grep", "Glob"] {
            assert!(!template.contains(word), "{role}: {word}");
        }
    }
}

#[test]
fn each_template_whose_agent_reads_a_repository_names_the_instruction_files() {
    for role in ["drover", "worker", "reviewer", "verifier"] {
        let template = shipped(&format!("heelr-{role}"));

        assert!(template.contains("`AGENTS.md`"), "{role}");
        assert!(template.contains("`CLAUDE.md`"), "{role}");
    }
}
