//! `heelr report`: a page that shows a space's progress outside Herdr.
//!
//! The page is built from the space's live terminals, its progress log, and its news log,
//! so no model writes it. It shows each run's name, status, and self-reported progress,
//! and what kind of news each run made. It leaves out folders, the line an agent reports
//! about its current step, and the detail of a piece of news, which can quote that line.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{AgentState, DEMO_LABEL, Hc, RUN_LABEL, Role, space_of};
use crate::publish_file;
use crate::run::{Progress, latest_progress};
use crate::state::{Demo, Space, write_whole};
use crate::watch::{Kind, News};

/// The version of the JSON `heelr report render --json` prints.
pub const SCHEMA: u32 = 1;

/// How many pieces of news the page shows.
pub const NEWS_SHOWN: usize = 20;

/// How long a run with no live terminal stays on the page after its last progress or
/// news, in milliseconds: one day.
pub const RUN_KEPT_MS: u64 = 24 * 60 * 60 * 1000;

const STYLE: &str = include_str!("report.css");
const SCRIPT: &str = include_str!("report.js");

/// Everything the page shows.
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    pub space: String,
    /// When the page was built, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The status the drover's terminal reports. `None` when the space has no live drover.
    pub drover: Option<Seat>,
    /// The runs, by name.
    pub runs: Vec<Run>,
    /// The latest news, newest first.
    pub news: Vec<News>,
    /// Whether the space runs a demo, which the page's heading says.
    pub demo: bool,
}

/// A live terminal, and the status its agent reports.
#[derive(Debug, PartialEq, Eq)]
pub struct Seat {
    pub status: Option<AgentState>,
}

/// A live terminal, as the page needs it. The CLI reads them from `hc`, and the watcher
/// already holds them from the events it follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live {
    /// What Heelr started the terminal for, from its `heelr.role` label.
    pub role: Option<Role>,
    /// The run a worker is doing, from its `heelr.run` label.
    pub run: Option<String>,
    /// What its agent reports.
    pub status: Option<AgentState>,
}

/// One run in the space.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub name: String,
    /// The worker's terminal. `None` when the run has no live terminal.
    pub worker: Option<Seat>,
    /// What the worker last reported with `heelr run status`.
    pub progress: Option<Progress>,
}

/// What `heelr report render` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Rendered {
    pub schema: u32,
    pub space: String,
    /// The page. A publisher takes it from here.
    pub path: PathBuf,
    /// When the page was built, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The copy the `file` publisher made. `None` when `heelr report file` set no place
    /// for one, when the copy couldn't be made, and from [`render_live`], which publishes
    /// nothing.
    pub published: Option<PathBuf>,
    /// Why the copy couldn't be made. The page is rendered all the same: a place that
    /// can't be written is the `file` publisher's trouble, and not the report's.
    pub copy_error: Option<String>,
}

impl Rendered {
    /// Whether the copy couldn't be made, which the command reports as a failure.
    pub fn copy_failed(&self) -> bool {
        self.copy_error.is_some()
    }

    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let rendered = format!("rendered {}", self.path.display());
        copy_text(
            rendered,
            ", and",
            self.published.as_deref(),
            self.copy_error.as_deref(),
        )
    }
}

/// `text`, with what became of the copy. `and` joins a copy that was made to the text.
fn copy_text(text: String, and: &str, published: Option<&Path>, error: Option<&str>) -> String {
    match (published, error) {
        (_, Some(error)) => format!("{text}\n{error:#}"),
        (Some(copy), None) => format!("{text}{and} copied it to {}", copy.display()),
        (None, None) => text,
    }
}

/// One turn of the report's switch, as a line of `report.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switch {
    /// When it was turned, in milliseconds since the Unix epoch.
    pub at: u64,
    pub on: bool,
}

/// What `heelr report on` or `heelr report off` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Switched {
    pub schema: u32,
    pub space: String,
    pub on: bool,
    /// The page, which `heelr report on` renders at once.
    pub path: Option<PathBuf>,
    /// The copy `heelr report on` made of the page, when `heelr report file` set a place.
    pub published: Option<PathBuf>,
    /// Why that copy couldn't be made. The report is on all the same.
    pub copy_error: Option<String>,
}

impl Switched {
    /// Whether the copy couldn't be made, which the command reports as a failure.
    pub fn copy_failed(&self) -> bool {
        self.copy_error.is_some()
    }

    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        match &self.path {
            Some(path) => copy_text(
                format!(
                    "the progress report is on for space {}: {}",
                    self.space,
                    path.display()
                ),
                ", and",
                self.published.as_deref(),
                self.copy_error.as_deref(),
            ),
            None => format!("the progress report is off for space {}", self.space),
        }
    }
}

/// Whether the space's watcher keeps the page up to date. It doesn't until
/// `heelr report on` runs for the space.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's report switch log can't be read.
pub fn is_on(space: &Space) -> anyhow::Result<bool> {
    let turns = space.report_switch().read::<Switch>()?.records;
    Ok(turns.last().is_some_and(|turn| turn.on))
}

/// Turns the report on for `space`, or for the space this runs in, and renders the page.
/// A copy that can't be made doesn't keep the report off.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when
/// the page or the switch can't be written, and the error `hc` reports when it can't list the
/// space's terminals.
pub fn turn_on(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    at: u64,
) -> anyhow::Result<Switched> {
    let space_id = space_of(hc, space)?;
    let rendered = render(hc, root, Some(&space_id), at)?;

    Space::new(root, &space_id)?
        .report_switch()
        .append(&Switch { at, on: true })?;

    Ok(Switched {
        schema: SCHEMA,
        space: space_id,
        on: true,
        path: Some(rendered.path),
        published: rendered.published,
        copy_error: rendered.copy_error,
    })
}

/// Turns the report off for `space`, or for the space this runs in. The page stays where
/// it is, as it last was.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when
/// the switch can't be written, and the error `hc` reports when it can't describe this terminal.
pub fn turn_off(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    at: u64,
) -> anyhow::Result<Switched> {
    let space_id = space_of(hc, space)?;

    Space::new(root, &space_id)?
        .report_switch()
        .append(&Switch { at, on: false })?;

    Ok(Switched {
        schema: SCHEMA,
        space: space_id,
        on: false,
        path: None,
        published: None,
        copy_error: None,
    })
}

/// Builds the page for `space`, or for the space this runs in, and writes it to the
/// space's folder under `root`. The live terminals come from `hc`. The page is then
/// copied to the place `heelr report file` set, when it set one. A copy that can't be
/// made is reported in what this returns, because the page itself is rendered.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when
/// the space's logs can't be read or the page can't be written, and the error `hc` reports when it
/// can't list the space's terminals. A copy that fails isn't an error.
pub fn render(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> anyhow::Result<Rendered> {
    let space_id = space_of(hc, space)?;
    let (rendered, html) = render_unpublished(hc, root, &space_id, at)?;
    match publish_file::publish_page(&Space::new(root, &space_id)?, &html) {
        Ok(published) => Ok(Rendered {
            published,
            ..rendered
        }),
        Err(error @ Error::Publish { .. }) => Ok(Rendered {
            copy_error: Some(format!("{error:#}")),
            ..rendered
        }),
        Err(error) => Err(error.into()),
    }
}

/// Builds the page for the space with the id `space_id` from the terminals `hc` lists,
/// and publishes nothing. It returns the page's HTML as well, for a publisher.
pub(crate) fn render_unpublished(
    hc: &impl Hc,
    root: &Path,
    space_id: &str,
    at: u64,
) -> anyhow::Result<(Rendered, String)> {
    write_page(root, space_id, live(hc, root, space_id)?, at)
}

/// Builds the page for the space with the id `space_id` from the live terminals in
/// `live`, and writes it to the space's folder under `root`. It calls nothing but the
/// file system, so the watcher can render on every change. It publishes nothing.
///
/// # Errors
///
/// Returns [`Error::SpaceName`] when `space_id` can't be a folder name, and [`Error::State`] when
/// the space's logs can't be read or the page can't be written.
pub fn render_live(
    root: &Path,
    space_id: &str,
    live: Vec<Live>,
    at: u64,
) -> anyhow::Result<Rendered> {
    write_page(root, space_id, live, at).map(|(rendered, _)| rendered)
}

fn write_page(
    root: &Path,
    space_id: &str,
    live: Vec<Live>,
    at: u64,
) -> anyhow::Result<(Rendered, String)> {
    let page = page_of(root, space_id, live, at)?;
    let path = Space::new(root, space_id)?.report();
    let html = page.to_html();

    write_whole(&path, &html)?;

    Ok((
        Rendered {
            schema: SCHEMA,
            space: page.space,
            path,
            at,
            published: None,
            copy_error: None,
        },
        html,
    ))
}

/// Gathers what the page shows for `space`, or for the space this runs in.
#[cfg(test)]
fn page(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> anyhow::Result<Page> {
    let space_id = space_of(hc, space)?;
    page_of(root, &space_id, live(hc, root, &space_id)?, at)
}

/// The space's live terminals, as `hc` lists them. While the space runs a demo, they're
/// the terminals that demo started and no others, which is what the demo's watcher
/// renders the page from.
fn live(hc: &impl Hc, root: &Path, space_id: &str) -> anyhow::Result<Vec<Live>> {
    let demo = Space::new(root, space_id)?.demo().map(Demo::label);
    let mut live = Vec::new();
    for listed in hc.terminals_in_space(space_id)? {
        // `hc ls` leaves the labels out, so each terminal takes one more call.
        let detail = hc.terminal(&listed.address)?;
        // `hc ls` leaves a finished terminal out, and one can end before this call. The
        // watcher's page leaves it out, and this one shows the same.
        if detail.is_finished() {
            continue;
        }
        let mut labels = detail.labels;
        if demo.is_some() && labels.get(DEMO_LABEL) != demo.as_ref() {
            continue;
        }
        live.push(Live {
            role: Role::of(&labels),
            run: labels.remove(RUN_LABEL),
            status: listed.status,
        });
    }
    Ok(live)
}

/// Gathers what the page shows for the space with the id `space_id`: the terminals in
/// `live`, and what the space's logs hold. A run with no live terminal is shown for a
/// day after its last progress or news, whichever it made.
///
/// # Errors
///
/// Returns [`Error::SpaceName`] when `space_id` can't be a folder name, and [`Error::State`] when
/// the space's progress or news can't be read.
pub fn page_of(root: &Path, space_id: &str, live: Vec<Live>, at: u64) -> anyhow::Result<Page> {
    let folder = Space::new(root, space_id)?;

    let mut drover = None;
    let mut workers = BTreeMap::new();
    for terminal in live {
        let seat = Seat {
            status: terminal.status,
        };
        if let Some(run) = terminal.run {
            workers.insert(run, seat);
        } else if terminal.role == Some(Role::Drover) {
            drover = Some(seat);
        }
    }

    let mut progress = latest_progress(&folder)?;
    let mut news = folder.news().read::<News>()?.records;
    let since = at.saturating_sub(RUN_KEPT_MS);
    let lately = progress
        .values()
        .filter(|progress| progress.at >= since)
        .map(|progress| &progress.run)
        .chain(
            news.iter()
                .filter(|news| news.is_of_run() && news.at >= since)
                .map(|news| &news.run),
        );
    let mut names: Vec<String> = workers.keys().chain(lately).cloned().collect();
    names.sort();
    names.dedup();
    let runs = names
        .into_iter()
        .map(|name| Run {
            worker: workers.remove(&name),
            progress: progress.remove(&name),
            name,
        })
        .collect();

    news.reverse();
    news.truncate(NEWS_SHOWN);

    Ok(Page {
        space: space_id.to_string(),
        at,
        drover,
        runs,
        news,
        demo: folder.demo().is_some(),
    })
}

impl Page {
    /// The page as one HTML file that needs nothing else. The same page always gives the
    /// same text.
    pub fn to_html(&self) -> String {
        let mut html = String::new();
        html.push_str("<!doctype html>\n<html lang=\"en-GB\">\n<head>\n");
        html.push_str("<meta charset=\"utf-8\">\n");
        html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        html.push_str("<title>Heelr progress</title>\n");
        let _ = writeln!(html, "<style>\n{STYLE}</style>");
        let _ = writeln!(html, "<script>\n{SCRIPT}</script>");
        html.push_str("</head>\n<body>\n<main>\n<header>\n");
        let heading = if self.demo { "Demo: space" } else { "Space" };
        let _ = writeln!(html, "<h1>{heading} {}</h1>", escape(&self.space));
        html.push_str("<div class=\"themes\" role=\"group\" aria-label=\"Theme\">");
        for (theme, label) in [("auto", "Auto"), ("dark", "Dark"), ("light", "Light")] {
            let _ = write!(
                html,
                "<button type=\"button\" data-set-theme=\"{theme}\" aria-pressed=\"false\">{label}</button>"
            );
        }
        html.push_str("</div>\n</header>\n");
        let _ = writeln!(
            html,
            "<p class=\"meta\">Rendered {}. Drover: {}.</p>",
            utc(self.at),
            match &self.drover {
                Some(seat) => escape(seat.status.as_ref().map_or("no status", AgentState::as_str)),
                None => "not running".to_string(),
            }
        );

        html.push_str("<h2>Runs</h2>\n");
        if self.runs.is_empty() {
            html.push_str("<p class=\"empty\">No runs yet.</p>\n");
        } else {
            html.push_str("<ul>\n");
            for run in &self.runs {
                html.push_str(&run.to_html());
            }
            html.push_str("</ul>\n");
        }

        html.push_str("<h2>News</h2>\n");
        if self.news.is_empty() {
            html.push_str("<p class=\"empty\">No news yet.</p>\n");
        } else {
            html.push_str("<ul>\n");
            for news in &self.news {
                html.push_str(&news_html(news));
            }
            html.push_str("</ul>\n");
        }

        html.push_str("</main>\n</body>\n</html>\n");
        html
    }
}

impl Run {
    fn to_html(&self) -> String {
        let status = match &self.worker {
            Some(seat) => seat.status.as_ref().map_or("no status", AgentState::as_str),
            None => "not running",
        };
        let mut html = format!(
            "<li>\n<div class=\"row\"><span class=\"name\">{}</span>{}</div>\n",
            escape(&self.name),
            status_html(status)
        );
        if let Some(progress) = &self.progress {
            let _ = writeln!(html, "<p class=\"text\">{}</p>", escape(&progress.text));
            // A log line written by hand could hold more than 100.
            let done = progress.done.map(|done| done.min(100));
            if let Some(done) = done {
                let _ = writeln!(
                    html,
                    "<div class=\"bar\" role=\"img\" aria-label=\"{done}% done\"><span style=\"width:{done}%\"></span></div>"
                );
            }
            html.push_str("<div class=\"when\">");
            if let Some(done) = done {
                let _ = write!(html, "{done}% done. ");
            }
            let _ = writeln!(html, "Reported {}</div>", utc(progress.at));
        }
        html.push_str("</li>\n");
        html
    }
}

/// The words a page or a panel shows for a kind of news.
pub(crate) const fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Ready => "ready",
        Kind::Reviewing => "in review",
        Kind::ReviewStopped => "review stopped",
        Kind::TurnEnded => "ended its turn",
        Kind::NeedsYou => "needs you",
        Kind::Failed => "failed",
        Kind::WorkingAgain => "working again",
        Kind::Approved => "approved",
        Kind::ConfirmedLate => "confirmed late",
        Kind::Unsettled => "can't tell",
        Kind::ChangesRequested => "changes requested",
        Kind::WorkSent => "work sent",
        Kind::Done => "done",
        Kind::DroverEnded => "drover ended",
        Kind::Setting => "setting",
    }
}

fn news_html(news: &News) -> String {
    let class = match news.kind {
        Kind::Ready => "ready",
        // A review is work in hand, and one that stopped waits on the engineer, so each
        // takes the colour the page already has for that.
        Kind::Reviewing => "working-again",
        Kind::ReviewStopped | Kind::ConfirmedLate | Kind::Unsettled => "needs-you",
        Kind::TurnEnded => "turn-ended",
        Kind::NeedsYou => "needs-you",
        Kind::Failed => "failed",
        Kind::WorkingAgain => "working-again",
        // An approved run is finished for now, and one with changes to make, or work the
        // engineer sent, is its worker's again.
        Kind::Approved => "ready",
        Kind::ChangesRequested | Kind::WorkSent => "working-again",
        // A run that's done is over, as a ready run is for now.
        Kind::Done => "ready",
        // The herd has nobody to bring its work in until `heelr up` starts a drover.
        Kind::DroverEnded => "failed",
        // The page lists only a run's news and the drover's end, so it shows none.
        Kind::Setting => "turn-ended",
    };
    let label = kind_label(news.kind);
    // The drover's end is the one piece of news that names no run.
    let name = if news.is_of_run() {
        news.run.as_str()
    } else {
        "drover"
    };
    // The detail stays off the page: for a blocked or failed agent it quotes the line the
    // agent reports, which can name a file.
    format!(
        "<li>\n<div class=\"row\"><span class=\"name\">{}</span><span class=\"status {class}\">{label}</span></div>\n<div class=\"when\">{}</div>\n</li>\n",
        escape(name),
        utc(news.at)
    )
}

/// A status word as a label. The word is also a class when it's one `hc` reports, so an
/// agent can't choose a class of its own.
fn status_html(status: &str) -> String {
    let class = match AgentState::from(status) {
        AgentState::Other(_) => "",
        _ => status,
    };
    format!("<span class=\"status {class}\">{}</span>", escape(status))
}

/// `text` with the characters HTML reads as markup replaced, for an element's text or a
/// quoted attribute.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// A time in milliseconds since the Unix epoch, as `2026-11-18 04:12 UTC`.
pub(crate) fn utc(at: u64) -> String {
    let minutes = at / 60_000;
    let days = minutes / 1440;
    let (hour, minute) = (minutes % 1440 / 60, minutes % 60);

    // Howard Hinnant's `civil_from_days`, for days on or after 1970-01-01.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

#[cfg(test)]
mod tests;
