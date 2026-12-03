//! The terminal's echo, which is the one thing here that differs by platform.
//!
//! A terminal in line mode prints what's typed into it. `hc` sends a message as a
//! bracketed paste, so the echo shows the message between the paste's marks, `^[[200~`
//! and `^[[201~`. A coding agent turns the echo off and draws its input itself, and so
//! does the fake agent.

/// Stops the terminal printing what's sent to it. It does nothing when the input isn't
/// a terminal, as in a test.
#[cfg(unix)]
pub fn off() {
    use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};

    let input = std::io::stdin();
    let Ok(mut modes) = tcgetattr(&input) else {
        return;
    };
    modes.local_modes.remove(LocalModes::ECHO);
    let _ = tcsetattr(&input, OptionalActions::Now, &modes);
}

/// Stops the console printing what's sent to it. It does nothing when the input isn't
/// a console, as in a test.
#[cfg(windows)]
pub fn off() {
    use windows_sys::Win32::System::Console::{
        ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
    };

    // SAFETY: the three calls take a handle and a pointer to a local `u32`, and each
    // reports a handle that isn't a console by failing.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(input, &raw mut mode) != 0 {
            SetConsoleMode(input, mode & !ENABLE_ECHO_INPUT);
        }
    }
}

#[cfg(not(any(unix, windows)))]
pub fn off() {}
