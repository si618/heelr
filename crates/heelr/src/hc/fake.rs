//! herdr-core with a fixed set of terminals, for the tests of the modules that call it.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

use super::{
    AgentState, Detail, Event, Events, FirstMessage, Hc, Launch, Line, Listed, Program,
    REVIEW_LABEL, RUN_LABEL, Reported, Role, SPACE_LABEL, Sending, Started, Typed, WATCHED_LABEL,
};
use crate::error::Error;

/// A live terminal at `address` with `labels`, which reports nothing.
pub(crate) fn terminal(address: &str, labels: &[(&str, &str)]) -> Detail {
    Detail {
        address: address.to_string(),
        labels: labels
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect(),
        ..Detail::default()
    }
}

/// What an agent reports when its state is `state`.
pub(crate) fn reported(state: &str) -> Reported {
    Reported {
        state: AgentState::from(state),
        app: Some("claude-code".to_string()),
        msg: None,
        kind: None,
    }
}

/// A live terminal at `address` with `labels`, whose agent reports `state` and the
/// line `msg`.
pub(crate) fn reporting(
    address: &str,
    state: &str,
    msg: Option<&str>,
    labels: &[(&str, &str)],
) -> Detail {
    Detail {
        status: Some(Reported {
            msg: msg.map(str::to_string),
            ..reported(state)
        }),
        ..terminal(address, labels)
    }
}

/// `detail` as `hc` lists a terminal started with `hc run --keep` while herdr-core
/// recovers it after `reason`, such as `server_stop`: still `live`, with no program and no
/// status. It comes back with its labels.
pub(crate) fn recovering(detail: Detail, reason: &str) -> Detail {
    Detail {
        state: Some("live".to_string()),
        status: None,
        exit_code: None,
        reason: Some(reason.to_string()),
        ..detail
    }
}

/// The event that the agent in `address` now reports `state`.
pub(crate) fn status(address: &str, state: &str) -> Event {
    Event::Status {
        address: address.to_string(),
        status: Some(reported(state)),
    }
}

/// How the real `hc` fails a send, for [`FakeHc::send_fails_as_cli`].
#[derive(Clone, Copy, Debug)]
pub enum SendFailure {
    /// `hc` refused it, as `Error::HcFailed`.
    Refused,
    /// `hc` printed what Heelr couldn't read, as `Error::HcOutput`.
    Unreadable,
}

#[derive(Default)]
pub(crate) struct FakeHc {
    pub own_address: Option<String>,
    pub terminals: Vec<Detail>,
    /// The folder each terminal is in, by address. One that isn't here is in `/work`.
    pub folders: std::collections::BTreeMap<String, String>,
    /// Terminals `hc` knows only once `start` or `run_program` has launched one, as the
    /// terminals a command starts.
    pub launched_terminals: Vec<Detail>,
    /// Whether a terminal that `kill` ended is listed no more, as the core does it.
    pub forgets_killed: bool,
    /// How many times `terminals_in_space` or `live_terminals` listed terminals.
    pub listings: Cell<u32>,
    pub templates: Vec<String>,
    /// Every launch `start` was asked for, in order.
    pub launched: RefCell<Vec<Launch>>,
    /// Whether `start` fails.
    pub refuse_start: Cell<bool>,
    /// How many launches `start` makes before it fails each one after. `None` sets no
    /// limit.
    pub start_at_most: Cell<Option<usize>>,
    /// What `start` reports about the first message.
    pub first_message: Option<FirstMessage>,
    /// Every program `run_program` was asked for, in order.
    pub programs: RefCell<Vec<Program>>,
    /// Whether `run_program` fails.
    pub refuse_run: Cell<bool>,
    /// Whether `run_program` refuses a program with a name, as `hc` does when a live
    /// terminal holds the name.
    pub name_taken: Cell<bool>,
    /// Whether `events` fails, as it does while the core is down.
    pub refuse_events: Cell<bool>,
    /// What `events` replays the first time. Each one's raw line is `line 1`, `line 2`,
    /// and so on.
    pub events: Vec<Event>,
    /// What `events` replays each later time, in order. After the last, it replays
    /// nothing.
    pub later_events: RefCell<std::collections::VecDeque<Vec<Event>>>,
    /// How many times `events` was called.
    pub followed: Cell<u32>,
    /// Every address and text `send` typed, in order.
    pub sent: RefCell<Vec<(String, String)>>,
    /// Whether `send` fails, as it does for a blocked program.
    pub refuse_send: Cell<bool>,
    /// How many of the next sends fail, as they do while a program is blocked, before
    /// `send` works again.
    pub refuse_sends: Cell<u32>,
    /// Whether `send` fails because `hc` no longer knows the terminal.
    pub send_gone: Cell<bool>,
    /// How the real `hc` fails each of the next sends, with the whole command in the
    /// error, its text among it. `send` makes the error of the next from the address and
    /// the text.
    pub send_fails_as_cli: RefCell<std::collections::VecDeque<SendFailure>>,
    /// Whether `first_message` finds no template, as when its file can't be read.
    pub no_template: Cell<bool>,
    /// For each call to `start_send`, in order, how many times `ended` finds the line held
    /// before `hc` types it. After the last, a line is typed at once.
    pub hold_sends: RefCell<std::collections::VecDeque<u32>>,
    /// Whether `hc` types a held line as soon as `ended` waits for it after its first look,
    /// as when the drover's terminal changes while the watcher waits.
    pub type_held_while_waited: Cell<bool>,
    /// The text of every line `start_send` was asked for, in order.
    pub send_starts: RefCell<Vec<String>>,
    /// The text of every held line whose send was dropped before `hc` typed it.
    pub cancelled: RefCell<Vec<String>>,
    /// Whether `send` reports that the agent didn't start a turn on the line, as `hc` does
    /// when the line waits in the agent's prompt.
    pub not_started: Cell<bool>,
    /// Every address, key, and value `label` set, in order.
    pub labelled: RefCell<Vec<(String, String, String)>>,
    /// Whether `label` fails.
    pub refuse_label: Cell<bool>,
    /// Every address `kill` ended, in order.
    pub killed: RefCell<Vec<String>>,
    /// Whether `kill` fails.
    pub refuse_kill: Cell<bool>,
    /// Every address `interrupt` pressed the stop key in, in order.
    pub interrupted: RefCell<Vec<String>>,
    /// Whether `interrupt` fails.
    pub refuse_interrupt: Cell<bool>,
    /// A file whose text `interrupt` records in `read_at_interrupt` each time it's called,
    /// or `None` while it isn't there, before it does anything else.
    pub read_on_interrupt: Option<PathBuf>,
    /// The text of `read_on_interrupt` at each call to `interrupt`, in order.
    pub read_at_interrupt: RefCell<Vec<Option<String>>>,
    /// Whether `terminals_in_space`, `role_terminals`, and `review_terminals` fail, as they do
    /// when the core answers nothing.
    pub refuse_list: Cell<bool>,
    /// The terminals a listing still names and `terminal` no longer finds, as when `hc rm`
    /// removes one between the two calls.
    pub removed_after_listing: Vec<String>,
    /// Whether `terminal` fails for a reason other than a removed terminal.
    pub refuse_get: Cell<bool>,
    /// Every address or name `terminal` was asked for, in order.
    pub got: RefCell<Vec<String>>,
    /// A file whose lock `watched` checks at each call it records.
    pub lock_file: Option<PathBuf>,
    /// With `lock_file`, each listing, start, run, and kill, in order, with whether another
    /// handle held the file's lock then.
    pub watched: RefCell<Vec<(&'static str, bool)>>,
    /// The status `terminal` reports for the terminal `start` made, each time it's
    /// asked, in order. After the last, it reports the last again.
    pub started_status: RefCell<std::collections::VecDeque<Option<Reported>>>,
    /// The moment the program that calls `hc` ends, by a panic: `before send`, `after send`,
    /// or `after start`. An empty one never comes.
    pub ends_at: Cell<&'static str>,
}

impl FakeHc {
    /// Ends the program that calls `hc`, when `moment` is when it ends.
    fn at(&self, moment: &str) {
        assert_ne!(self.ends_at.get(), moment, "the program ended");
    }

    /// Records `call`, with whether another handle holds the lock on `lock_file`.
    fn watch(&self, call: &'static str) {
        let Some(path) = &self.lock_file else {
            return;
        };
        let held = File::open(path)
            .is_ok_and(|file| matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)));
        self.watched.borrow_mut().push((call, held));
    }

    /// The terminals `hc` knows: `terminals`, and `launched_terminals` once one launched,
    /// without the ones it killed when `forgets_killed` says so.
    fn known(&self) -> impl Iterator<Item = &Detail> {
        let launched = !self.launched.borrow().is_empty() || !self.programs.borrow().is_empty();
        self.terminals
            .iter()
            .chain(self.launched_terminals.iter().filter(move |_| launched))
            .filter(|detail| {
                !self.forgets_killed || !self.killed.borrow().contains(&detail.address)
            })
    }

    /// The terminals `wanted` takes, as `hc ls` lists them.
    fn listed(&self, wanted: impl Fn(&Detail) -> bool) -> Vec<Listed> {
        self.known()
            .filter(|detail| wanted(detail))
            .map(|detail| Listed {
                address: detail.address.clone(),
                agent: Some("claude-code".to_string()),
                status: detail
                    .status
                    .as_ref()
                    .map(|reported| reported.state.clone()),
                cwd: Some(
                    self.folders
                        .get(&detail.address)
                        .map_or_else(|| "/work".to_string(), Clone::clone),
                ),
                state: detail.state.clone(),
            })
            .collect()
    }
}

/// A line [`FakeHc`] types once `ended` has found it held `looks` times.
struct HeldSend<'a> {
    hc: &'a FakeHc,
    address: String,
    text: String,
    looks: u32,
    /// Whether `ended` types the line at a look that waits, after the first.
    typed_while_waited: bool,
    looked: bool,
    over: bool,
}

impl Sending for HeldSend<'_> {
    fn ended(&mut self, wait: Duration) -> Option<anyhow::Result<Typed>> {
        let waited = self.looked && !wait.is_zero();
        self.looked = true;
        if self.looks > 0 && !(self.typed_while_waited && waited) {
            self.looks -= 1;
            return None;
        }
        self.over = true;
        Some(
            self.hc
                .send(&self.address, &self.text)
                .map_err(anyhow::Error::from),
        )
    }
}

impl Drop for HeldSend<'_> {
    fn drop(&mut self) {
        if !self.over {
            self.hc.cancelled.borrow_mut().push(self.text.clone());
        }
    }
}

impl Hc for FakeHc {
    fn terminals_in_space(&self, space: &str) -> Result<Vec<Listed>, Error> {
        self.watch("ls");
        if self.refuse_list.get() {
            return Err(Error::HcFailed {
                args: vec!["ls".to_string()],
                stderr: "no answer in 4 seconds".to_string(),
            });
        }
        self.listings.set(self.listings.get() + 1);
        let either = |detail: &Detail| {
            detail.has_label(SPACE_LABEL, space) || detail.has_label(WATCHED_LABEL, space)
        };
        Ok(self.listed(either))
    }

    fn app_terminals(&self, space: &str) -> Result<Vec<Listed>, Error> {
        Ok(self.listed(|detail| detail.has_label(SPACE_LABEL, space)))
    }

    fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<Listed>> {
        Ok(self.listed(|detail| detail.has_label(RUN_LABEL, run)))
    }

    fn role_terminals(&self, role: &Role) -> anyhow::Result<Vec<Listed>> {
        if self.refuse_list.get() {
            return Err(Error::HcFailed {
                args: vec!["ls".to_string()],
                stderr: "no answer in 4 seconds".to_string(),
            }
            .into());
        }
        Ok(self.listed(|detail| detail.has_role(role)))
    }

    fn review_terminals(&self, worktree: &str) -> Result<Vec<Listed>, Error> {
        if self.refuse_list.get() {
            return Err(Error::HcFailed {
                args: vec!["ls".to_string()],
                stderr: "no answer in 4 seconds".to_string(),
            });
        }
        Ok(self.listed(|detail| detail.has_label(REVIEW_LABEL, worktree)))
    }

    fn live_terminals(&self) -> Result<Vec<Listed>, Error> {
        self.listings.set(self.listings.get() + 1);
        Ok(self.listed(|_| true))
    }

    fn terminal(&self, address: &str) -> Result<Detail, Error> {
        self.got.borrow_mut().push(address.to_string());
        if address == "t99" && !self.started_status.borrow().is_empty() {
            let mut statuses = self.started_status.borrow_mut();
            let status = if statuses.len() > 1 {
                statuses.pop_front().flatten()
            } else {
                statuses.front().cloned().flatten()
            };
            return Ok(Detail {
                address: address.to_string(),
                status,
                state: Some("live".to_string()),
                ..Detail::default()
            });
        }
        if self
            .removed_after_listing
            .iter()
            .any(|gone| gone == address)
        {
            return Err(Error::HcFailed {
                args: vec!["get".to_string(), address.to_string()],
                stderr: format!(
                    r#"{{"error":{{"kind":"not_found","message":"no terminal {address}"}}}}"#
                ),
            });
        }
        if self.refuse_get.get() {
            return Err(Error::HcFailed {
                args: vec!["get".to_string(), address.to_string()],
                stderr: "the core stopped".to_string(),
            });
        }
        // `hc` takes a terminal's name in place of its address.
        self.known()
            .find(|detail| detail.address == address || detail.name.as_deref() == Some(address))
            .cloned()
            .ok_or_else(|| Error::HcFailed {
                args: vec!["get".to_string(), address.to_string()],
                stderr: "no such terminal".to_string(),
            })
    }

    fn own_address(&self) -> Option<&str> {
        self.own_address.as_deref()
    }

    fn templates(&self) -> Result<Vec<String>, Error> {
        Ok(self.templates.clone())
    }

    fn start(&self, launch: &Launch) -> Result<Started, Error> {
        self.watch("start");
        let full = self
            .start_at_most
            .get()
            .is_some_and(|most| self.launched.borrow().len() >= most);
        if self.refuse_start.get() || full {
            return Err(Error::HcFailed {
                args: vec!["run".to_string(), launch.template.clone()],
                stderr: "the core stopped".to_string(),
            });
        }
        self.launched.borrow_mut().push(launch.clone());
        self.at("after start");
        Ok(Started {
            address: "t99".to_string(),
            first_message: self.first_message.clone(),
        })
    }

    fn run_program(&self, program: &Program) -> Result<Started, Error> {
        self.watch("run");
        if self.refuse_run.get() {
            return Err(Error::HcFailed {
                args: vec!["run".to_string()],
                stderr: "the core stopped".to_string(),
            });
        }
        if self.name_taken.get() && program.name.is_some() {
            return Err(Error::HcFailed {
                args: vec!["run".to_string()],
                stderr: r#"{"error":{"kind":"name_taken"}}"#.to_string(),
            });
        }
        self.programs.borrow_mut().push(program.clone());
        Ok(Started {
            address: "t98".to_string(),
            first_message: None,
        })
    }

    fn first_message(&self, template: &str, task: &str) -> Option<String> {
        (!self.no_template.get()).then(|| format!("{template} instructions\n\n{task}"))
    }

    fn send(&self, address: &str, text: &str) -> Result<Typed, Error> {
        let refusing = self.refuse_sends.get();
        if refusing > 0 {
            self.refuse_sends.set(refusing - 1);
        }
        let args = || {
            ["send", "--json", address, text]
                .map(str::to_string)
                .to_vec()
        };
        match self.send_fails_as_cli.borrow_mut().pop_front() {
            Some(SendFailure::Refused) => {
                return Err(Error::HcFailed {
                    args: args(),
                    stderr: "blocked (permission)\n".to_string(),
                });
            }
            Some(SendFailure::Unreadable) => {
                return Err(Error::HcOutput {
                    args: args(),
                    source: serde_json::from_str::<serde_json::Value>("not json").unwrap_err(),
                });
            }
            None => {}
        }
        if self.send_gone.get() {
            return Err(Error::HcFailed {
                args: vec!["send".to_string(), address.to_string()],
                stderr: r#"{"error":{"kind":"not_found"}}"#.to_string(),
            });
        }
        if self.refuse_send.get() || refusing > 0 {
            return Err(Error::HcFailed {
                args: vec!["send".to_string(), address.to_string()],
                stderr: "blocked".to_string(),
            });
        }
        self.at("before send");
        self.sent
            .borrow_mut()
            .push((address.to_string(), text.to_string()));
        self.at("after send");
        Ok(Typed {
            started: Some(!self.not_started.get()),
        })
    }

    fn start_send(&self, address: &str, text: &str) -> anyhow::Result<Box<dyn Sending + '_>> {
        self.send_starts.borrow_mut().push(text.to_string());
        Ok(Box::new(HeldSend {
            hc: self,
            address: address.to_string(),
            text: text.to_string(),
            looks: self.hold_sends.borrow_mut().pop_front().unwrap_or_default(),
            typed_while_waited: self.type_held_while_waited.get(),
            looked: false,
            over: false,
        }))
    }

    fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()> {
        if self.refuse_label.get() {
            return Err(Error::HcFailed {
                args: vec!["label".to_string(), address.to_string()],
                stderr: "no such terminal".to_string(),
            }
            .into());
        }
        self.labelled
            .borrow_mut()
            .push((address.to_string(), key.to_string(), value.to_string()));
        Ok(())
    }

    fn kill(&self, address: &str) -> Result<(), Error> {
        self.watch("kill");
        if self.refuse_kill.get() {
            return Err(Error::HcFailed {
                args: vec!["kill".to_string()],
                stderr: "the core stopped".to_string(),
            });
        }
        self.killed.borrow_mut().push(address.to_string());
        Ok(())
    }

    fn interrupt(&self, address: &str) -> anyhow::Result<()> {
        if let Some(path) = &self.read_on_interrupt {
            self.read_at_interrupt
                .borrow_mut()
                .push(std::fs::read_to_string(path).ok());
        }
        if self.refuse_interrupt.get() {
            return Err(Error::HcFailed {
                args: vec!["interrupt".to_string(), address.to_string()],
                stderr: "no such terminal".to_string(),
            }
            .into());
        }
        self.interrupted.borrow_mut().push(address.to_string());
        Ok(())
    }

    fn events(&self, _space: &str) -> anyhow::Result<Events> {
        let times = self.followed.get();
        self.followed.set(times + 1);
        if self.refuse_events.get() {
            return Err(Error::HcFailed {
                args: vec!["events".to_string()],
                stderr: "the core stopped".to_string(),
            }
            .into());
        }
        let events = if times == 0 {
            self.events.clone()
        } else {
            self.later_events
                .borrow_mut()
                .pop_front()
                .unwrap_or_default()
        };
        let lines = events.into_iter().zip(1..);
        Ok(Box::new(lines.map(|(event, number)| Line {
            raw: format!("line {number}"),
            event,
        })))
    }
}
