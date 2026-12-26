//! The format of `route.md`: Markdown a person can read, that reads back as it was written.
//! Every text in it is one line, so none can start a step of its own.

use std::fmt;
use std::str::Lines;

use serde::Serialize;

use crate::run;

/// What `next:` says when no step is next. No step can take it as its id.
pub(crate) const NO_NEXT: &str = "none";

/// A space's plan, as `route.md` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub title: String,
    /// What the space is for.
    pub about: String,
    /// The branch the space's work merges into.
    pub base: String,
    /// The step the drover starts next. It's in the route, and has no marker.
    pub next: Option<String>,
    pub steps: Vec<Step>,
}

/// One piece of the space's work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "RouteStep"))]
pub struct Step {
    pub id: String,
    pub title: String,
    /// Who moves the step next. `None` for one that hasn't started.
    pub marker: Option<Marker>,
    /// The run that works on it.
    pub run: Option<String>,
    /// What has to be true for the engineer to approve it.
    pub done_when: Option<String>,
    /// The stage of the playbook it belongs to.
    pub stage: Option<String>,
    pub approved: Option<Approved>,
}

/// How far a step that has started has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "RouteMarker"))]
pub enum Marker {
    Active,
    Ready,
    Blocked,
    Done,
}

/// The work the engineer accepted for a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "RouteApproved"))]
pub struct Approved {
    /// The git tree of the work.
    pub tree: String,
    /// When it was written, in UTC, as `2026-12-11T04:12:09Z`.
    pub at: String,
}

/// Why a file isn't a route, and the line that says so, counted from 1.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Fault {
    pub(crate) line: usize,
    pub(crate) why: String,
}

impl Marker {
    const ALL: [Self; 4] = [Self::Active, Self::Ready, Self::Blocked, Self::Done];

    /// The marker as the file has it, between its brackets.
    const fn name(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Ready => "READY",
            Self::Blocked => "BLOCKED",
            Self::Done => "DONE",
        }
    }
}

impl Step {
    /// A step that hasn't started.
    pub(crate) fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            marker: None,
            run: None,
            done_when: None,
            stage: None,
            approved: None,
        }
    }
}

impl Route {
    /// Where the step `id` is among the steps.
    pub(crate) fn place(&self, id: &str) -> Option<usize> {
        self.steps.iter().position(|step| step.id == id)
    }

    /// The first step with no marker from the place `from` on, else from the first step.
    pub(crate) fn waiting_from(&self, from: usize) -> Option<&str> {
        let waits = |step: &&Step| step.marker.is_none();
        let after = self.steps.iter().skip(from).find(waits);
        after
            .or_else(|| self.steps.iter().find(waits))
            .map(|step| step.id.as_str())
    }
}

/// Checks that `text` is one line that reads back from the file as it was written.
pub(crate) fn check_text(text: &str) -> Result<(), String> {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if text.trim().is_empty() {
        Err("the text is empty".to_string())
    } else if text.contains(breaks) {
        Err("the text holds a line break, a tab, or another control character".to_string())
    } else if text.trim() != text {
        Err("the text starts or ends with white space".to_string())
    } else {
        Ok(())
    }
}

/// Checks that `id` can name a step: kebab-case, from 1 to 64 characters, and not `none`.
pub(crate) fn check_id(id: &str) -> Result<(), String> {
    let word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    if id == NO_NEXT {
        Err("`none` can't be a step's id, because `next: none` says that no step is next".into())
    } else if id.len() > 64 || !id.split('-').all(word) {
        Err(format!(
            "`{}` isn't a step's id, which is 1 to 64 lowercase letters and digits, with a `-` between words",
            id.escape_debug()
        ))
    } else {
        Ok(())
    }
}

/// Checks that `base` can be a branch's name.
pub(crate) fn check_base(base: &str) -> Result<(), String> {
    check_text(base)?;
    if base.starts_with('-') || base.contains(char::is_whitespace) {
        return Err(format!("`{base}` isn't a branch's name"));
    }
    Ok(())
}

/// The lines of a file that hold something, each with its number.
struct Reader<'a> {
    lines: std::iter::Enumerate<Lines<'a>>,
    /// The number of the last line read.
    at: usize,
}

impl<'a> Iterator for Reader<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        for (index, line) in self.lines.by_ref() {
            self.at = index + 1;
            if !line.trim().is_empty() {
                return Some(line);
            }
        }
        None
    }
}

impl Reader<'_> {
    fn fault(&self, why: impl Into<String>) -> Fault {
        Fault {
            line: self.at.max(1),
            why: why.into(),
        }
    }

    /// The next line of the head, which starts with `prefix` and holds `what`.
    fn head(
        &mut self,
        prefix: &str,
        what: &str,
        check: fn(&str) -> Result<(), String>,
    ) -> Result<String, Fault> {
        let line = self
            .next()
            .ok_or_else(|| self.fault(format!("the file ends before {what}")))?;
        let value = line.strip_prefix(prefix).ok_or_else(|| {
            self.fault(format!(
                "{what} belongs here, on a line that starts `{prefix}`"
            ))
        })?;
        check(value).map_err(|why| self.fault(why))?;
        Ok(value.to_string())
    }
}

/// Reads a route from the `text` of its file.
pub(crate) fn parse(text: &str) -> Result<Route, Fault> {
    let mut lines = Reader {
        lines: text.lines().enumerate(),
        at: 0,
    };
    let title = lines.head("# ", "the title", check_text)?;
    let about = lines.head("", "what the space is for", check_text)?;
    let base = lines.head("base: ", "the base branch", check_base)?;
    let next = lines.head("next: ", "the next step", check_text)?;
    let next_at = lines.at;
    let mut steps: Vec<Step> = Vec::new();
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("- ") {
            let step = parse_step(rest).map_err(|why| lines.fault(why))?;
            if steps.iter().any(|earlier| earlier.id == step.id) {
                return Err(lines.fault(format!("`{}` is already a step", step.id)));
            }
            steps.push(step);
        } else if let Some(rest) = line.strip_prefix("  - ")
            && let Some(step) = steps.last_mut()
        {
            read_into(step, rest).map_err(|why| lines.fault(why))?;
        } else {
            return Err(lines.fault("it's neither a step nor a line of one"));
        }
    }
    let next = Some(next).filter(|next| next != NO_NEXT);
    if let Some(next) = &next
        && !steps
            .iter()
            .any(|step| step.id == *next && step.marker.is_none())
    {
        return Err(Fault {
            line: next_at,
            why: format!("`{next}` isn't a step with no marker"),
        });
    }
    Ok(Route {
        title,
        about,
        base,
        next,
        steps,
    })
}

/// Reads a step's own line, after its bullet.
fn parse_step(line: &str) -> Result<Step, String> {
    let (marker, rest) = match line.strip_prefix('[').and_then(|it| it.split_once("] ")) {
        Some((name, rest)) => {
            let marker = Marker::ALL.into_iter().find(|it| it.name() == name);
            let marker = marker.ok_or_else(|| {
                format!("`[{name}]` isn't `[ACTIVE]`, `[READY]`, `[BLOCKED]`, or `[DONE]`")
            })?;
            (Some(marker), rest)
        }
        None => (None, line),
    };
    let (id, title) = rest
        .strip_prefix('`')
        .and_then(|rest| rest.split_once("`: "))
        .ok_or("a step is its id in backticks, a colon, and its title")?;
    check_id(id)?;
    check_text(title)?;
    Ok(Step {
        marker,
        ..Step::new(id, title)
    })
}

/// Reads one of the lines under a step, after its bullet, into `step`.
fn read_into(step: &mut Step, line: &str) -> Result<(), String> {
    let (key, value) = line.split_once(": ").unwrap_or((line, ""));
    check_text(value)?;
    let earlier = match key {
        "run" => {
            run::check_name(value).map_err(|error| error.to_string())?;
            step.run.replace(value.to_string()).is_some()
        }
        "done when" => step.done_when.replace(value.to_string()).is_some(),
        "stage" => step.stage.replace(value.to_string()).is_some(),
        "approved" => {
            let approved = parse_approved(value).ok_or(
                "an approval is a git tree, ` at `, and a time such as `2026-12-11T04:12:09Z`",
            )?;
            step.approved.replace(approved).is_some()
        }
        _ => return Err(format!("a step has no line `{key}`")),
    };
    if earlier {
        return Err(format!("the step already has a line `{key}`"));
    }
    Ok(())
}

fn parse_approved(value: &str) -> Option<Approved> {
    let (tree, at) = value.split_once(" at ")?;
    let is_tree = matches!(tree.len(), 40 | 64)
        && tree.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let shape = "0000-00-00T00:00:00Z";
    let is_time = at.len() == shape.len()
        && at.bytes().zip(shape.bytes()).all(|(b, like)| match like {
            b'0' => b.is_ascii_digit(),
            _ => b == like,
        });
    (is_tree && is_time).then(|| Approved {
        tree: tree.to_string(),
        at: at.to_string(),
    })
}

impl fmt::Display for Route {
    /// Writes the whole of the route's file.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let next = self.next.as_deref().unwrap_or(NO_NEXT);
        writeln!(f, "# {}\n\n{}\n", self.title, self.about)?;
        writeln!(f, "base: {}\nnext: {next}", self.base)?;
        for (index, step) in self.steps.iter().enumerate() {
            if index == 0 {
                writeln!(f)?;
            }
            f.write_str("- ")?;
            if let Some(marker) = step.marker {
                write!(f, "[{}] ", marker.name())?;
            }
            writeln!(f, "`{}`: {}", step.id, step.title)?;
            if let Some(run) = &step.run {
                writeln!(f, "  - run: {run}")?;
            }
            if let Some(done_when) = &step.done_when {
                writeln!(f, "  - done when: {done_when}")?;
            }
            if let Some(stage) = &step.stage {
                writeln!(f, "  - stage: {stage}")?;
            }
            if let Some(Approved { tree, at }) = &step.approved {
                writeln!(f, "  - approved: {tree} at {at}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
