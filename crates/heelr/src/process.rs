//! How Heelr gives its place in a terminal to another program, and which file is a program,
//! which differ by platform.

use std::io;
use std::path::Path;
use std::process::Command;

/// Runs `command` in place of this program, with this one's terminal, folder, and
/// environment. It returns only when the program didn't start, with the reason.
#[cfg(unix)]
pub fn replace_with(command: &mut Command) -> io::Error {
    use std::os::unix::process::CommandExt;

    command.exec()
}

/// Runs `command` in place of this program, with this one's terminal, folder, and
/// environment. It returns only when the program didn't start, with the reason. Windows can't
/// replace a process, so this one waits for the program, and then ends with its exit code.
#[cfg(windows)]
pub fn replace_with(command: &mut Command) -> io::Error {
    // Ctrl+C reaches every program on the console. It's the agent's to act on, and this one
    // has to outlive it to return its exit code. Without the handler the agent still runs.
    let _ = ctrlc::set_handler(|| {});
    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => error,
    }
}

/// Whether `file` is a file this platform can run, which on Unix has an execute permission.
/// Windows has no such permission.
pub(crate) fn can_run(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        file.metadata()
            .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    file.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arguments that make this test program run its test `name` alone.
    fn only(name: &str) -> [String; 4] {
        let (_, module) = module_path!().split_once("::").unwrap();
        [
            "--ignored".to_string(),
            "--exact".to_string(),
            "--nocapture".to_string(),
            format!("{module}::{name}"),
        ]
    }

    fn this_test_program(name: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(only(name));
        command
    }

    /// Not a test of its own: the program that `replaces_itself` runs in its place.
    #[test]
    #[ignore = "a helper that ends with an exit code"]
    fn ends_with_7() {
        std::process::exit(7);
    }

    /// Not a test of its own: a program that gives its place to `ends_with_7`.
    #[test]
    #[ignore = "a helper that another test starts"]
    fn replaces_itself() {
        let error = replace_with(&mut this_test_program("ends_with_7"));

        panic!("{error}");
    }

    #[test]
    fn replace_with_ends_with_the_exit_code_of_the_program() {
        let status = this_test_program("replaces_itself")
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();

        assert_eq!(status.code(), Some(7));
    }

    #[test]
    fn replace_with_returns_the_reason_when_the_program_is_not_found() {
        let error = replace_with(&mut Command::new("heelr-no-such-program"));

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
