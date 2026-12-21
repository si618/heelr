//! Stands in for a coding agent in a terminal that `hc` runs. See the library.

use std::env;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

use heelr_fake_agent::{Messages, World, play, shown};

// Windows turns the console's echo off through `windows-sys`, which has no safe call for it.
#[cfg_attr(
    windows,
    expect(unsafe_code, reason = "the Windows console API is FFI")
)]
mod echo;

struct Terminal<I> {
    input: Messages<I>,
}

impl<I: BufRead> World for Terminal<I> {
    fn next_message(&mut self) -> Option<String> {
        let message = self.input.next_message()?;
        // The terminal doesn't echo what's sent to it, so the agent shows it.
        self.print(&shown(&message));
        Some(message)
    }

    fn print(&mut self, text: &str) {
        let mut out = io::stdout().lock();
        // A terminal that has gone takes the program with it, so nothing is left to tell.
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }

    fn sleep(&mut self, ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }

    fn run(&mut self, argv: &[String], folder: &Path) -> Result<(), String> {
        let line = argv.join(" ");
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| "a run step names no program".to_string())?;
        let status = Command::new(program)
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .status()
            .map_err(|error| format!("`{line}` didn't start: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("`{line}` failed: {status}"))
        }
    }

    fn output(&mut self, argv: &[String], folder: &Path) -> Result<String, String> {
        let line = argv.join(" ");
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| "a run step names no program".to_string())?;
        let output = Command::new(program)
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| format!("`{line}` didn't start: {error}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(format!("`{line}` failed: {}", output.status))
        }
    }
}

fn main() -> ExitCode {
    let base = match env::current_dir() {
        Ok(base) => base,
        Err(error) => {
            eprintln!("heelr-fake-agent: the folder it started in can't be read: {error}");
            return ExitCode::FAILURE;
        }
    };
    echo::off();
    let mut terminal = Terminal {
        input: Messages::new(io::stdin().lock()),
    };
    play(&mut terminal, &base);
    ExitCode::SUCCESS
}
