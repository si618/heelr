//! A stand-in for a coding agent, so Heelr can be tried and tested without a model.
//!
//! It behaves as an agent does in a terminal that `hc` runs: it reports its status with
//! OSC 7501, takes each message as one bracketed paste, and runs commands. What it does
//! comes from a scenario, a JSON file that a message names by its path. A Markdown file it
//! names can hold one in a fenced `json` block, or name the JSON file. A drover's task names
//! its route, and a worker's names its brief, so a fake agent needs no option of its own. A fake drover answers the
//! watcher's nudge with `heelr news read`, and takes what that prints as the message. It also answers
//! the engineer's question, and each fix a submission asks for, with an apology, so a person who tries a review in a demo sees an answer
//! arrive.

use std::fs;
use std::io::{BufRead, Write as _};
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The name this program reports as its app, which `hc` shows beside a terminal.
pub const APP: &str = "fake-agent";

/// Asks the terminal to wrap each paste in [`PASTE_START`] and [`PASTE_END`], so a
/// message of several lines arrives as one.
pub const PASTE_ON: &str = "\x1b[?2004h";
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// What a fake agent does, in order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub steps: Vec<Step>,
}

/// One thing a fake agent does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// Prints a line, as an agent says something.
    Say(String),
    /// Sets the terminal's title, as an agent names its session. The Herdr app shows it
    /// on the terminal's tab, which otherwise reads `fake-agent`.
    Title(String),
    /// Reports a status, such as `blocked` on a question.
    Status(Status),
    /// Waits, so a person can watch the herd.
    SleepMs(u64),
    /// Writes a file, in place of the one that was there.
    Write(FileText),
    /// Adds to the end of a file, and creates it when it isn't there.
    Append(FileText),
    /// Runs a program and waits for it. A program that fails ends the scenario.
    Run(Vec<String>),
    /// Runs a program in another folder and waits for it, as [`Step::Run`] does.
    RunIn(RunIn),
    /// Finishes the review of the worktree in this folder, in the engineer's place: it reads
    /// the finish list, and does what the list's one button does.
    FinishReview(PathBuf),
    /// Ends the turn, and waits for the next message. The engineer's question, a submission that
    /// asks for no fix, and the line of `heelr resume` don't end the wait.
    WaitForMessage,
    /// Answers each finding and comment the last message's submission names as fixed, with this note.
    AnswerFixed(String),
    /// Ends the turn, and waits until each of these texts has arrived in a message. A
    /// message that holds none of them is passed over, so news of a run that failed
    /// doesn't count as news that it's ready.
    WaitForAll(Vec<String>),
}

/// A file a step writes. A relative path is in the folder the agent started in, and the
/// folders it's in are made when they aren't there.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileText {
    pub path: PathBuf,
    pub text: String,
}

/// A program a step runs in a folder of its choice. A relative folder is in the folder the
/// agent started in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunIn {
    pub folder: PathBuf,
    pub command: Vec<String>,
}

/// The states `hc` reads in a report.
const STATES: [&str; 5] = ["idle", "working", "done", "blocked", "error"];
/// What `hc` reads as the kind of a block.
const KINDS: [&str; 3] = ["permission", "question", "auth"];

/// A status as OSC 7501 carries it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    /// `idle`, `working`, `done`, `blocked`, or `error`.
    pub state: String,
    #[serde(default)]
    pub msg: Option<String>,
    /// 0 to 100.
    #[serde(default)]
    pub progress: Option<u8>,
    /// `permission`, `question`, or `auth`, when the state is `blocked`.
    #[serde(default)]
    pub kind: Option<String>,
}

impl Status {
    fn of(state: &str) -> Self {
        Self {
            state: state.to_string(),
            msg: None,
            progress: None,
            kind: None,
        }
    }

    /// Why `hc` can't read this status. It drops such a report whole, and the terminal
    /// would keep the status it had.
    fn check(&self) -> Result<(), String> {
        if !STATES.contains(&self.state.as_str()) {
            return Err(format!(
                "`{}` isn't a state hc reads: use {}",
                self.state,
                STATES.join(", ")
            ));
        }
        if let Some(kind) = self
            .kind
            .as_ref()
            .filter(|kind| !KINDS.contains(&kind.as_str()))
        {
            return Err(format!(
                "`{kind}` isn't a kind hc reads: use {}",
                KINDS.join(", ")
            ));
        }
        if let Some(progress) = self.progress.filter(|progress| *progress > 100) {
            return Err(format!("progress is 0 to 100, not {progress}"));
        }
        Ok(())
    }

    /// The escape sequence that tells `hc` this status. The fields are `key=value`,
    /// separated by colons, and `hc` reads the message as base64, measured on `hc` 0.1.21.
    pub fn report(&self) -> String {
        let mut fields = format!("state={}:app={APP}", self.state);
        if let Some(kind) = &self.kind {
            fields.push_str(&format!(":kind={kind}"));
        }
        if let Some(progress) = self.progress {
            fields.push_str(&format!(":progress={progress}"));
        }
        if let Some(msg) = &self.msg {
            fields.push_str(&format!(":msg={}", base64(msg.as_bytes())));
        }
        format!("\x1b]7501;{fields}\x1b\\")
    }
}

/// `bytes` in base64, with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |group, (at, byte)| {
            group | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            if at <= chunk.len() {
                let index = (group >> (18 - 6 * at)) & 63;
                text.push(char::from(ALPHABET[index as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// A scenario is a small file, so nothing larger is read.
const LARGEST_SCENARIO: u64 = 1024 * 1024;

/// The first scenario that `message` names: the path of a file that holds one, or of a brief
/// that names one's `.json` file. A path starts with `/`, `./`, `../`, or a drive such as `C:\`, so no other word is tried as a
/// file. It can hold spaces: a path is tried up to the end of each later word on its line.
/// A relative path is in `base`.
pub fn scenario_in(message: &str, base: &Path) -> Option<Scenario> {
    named_in(message, |path| {
        let text = read_small(&base.join(path))?;
        scenario_of(&text).or_else(|| script_in(&text, base))
    })
}

/// The scenario in the first `.json` file that `brief`, a file's text, names. No other file
/// counts, because a reviewer's brief names the worker's.
fn script_in(brief: &str, base: &Path) -> Option<Scenario> {
    named_in(brief, |path| {
        let script = Path::new(path);
        let json = script.extension().is_some_and(|it| it == "json");
        scenario_of(&read_small(&base.join(json.then_some(script)?))?)
    })
}

/// What `read` makes of the first path in `text` that it takes.
fn named_in(text: &str, read: impl Fn(&str) -> Option<Scenario>) -> Option<Scenario> {
    text.lines().find_map(|line| {
        let line = line.split("</hc>").next().unwrap_or(line);
        word_starts(line).find_map(|start| {
            let rest = line[start..].trim_start_matches(|c| "`'\"<([".contains(c));
            if !starts_a_path(rest) {
                return None;
            }
            word_ends(rest)
                .find_map(|end| read(rest[..end].trim_end_matches(|c| "`'\">)],;:.".contains(c))))
        })
    })
}

/// Where each word of `line` starts.
fn word_starts(line: &str) -> impl Iterator<Item = usize> {
    let mut after_space = true;
    line.char_indices().filter_map(move |(at, c)| {
        let starts = after_space && !c.is_whitespace();
        after_space = c.is_whitespace();
        starts.then_some(at)
    })
}

/// Where each word of `text` ends, the last one at the end of `text`.
fn word_ends(text: &str) -> impl Iterator<Item = usize> {
    text.char_indices()
        .filter(|(_, c)| c.is_whitespace())
        .map(|(at, _)| at)
        .chain([text.len()])
}

fn starts_a_path(text: &str) -> bool {
    let drive =
        matches!(text.as_bytes(), [letter, b':', b'/' | b'\\', ..] if letter.is_ascii_alphabetic());
    drive
        || ["/", "./", "../", ".\\", "..\\", "\\\\"]
            .iter()
            .any(|start| text.starts_with(start))
}

/// The text of the file at `path`, when it's small enough to be a scenario.
fn read_small(path: &Path) -> Option<String> {
    let file = fs::metadata(path).ok()?;
    if !file.is_file() || file.len() > LARGEST_SCENARIO {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// The scenario `text` holds: the whole of it, or else its first fenced `json` block, as a
/// Markdown brief holds one.
pub fn scenario_of(text: &str) -> Option<Scenario> {
    serde_json::from_str(text)
        .ok()
        .or_else(|| serde_json::from_str(&fenced_json(text)?).ok())
}

/// The text of the first fenced `json` block in `text`, without its fences.
fn fenced_json(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim_end);
    lines.find(|line| *line == "```json")?;
    let mut block = String::new();
    for line in lines {
        if line == "```" {
            return Some(block);
        }
        block.push_str(line);
        block.push('\n');
    }
    None
}

/// How long a fake agent waits before it answers the engineer, so a person sees that the
/// comment waits for its worker first.
pub const APOLOGY_MS: u64 = 3000;

/// What a fake agent answers to the engineer.
pub const APOLOGY: &str = "Sorry, I'm a fake agent that stands in for a real one in this demo, so I can't give you a real answer.";

/// The command a nudge names, which prints the news that waits for the drover.
const NEWS_READ: [&str; 3] = ["heelr", "news", "read"];

/// The line the watcher types to the drover when news waits, as `heelr` has it.
const NUDGE: &str = "run `heelr news read`";

/// Whether `message` is the watcher's nudge and nothing more. A piece of news, a brief, or a
/// task can mention the command too.
pub fn nudges(message: &str) -> bool {
    message.trim() == NUDGE
}

/// What the line of `heelr resume` holds, as `heelr` has it.
pub const RESUMED: &str = "The engineer resumed this space with `heelr resume`.";

/// What a message of Heelr's tells a worker to read from the engineer, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// A question, which `heelr review read --ask` prints.
    Question(String),
    /// A submitted round, which `heelr review read --submission` prints.
    Submission(String),
}

/// What `message` tells a worker to read from the engineer, when it names the command
/// that prints it.
pub fn asked_in(message: &str) -> Option<Asked> {
    let id_after = |option: &str| {
        let rest = message
            .split_once(&format!("heelr review read {option} "))?
            .1;
        let id: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        (!id.is_empty()).then_some(id)
    };
    id_after("--ask")
        .map(Asked::Question)
        .or_else(|| id_after("--submission").map(Asked::Submission))
}

/// What `heelr review finish --json` prints, as far as [`Step::FinishReview`] reads it.
#[derive(Deserialize)]
struct FinishList {
    stamp: String,
    button: Option<FinishButton>,
}

#[derive(Deserialize)]
struct FinishButton {
    approves: bool,
}

/// The fixes a submission asks its worker for, by id. `printed` is what
/// `heelr review read --submission <id> --json` prints.
fn to_answer(printed: &str) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Read {
        fixes: Vec<String>,
    }
    serde_json::from_str(printed)
        .map(|read: Read| read.fixes)
        .map_err(|error| format!("heelr printed a submission that can't be read: {error}"))
}

/// The messages that arrive on a terminal's input.
pub struct Messages<R> {
    input: R,
    /// A line that was read while the message before it was still open.
    held: Option<String>,
}

impl<R: BufRead> Messages<R> {
    pub const fn new(input: R) -> Self {
        Self { input, held: None }
    }

    /// The next message. A bracketed paste is one message, however many lines it holds,
    /// and any other line that isn't blank is one too. `None` when the input ends.
    pub fn next_message(&mut self) -> Option<String> {
        let mut message = String::new();
        let mut pasting = false;
        loop {
            let Some(line) = self.held.take().or_else(|| self.read_line()) else {
                // The input ended inside a paste, and what arrived is still a message.
                return Some(message.trim().to_string()).filter(|message| !message.is_empty());
            };
            if pasting && line.contains(PASTE_START) {
                // A terminal in line mode cuts a line at 4,095 bytes, which can lose the
                // end of a paste. The start of the next one ends it too.
                self.held = Some(line);
                return Some(message.trim().to_string());
            }
            pasting |= line.contains(PASTE_START);
            let ends = line.contains(PASTE_END);
            message.push_str(&line.replace(PASTE_START, "").replace(PASTE_END, ""));
            if pasting && !ends {
                continue;
            }
            if !message.trim().is_empty() {
                return Some(message.trim().to_string());
            }
            message.clear();
            pasting = false;
        }
    }

    /// The next line, with any byte that isn't UTF-8 replaced. `None` when the input ends.
    fn read_line(&mut self) -> Option<String> {
        let mut line = Vec::new();
        match self.input.read_until(b'\n', &mut line) {
            Ok(read) if read > 0 => Some(String::from_utf8_lossy(&line).into_owned()),
            _ => None,
        }
    }
}

/// `message` as a fake agent shows it once it has arrived: each line after `> `, without
/// the marks of the paste it came in.
pub fn shown(message: &str) -> String {
    message
        .lines()
        .map(|line| format!("> {line}\r\n"))
        .collect()
}

/// The sequence that sets a terminal's title to `title`, OSC 2. A control character
/// would end the sequence early, so each becomes a space.
fn title_sequence(title: &str) -> String {
    let shown: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!("\x1b]2;{shown}\x07")
}

/// Everything a fake agent does to the world outside its own files.
pub trait World {
    /// The next message someone sent. `None` when no more can come.
    fn next_message(&mut self) -> Option<String>;
    /// Writes `text` to the terminal as it is.
    fn print(&mut self, text: &str);
    fn sleep(&mut self, ms: u64);
    /// Runs a program in `folder`, and waits for it. The program gets no input, so it
    /// can't take a message meant for the agent. The error says why it failed.
    ///
    /// # Errors
    ///
    /// Returns a message that says why when `argv` names no program, the program doesn't start, or
    /// it exits with a failure.
    fn run(&mut self, argv: &[String], folder: &Path) -> Result<(), String>;
    /// Runs a program in `folder` as [`World::run`] does, and gives what it printed.
    ///
    /// # Errors
    ///
    /// Returns a message that says why, as [`World::run`] does, when the program can't start or
    /// fails.
    fn output(&mut self, argv: &[String], folder: &Path) -> Result<String, String>;
}

/// Runs a fake agent until its input ends. It plays the scenario that each message names,
/// in `base`, the folder it started in.
pub fn play(world: &mut impl World, base: &Path) {
    let mut agent = Agent {
        world,
        base,
        state: String::new(),
        fixes: no_submission(),
    };
    agent.world.print(PASTE_ON);
    agent.say(
        "heelr-fake-agent stands in for a coding agent. It plays the scenario a message names.",
    );
    agent.report(&Status::of("idle"));
    while let Some(message) = agent.world.next_message() {
        if nudges(&message) {
            agent.report(&Status::of("working"));
            agent.read_news();
            agent.report(&Status::of("idle"));
            continue;
        }
        match scenario_in(&message, base) {
            Some(scenario) => {
                if !agent.play(&scenario) {
                    return;
                }
            }
            None => match asked_in(&message) {
                Some(asked) => {
                    agent.report(&Status::of("working"));
                    agent.apologise(&asked);
                    agent.report(&Status::of("idle"));
                }
                None => agent.say("that message names no scenario, so there's nothing to do"),
            },
        }
    }
}

struct Agent<'a, W: World> {
    world: &'a mut W,
    base: &'a Path,
    /// The state it last reported.
    state: String,
    /// The fixes that the message its scenario last waited for asks for, by id.
    fixes: Result<Vec<String>, String>,
}

fn no_submission() -> Result<Vec<String>, String> {
    Err("the last message names no submission".to_string())
}

impl<W: World> Agent<'_, W> {
    fn say(&mut self, line: &str) {
        self.world.print(&format!("{line}\r\n"));
    }

    fn report(&mut self, status: &Status) {
        self.state.clone_from(&status.state);
        self.world.print(&status.report());
    }

    /// Plays `scenario`. False when the input ended while it waited for a message.
    fn play(&mut self, scenario: &Scenario) -> bool {
        self.report(&Status::of("working"));
        for step in &scenario.steps {
            let done = match step {
                Step::Say(line) => {
                    self.say(line);
                    Ok(())
                }
                Step::Title(title) => {
                    self.world.print(&title_sequence(title));
                    Ok(())
                }
                Step::Status(status) => status.check().map(|()| self.report(status)),
                Step::SleepMs(ms) => {
                    self.world.sleep(*ms);
                    Ok(())
                }
                Step::Write(file) => self.write(file, false),
                Step::Append(file) => self.write(file, true),
                Step::Run(argv) => self.world.run(argv, self.base),
                Step::RunIn(run) => self.world.run(&run.command, &self.base.join(&run.folder)),
                Step::FinishReview(folder) => self.finish_review(&self.base.join(folder)),
                Step::WaitForMessage => {
                    if self.wait().is_none() {
                        return false;
                    }
                    Ok(())
                }
                Step::AnswerFixed(note) => self
                    .fixes
                    .clone()
                    .and_then(|ids| self.answer(&ids, "--fixed", note)),
                Step::WaitForAll(wanted) => {
                    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
                    while !wanted.is_empty() {
                        let Some(message) = self.wait() else {
                            return false;
                        };
                        wanted.retain(|text| !message.contains(text));
                        if !wanted.is_empty() {
                            self.say(&format!("still waiting for: {}", wanted.join(", ")));
                        }
                    }
                    Ok(())
                }
            };
            if let Err(why) = done {
                self.say(&format!("the scenario stopped: {why}"));
                self.report(&Status {
                    msg: Some(why),
                    ..Status::of("error")
                });
                return true;
            }
        }
        // A scenario whose last step reports a status ends its turn on that status.
        if self.state == "working" {
            self.report(&Status::of("idle"));
        }
        true
    }

    /// Ends the turn and gives the message that ends the wait, or `None` when the input ended.
    /// A question, a submission that asks for no fix, and the line of `heelr resume` are passed
    /// over. A nudge gives the news.
    fn wait(&mut self) -> Option<String> {
        loop {
            // A scenario that asks a question has already said it's blocked.
            if self.state == "working" {
                self.report(&Status::of("idle"));
            }
            let message = self.world.next_message()?;
            let resumes = message.contains(RESUMED);
            // The line answers no question, so an agent that's blocked on one stays blocked.
            if !(resumes && self.state == "blocked") {
                self.report(&Status::of("working"));
            }
            // The stop key ends no turn here, so there's nothing to carry on with.
            if resumes {
                self.say("Nothing stopped, so the wait goes on.");
                continue;
            }
            if nudges(&message) {
                return Some(self.read_news());
            }
            match asked_in(&message) {
                Some(asked @ Asked::Question(_)) => self.apologise(&asked),
                Some(asked) => {
                    self.fixes = self.asked_of(&asked);
                    // An approval that leaves a thread as it is names a submission too.
                    if !self.fixes.as_ref().is_ok_and(Vec::is_empty) {
                        return Some(message);
                    }
                    self.say("The engineer asks for no fix, so the work stays as it is.");
                }
                None => {
                    self.fixes = no_submission();
                    return Some(message);
                }
            }
        }
    }

    /// Runs what the button of the review's finish list does, in `folder`.
    fn finish_review(&mut self, folder: &Path) -> Result<(), String> {
        let heelr = |args: &[&str]| -> Vec<String> {
            ["heelr", "review"]
                .iter()
                .chain(args)
                .map(ToString::to_string)
                .collect()
        };
        let printed = self.world.output(&heelr(&["finish", "--json"]), folder)?;
        let list: FinishList = serde_json::from_str(&printed)
            .map_err(|error| format!("heelr printed a finish list that can't be read: {error}"))?;
        let does = match list.button {
            Some(button) if button.approves => "approve",
            Some(_) => "send",
            None => return Err("the review has nothing to finish".to_string()),
        };
        self.world
            .run(&heelr(&[does, "--seen", &list.stamp]), folder)
    }

    /// Runs `heelr news read`, says what it printed, and returns it: nothing, when it
    /// failed, which it says instead.
    fn read_news(&mut self) -> String {
        let argv = NEWS_READ.map(String::from);
        match self.world.output(&argv, self.base) {
            Ok(printed) => {
                for line in printed.lines() {
                    self.say(line);
                }
                printed
            }
            Err(why) => {
                self.say(&format!("couldn't read the news: {why}"));
                String::new()
            }
        }
    }

    /// Answers what the engineer sent with [`APOLOGY`], after [`APOLOGY_MS`]: a question,
    /// or each fix a submission asks for.
    fn apologise(&mut self, asked: &Asked) {
        self.say("The engineer wants an answer, and a fake agent has none to give.");
        self.world.sleep(APOLOGY_MS);
        let ids = self.asked_of(asked);
        match ids.and_then(|ids| self.answer(&ids, "--answered", APOLOGY)) {
            Ok(()) => self.say("Answered with an apology."),
            Err(why) => self.say(&format!("couldn't answer the engineer: {why}")),
        }
    }

    /// The threads `asked` wants an answer in, by id.
    fn asked_of(&mut self, asked: &Asked) -> Result<Vec<String>, String> {
        match asked {
            Asked::Question(id) => Ok(vec![id.clone()]),
            Asked::Submission(id) => {
                let read = ["heelr", "review", "read", "--submission", id, "--json"];
                let printed = self.world.output(&read.map(String::from), self.base)?;
                to_answer(&printed)
            }
        }
    }

    /// Replies to each of these threads, with `outcome`, an option of `heelr review reply`.
    fn answer(&mut self, ids: &[String], outcome: &str, note: &str) -> Result<(), String> {
        ids.iter().try_for_each(|id| {
            let reply = ["heelr", "review", "reply", id, outcome, "--note", note];
            self.world.run(&reply.map(String::from), self.base)
        })
    }

    fn write(&self, file: &FileText, append: bool) -> Result<(), String> {
        let path = self.base.join(&file.path);
        let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
        let written = folder
            .and_then(|()| {
                fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .append(append)
                    .truncate(!append)
                    .open(&path)
            })
            .and_then(|mut opened| opened.write_all(file.text.as_bytes()));
        written.map_err(|error| format!("{} can't be written: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests;
