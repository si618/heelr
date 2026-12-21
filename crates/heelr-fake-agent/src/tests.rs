//! The fake agent's tests. Most play a scenario in a world that records what the agent
//! does, and the modules sort them by the part they cover.

use std::collections::VecDeque;

use super::*;

mod apology;
mod messages;
mod news;
mod playing;
mod scenarios;
mod status;

/// A world that records what the agent does, and hands it `messages` in order.
#[derive(Default)]
struct FakeWorld {
    messages: VecDeque<String>,
    printed: Vec<String>,
    slept: Vec<u64>,
    ran: Vec<Vec<String>>,
    /// The folder each program ran in.
    ran_in: Vec<PathBuf>,
    /// The program that fails when it runs.
    failing: Option<String>,
    /// What a program prints when the agent asks for its output.
    prints: String,
    /// What each `heelr news read` prints, in turn. Once it's empty, it prints `prints`.
    news: VecDeque<String>,
}

impl World for FakeWorld {
    fn next_message(&mut self) -> Option<String> {
        self.messages.pop_front()
    }

    fn print(&mut self, text: &str) {
        self.printed.push(text.to_string());
    }

    fn sleep(&mut self, ms: u64) {
        self.slept.push(ms);
    }

    fn run(&mut self, argv: &[String], folder: &Path) -> Result<(), String> {
        self.ran.push(argv.to_vec());
        self.ran_in.push(folder.to_path_buf());
        if self.failing.as_ref() == argv.first() {
            return Err(format!("`{}` failed", argv.join(" ")));
        }
        Ok(())
    }

    fn output(&mut self, argv: &[String], folder: &Path) -> Result<String, String> {
        self.run(argv, folder)?;
        if argv == ["heelr", "news", "read"]
            && let Some(news) = self.news.pop_front()
        {
            return Ok(news);
        }
        Ok(self.prints.clone())
    }
}

impl FakeWorld {
    /// The states it reported, in order, each with its message when it has one.
    fn states(&self) -> Vec<String> {
        self.printed
            .iter()
            .filter_map(|text| {
                text.strip_prefix("\x1b]7501;state=")?
                    .strip_suffix("\x1b\\")
            })
            .map(|fields| fields.replace(":app=fake-agent", ""))
            .collect()
    }

    /// The lines it said, without the one it opens with.
    fn said(&self) -> Vec<&str> {
        self.printed
            .iter()
            .filter_map(|text| text.strip_suffix("\r\n"))
            .skip(1)
            .collect()
    }
}
