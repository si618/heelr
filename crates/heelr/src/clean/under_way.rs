//! Whether `heelr clean --yes` runs in a space now, and how the last one that failed there
//! ended. A removal can outlive whatever started it: the `heelr-clean` dialog can close
//! while one runs, and the next dialog has only the CLI to ask.
//!
//! A removal locks the space's `clean.lock` from before it looks until it ends. The file
//! holds nothing unless the last removal failed or was stopped, and then it says why.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::time::{Duration, Instant};

use crate::error::Error;
use crate::state::Space;

/// What the file says while a removal runs, so it's what's left when one is stopped.
const STOPPED: &str = "it was stopped before it finished";

/// How long [`find`] tries for the lock before it says a removal runs. A process another
/// one starts holds a copy of its open files, and so its locks, until the program it runs
/// starts, which takes far less.
const TRIED: Duration = Duration::from_millis(250);

/// A removal's hold on its space, which ends when this is dropped.
pub(super) struct Removing<'a> {
    space: &'a Space,
    file: File,
}

impl<'a> Removing<'a> {
    /// Waits until no other removal and no list runs in `space`, and keeps them out.
    pub(super) fn hold(space: &'a Space) -> Result<Self, Error> {
        let held = || -> io::Result<File> {
            fs::create_dir_all(space.dir())?;
            let file = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(space.clean_lock())?;
            file.lock()?;
            Ok(file)
        };
        let file = held().map_err(|source| failed(space, source))?;
        Ok(Self { space, file })
    }

    /// Runs `remove`, and records how it ended when it fails or is stopped.
    pub(super) fn run<T>(mut self, remove: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
        self.say(STOPPED)?;
        let result = remove();
        let why = result.as_ref().err().map(Error::to_string);
        let said = self.say(why.as_deref().unwrap_or_default());
        // The removal's own error says more than one about its record.
        let value = result?;
        said?;
        Ok(value)
    }

    fn say(&mut self, why: &str) -> Result<(), Error> {
        let file = &mut self.file;
        file.set_len(0)
            .and_then(|()| file.rewind())
            .and_then(|()| file.write_all(why.as_bytes()))
            .map_err(|source| failed(self.space, source))
    }
}

/// What a list finds of the removals in its space.
pub(super) enum UnderWay {
    /// One runs now.
    Running,
    /// None runs, and none starts until this is dropped.
    Ended {
        /// Why the last one failed, when it did.
        failed: Option<String>,
        /// Holds removals off while the list is made. `None` in a space that never had one.
        _hold: Option<File>,
    },
}

/// Looks for a removal in `space`, without waiting for one to end.
pub(super) fn find(space: &Space) -> Result<UnderWay, Error> {
    let mut file = match File::open(space.clean_lock()) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(UnderWay::Ended {
                failed: None,
                _hold: None,
            });
        }
        Err(source) => return Err(failed(space, source)),
    };
    let tried = Instant::now();
    loop {
        match file.try_lock_shared() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if tried.elapsed() < TRIED => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => return Ok(UnderWay::Running),
            Err(TryLockError::Error(source)) => return Err(failed(space, source)),
        }
    }
    let mut why = String::new();
    file.read_to_string(&mut why)
        .map_err(|source| failed(space, source))?;
    Ok(UnderWay::Ended {
        failed: (!why.is_empty()).then_some(why),
        _hold: Some(file),
    })
}

fn failed(space: &Space, source: io::Error) -> Error {
    Error::State {
        path: space.clean_lock(),
        source,
    }
}
