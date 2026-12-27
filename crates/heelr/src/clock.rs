//! The time, for a step that takes long enough that its start isn't when each thing in it happened.

/// Gives the time in milliseconds since the Unix epoch, each time it's asked.
pub trait Clock {
    /// The time as it's asked.
    fn now(&self) -> u64;
}

impl<F: Fn() -> u64> Clock for F {
    fn now(&self) -> u64 {
        self()
    }
}

/// A clock that stands still, for a step whose length doesn't matter.
impl Clock for u64 {
    fn now(&self) -> u64 {
        *self
    }
}
