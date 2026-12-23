//! Claude Code's reader. Claude Code records a session in
//! `projects/<folder>/<session>.jsonl` in its config folder, with a line for each event, and
//! a subagent's lines in `<session>/subagents/agent-<id>.jsonl` beside it.

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{Span, Tokens, UNNAMED, Usage, parse_utc};
use crate::error::Error;
use crate::state::Platform;

/// The model Claude Code names on a reply it wrote itself, such as an error, which no
/// request made.
const SYNTHETIC: &str = "<synthetic>";

/// The model whose list price is higher for a prompt over [`LONG_PROMPT`] tokens. Every
/// record on the machine the reader was built on names a model by its bare id, with no
/// date, so the id is matched whole.
const LONG_PROMPT_MODEL: &str = "claude-haiku-5-5";

/// The most tokens a prompt to [`LONG_PROMPT_MODEL`] has at its usual price. A prompt is
/// the request's input, cache read, and cache write tokens together.
const LONG_PROMPT: u64 = 100_000;

/// Claude Code's config folder: the one `CLAUDE_CONFIG_DIR` names, else `.claude` in the
/// home folder. `var` reads an environment variable. A variable set to nothing counts as
/// unset.
pub fn config_folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let home = match platform {
        Platform::Linux | Platform::MacOs => "HOME",
        Platform::Windows => "USERPROFILE",
    };
    folder("CLAUDE_CONFIG_DIR").or_else(|| folder(home).map(|home| home.join(".claude")))
}

/// Claude Code's config folder for this process.
pub fn config_folder_from_env() -> Option<PathBuf> {
    config_folder(Platform::current(), |name| env::var_os(name))
}

/// The name of the folder under `projects/` that holds the records of sessions started
/// in `folder`. Claude Code writes each character of the path that isn't an ASCII letter
/// or digit as `-`, once for each UTF-16 unit it takes, so `/home/me/.config` is
/// `-home-me--config` and `C:\Users\me` is `C--Users-me`.
pub fn project_folder(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .chars()
        .flat_map(|character| {
            let kept = character.is_ascii_alphanumeric();
            let count = if kept { 1 } else { character.len_utf16() };
            std::iter::repeat_n(if kept { character } else { '-' }, count)
        })
        .collect()
}

/// The usage of `session`, which started in `folder`, from the record in Claude Code's
/// config folder `config`. `None` when there's no record of it, because the session never
/// started or Claude Code has removed it.
///
/// The record is looked for in the folder [`project_folder`] names first. A session id is
/// unique, so when it isn't there, every folder under `projects/` is tried: Claude Code
/// shortens a long folder's name in a way the records here don't show.
///
/// # Errors
///
/// Returns [`Error::Usage`] when the record, a subagent's record, or a folder that could hold one
/// is there and can't be read.
pub fn read(config: &Path, folder: &Path, session: &str) -> anyhow::Result<Option<Usage>> {
    let file_name = format!("{session}.jsonl");
    let projects = config.join("projects");
    let expected = projects.join(project_folder(folder)).join(&file_name);
    let Some(record) = find(&projects, &expected, &file_name)? else {
        return Ok(None);
    };
    let mut reader = Reader::default();
    let own = reader.file(&record, true)?;
    if !own {
        return Ok(None);
    }
    let subagents = record.with_extension("").join("subagents");
    for file in subagent_files(&subagents)? {
        reader.file(&file, false)?;
    }
    Ok(Some(reader.finish()))
}

/// The record at `expected`, else the first folder under `projects` that holds `file_name`.
/// A folder that's there and can't be searched is an error, because the record could be in
/// it.
fn find(projects: &Path, expected: &Path, file_name: &str) -> anyhow::Result<Option<PathBuf>> {
    if is_record(expected)? {
        return Ok(Some(expected.to_path_buf()));
    }
    let entries = match fs::read_dir(projects) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(unreadable(projects, source).into()),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|source| unreadable(projects, source))?
            .path()
            .join(file_name);
        if is_record(&path)? {
            found.push(path);
        }
    }
    found.sort();
    Ok(found.into_iter().next())
}

/// Whether `path` is a file. `false` when nothing is there, when what's above it isn't a
/// folder, or when a name in it is too long to be there, as a long folder's name is
/// before Claude Code shortens it. Any other failure to look, such as a folder that can't
/// be searched, is an error.
fn is_record(path: &Path) -> anyhow::Result<bool> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(source)
            if matches!(
                source.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::InvalidFilename
            ) =>
        {
            Ok(false)
        }
        Err(source) => Err(unreadable(path, source).into()),
    }
}

/// The `.jsonl` files in a session's `subagents` folder, in name order. None when it has
/// no such folder.
fn subagent_files(folder: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(unreadable(folder, source).into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|source| unreadable(folder, source))?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "jsonl")
            && is_record(&path)?
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn unreadable(path: &Path, source: io::Error) -> Error {
    Error::Usage {
        path: path.to_path_buf(),
        source,
    }
}

/// The totals so far, the replies already counted, and what each Claude Code process
/// that wrote to the session counted.
#[derive(Default)]
struct Reader {
    usage: Usage,
    counted: HashSet<String>,
    /// Each request counted: its model, its time, and its tokens.
    requests: Vec<(String, Option<u64>, Tokens)>,
    /// The `cost-state` line of each process that it wrote last, by the time the process
    /// started.
    processes: BTreeMap<u64, Counted>,
}

/// What one Claude Code process had counted for the session when it wrote a `cost-state`
/// line. It counts from when it started, so a session that's resumed starts again at 0.
struct Counted {
    /// When the process wrote the line, in milliseconds since the Unix epoch.
    at: u64,
    models: BTreeMap<String, Tokens>,
}

impl Reader {
    /// Adds the tokens of the record at `path`, and its times when it's the session's
    /// `own` record and not a subagent's. `false` when the file has gone since it was found.
    fn file(&mut self, path: &Path, own: bool) -> anyhow::Result<bool> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(source) => return Err(unreadable(path, source).into()),
        };
        let mut lines = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = lines
                .read_until(b'\n', &mut line)
                .map_err(|source| unreadable(path, source))?;
            if read == 0 {
                return Ok(true);
            }
            if line.trim_ascii().is_empty() {
                continue;
            }
            match serde_json::from_slice::<Line>(&line) {
                Ok(parsed) => {
                    if !self.line(parsed, own) {
                        self.usage.skipped = self.usage.skipped.saturating_add(1);
                    }
                }
                Err(_) => self.usage.skipped = self.usage.skipped.saturating_add(1),
            }
        }
    }

    /// The totals, with the tokens each process counted beyond the requests the record has
    /// for its time added under `unrecorded`. A process counts requests that have no
    /// `assistant` line, and the record says nothing of them but their tokens.
    ///
    /// A request is in a process's time by its `timestamp`, which every `assistant` line
    /// of Claude Code 2.1.341 has. A request without one is in no process's time, so a
    /// process that counted it counts it again under `unrecorded`. The record names no
    /// process on a request, so two processes that ran at once both take each other's
    /// requests as recorded, and their `unrecorded` is too small.
    fn finish(mut self) -> Usage {
        for (started, counted) in &self.processes {
            for (model, tokens) in &counted.models {
                let mut recorded = Tokens::default();
                for (_, _, request) in self.requests.iter().filter(|(of, at, _)| {
                    of == model && at.is_some_and(|at| (*started..=counted.at).contains(&at))
                }) {
                    recorded.add(request);
                }
                let unrecorded = tokens.beyond(&recorded);
                if unrecorded.is_empty() {
                    continue;
                }
                let usage = self.usage.models.entry(model.clone()).or_default();
                usage.tokens.add(&unrecorded);
                usage.unrecorded.add(&unrecorded);
            }
        }
        self.usage
    }

    /// Adds one line. `false` when its time isn't a time, or when it's a `cost-state`
    /// line without its start, its duration, or its counts.
    fn line(&mut self, line: Line, own: bool) -> bool {
        let at = match line.timestamp.as_deref().map(parse_utc) {
            Some(Some(at)) => Some(at),
            Some(None) => return false,
            None => None,
        };
        if own {
            if let Some(at) = at {
                self.usage.span = Some(Span::widen(self.usage.span, at));
            }
            if line.kind.as_deref() == Some("system")
                && line.subtype.as_deref() == Some("turn_duration")
                && let Some(duration) = line.duration_ms
            {
                let working = self.usage.working.get_or_insert(0);
                *working = working.saturating_add(duration);
            }
        }
        if line.kind.as_deref() == Some("cost-state") {
            let (Some(started), Some(duration), Some(models)) =
                (line.start_time, line.total_duration, line.model_usage)
            else {
                return false;
            };
            let models = models
                .into_iter()
                .map(|(model, counted)| (model, counted.tokens()))
                .collect();
            let at = started.saturating_add(duration);
            // A process's lines aren't always in time order, and a `cost-state` line has no
            // `timestamp`, so the one written last is the one that has run longest.
            if self
                .processes
                .get(&started)
                .is_none_or(|counted| counted.at <= at)
            {
                self.processes.insert(started, Counted { at, models });
            }
        }
        if line.kind.as_deref() == Some("assistant")
            && let Some(message) = line.message
        {
            self.reply(message, at);
        }
        true
    }

    /// Adds a reply's request, made at `at`, once for each message id.
    fn reply(&mut self, message: Message, at: Option<u64>) {
        let (Some(model), Some(usage)) = (message.model, message.usage) else {
            return;
        };
        if model == SYNTHETIC {
            return;
        }
        if let Some(id) = message.id
            && !self.counted.insert(id)
        {
            return;
        }
        let tokens = usage.tokens();
        let fast = usage
            .speed
            .as_deref()
            .is_some_and(|speed| speed != "standard");
        let us_only = usage
            .inference_geo
            .as_deref()
            .is_some_and(|geo| geo != "global");
        let web_searches = usage
            .server_tool_use
            .and_then(|tools| tools.web_search_requests)
            .unwrap_or(0);
        let prompt = (tokens.cache_write.values().copied())
            .chain([tokens.input, tokens.cache_read])
            .fold(0, u64::saturating_add);
        let long_prompt = model == LONG_PROMPT_MODEL && prompt > LONG_PROMPT;
        self.requests.push((model.clone(), at, tokens.clone()));
        let model = self.usage.models.entry(model).or_default();
        model.requests = model.requests.saturating_add(1);
        model.tokens.add(&tokens);
        if fast || us_only || web_searches > 0 || long_prompt {
            let not_priced = &mut model.not_priced;
            not_priced.requests = not_priced.requests.saturating_add(1);
            not_priced.tokens.add(&tokens);
            not_priced.fast = not_priced.fast.saturating_add(u64::from(fast));
            not_priced.us_only = not_priced.us_only.saturating_add(u64::from(us_only));
            not_priced.web_searches = not_priced.web_searches.saturating_add(web_searches);
            not_priced.long_prompts = not_priced
                .long_prompts
                .saturating_add(u64::from(long_prompt));
        }
    }
}

/// The parts of a record's line the reader uses. A line of any other type has none of
/// them, or only a time.
#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    subtype: Option<String>,
    timestamp: Option<String>,
    #[serde(rename = "durationMs")]
    duration_ms: Option<u64>,
    message: Option<Message>,
    /// On a `cost-state` line, when the process that wrote it started.
    #[serde(rename = "startTime")]
    start_time: Option<u64>,
    /// On a `cost-state` line, how long the process had run when it wrote it.
    #[serde(rename = "totalDuration")]
    total_duration: Option<u64>,
    /// On a `cost-state` line, the tokens the process had counted for each model.
    #[serde(rename = "modelUsage")]
    model_usage: Option<BTreeMap<String, CostModel>>,
}

/// One model's part of a `cost-state` line.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CostModel {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_creation_ephemeral5m_input_tokens: Option<u64>,
    cache_creation_ephemeral1h_input_tokens: Option<u64>,
}

impl CostModel {
    fn tokens(self) -> Tokens {
        cache_tokens(
            self.input_tokens,
            self.output_tokens,
            self.cache_read_input_tokens,
            self.cache_creation_input_tokens,
            [
                (
                    "ephemeral_5m_input_tokens".to_string(),
                    self.cache_creation_ephemeral5m_input_tokens,
                ),
                (
                    "ephemeral_1h_input_tokens".to_string(),
                    self.cache_creation_ephemeral1h_input_tokens,
                ),
            ],
        )
    }
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<LineUsage>,
}

/// A reply's `message.usage`, which every line of the reply repeats.
#[derive(Deserialize)]
struct LineUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    /// The cache writes by kind, such as `ephemeral_5m_input_tokens`.
    cache_creation: Option<BTreeMap<String, Option<u64>>>,
    speed: Option<String>,
    inference_geo: Option<String>,
    server_tool_use: Option<ServerToolUse>,
}

#[derive(Deserialize)]
struct ServerToolUse {
    web_search_requests: Option<u64>,
}

impl LineUsage {
    fn tokens(&self) -> Tokens {
        cache_tokens(
            self.input_tokens,
            self.output_tokens,
            self.cache_read_input_tokens,
            self.cache_creation_input_tokens,
            self.cache_creation
                .iter()
                .flatten()
                .map(|(key, tokens)| (key.clone(), *tokens)),
        )
    }
}

/// Tokens of each kind. `written` is the cache writes by kind, keyed as `cache_creation`
/// keys them, such as `ephemeral_5m_input_tokens`, which becomes `5m`. Any of
/// `cache_write_total` that no kind names is under `unnamed`.
fn cache_tokens(
    input: Option<u64>,
    output: Option<u64>,
    cache_read: Option<u64>,
    cache_write_total: Option<u64>,
    written: impl IntoIterator<Item = (String, Option<u64>)>,
) -> Tokens {
    let mut cache_write = BTreeMap::new();
    let mut named: u64 = 0;
    for (key, tokens) in written {
        let tokens = tokens.unwrap_or(0);
        if tokens == 0 {
            continue;
        }
        named = named.saturating_add(tokens);
        let kind = key
            .strip_prefix("ephemeral_")
            .and_then(|kind| kind.strip_suffix("_input_tokens"))
            .map_or_else(|| key.clone(), str::to_string);
        let total: &mut u64 = cache_write.entry(kind).or_default();
        *total = total.saturating_add(tokens);
    }
    let unnamed = cache_write_total.unwrap_or(0).saturating_sub(named);
    if unnamed > 0 {
        let total: &mut u64 = cache_write.entry(UNNAMED.to_string()).or_default();
        *total = total.saturating_add(unnamed);
    }
    Tokens {
        input: input.unwrap_or(0),
        output: output.unwrap_or(0),
        cache_read: cache_read.unwrap_or(0),
        cache_write,
    }
}

#[cfg(test)]
mod tests;
