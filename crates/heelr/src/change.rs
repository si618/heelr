//! The kind of change a review reads. It says who can change the code, who answers a
//! question, and what finishing the review does. Nothing else asks which kind it is.

/// A change under review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// The work of a run, which its worker can change.
    Run,
}

impl Change {
    /// The heading over what goes to the author when the engineer finishes.
    pub(crate) const fn destination(self) -> &'static str {
        match self {
            Self::Run => "For the worker",
        }
    }

    /// What the button that finishes round `n` says, with `fixes` to send.
    pub(crate) fn button(self, fixes: usize, n: u32) -> String {
        match (self, fixes) {
            (Self::Run, 0) => format!("Approve round {n}"),
            (Self::Run, 1) => "Send 1 fix".to_string(),
            (Self::Run, fixes) => format!("Send {fixes} fixes"),
        }
    }

    /// What finishing round `n` leads to, with `fixes` to send.
    pub(crate) fn outcome(self, fixes: usize, n: u32) -> String {
        match (self, fixes) {
            (Self::Run, 0) => "The run is approved, and nothing is pushed or merged".to_string(),
            (Self::Run, _) => format!("The worker makes the fixes and delivers round {}", n + 1),
        }
    }
}
