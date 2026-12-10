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

use super::{Span, Tokens, Usage, parse_utc};
use crate::error::Error;
use crate::state::Platform;

/// The model Claude Code names on a reply it wrote itself, such as an error, which no
/// request made.
const SYNTHETIC: &str = "<synthetic>";

/// The kind a cache write is under when the record gives its total and not its kinds.
const UNNAMED: &str = "unnamed";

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
pub fn read(config: &Path, folder: &Path, session: &str) -> Result<Option<Usage>, Error> {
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
    Ok(Some(reader.usage))
}

/// The record at `expected`, else the first folder under `projects` that holds `file_name`.
/// A folder that's there and can't be searched is an error, because the record could be in
/// it.
fn find(projects: &Path, expected: &Path, file_name: &str) -> Result<Option<PathBuf>, Error> {
    if is_record(expected)? {
        return Ok(Some(expected.to_path_buf()));
    }
    let entries = match fs::read_dir(projects) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(unreadable(projects, source)),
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
/// before Claude Code shortens it. Any other failure to look, such as a folder that can't be searched, is an
/// error.
fn is_record(path: &Path) -> Result<bool, Error> {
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
        Err(source) => Err(unreadable(path, source)),
    }
}

/// The `.jsonl` files in a session's `subagents` folder, in name order. None when it has
/// no such folder.
fn subagent_files(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(unreadable(folder, source)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|source| unreadable(folder, source))?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "jsonl")
            && path.is_file()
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

/// The totals so far, and the replies already counted.
#[derive(Default)]
struct Reader {
    usage: Usage,
    counted: HashSet<String>,
}

impl Reader {
    /// Adds the tokens of the record at `path`, and its times when it's the session's
    /// `own` record and not a subagent's. `false` when the file has gone since it was found.
    fn file(&mut self, path: &Path, own: bool) -> Result<bool, Error> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(source) => return Err(unreadable(path, source)),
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
                        self.usage.skipped += 1;
                    }
                }
                Err(_) => self.usage.skipped += 1,
            }
        }
    }

    /// Adds one line. `false` when its time isn't a time.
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
                *self.usage.working.get_or_insert(0) += duration;
            }
        }
        if line.kind.as_deref() == Some("assistant")
            && let Some(message) = line.message
        {
            self.reply(message);
        }
        true
    }

    /// Adds a reply's request, once for each message id.
    fn reply(&mut self, message: Message) {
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
        let model = self.usage.models.entry(model).or_default();
        model.requests += 1;
        model.tokens.add(&tokens);
        if fast || us_only || web_searches > 0 {
            let not_priced = &mut model.not_priced;
            not_priced.requests += 1;
            not_priced.tokens.add(&tokens);
            not_priced.fast += u64::from(fast);
            not_priced.us_only += u64::from(us_only);
            not_priced.web_searches += web_searches;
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
        let mut cache_write = BTreeMap::new();
        let mut named = 0;
        for (key, tokens) in self.cache_creation.iter().flatten() {
            let tokens = tokens.unwrap_or(0);
            if tokens == 0 {
                continue;
            }
            named += tokens;
            let kind = key
                .strip_prefix("ephemeral_")
                .and_then(|kind| kind.strip_suffix("_input_tokens"))
                .unwrap_or(key)
                .to_string();
            *cache_write.entry(kind).or_default() += tokens;
        }
        let unnamed = self
            .cache_creation_input_tokens
            .unwrap_or(0)
            .saturating_sub(named);
        if unnamed > 0 {
            *cache_write.entry(UNNAMED.to_string()).or_default() += unnamed;
        }
        Tokens {
            input: self.input_tokens.unwrap_or(0),
            output: self.output_tokens.unwrap_or(0),
            cache_read: self.cache_read_input_tokens.unwrap_or(0),
            cache_write,
        }
    }
}

#[cfg(test)]
mod tests;
