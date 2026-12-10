use super::*;
use crate::usage::{ModelUsage, NotPriced};

/// The session the fixtures record. They're trimmed copies of a real Claude Code 2.1.341
/// record, with no text of the conversation, and their ids replaced.
const SESSION: &str = "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60";
/// Three turns: Claude Opus 5.5 answers in two messages, the first over two lines, then
/// Claude Fable 5.2 in one message over two lines. Two turns end with `turn_duration`.
const RECORD: &str = include_str!("fixtures/session.jsonl");
/// Two subagents on Claude Haiku 5.5, the second's one message over two lines.
const SUBAGENTS: [(&str, &str); 3] = [
    (
        "agent-a0f1e2d3c4b5a6978.jsonl",
        include_str!("fixtures/subagents/agent-a0f1e2d3c4b5a6978.jsonl"),
    ),
    (
        "agent-a8796a5b4c3d2e1f0.jsonl",
        include_str!("fixtures/subagents/agent-a8796a5b4c3d2e1f0.jsonl"),
    ),
    (
        "agent-a8796a5b4c3d2e1f0.meta.json",
        include_str!("fixtures/subagents/agent-a8796a5b4c3d2e1f0.meta.json"),
    ),
];
/// A session with one message and no `turn_duration`, as `claude -p` writes.
const NO_TURNS: &str = include_str!("fixtures/no-turns.jsonl");
/// A session whose last line was cut short as it was written.
const CUT_SHORT: &str = include_str!("fixtures/cut-short.jsonl");

const OPUS: &str = "claude-opus-5-5";
const FABLE: &str = "claude-fable-5-2";
const HAIKU: &str = "claude-haiku-5-5";

fn folder() -> PathBuf {
    Path::new("/home/me/work/repo").to_path_buf()
}

/// A config folder that holds `record` as the session's record, under `project`, and
/// `subagents` beside it.
fn config_with(project: &str, record: &str, subagents: &[(&str, &str)]) -> tempfile::TempDir {
    let config = tempfile::tempdir().unwrap();
    let projects = config.path().join("projects").join(project);
    fs::create_dir_all(&projects).unwrap();
    fs::write(projects.join(format!("{SESSION}.jsonl")), record).unwrap();
    if !subagents.is_empty() {
        let folder = projects.join(SESSION).join("subagents");
        fs::create_dir_all(&folder).unwrap();
        for (name, text) in subagents {
            fs::write(folder.join(name), text).unwrap();
        }
    }
    config
}

fn config(record: &str, subagents: &[(&str, &str)]) -> tempfile::TempDir {
    config_with(&project_folder(&folder()), record, subagents)
}

fn read_session(config: &tempfile::TempDir) -> Usage {
    read(config.path(), &folder(), SESSION).unwrap().unwrap()
}

fn tokens(input: u64, output: u64, cache_read: u64, cache_write: &[(&str, u64)]) -> Tokens {
    Tokens {
        input,
        output,
        cache_read,
        cache_write: cache_write
            .iter()
            .map(|&(kind, tokens)| (kind.to_string(), tokens))
            .collect(),
    }
}

fn used(requests: u64, tokens: Tokens) -> ModelUsage {
    ModelUsage {
        requests,
        tokens,
        not_priced: NotPriced::default(),
    }
}

fn var_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let pairs: Vec<(String, OsString)> = pairs
        .iter()
        .map(|&(name, value)| (name.to_string(), OsString::from(value)))
        .collect();
    move |name| {
        pairs
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn project_folder_writes_each_character_but_a_letter_or_digit_as_a_dash() {
    let names = [
        project_folder(Path::new("/home/me/.local/state/heelr/demo_1")),
        project_folder(Path::new(r"C:\Users\me\Code")),
        project_folder(Path::new("/home/me/café")),
    ];

    assert_eq!(
        names,
        [
            "-home-me--local-state-heelr-demo-1",
            "C--Users-me-Code",
            "-home-me-caf-",
        ]
    );
}

#[test]
fn project_folder_writes_a_dash_for_each_utf16_unit() {
    let name = project_folder(Path::new("/a/\u{1F404}"));

    assert_eq!(name, "-a---");
}

#[test]
fn config_folder_is_the_one_claude_config_dir_names() {
    let var = var_of(&[("CLAUDE_CONFIG_DIR", "/elsewhere"), ("HOME", "/home/me")]);

    let folder = config_folder(Platform::Linux, var);

    assert_eq!(folder, Some(PathBuf::from("/elsewhere")));
}

#[test]
fn config_folder_is_dot_claude_in_the_home_folder_by_default() {
    let unix = config_folder(
        Platform::MacOs,
        var_of(&[("CLAUDE_CONFIG_DIR", ""), ("HOME", "/home/me")]),
    );
    let windows = config_folder(
        Platform::Windows,
        var_of(&[("HOME", "/home/me"), ("USERPROFILE", r"C:\Users\me")]),
    );
    let none = config_folder(Platform::Linux, var_of(&[("USERPROFILE", r"C:\Users\me")]));

    assert_eq!(unix, Some(Path::new("/home/me").join(".claude")));
    assert_eq!(windows, Some(Path::new(r"C:\Users\me").join(".claude")));
    assert_eq!(none, None);
}

#[test]
fn read_counts_a_message_over_several_lines_once() {
    let config = config(RECORD, &[]);

    let usage = read_session(&config);

    // Fails if each line counts: the first message's two lines would give 4 input tokens.
    assert_eq!(
        usage.models.get(OPUS),
        Some(&used(2, tokens(4, 426, 64_114, &[("1h", 25_643)])))
    );
    assert_eq!(
        usage.models.get(FABLE),
        Some(&used(1, tokens(2, 242, 19_612, &[("1h", 27_873)])))
    );
    assert_eq!(usage.models.len(), 2);
    assert_eq!(usage.skipped, 0);
}

#[test]
fn read_adds_a_subagents_tokens_under_its_own_model() {
    let config = config(RECORD, &SUBAGENTS);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(HAIKU),
        Some(&used(2, tokens(4, 682, 0, &[("5m", 36_084)])))
    );
    assert_eq!(
        usage.models.get(OPUS),
        Some(&used(2, tokens(4, 426, 64_114, &[("1h", 25_643)])))
    );
    assert_eq!(usage.models.len(), 3);
}

#[test]
fn read_times_the_sessions_own_record_alone() {
    let config = config(RECORD, &SUBAGENTS);

    let usage = read_session(&config);

    // The first line with a time is an attachment, 2 ms before the first user line, and
    // the subagents' lines, from 23:53:44 on, add no time.
    assert_eq!(
        usage.span,
        Some(Span {
            started: parse_utc("2026-12-09T23:42:58.388Z").unwrap(),
            ended: parse_utc("2026-12-09T23:53:15.467Z").unwrap(),
        })
    );
    assert_eq!(usage.span.map(Span::elapsed), Some(617_079));
    assert_eq!(usage.working, Some(28_521 + 28_051));
}

#[test]
fn read_counts_the_time_of_turns_alone() {
    let record = RECORD.replace(
        r#""subtype":"away_summary","durationMs":null"#,
        r#""subtype":"away_summary","durationMs":1000"#,
    );
    let config = config(&record, &[]);

    let usage = read_session(&config);

    assert_ne!(record, RECORD, "the fixture's away summary moved");
    assert_eq!(usage.working, Some(28_521 + 28_051));
}

#[test]
fn read_gives_no_working_time_to_a_session_without_turns() {
    let config = config(NO_TURNS, &[]);

    let usage = read_session(&config);

    assert_eq!(usage.working, None);
    assert_eq!(usage.span.map(Span::elapsed), Some(2_108));
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&used(1, tokens(2, 214, 0, &[("5m", 4_774)])))
    );
}

#[test]
fn read_skips_a_line_cut_short_and_counts_the_rest() {
    let config = config(CUT_SHORT, &[]);

    let usage = read_session(&config);

    assert_eq!(usage.skipped, 1);
    assert_eq!(
        usage.models.get(OPUS),
        Some(&used(1, tokens(2, 183, 44_502, &[("1h", 753)])))
    );
    assert_eq!(usage.span.map(Span::elapsed), Some(2_038));
}

#[test]
fn read_skips_a_line_whose_time_is_not_a_time() {
    let record = NO_TURNS.replace("2026-12-09T23:42:03.112Z", "yesterday");
    let config = config(&record, &[]);

    let usage = read_session(&config);

    assert_eq!(usage.skipped, 1);
    assert_eq!(usage.models.get(HAIKU), None);
    assert_eq!(usage.span.map(Span::elapsed), Some(0));
}

#[test]
fn read_counts_a_skipped_line_in_a_subagents_file() {
    let subagents = [(
        "agent-a0f1e2d3c4b5a6978.jsonl",
        "{\"type\":\"assistant\",\n",
    )];
    let config = config(RECORD, &subagents);

    let usage = read_session(&config);

    assert_eq!(usage.skipped, 1);
}

#[test]
fn read_leaves_out_a_reply_claude_code_wrote_itself() {
    let record = NO_TURNS.replace(HAIKU, SYNTHETIC);
    let config = config(&record, &[]);

    let usage = read_session(&config);

    assert_eq!(usage.models, BTreeMap::new());
    assert_eq!(usage.skipped, 0);
}

#[test]
fn read_puts_a_cache_write_of_no_named_kind_under_unnamed() {
    let record = NO_TURNS.replace(
        r#""cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":4774},"#,
        "",
    );
    let config = config(&record, &[]);

    let usage = read_session(&config);

    assert_ne!(record, NO_TURNS, "the fixture's cache writes moved");
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&used(1, tokens(2, 214, 0, &[(UNNAMED, 4_774)])))
    );
}

#[test]
fn read_marks_fast_us_only_and_web_search_requests_as_not_priced() {
    // The record names `speed`, `inference_geo`, and `web_search_requests` on every
    // request. No record here has a value but `standard`, `global`, and 0, so `fast` and
    // `us` are the values the Claude API documents.
    let mut lines: Vec<String> = RECORD.lines().map(str::to_string).collect();
    let change = |line: &mut String, from: &str, to: &str| {
        assert!(line.contains(from), "{from} isn't in {line}");
        *line = line.replace(from, to);
    };
    change(&mut lines[3], r#""speed":"standard""#, r#""speed":"fast""#);
    change(&mut lines[4], r#""speed":"standard""#, r#""speed":"fast""#);
    change(
        &mut lines[6],
        r#""inference_geo":"global""#,
        r#""inference_geo":"us""#,
    );
    change(
        &mut lines[9],
        r#""web_search_requests":0"#,
        r#""web_search_requests":2"#,
    );
    change(
        &mut lines[10],
        r#""web_search_requests":0"#,
        r#""web_search_requests":2"#,
    );
    let config = config(&(lines.join("\n") + "\n"), &[]);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(OPUS).map(|model| &model.not_priced),
        Some(&NotPriced {
            requests: 2,
            tokens: tokens(4, 426, 64_114, &[("1h", 25_643)]),
            fast: 1,
            us_only: 1,
            web_searches: 0,
        })
    );
    assert_eq!(
        usage.models.get(FABLE).map(|model| &model.not_priced),
        Some(&NotPriced {
            requests: 1,
            tokens: tokens(2, 242, 19_612, &[("1h", 27_873)]),
            fast: 0,
            us_only: 0,
            web_searches: 2,
        })
    );
    assert_eq!(
        usage.models.get(OPUS).map(|model| &model.tokens),
        Some(&tokens(4, 426, 64_114, &[("1h", 25_643)]))
    );
}

#[test]
fn read_returns_none_without_a_record() {
    let config = tempfile::tempdir().unwrap();

    let usage = read(config.path(), &folder(), SESSION).unwrap();

    assert_eq!(usage, None);
}

#[test]
fn read_finds_a_record_under_a_folder_of_another_name() {
    let config = config_with("-home-me-work-repo-123abc", NO_TURNS, &[]);

    let usage = read(config.path(), &folder(), SESSION).unwrap();

    assert_eq!(usage.map(|usage| usage.models.len()), Some(1));
}

#[test]
fn read_reports_a_subagents_folder_it_cant_read() {
    let config = config(RECORD, &[]);
    let session = config
        .path()
        .join("projects")
        .join(project_folder(&folder()))
        .join(SESSION);
    fs::create_dir_all(&session).unwrap();
    fs::write(session.join("subagents"), "not a folder").unwrap();

    let result = read(config.path(), &folder(), SESSION);

    assert!(
        matches!(&result, Err(Error::Usage { path, .. }) if path == &session.join("subagents")),
        "{result:?}"
    );
}

#[test]
fn read_finds_a_record_when_projects_holds_a_file() {
    let config = config_with("-home-me-work-repo-123abc", NO_TURNS, &[]);
    fs::write(config.path().join("projects").join("stray"), "").unwrap();

    let usage = read(config.path(), &folder(), SESSION).unwrap();

    assert_eq!(usage.map(|usage| usage.models.len()), Some(1));
}

#[cfg(unix)]
#[test]
fn read_reports_a_project_folder_it_cant_search() {
    use std::os::unix::fs::PermissionsExt;
    let config = config(NO_TURNS, &[]);
    let project = config
        .path()
        .join("projects")
        .join(project_folder(&folder()));
    fs::set_permissions(&project, fs::Permissions::from_mode(0o600)).unwrap();
    let searchable = project.join(format!("{SESSION}.jsonl")).metadata().is_ok();

    let result = read(config.path(), &folder(), SESSION);

    fs::set_permissions(&project, fs::Permissions::from_mode(0o700)).unwrap();
    // A user who can search any folder, such as root, finds the record.
    if searchable {
        return;
    }
    assert!(
        matches!(&result, Err(Error::Usage { path, .. }) if path == &project.join(format!("{SESSION}.jsonl"))),
        "{result:?}"
    );
}

#[test]
fn read_finds_the_record_of_a_folder_whose_name_is_too_long() {
    let long = Path::new("/home/me").join("a".repeat(300));
    let config = config_with("-home-me-aaaa-1a2b3c", NO_TURNS, &[]);

    let usage = read(config.path(), &long, SESSION).unwrap();

    assert_eq!(usage.map(|usage| usage.models.len()), Some(1));
}
