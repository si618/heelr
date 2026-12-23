//! What an agent session used: its tokens for each model, and its times, read from the
//! record the agent keeps on this machine. Heelr counts no tokens itself. Each agent has a
//! reader of its own that returns a [`Usage`], and Claude Code's is the first.

// The counts come from an agent's record, so their sums saturate.
#![warn(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

mod claude_code;

pub use claude_code::{
    config_folder as claude_code_config_folder,
    config_folder_from_env as claude_code_config_folder_from_env,
    project_folder as claude_code_project_folder, read as read_claude_code,
};

/// The kind a cache write is under when the record gives its total and not its kinds.
const UNNAMED: &str = "unnamed";

/// One session's usage, as its record gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    /// The session's tokens for each model, by the model's id. A subagent's tokens are
    /// under its own model.
    pub models: BTreeMap<String, ModelUsage>,
    /// When the session's own record starts and ends. `None` when no line has a time.
    pub span: Option<Span>,
    /// The sum of the session's turns, in milliseconds. `None` when the record has no
    /// turns, as a session the agent ran without a conversation has none.
    pub working: Option<u64>,
    /// How many lines of the record couldn't be read. A session that's still writing, or
    /// that was killed while it wrote, ends with a line cut short.
    pub skipped: usize,
}

/// The first and last times in a session's record, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub started: u64,
    pub ended: u64,
}

impl Span {
    /// The time from the first line to the last, in milliseconds. 0 for a span whose end
    /// is before its start.
    pub fn elapsed(self) -> u64 {
        self.ended.saturating_sub(self.started)
    }

    fn widen(span: Option<Self>, at: u64) -> Self {
        match span {
            Some(span) => Self {
                started: span.started.min(at),
                ended: span.ended.max(at),
            },
            None => Self {
                started: at,
                ended: at,
            },
        }
    }
}

/// One model's part of a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelUsage {
    /// How many requests the session made to the model, as the record has a line for.
    pub requests: u64,
    /// The session's tokens on the model: those of every request, the ones in
    /// `not_priced` included, and `unrecorded`.
    pub tokens: Tokens,
    /// The requests whose price the list price alone can't give.
    pub not_priced: NotPriced,
    /// Tokens the agent counted for the session with no request in the record, so nothing
    /// says whether a list price applies to them.
    pub unrecorded: Tokens,
}

/// The requests to one model that a price list of one price for each kind of token can't
/// price, and why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotPriced {
    /// How many requests have one or more of the reasons below.
    pub requests: u64,
    /// The tokens of those requests.
    pub tokens: Tokens,
    /// Requests in fast mode, which has prices of its own.
    pub fast: u64,
    /// Requests run in the US alone, which cost more for each token.
    pub us_only: u64,
    /// Web searches, which are priced for each search.
    pub web_searches: u64,
    /// Requests to Claude Haiku 5.5 whose prompt is over 100,000 tokens, which cost more
    /// for each token.
    pub long_prompts: u64,
}

/// Tokens of each kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    /// Tokens written to the cache, by how long the cache keeps them, such as `5m` and
    /// `1h`. Tokens the record doesn't give a kind are under `unnamed`.
    pub cache_write: BTreeMap<String, u64>,
}

impl Tokens {
    /// Whether every kind is 0.
    fn is_empty(&self) -> bool {
        self.input == 0
            && self.output == 0
            && self.cache_read == 0
            && self.cache_write.values().all(|tokens| *tokens == 0)
    }

    /// The tokens of each kind that `self` has beyond `other`, and none of a kind where
    /// `other` has as many or more.
    ///
    /// A cache write under `unnamed` could be of any kind, so on either side it stands for
    /// the other side's writes of a named kind it has fewer of.
    fn beyond(&self, other: &Self) -> Self {
        let named = |tokens: &Self, kind: &str| tokens.cache_write.get(kind).copied().unwrap_or(0);
        let ours = named(self, UNNAMED);
        let theirs = named(other, UNNAMED);
        let mut spare = theirs.saturating_sub(ours);
        let mut cache_write = BTreeMap::new();
        for (kind, tokens) in &self.cache_write {
            if kind == UNNAMED {
                continue;
            }
            let more = tokens.saturating_sub(named(other, kind));
            let stood_for = more.min(spare);
            spare = spare.saturating_sub(stood_for);
            cache_write.insert(kind.clone(), more.saturating_sub(stood_for));
        }
        let their_named_beyond: u64 = other
            .cache_write
            .iter()
            .filter(|(kind, _)| kind.as_str() != UNNAMED)
            .map(|(kind, tokens)| tokens.saturating_sub(named(self, kind)))
            .fold(0, u64::saturating_add);
        let unnamed = ours
            .saturating_sub(theirs)
            .saturating_sub(their_named_beyond);
        cache_write.insert(UNNAMED.to_string(), unnamed);
        cache_write.retain(|_, tokens| *tokens > 0);
        Self {
            input: self.input.saturating_sub(other.input),
            output: self.output.saturating_sub(other.output),
            cache_read: self.cache_read.saturating_sub(other.cache_read),
            cache_write,
        }
    }

    fn add(&mut self, other: &Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        for (kind, tokens) in &other.cache_write {
            let total = self.cache_write.entry(kind.clone()).or_default();
            *total = total.saturating_add(*tokens);
        }
    }
}

/// A time written as `2026-12-09T23:42:58.390Z`, in milliseconds since the Unix epoch.
/// `None` for any other form, or a time before 1970.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "each number is read from at most four digits, so nothing overflows"
)]
fn parse_utc(time: &str) -> Option<u64> {
    let bytes = time.as_bytes();
    let number = |from: usize, to: usize| -> Option<u64> {
        let digits = time.get(from..to)?;
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if bytes.len() < 20
        || bytes.last() != Some(&b'Z')
        || separators
            .iter()
            .any(|&(at, separator)| bytes.get(at) != Some(&separator))
    {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let millis = match time.get(19..)?.strip_suffix('Z')? {
        "" => 0,
        fraction => {
            let digits = fraction.strip_prefix('.')?;
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            // Milliseconds are the first three digits, and any after them are dropped.
            let padded = format!("{digits:0<3}");
            padded[..3].parse::<u64>().ok()?
        }
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if year < 1970 || !(1..=days_in_month).contains(&day) || hour > 23 || minute > 59 || second > 60
    {
        return None;
    }
    // Howard Hinnant's `days_from_civil`, for days on or after 1970-01-01.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year / 400;
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = (era * 146_097 + day_of_era).checked_sub(719_468)?;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_utc_reads_a_record_time() {
        let at = parse_utc("2026-12-09T23:42:58.390Z");

        assert_eq!(at, Some(1_796_859_778_390));
    }

    #[test]
    fn parse_utc_reads_the_epoch_and_a_leap_day() {
        let epoch = parse_utc("1970-01-01T00:00:00Z");
        let leap = parse_utc("2024-02-29T12:00:00.5Z");

        assert_eq!(epoch, Some(0));
        assert_eq!(leap, Some(1_709_208_000_500));
    }

    #[test]
    fn parse_utc_refuses_other_forms() {
        let refused = [
            "",
            "2026-12-09",
            "2026-12-09 23:42:58Z",
            "2026-12-09T23:42:58",
            "2026-12-09T23:42:58+10:00",
            "2026-13-09T23:42:58Z",
            "2026-12-09T24:42:58Z",
            "2026-12-09T23:42:58.Z",
            "2026-12-09T23:42:58.3x0Z",
            "1969-12-31T23:59:59Z",
            "+026-12-09T23:42:58Z",
        ];

        let parsed: Vec<_> = refused.iter().map(|time| parse_utc(time)).collect();

        assert_eq!(parsed, vec![None; refused.len()]);
    }

    #[test]
    fn parse_utc_refuses_a_year_before_1970_without_overflowing() {
        let years = [
            "0000-01-01T00:00:00Z",
            "0000-03-01T00:00:00Z",
            "1969-03-01T00:00:00Z",
        ];

        let parsed: Vec<_> = years.iter().map(|time| parse_utc(time)).collect();

        assert_eq!(parsed, vec![None; years.len()]);
    }

    #[test]
    fn parse_utc_refuses_a_day_its_month_does_not_have() {
        let days = [
            "2026-02-29T00:00:00Z",
            "2026-02-31T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2100-02-29T00:00:00Z",
        ];

        let parsed: Vec<_> = days.iter().map(|time| parse_utc(time)).collect();

        assert_eq!(parsed, vec![None; days.len()]);
    }

    #[test]
    fn parse_utc_reads_the_last_day_of_each_kind_of_month() {
        let days = [
            ("2026-01-31T00:00:00Z", 1_769_817_600_000),
            ("2026-04-30T00:00:00Z", 1_777_507_200_000),
            ("2026-02-28T00:00:00Z", 1_772_236_800_000),
            ("2000-02-29T00:00:00Z", 951_782_400_000),
        ];

        let parsed: Vec<_> = days.iter().map(|(time, _)| parse_utc(time)).collect();

        let expected: Vec<_> = days.iter().map(|&(_, at)| Some(at)).collect();
        assert_eq!(parsed, expected);
    }

    #[test]
    fn span_elapsed_is_0_when_it_ends_before_it_starts() {
        let span = Span {
            started: 90,
            ended: 20,
        };

        let elapsed = span.elapsed();

        assert_eq!(elapsed, 0);
    }

    #[test]
    fn span_widens_to_an_earlier_and_a_later_time() {
        let span = Span::widen(None, 50);
        let span = Span::widen(Some(span), 20);
        let span = Span::widen(Some(span), 90);
        let span = Span::widen(Some(span), 60);

        assert_eq!(
            span,
            Span {
                started: 20,
                ended: 90
            }
        );
        assert_eq!(span.elapsed(), 70);
    }

    #[test]
    fn tokens_beyond_keeps_what_one_has_more_of() {
        let counted = Tokens {
            input: 10,
            output: 5,
            cache_read: 30,
            cache_write: BTreeMap::from([("1h".to_string(), 40), ("5m".to_string(), 7)]),
        };
        let recorded = Tokens {
            input: 4,
            output: 9,
            cache_read: 30,
            cache_write: BTreeMap::from([("1h".to_string(), 15)]),
        };

        let beyond = counted.beyond(&recorded);

        assert_eq!(
            beyond,
            Tokens {
                input: 6,
                output: 0,
                cache_read: 0,
                cache_write: BTreeMap::from([("1h".to_string(), 25), ("5m".to_string(), 7)]),
            }
        );
    }

    fn written(kinds: &[(&str, u64)]) -> Tokens {
        Tokens {
            cache_write: kinds
                .iter()
                .map(|&(kind, tokens)| (kind.to_string(), tokens))
                .collect(),
            ..Tokens::default()
        }
    }

    #[test]
    fn tokens_beyond_takes_an_unnamed_write_for_a_named_kind() {
        let counted = written(&[("1h", 100), ("5m", 30)]);
        let recorded = written(&[("5m", 10), (UNNAMED, 90)]);

        let beyond = counted.beyond(&recorded);

        assert_eq!(beyond, written(&[("1h", 10), ("5m", 20)]));
    }

    #[test]
    fn tokens_beyond_matches_unnamed_writes_with_each_other_first() {
        let counted = written(&[(UNNAMED, 50), ("1h", 30)]);
        let recorded = written(&[(UNNAMED, 50)]);

        let beyond = counted.beyond(&recorded);

        assert_eq!(beyond, written(&[("1h", 30)]));
    }

    #[test]
    fn tokens_beyond_takes_a_named_write_for_an_unnamed_one() {
        let counted = written(&[(UNNAMED, 100), ("1h", 5)]);
        let recorded = written(&[("1h", 75), (UNNAMED, 10)]);

        let beyond = counted.beyond(&recorded);

        assert_eq!(beyond, written(&[(UNNAMED, 20)]));
    }

    #[test]
    fn tokens_is_empty_only_when_every_kind_is_0() {
        let empty = Tokens {
            cache_write: BTreeMap::from([("1h".to_string(), 0)]),
            ..Tokens::default()
        };
        let written = Tokens {
            cache_write: BTreeMap::from([("1h".to_string(), 1)]),
            ..Tokens::default()
        };
        let output = Tokens {
            output: 1,
            ..Tokens::default()
        };

        assert!(empty.is_empty());
        assert!(!written.is_empty());
        assert!(!output.is_empty());
    }

    #[test]
    fn tokens_add_sums_each_kind_and_keeps_each_cache_write_apart() {
        let mut total = Tokens {
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: BTreeMap::from([("1h".to_string(), 4)]),
        };
        let more = Tokens {
            input: 10,
            output: 20,
            cache_read: 30,
            cache_write: BTreeMap::from([("1h".to_string(), 40), ("5m".to_string(), 50)]),
        };

        total.add(&more);

        assert_eq!(
            total,
            Tokens {
                input: 11,
                output: 22,
                cache_read: 33,
                cache_write: BTreeMap::from([("1h".to_string(), 44), ("5m".to_string(), 50)]),
            }
        );
    }

    #[test]
    fn tokens_add_stops_at_the_most_a_count_can_be() {
        let most = Tokens {
            input: u64::MAX,
            output: u64::MAX,
            cache_read: u64::MAX,
            cache_write: BTreeMap::from([("1h".to_string(), u64::MAX)]),
        };
        let mut total = most.clone();

        total.add(&most);

        assert_eq!(total, most);
    }

    #[test]
    fn tokens_beyond_takes_named_writes_too_large_to_add_from_an_unnamed_one() {
        let counted = written(&[(UNNAMED, 100)]);
        let recorded = written(&[("1h", u64::MAX), ("5m", 1)]);

        let beyond = counted.beyond(&recorded);

        assert_eq!(beyond, Tokens::default());
    }
}
