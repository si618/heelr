//! The watcher's `hc`, which records in `watcher-heartbeat` that the watcher works after
//! each call, whatever the call gives back. A command that finds the record old takes the
//! watcher as stuck, so a watcher making call after slow call isn't taken as stuck.

use crate::error::Error;
use crate::hc::{Detail, Events, Hc, Launch, Listed, Program, Role, Sending, Started, Typed};
use crate::run;
use crate::state::{Space, write_whole};

/// Records in `folder`'s `watcher-heartbeat` that the watcher works now. It reads the
/// system's clock, which is the one a command compares the record with.
pub(super) fn record(folder: &Space) -> anyhow::Result<()> {
    Ok(write_whole(
        &folder.watcher_heartbeat(),
        &run::now().to_string(),
    )?)
}

/// `hc`, recording that the watcher of `folder` works after each call. A record that fails
/// is said by the next event's, which writes the same file.
pub(super) struct Alive<'a, H> {
    pub hc: &'a H,
    pub folder: &'a Space,
}

impl<H: Hc> Alive<'_, H> {
    fn after<T, E>(&self, result: Result<T, E>) -> Result<T, E> {
        let _ = record(self.folder);
        result
    }
}

impl<H: Hc> Hc for Alive<'_, H> {
    fn terminals_in_space(&self, space: &str) -> Result<Vec<Listed>, Error> {
        self.after(self.hc.terminals_in_space(space))
    }

    fn app_terminals(&self, space: &str) -> Result<Vec<Listed>, Error> {
        self.after(self.hc.app_terminals(space))
    }

    fn terminal(&self, address: &str) -> Result<Detail, Error> {
        self.after(self.hc.terminal(address))
    }

    fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<Listed>> {
        self.after(self.hc.run_terminals(run))
    }

    fn role_terminals(&self, role: &Role) -> anyhow::Result<Vec<Listed>> {
        self.after(self.hc.role_terminals(role))
    }

    fn review_terminals(&self, worktree: &str) -> Result<Vec<Listed>, Error> {
        self.after(self.hc.review_terminals(worktree))
    }

    fn live_terminals(&self) -> Result<Vec<Listed>, Error> {
        self.after(self.hc.live_terminals())
    }

    fn own_address(&self) -> Option<&str> {
        self.hc.own_address()
    }

    fn templates(&self) -> Result<Vec<String>, Error> {
        self.after(self.hc.templates())
    }

    fn start(&self, launch: &Launch) -> Result<Started, Error> {
        self.after(self.hc.start(launch))
    }

    fn first_message(&self, template: &str, task: &str) -> Option<String> {
        self.hc.first_message(template, task)
    }

    fn run_program(&self, program: &Program) -> Result<Started, Error> {
        self.after(self.hc.run_program(program))
    }

    fn send(&self, address: &str, text: &str) -> Result<Typed, Error> {
        self.after(self.hc.send(address, text))
    }

    fn start_send(&self, address: &str, text: &str) -> anyhow::Result<Box<dyn Sending + '_>> {
        self.after(self.hc.start_send(address, text))
    }

    fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()> {
        self.after(self.hc.label(address, key, value))
    }

    fn kill(&self, address: &str) -> Result<(), Error> {
        self.after(self.hc.kill(address))
    }

    fn interrupt(&self, address: &str) -> anyhow::Result<()> {
        self.after(self.hc.interrupt(address))
    }

    fn events(&self, space: &str) -> anyhow::Result<Events> {
        self.after(self.hc.events(space))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::FakeHc;

    /// Whether `folder`'s record exists, removing it so the next call writes it again.
    fn taken(folder: &Space) -> bool {
        std::fs::remove_file(folder.watcher_heartbeat()).is_ok()
    }

    #[test]
    fn alive_records_after_each_call_whatever_it_gives_back() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let fake = FakeHc::default();
        fake.refuse_kill.set(true);
        let hc = Alive {
            hc: &fake,
            folder: &folder,
        };
        let before = run::now();

        let listed = hc.terminals_in_space("sp1").is_ok();
        let after_listing = std::fs::read_to_string(folder.watcher_heartbeat()).unwrap();
        let after_listing_taken = taken(&folder);
        let killed = hc.kill("t1").is_ok();
        let after_kill = taken(&folder);
        let _ = hc.own_address();
        let after_own_address = taken(&folder);

        assert!(listed);
        assert!(
            after_listing.parse::<u64>().unwrap() >= before,
            "{after_listing}"
        );
        assert!(after_listing_taken);
        assert!(!killed);
        assert!(after_kill, "a call that fails is still a call");
        assert!(!after_own_address, "own_address asks `hc` nothing");
    }
}
