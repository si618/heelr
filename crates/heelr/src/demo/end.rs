//! `heelr demo end`: stops a demo's terminals and removes everything it wrote.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{SCHEMA, live_demo_terminal, recorded, remove, stop};
use crate::error::Error;
use crate::hc::{DEMO_SPACE, DEMO_SPACES, Hc};
use crate::publish_artifact;
use crate::state::{Space, demo_folder};

/// What `heelr demo end` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ended {
    pub schema: u32,
    pub space: String,
    /// The terminals it stopped.
    pub stopped: Vec<String>,
    /// The folder it removed.
    pub folder: PathBuf,
    /// The artifact the demo's drover published, which the CLI can't remove.
    pub artifact: Option<String>,
}

impl Ended {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let stopped = if self.stopped.is_empty() {
            "no terminal of it was live".to_string()
        } else {
            format!("stopped {}", self.stopped.join(", "))
        };
        let mut text = format!(
            "ended the demo in space {}: {stopped}, and removed {}",
            self.space,
            self.folder.display()
        );
        if let Some(url) = &self.artifact {
            text.push_str(&format!(
                "\nits artifact is still at {url}: delete it there if you don't want it"
            ));
        }
        text
    }
}

/// Ends the demo this machine runs, whatever space this runs in: stops the terminals a
/// demo started in either demo space, and removes the demo's folder and the file that
/// points each demo space at it, and in the space its record names when that's another.
/// It finds the demo without its record or either file, from its live terminals, so it
/// always clears one. The Herdr app closes the demo's space with its last terminal. The
/// terminal this runs in is left alone, even when the demo started it. A terminal that
/// can't be stopped leaves the demo's state where it is, so `heelr demo end` can run
/// again.
///
/// # Errors
///
/// Returns [`Error::NoDemo`] when no demo runs and none left a trace. Returns the error `hc`
/// reports when it can't list or stop a demo's terminal, and [`Error::State`] when the demo's files
/// can't be removed.
pub fn end(hc: &impl Hc, root: &Path) -> anyhow::Result<Ended> {
    let pointed: Vec<&str> = DEMO_SPACES
        .into_iter()
        .filter(|space| Space::own(root, space).is_ok_and(|own| own.demo_pointer().is_file()))
        .collect();
    let live = live_demo_terminal(hc)?;
    if pointed.is_empty() && live.is_none() && !demo_folder(root).exists() {
        return Err(Error::NoDemo.into());
    }
    // The demo's record names its space. One that can't be read is removed with the rest.
    let space_id = recorded(root)
        .ok()
        .flatten()
        .map(|running| running.space)
        .or_else(|| pointed.first().map(ToString::to_string))
        .or_else(|| live.map(|(space, _)| space.to_string()))
        .unwrap_or_else(|| DEMO_SPACE.to_string());

    // A record can name a space that isn't a demo space, so that space is cleared too.
    let spaces: Vec<&str> = Some(space_id.as_str())
        .filter(|space| !DEMO_SPACES.contains(space))
        .into_iter()
        .chain(DEMO_SPACES)
        .collect();

    let artifact = Space::own(root, &space_id)?
        .demo_pointer()
        .is_file()
        .then(|| Space::new(root, &space_id))
        .and_then(Result::ok)
        .and_then(|space| publish_artifact::setting(&space).ok())
        .and_then(|setting| setting.url);

    // A terminal that can't be stopped returns before the next space is tried and before
    // anything is removed, on purpose: the state stays, so running `end` again recovers.
    let mut stopped = Vec::new();
    for space in &spaces {
        stopped.extend(stop(hc, space, None)?);
    }
    for space in &spaces {
        remove(root, &Space::own(root, space)?)?;
    }

    Ok(Ended {
        schema: SCHEMA,
        space: space_id,
        stopped,
        folder: demo_folder(root),
        artifact,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use super::super::fixture::*;
    use super::*;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{Detail, ROLE_LABEL, SPACE_LABEL};
    use crate::publish_artifact::Setting;
    use crate::state::write_whole;

    #[test]
    fn end_stops_the_demos_terminals_in_the_space_and_removes_every_trace() {
        let root = tempfile::tempdir().unwrap();
        let own = Space::own(root.path(), "heelr-demo").unwrap();
        own.news().append(&"kept").unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let hc = hc_in_a_demo();

        let ended = end(&hc, root.path()).unwrap();

        assert_eq!(
            ended,
            Ended {
                schema: 1,
                space: "heelr-demo".to_string(),
                stopped: vec!["t5".to_string(), "t6".to_string()],
                folder: root.path().join("demo"),
                artifact: None,
            }
        );
        assert_eq!(*hc.killed.borrow(), ["t5", "t6"]);
        assert!(!root.path().join("demo").exists());
        assert!(!own.demo_pointer().exists());
        let space = Space::new(root.path(), "heelr-demo").unwrap();
        assert_eq!(space.demo(), None);
        assert_eq!(space.news().read::<String>().unwrap().records, ["kept"]);
        assert_eq!(
            ended.to_text(),
            format!(
                "ended the demo in space heelr-demo: stopped t5, t6, and removed {}",
                root.path().join("demo").display()
            )
        );
    }

    #[test]
    fn end_removes_the_folder_of_a_space_that_held_only_the_demo() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();

        end(&hc_in_a_demo(), root.path()).unwrap();

        let left: Vec<_> = fs::read_dir(root.path())
            .unwrap()
            .chain(fs::read_dir(root.path().join("spaces")).unwrap())
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["spaces"]);
    }

    #[test]
    fn end_leaves_the_terminal_it_runs_in_alone() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let mut hc = hc_in_a_demo();
        hc.own_address = Some("t6".to_string());

        let ended = end(&hc, root.path()).unwrap();

        assert_eq!(ended.stopped, ["t5"]);
    }

    #[test]
    fn end_gives_the_url_of_the_artifact_it_cannot_remove() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let url = "https://claude.ai/artifact/abc";
        Space::new(root.path(), "heelr-demo")
            .unwrap()
            .report_artifact()
            .append(&Setting {
                at: 1,
                on: true,
                url: Some(url.to_string()),
            })
            .unwrap();

        let ended = end(&hc_in_a_demo(), root.path()).unwrap();

        assert_eq!(ended.artifact.as_deref(), Some(url));
        assert!(
            ended.to_text().ends_with(
                "\nits artifact is still at https://claude.ai/artifact/abc: delete it there if you don't want it"
            ),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_refuses_when_no_demo_runs_and_stops_nothing() {
        let root = tempfile::tempdir().unwrap();
        let mut hc = hc();
        // An engineer's own herd in a demo space is no demo.
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "heelr-demo"), (ROLE_LABEL, "drover")],
        ));

        let result = end(&hc, root.path());

        assert_matches!(error_of(&result), Some(Error::NoDemo));
        assert_eq!(
            result.unwrap_err().to_string(),
            "no demo runs on this machine"
        );
        assert!(hc.killed.borrow().is_empty());
    }

    #[test]
    fn end_from_another_space_or_none_ends_the_demo() {
        for own_address in [Some("t1".to_string()), None] {
            let root = tempfile::tempdir().unwrap();
            start_in(&hc(), root.path(), options()).unwrap();
            let mut elsewhere = hc_in_a_demo();
            elsewhere.own_address = own_address;

            let ended = end(&elsewhere, root.path()).unwrap();

            assert_eq!(ended.space, "heelr-demo");
            assert_eq!(*elsewhere.killed.borrow(), ["t5", "t6"]);
            assert!(!root.path().join("demo").exists());
        }
    }

    #[test]
    fn end_ends_a_demo_in_the_space_its_record_names_and_in_both_demo_spaces() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let record = root.path().join("demo").join("demo.json");
        let moved = fs::read_to_string(&record)
            .unwrap()
            .replace("heelr-demo", "sp2");
        fs::write(&record, &moved).unwrap();
        let pointer = Space::own(root.path(), "sp2").unwrap().demo_pointer();
        write_whole(&pointer, &moved).unwrap();
        Space::new(root.path(), "sp2")
            .unwrap()
            .report_artifact()
            .append(&Setting {
                at: 1,
                on: true,
                url: Some("https://claude.ai/artifact/sp2".to_string()),
            })
            .unwrap();
        let hc = hc_in_a_demo();

        let ended = end(&hc, root.path()).unwrap();

        assert_eq!(ended.space, "sp2");
        assert_eq!(*hc.killed.borrow(), ["t7", "t5", "t6"]);
        assert!(!pointer.exists());
        assert_eq!(
            ended.artifact.as_deref(),
            Some("https://claude.ai/artifact/sp2")
        );
    }

    #[test]
    fn end_removes_a_demo_whose_record_cannot_be_read() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        fs::write(root.path().join("demo").join("demo.json"), "{").unwrap();
        let hc = hc_in_a_demo();

        end(&hc, root.path()).unwrap();

        assert_eq!(*hc.killed.borrow(), ["t5", "t6"]);
        assert!(!root.path().join("demo").exists());
    }

    #[test]
    fn end_removes_a_demo_whose_space_was_never_pointed_at_it() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let own = Space::own(root.path(), "heelr-demo").unwrap();
        fs::remove_file(own.demo_pointer()).unwrap();

        let ended = end(&hc(), root.path()).unwrap();

        assert!(ended.stopped.is_empty());
        assert!(!root.path().join("demo").exists());
        assert!(
            ended
                .to_text()
                .contains("no terminal of it was live, and removed"),
            "{}",
            ended.to_text()
        );
    }

    #[test]
    fn end_removes_a_demo_whose_pointer_cannot_be_read() {
        let root = tempfile::tempdir().unwrap();
        let pointer = Space::own(root.path(), "heelr-demo")
            .unwrap()
            .demo_pointer();
        write_whole(&pointer, "{\"space\":").unwrap();

        end(&hc(), root.path()).unwrap();

        assert!(!pointer.exists());
    }

    /// `hc` that can't stop the terminal `stubborn`. `gone` says that terminal ended on
    /// its own, so `hc` no longer knows it.
    struct Stubborn<'a> {
        hc: &'a FakeHc,
        stubborn: &'a str,
        gone: bool,
    }

    impl Hc for Stubborn<'_> {
        fn terminals_in_space(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.terminals_in_space(space)
        }

        fn app_terminals(&self, space: &str) -> Result<Vec<crate::hc::Listed>, Error> {
            self.hc.app_terminals(space)
        }

        fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<crate::hc::Listed>> {
            self.hc.run_terminals(run)
        }

        fn role_terminals(&self, role: &crate::hc::Role) -> anyhow::Result<Vec<crate::hc::Listed>> {
            self.hc.role_terminals(role)
        }

        fn terminal(&self, address: &str) -> Result<Detail, Error> {
            let tried = self
                .hc
                .killed
                .borrow()
                .iter()
                .any(|killed| killed == address);
            if self.gone && address == self.stubborn && tried {
                return self.hc.terminal("no such terminal");
            }
            self.hc.terminal(address)
        }

        fn own_address(&self) -> Option<&str> {
            self.hc.own_address()
        }

        fn templates(&self) -> Result<Vec<String>, Error> {
            self.hc.templates()
        }

        fn start(&self, launch: &crate::hc::Launch) -> Result<crate::hc::Started, Error> {
            self.hc.start(launch)
        }

        fn first_message(&self, template: &str, task: &str) -> Option<String> {
            self.hc.first_message(template, task)
        }

        fn run_program(&self, program: &crate::hc::Program) -> Result<crate::hc::Started, Error> {
            self.hc.run_program(program)
        }

        fn send(&self, address: &str, text: &str) -> Result<crate::hc::Typed, Error> {
            self.hc.send(address, text)
        }
        fn start_send(
            &self,
            address: &str,
            text: &str,
        ) -> anyhow::Result<Box<dyn crate::hc::Sending + '_>> {
            self.hc.start_send(address, text)
        }

        fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()> {
            self.hc.label(address, key, value)
        }

        fn interrupt(&self, address: &str) -> anyhow::Result<()> {
            self.hc.interrupt(address)
        }
        fn kill(&self, address: &str) -> Result<(), Error> {
            self.hc.kill(address)?;
            if address == self.stubborn {
                return Err(Error::HcFailed {
                    args: vec!["kill".to_string(), address.to_string()],
                    stderr: "couldn't stop it".to_string(),
                });
            }
            Ok(())
        }

        fn events(&self, space: &str) -> anyhow::Result<crate::hc::Events> {
            self.hc.events(space)
        }
    }

    #[test]
    fn end_stops_the_rest_and_keeps_the_demo_when_a_terminal_cannot_be_stopped() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let fake = hc_in_a_demo();
        let hc = Stubborn {
            hc: &fake,
            stubborn: "t5",
            gone: false,
        };

        let result = end(&hc, root.path());

        assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
        assert_eq!(*fake.killed.borrow(), ["t5", "t6"]);
        assert!(
            Space::new(root.path(), "heelr-demo")
                .unwrap()
                .demo()
                .is_some()
        );
    }

    #[test]
    fn end_counts_a_terminal_that_ended_on_its_own_as_stopped() {
        let root = tempfile::tempdir().unwrap();
        start_in(&hc(), root.path(), options()).unwrap();
        let fake = hc_in_a_demo();
        let hc = Stubborn {
            hc: &fake,
            stubborn: "t5",
            gone: true,
        };

        let ended = end(&hc, root.path()).unwrap();

        assert_eq!(ended.stopped, ["t6"]);
        assert!(!root.path().join("demo").exists());
    }
}
