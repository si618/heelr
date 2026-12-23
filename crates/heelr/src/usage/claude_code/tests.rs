use std::assert_matches;

use super::*;
use crate::error::error_of;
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
        unrecorded: Tokens::default(),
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
            long_prompts: 0,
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
            long_prompts: 0,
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

    assert_matches!(error_of(&result), Some(Error::Usage { path, .. }) if path == &session.join("subagents"));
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
    assert_matches!(error_of(&result), Some(Error::Usage { path, .. }) if path == &project.join(format!("{SESSION}.jsonl")));
}

#[test]
fn read_finds_the_record_of_a_folder_whose_name_is_too_long() {
    let long = Path::new("/home/me").join("a".repeat(300));
    let config = config_with("-home-me-aaaa-1a2b3c", NO_TURNS, &[]);

    let usage = read(config.path(), &long, SESSION).unwrap();

    assert_eq!(usage.map(|usage| usage.models.len()), Some(1));
}

/// The session's record with a `cost-state` line whose counts equal its lines' and its
/// subagents'.
const COST_STATE_MATCHES: &str = include_str!("fixtures/cost-state-matches.jsonl");
/// The same with a `cost-state` line that counts 1,642 more input tokens on Claude Opus 5.5,
/// and 2,988 more input and 28 more output on Claude Haiku 5.5, as the session's title and
/// other requests with no line of their own do.
const COST_STATE_MORE: &str = include_str!("fixtures/cost-state-more.jsonl");
/// `COST_STATE_MORE`, then the session resumed by a second process, whose first
/// `cost-state` line counts nothing and whose last counts 500 more input tokens on Claude
/// Opus 5.5 than its one request, and 1,943 input and 134 output on Claude Haiku 5.5. A
/// request after that line is one the process hasn't written a count for yet.
const RESUMED: &str = include_str!("fixtures/resumed.jsonl");

fn with_unrecorded(requests: u64, tokens: Tokens, unrecorded: Tokens) -> ModelUsage {
    ModelUsage {
        unrecorded,
        ..used(requests, tokens)
    }
}

#[test]
fn read_takes_the_lines_alone_without_cost_state() {
    let config = config(RECORD, &SUBAGENTS);

    let usage = read_session(&config);

    let unrecorded: Vec<&Tokens> = usage
        .models
        .values()
        .map(|model| &model.unrecorded)
        .collect();
    assert_eq!(unrecorded, vec![&Tokens::default(); 3]);
}

#[test]
fn read_adds_nothing_when_cost_state_counts_what_the_lines_do() {
    let config = config(COST_STATE_MATCHES, &SUBAGENTS);

    let usage = read_session(&config);

    assert_eq!(
        usage.models,
        BTreeMap::from([
            (
                FABLE.to_string(),
                used(1, tokens(2, 242, 19_612, &[("1h", 27_873)]))
            ),
            (
                HAIKU.to_string(),
                used(2, tokens(4, 682, 0, &[("5m", 36_084)]))
            ),
            (
                OPUS.to_string(),
                used(2, tokens(4, 426, 64_114, &[("1h", 25_643)]))
            ),
        ])
    );
}

#[test]
fn read_adds_what_cost_state_counts_beyond_the_lines_as_unrecorded() {
    let config = config(COST_STATE_MORE, &SUBAGENTS);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(OPUS),
        Some(&with_unrecorded(
            2,
            tokens(1_646, 426, 64_114, &[("1h", 25_643)]),
            tokens(1_642, 0, 0, &[]),
        ))
    );
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&with_unrecorded(
            2,
            tokens(2_992, 710, 0, &[("5m", 36_084)]),
            tokens(2_988, 28, 0, &[]),
        ))
    );
    assert_eq!(
        usage.models.get(FABLE),
        Some(&used(1, tokens(2, 242, 19_612, &[("1h", 27_873)])))
    );
}

#[test]
fn read_gives_a_model_with_no_lines_what_cost_state_counts() {
    let config = config(COST_STATE_MORE, &[]);

    let usage = read_session(&config);

    let counted = tokens(2_992, 710, 0, &[("5m", 36_084)]);
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&with_unrecorded(0, counted.clone(), counted))
    );
}

#[test]
fn read_adds_what_each_process_counts_beyond_its_own_lines() {
    let config = config(RESUMED, &SUBAGENTS);

    let usage = read_session(&config);

    // Fails if the last `cost-state` line is the total: the first process's requests,
    // and the request after the line, would be lost.
    assert_eq!(
        usage.models.get(OPUS),
        Some(&with_unrecorded(
            4,
            tokens(2_150, 792, 153_118, &[("1h", 27_149)]),
            tokens(2_142, 0, 0, &[]),
        ))
    );
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&with_unrecorded(
            2,
            tokens(4_935, 844, 0, &[("5m", 36_084)]),
            tokens(4_931, 162, 0, &[]),
        ))
    );
    assert_eq!(
        usage.models.get(FABLE).map(|model| &model.unrecorded),
        Some(&Tokens::default())
    );
}

#[test]
fn read_skips_a_cost_state_line_without_its_start() {
    let record = COST_STATE_MORE.replace(r#""startTime":"#, r#""started":"#);
    let config = config(&record, &SUBAGENTS);

    let usage = read_session(&config);

    assert_ne!(record, COST_STATE_MORE, "the fixture's start moved");
    assert_eq!(usage.skipped, 1);
    assert_eq!(
        usage.models.get(OPUS).map(|model| &model.unrecorded),
        Some(&Tokens::default())
    );
}

#[test]
fn read_counts_a_cache_write_once_when_cost_state_names_a_kind_the_record_leaves_out() {
    let record = NO_TURNS.replace(
        r#""cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":4774},"#,
        "",
    );
    let started = parse_utc("2026-12-09T23:42:00.000Z").unwrap();
    let cost_state = format!(
        r#"{{"type":"cost-state","sessionId":"{SESSION}","totalDuration":10000,"startTime":{started},"modelUsage":{{"{HAIKU}":{{"inputTokens":2,"outputTokens":214,"cacheReadInputTokens":0,"cacheCreationInputTokens":4774,"cacheCreationEphemeral5mInputTokens":4774,"cacheCreationEphemeral1hInputTokens":0}}}}}}"#
    );
    let config = config(&format!("{record}{cost_state}\n"), &[]);

    let usage = read_session(&config);

    assert_ne!(record, NO_TURNS, "the fixture's cache writes moved");
    // Fails if the 5m write cost-state names is taken as a write beside the unnamed one.
    assert_eq!(
        usage.models.get(HAIKU),
        Some(&used(1, tokens(2, 214, 0, &[(UNNAMED, 4_774)])))
    );
}

/// `NO_TURNS`, its one request on `model` with a prompt of `prompt` tokens: 2 of input,
/// 4,774 of cache write, and the rest of cache read.
fn one_prompt(model: &str, prompt: u64) -> String {
    let record = NO_TURNS.replace(HAIKU, model).replace(
        r#""cache_read_input_tokens":0,"#,
        &format!(
            r#""cache_read_input_tokens":{},"#,
            prompt.checked_sub(4_776).unwrap()
        ),
    );
    assert_ne!(record, NO_TURNS, "the fixture's request moved");
    record
}

#[test]
fn read_marks_a_haiku_prompt_over_100000_tokens_as_not_priced() {
    let config = config(&one_prompt(HAIKU, 100_001), &[]);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(HAIKU).map(|model| &model.not_priced),
        Some(&NotPriced {
            requests: 1,
            tokens: tokens(2, 214, 95_225, &[("5m", 4_774)]),
            fast: 0,
            us_only: 0,
            web_searches: 0,
            long_prompts: 1,
        })
    );
}

#[test]
fn read_prices_a_haiku_prompt_of_100000_tokens() {
    let config = config(&one_prompt(HAIKU, 100_000), &[]);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(HAIKU).map(|model| &model.not_priced),
        Some(&NotPriced::default())
    );
}

#[test]
fn read_prices_a_long_prompt_on_another_model() {
    let config = config(&one_prompt(OPUS, 150_000), &[]);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(OPUS).map(|model| &model.not_priced),
        Some(&NotPriced::default())
    );
}

#[cfg(unix)]
#[test]
fn read_reports_a_subagents_file_it_cant_look_at() {
    use std::os::unix::fs::PermissionsExt;
    let config = config(RECORD, &SUBAGENTS[..1]);
    let subagents = config
        .path()
        .join("projects")
        .join(project_folder(&folder()))
        .join(SESSION)
        .join("subagents");
    fs::set_permissions(&subagents, fs::Permissions::from_mode(0o400)).unwrap();
    let file = subagents.join(SUBAGENTS[0].0);
    let searchable = file.metadata().is_ok();

    let result = read(config.path(), &folder(), SESSION);

    fs::set_permissions(&subagents, fs::Permissions::from_mode(0o700)).unwrap();
    // A user who can search any folder, such as root, reads the file.
    if searchable {
        return;
    }
    assert_matches!(error_of(&result), Some(Error::Usage { path, .. }) if path == &file);
}

#[test]
fn read_takes_the_longest_running_cost_state_line_of_a_process_wherever_it_is() {
    let last = COST_STATE_MORE.lines().last().unwrap();
    let earlier = last
        .replace(r#""totalDuration":"#, r#""totalDuration":1,"was":"#)
        .replace(r#""inputTokens":1646"#, r#""inputTokens":4"#);
    let record = format!("{COST_STATE_MORE}{earlier}\n");
    let config = config(&record, &SUBAGENTS);

    let usage = read_session(&config);

    assert_ne!(earlier, last, "the fixture's cost-state line moved");
    // Fails if the line read last wins: its 1 ms holds no request, so every token it counts
    // on Claude Opus 5.5 would be unrecorded.
    assert_eq!(
        usage.models.get(OPUS).map(|model| &model.unrecorded),
        Some(&tokens(1_642, 0, 0, &[]))
    );
}

/// A reply on Claude Haiku 5.5 whose `message.usage` is `usage`.
fn reply_that_used(id: &str, usage: &str) -> String {
    format!(r#"{{"type":"assistant","message":{{"id":"{id}","model":"{HAIKU}","usage":{usage}}}}}"#)
}

#[test]
fn read_holds_cache_writes_of_one_request_too_large_to_add_at_the_most_a_count_can_be() {
    let max = u64::MAX;
    let usage = format!(
        r#"{{"cache_creation_input_tokens":{max},"cache_creation":{{"ephemeral_5m_input_tokens":{max},"5m":{max},"ephemeral_1h_input_tokens":{max}}}}}"#
    );
    let config = config(&reply_that_used("a", &usage), &[]);

    let usage = read_session(&config);

    assert_eq!(
        usage.models.get(HAIKU).map(|model| &model.tokens),
        Some(&tokens(0, 0, 0, &[("1h", max), ("5m", max)]))
    );
}

#[test]
fn read_holds_times_searches_and_prompts_too_large_to_add_at_the_most_a_count_can_be() {
    let max = u64::MAX;
    let usage = format!(
        r#"{{"input_tokens":{max},"cache_read_input_tokens":1,"server_tool_use":{{"web_search_requests":{max}}}}}"#
    );
    let turn = format!(r#"{{"type":"system","subtype":"turn_duration","durationMs":{max}}}"#);
    let replies = [
        reply_that_used("a", &usage),
        reply_that_used("b", &usage),
        turn.clone(),
        turn,
    ];
    let config = config(&replies.join("\n"), &[]);

    let usage = read_session(&config);

    let not_priced = &usage.models[HAIKU].not_priced;
    assert_eq!(usage.working, Some(max));
    assert_eq!(not_priced.web_searches, max);
    assert_eq!(not_priced.long_prompts, 2);
}
