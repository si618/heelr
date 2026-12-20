//! The line on its way to the drover. `hc` holds a send while the engineer has an
//! unfinished draft in the drover's terminal, for up to herdr-core's `draft_wait`, and types
//! it once they send or clear the draft. The watcher leaves a held line with `hc` and works
//! on, so there's no try that ends early and no second copy of a line `hc` already typed.

use std::time::Duration;

use crate::error::Error;
use crate::hc::{Hc, Sending};
use crate::publish_artifact::Request;

/// How long the watcher waits for a line to go before it leaves it with `hc`, and for a held
/// line to go once the drover's status changes. An agent at an empty prompt takes a line in
/// about half a second, so several pieces of news follow each other in one go.
pub(super) const BRIEF: Duration = Duration::from_secs(1);

/// What a line to the drover is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Carried {
    /// The nudge that says news waits, which the watcher asked `hc` to send at `at`.
    Nudge { at: u64 },
    /// A request to publish the progress report. `changed` says the page was rendered again
    /// while `hc` held the request.
    Publish { request: Request, changed: bool },
}

/// A line `hc` has that it hasn't typed yet, as far as the watcher knows.
struct Held<'h> {
    drover: String,
    carried: Carried,
    sending: Box<dyn Sending + 'h>,
}

/// The line `hc` holds for the drover. There's one at a time, so the drover gets its lines
/// in order.
#[derive(Default)]
pub(super) struct Outbox<'h> {
    held: Option<Held<'h>>,
}

impl<'h> Outbox<'h> {
    /// Whether `hc` holds a line, so nothing else is sent yet.
    pub(super) const fn is_holding(&self) -> bool {
        self.held.is_some()
    }

    /// Sends `drover` a line, and says whether it went. When it didn't, `hc` holds it, and
    /// [`Outbox::ended`] says what came of it later.
    pub(super) fn send(
        &mut self,
        hc: &'h impl Hc,
        drover: &str,
        text: &str,
        carried: Carried,
    ) -> Result<bool, Error> {
        let mut sending = hc.start_send(drover, text)?;
        if let Some(ended) = sending.ended(BRIEF) {
            return ended.map(|_| true);
        }
        self.held = Some(Held {
            drover: drover.to_string(),
            carried,
            sending,
        });
        Ok(false)
    }

    /// What came of the line `hc` held, with the drover it was for, once it's known, waiting
    /// up to `wait` for it.
    pub(super) fn ended(&mut self, wait: Duration) -> Option<(String, Carried, Result<(), Error>)> {
        let ended = self.held.as_mut()?.sending.ended(wait)?;
        let held = self.held.take()?;
        Some((held.drover, held.carried, ended.map(|_| ())))
    }

    /// Cancels a line held for any terminal but `drover`, so it can go to the space's
    /// drover as it is now. A nudge `hc` held was never typed, so it's still owed.
    pub(super) fn keep_for(&mut self, drover: Option<&str>) {
        if self
            .held
            .as_ref()
            .is_some_and(|held| Some(held.drover.as_str()) != drover)
        {
            self.held = None;
        }
    }

    /// Whether the line `hc` holds is a nudge.
    pub(super) const fn holds_nudge(&self) -> bool {
        matches!(
            &self.held,
            Some(Held {
                carried: Carried::Nudge { .. },
                ..
            })
        )
    }

    /// Cancels the nudge that `hc` holds, and returns the drover it was for. A held request
    /// to publish stays.
    pub(super) fn cancel_nudge(&mut self) -> Option<String> {
        if !self.holds_nudge() {
            return None;
        }
        self.held.take().map(|held| held.drover)
    }

    /// The request to publish that `hc` holds, if the line it holds is one.
    pub(super) const fn held_request(&self) -> Option<&Request> {
        match &self.held {
            Some(Held {
                carried: Carried::Publish { request, .. },
                ..
            }) => Some(request),
            _ => None,
        }
    }

    /// Cancels the request to publish that `hc` holds, and returns the drover it was for.
    /// A held nudge stays.
    pub(super) fn cancel_request(&mut self) -> Option<String> {
        self.held_request()?;
        self.held.take().map(|held| held.drover)
    }

    /// Notes that the page was rendered again, for a request that `hc` holds.
    pub(super) fn page_changed(&mut self) {
        if let Some(Held {
            carried: Carried::Publish { changed, .. },
            ..
        }) = &mut self.held
        {
            *changed = true;
        }
    }
}
