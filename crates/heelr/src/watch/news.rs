//! The news of a run: what changed for it, as the watcher records it in `news.jsonl`.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Tells the drover to run `heelr news read`, without carrying any news.
pub const NUDGE: &str = "run `heelr news read`";

/// What changed for a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "NewsKind"))]
pub enum Kind {
    /// The run is ready for the engineer. Its worker ended its turn after `heelr run deliver`
    /// passed the repository's checks, and its review, when it has one, found nothing the
    /// worker must fix.
    Ready,
    /// The worker ended its turn after `heelr run deliver`, and the run's review starts.
    Reviewing,
    /// The run's review stopped with findings that nobody is fixing, so the engineer
    /// decides: its rounds ran out, a round couldn't be read, or its reviewer stopped before
    /// it said it was done.
    ReviewStopped,
    /// The worker ended its turn without `heelr run deliver`: it asks something,
    /// stopped early, or finished a run that only reads, whose report is ready.
    TurnEnded,
    /// The worker is blocked on a permission, a question, or a sign-in.
    NeedsYou,
    /// The worker reported an error, or its program ended before the run was ready.
    Failed,
    /// The worker went back to work after one of the other three.
    WorkingAgain,
    /// The engineer approved the latest round of the run's review, so the run waits on
    /// nobody.
    Approved,
    /// A finding was confirmed after the engineer approved the round it's on, so the run
    /// waits on them again. The approval stays in the review's log.
    ConfirmedLate,
    /// A verifier couldn't tell on a finding, so it waits for the engineer while the worker has
    /// the round's others to fix. The run's review goes on, so what its last news said still holds.
    Unsettled,
    /// The engineer asked for changes on a round of the run's review, so the run waits on
    /// its worker.
    ChangesRequested,
    /// The engineer sent the worker of a run that was ready, approved, or whose review
    /// stopped something to act on, such as what to leave as it is. The run waits on its
    /// worker until its next news.
    WorkSent,
    /// The drover ran `heelr run done` when the engineer said the run's work was accepted,
    /// merged, or dropped. The run is over, waits on nobody, and its worker's terminal was
    /// ended after this was recorded.
    Done,
    /// The space's drover ended: its program exited or crashed, or its terminal went. It's
    /// no run's news, so its `run` is empty and its `address` is the drover's terminal. The
    /// next drover is sent it.
    DroverEnded,
    /// A setting at the user or the session level changed since the space's last-seen copy,
    /// a space's own file isn't settings, or writing that file afresh dropped a value. A
    /// change its log doesn't record says so. A profile file in `agents/` that was added,
    /// changed, or removed is this kind too. It's no run's news, so its `run` and `address`
    /// are empty, and its `detail` names the key, the level, and the values, or the profile
    /// file and what happened to it. Only the log takes it.
    Setting,
}

impl Kind {
    /// Whether the drover is nudged for this news, and reads it. The rest only updates the
    /// log.
    pub const fn needs_judgement(self) -> bool {
        !matches!(
            self,
            Self::WorkingAgain | Self::Reviewing | Self::Done | Self::Setting
        )
    }

    /// Whether it only says that the worker's turn began, stopped, or ended without a delivery.
    /// Changes the engineer asked for stay asked for through it.
    pub(crate) const fn is_of_a_turn(self) -> bool {
        matches!(
            self,
            Self::WorkingAgain | Self::NeedsYou | Self::TurnEnded | Self::Failed
        )
    }

    /// Whether a run with this news can still wait on its worker. The engineer's approval, and the
    /// run's end, settle what the worker said.
    pub(crate) const fn is_open_to_the_worker(self) -> bool {
        !matches!(self, Self::Approved | Self::ConfirmedLate | Self::Done)
    }

    /// Whether the run's work is delivered, so a turn after this waits to end before it's news.
    /// One that changes nothing makes none, or after `WorkSent`, what the run was before.
    pub(crate) const fn outlasts_a_quiet_turn(self) -> bool {
        matches!(
            self,
            Self::Ready
                | Self::Reviewing
                | Self::ReviewStopped
                | Self::Approved
                | Self::ConfirmedLate
                | Self::WorkSent
        )
    }
}

/// One status change the watcher recorded, as a line of `news.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct News {
    /// When the watcher saw it, in milliseconds since the Unix epoch.
    pub at: u64,
    pub kind: Kind,
    pub run: String,
    /// The worker's terminal, or the drover's for `drover-ended`.
    pub address: String,
    /// What a blocked worker waits for, or how a failed worker or the drover ended.
    pub detail: Option<String>,
}

impl News {
    /// The news that the drover in terminal `address` ended, as `detail` says.
    pub fn drover_ended(at: u64, address: &str, detail: String) -> Self {
        Self {
            at,
            kind: Kind::DroverEnded,
            run: String::new(),
            address: address.to_string(),
            detail: Some(detail),
        }
    }

    /// The news of a setting, as `detail` says it.
    pub fn setting(at: u64, detail: String) -> Self {
        Self {
            at,
            kind: Kind::Setting,
            run: String::new(),
            address: String::new(),
            detail: Some(detail),
        }
    }

    /// Whether it's the news that the run's worker ended its turn after `heelr run deliver`.
    /// Ready news with a detail is of a review that ended, or of a turn that left the work
    /// as it was delivered, and neither is a delivery to review.
    pub fn is_delivery(&self) -> bool {
        self.kind == Kind::Ready && self.detail.is_none()
    }

    /// Whether it settles a finding confirmed after its run's approval: a delivery, a verdict, or
    /// the run's end. A review that ends doesn't, because it might be the approved round's.
    pub(crate) fn settles_late(&self) -> bool {
        self.is_delivery()
            || matches!(
                self.kind,
                Kind::Reviewing | Kind::Approved | Kind::ChangesRequested | Kind::Done
            )
    }

    /// Whether it's a run's news. The drover's end is the one piece that isn't.
    pub fn is_of_run(&self) -> bool {
        !matches!(self.kind, Kind::DroverEnded | Kind::Setting)
    }

    /// The line that tells a person or the drover what happened.
    pub fn to_text(&self) -> String {
        if self.kind == Kind::Setting {
            return format!("setting: {}", self.detail.as_deref().unwrap_or_default());
        }
        if self.kind == Kind::DroverEnded {
            let mut text = format!("the drover in terminal {} ended", self.address);
            if let Some(detail) = &self.detail {
                let _ = write!(text, ": {detail}");
            }
            return text;
        }
        let (what, how) = match self.kind {
            Kind::Ready => ("is ready", ""),
            Kind::Reviewing => ("was delivered", ", and its review starts"),
            Kind::ReviewStopped => ("needs you", ""),
            Kind::TurnEnded => ("ended its turn", " without `heelr run deliver`"),
            Kind::NeedsYou => ("needs you", ""),
            Kind::Failed => ("failed", ""),
            Kind::WorkingAgain => ("is working again", ""),
            Kind::Approved => ("was approved", ""),
            Kind::ConfirmedLate | Kind::Unsettled => ("needs you", ""),
            Kind::ChangesRequested => ("has changes to make", ""),
            Kind::WorkSent => ("has work again", ""),
            Kind::Done => ("is done", ""),
            // Said above, because each names no run.
            Kind::DroverEnded | Kind::Setting => ("", ""),
        };
        let mut text = format!(
            "run `{}` {what} in terminal {}{how}",
            self.run, self.address
        );
        if let Some(detail) = &self.detail {
            let _ = write!(text, ": {detail}");
        }
        text
    }

    /// The id that names this piece of news to the drover: eight hexadecimal digits of the
    /// FNV-1a hash of its line in `news.jsonl`. `heelr news read` and `heelr news wait` both
    /// print it, so a drover can tell a piece it has handled.
    ///
    /// # Panics
    ///
    /// Panics if the news can't be serialised to JSON, which can't happen: every field is a plain
    /// string, number, or enum.
    pub fn id(&self) -> String {
        let line = serde_json::to_string(self).expect("news should always serialise");
        let hash = line.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        format!("{hash:08x}")
    }

    /// The line `heelr news read` and `heelr news wait` print for it, with its id.
    pub fn to_message(&self) -> String {
        format!("heelr news {}: {}", self.id(), self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch::fixture::*;

    #[test]
    fn news_serialises_its_kind_in_kebab_case() {
        let json = serde_json::to_string(&news(Kind::NeedsYou, Some("question"))).unwrap();

        assert_eq!(
            json,
            r#"{"at":5,"kind":"needs-you","run":"fix-anchors","address":"t2","detail":"question"}"#
        );
    }

    #[test]
    fn id_is_the_fnv_1a_hash_of_the_news_line() {
        let ready = news(Kind::Ready, None);
        let line = serde_json::to_string(&ready).unwrap();

        let id = ready.id();

        assert_eq!(
            line,
            r#"{"at":5,"kind":"ready","run":"fix-anchors","address":"t2","detail":null}"#
        );
        assert_eq!(id, "5746d915");
    }

    #[test]
    fn id_differs_for_news_that_differs_only_in_its_time() {
        let first = news(Kind::Ready, None);
        let later = News {
            at: 6,
            ..first.clone()
        };

        assert_ne!(first.id(), later.id());
    }

    #[test]
    fn to_message_starts_with_the_news_prefix_and_its_id() {
        let ready = news(Kind::Ready, None);

        let message = ready.to_message();

        assert_eq!(
            message,
            format!(
                "heelr news {}: run `fix-anchors` is ready in terminal t2",
                ready.id()
            )
        );
    }

    #[test]
    fn without_ids_takes_out_only_an_id() {
        let text = "heelr news 0a1b2c3d: run `a` is ready\nheelr news about x\nheelr news 0a1b2c3de: y\nheelr news zzzzzzzz: y";

        let stripped = without_ids(text);

        assert_eq!(
            stripped,
            "heelr news: run `a` is ready\nheelr news about x\nheelr news 0a1b2c3de: y\nheelr news zzzzzzzz: y"
        );
    }

    #[test]
    fn to_message_names_the_run_after_the_news_prefix() {
        let ready = without_ids(&news(Kind::Ready, None).to_message());
        let failed = without_ids(&news(Kind::Failed, Some("exited with code 3")).to_message());

        assert_eq!(
            ready,
            "heelr news: run `fix-anchors` is ready in terminal t2"
        );
        assert_eq!(
            failed,
            "heelr news: run `fix-anchors` failed in terminal t2: exited with code 3"
        );
    }

    #[test]
    fn to_text_says_a_turn_ended_without_run_deliver() {
        let text = news(Kind::TurnEnded, None).to_text();
        let json = serde_json::to_string(&news(Kind::TurnEnded, None)).unwrap();

        assert_eq!(
            text,
            "run `fix-anchors` ended its turn in terminal t2 without `heelr run deliver`"
        );
        assert!(json.contains(r#""kind":"turn-ended""#), "{json}");
    }

    #[test]
    fn only_working_again_stays_out_of_the_drovers_terminal() {
        let sent: Vec<_> = [
            Kind::Ready,
            Kind::TurnEnded,
            Kind::NeedsYou,
            Kind::Failed,
            Kind::WorkingAgain,
        ]
        .into_iter()
        .filter(|kind| kind.needs_judgement())
        .collect();

        assert_eq!(
            sent,
            [Kind::Ready, Kind::TurnEnded, Kind::NeedsYou, Kind::Failed]
        );
    }

    #[test]
    fn to_text_says_a_run_was_delivered_and_its_review_starts() {
        let text = news(Kind::Reviewing, None).to_text();

        assert_eq!(
            text,
            "run `fix-anchors` was delivered in terminal t2, and its review starts"
        );
    }

    #[test]
    fn to_text_says_a_run_needs_the_engineer_when_its_review_stopped() {
        let text = news(Kind::ReviewStopped, Some("its rounds ran out")).to_text();

        assert_eq!(
            text,
            "run `fix-anchors` needs you in terminal t2: its rounds ran out"
        );
    }

    #[test]
    fn needs_judgement_is_so_for_a_review_that_ended_and_not_for_one_that_starts() {
        let sent: Vec<bool> = [Kind::Reviewing, Kind::ReviewStopped, Kind::Ready]
            .into_iter()
            .map(Kind::needs_judgement)
            .collect();

        assert_eq!(sent, [false, true, true]);
    }

    #[test]
    fn kind_is_written_to_the_log_in_kebab_case() {
        let written: Vec<String> = [
            Kind::Reviewing,
            Kind::ReviewStopped,
            Kind::Approved,
            Kind::ChangesRequested,
        ]
        .iter()
        .map(|kind| serde_json::to_string(kind).unwrap())
        .collect();

        assert_eq!(
            written,
            [
                "\"reviewing\"",
                "\"review-stopped\"",
                "\"approved\"",
                "\"changes-requested\""
            ]
        );
    }

    #[test]
    fn to_message_tells_the_drover_what_the_engineer_decided() {
        let approved =
            without_ids(&news(Kind::Approved, Some("the engineer approved round 2")).to_message());
        let changes = news(Kind::ChangesRequested, Some("the engineer asked")).to_text();

        assert_eq!(
            approved,
            "heelr news: run `fix-anchors` was approved in terminal t2: the engineer approved round 2"
        );
        assert_eq!(
            changes,
            "run `fix-anchors` has changes to make in terminal t2: the engineer asked"
        );
    }

    #[test]
    fn done_is_written_in_kebab_case_and_never_sent_to_the_drover() {
        let done = news(Kind::Done, None);

        let json = serde_json::to_string(&done).unwrap();

        assert!(json.contains(r#""kind":"done""#), "{json}");
        assert_eq!(done.to_text(), "run `fix-anchors` is done in terminal t2");
        // The drover ran `heelr run done` itself.
        assert!(!Kind::Done.needs_judgement());
    }

    #[test]
    fn drover_ended_names_the_drovers_terminal_and_no_run() {
        let ended = News::drover_ended(5, "t1", "exited with code 0".to_string());

        let json = serde_json::to_string(&ended).unwrap();

        assert_eq!(
            json,
            r#"{"at":5,"kind":"drover-ended","run":"","address":"t1","detail":"exited with code 0"}"#
        );
        assert_eq!(
            without_ids(&ended.to_message()),
            "heelr news: the drover in terminal t1 ended: exited with code 0"
        );
        assert!(!ended.is_of_run());
        assert!(news(Kind::Failed, None).is_of_run());
    }

    #[test]
    fn setting_names_no_run_and_stays_in_the_log() {
        let setting = News::setting(5, "`news.days` changed".to_string());

        let json = serde_json::to_string(&setting).unwrap();

        assert_eq!(
            json,
            r#"{"at":5,"kind":"setting","run":"","address":"","detail":"`news.days` changed"}"#
        );
        assert_eq!(setting.to_text(), "setting: `news.days` changed");
        assert!(!setting.is_of_run());
        assert!(!Kind::Setting.needs_judgement());
    }

    #[test]
    fn drover_ended_is_sent_to_the_next_drover() {
        assert!(Kind::DroverEnded.needs_judgement());
    }

    #[test]
    fn work_sent_is_sent_to_the_drover_and_says_the_run_has_work_again() {
        let sent = news(Kind::WorkSent, Some("the engineer left F3"));

        let json = serde_json::to_string(&sent).unwrap();

        assert!(Kind::WorkSent.needs_judgement());
        assert!(json.contains(r#""kind":"work-sent""#), "{json}");
        assert_eq!(
            without_ids(&sent.to_message()),
            "heelr news: run `fix-anchors` has work again in terminal t2: the engineer left F3"
        );
    }

    #[test]
    fn settles_late_is_so_for_a_delivery_a_verdict_and_the_runs_end_alone() {
        let settles = [
            news(Kind::Ready, None),
            news(Kind::Reviewing, None),
            news(Kind::Approved, None),
            news(Kind::ChangesRequested, None),
            news(Kind::Done, None),
        ];
        let leaves = [
            news(Kind::Ready, Some("round 1 found nothing to fix")),
            news(Kind::ReviewStopped, None),
            news(Kind::WorkSent, None),
            news(Kind::WorkingAgain, None),
            news(Kind::TurnEnded, None),
        ];

        assert_eq!(settles.map(|item| item.settles_late()), [true; 5]);
        assert_eq!(leaves.map(|item| item.settles_late()), [false; 5]);
    }

    #[test]
    fn is_delivery_is_so_only_for_ready_news_without_a_detail() {
        let delivered = [
            news(Kind::Ready, None),
            news(Kind::Ready, Some("its review found nothing to fix")),
            news(Kind::Approved, None),
        ]
        .map(|item| item.is_delivery());

        assert_eq!(delivered, [true, false, false]);
    }

    #[test]
    fn needs_judgement_is_so_for_each_verdict_of_the_engineers() {
        let sent = [Kind::Approved, Kind::ChangesRequested].map(Kind::needs_judgement);

        assert_eq!(sent, [true, true]);
    }
}
