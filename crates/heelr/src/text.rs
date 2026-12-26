//! Text put into a file an agent reads, so it can't be taken for the file's own structure,
//! and how a size reads.

/// `text` with each run of white space as one space, so a claim can't start a line of its
/// own and read as a heading or a list item of the brief.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How a prompt says to type the free text of a command it shows, in place of `'<text>'`.
pub(crate) const QUOTING: &str = "Keep the single quotes, because a shell acts on a backtick \
    or a `$` inside double ones, and write an apostrophe as `'\\''`, or `''` in PowerShell.";

/// Whether `c` hides or turns the text around it: what Unicode says to draw nothing for, and
/// its line separators.
pub(crate) const fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// `text` with nothing in it that a terminal acts on, such as the escape that starts a
/// colour or moves the cursor, and nothing unseen but what draws an emoji. Lines and tabs stay.
pub(crate) fn for_terminal(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let mut chars = text.chars().peekable();
    let (mut earlier, mut last) = (' ', ' ');
    let mut shown = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        let after_emoji = is_emoji(last) || (last == EMOJI_STYLE && is_emoji(earlier));
        let draws = match c {
            EMOJI_STYLE => is_emoji(last),
            JOINER => after_emoji && chars.peek().copied().is_some_and(is_emoji),
            '\n' | '\t' => true,
            c => !is_unseen(c) && !c.is_control(),
        };
        shown.push(if draws { c } else { '\u{fffd}' });
        (earlier, last) = (last, c);
    }
    shown
}

/// Draws the symbol before it as an emoji.
const EMOJI_STYLE: char = '\u{fe0f}';

/// Draws the emoji on each side of it as one.
const JOINER: char = '\u{200d}';

/// Whether `c` is in a block of Unicode that holds emoji. PHP and Swift take some of them in a
/// name, so two names can print alike: that's accepted, because marking them would break emoji.
const fn is_emoji(c: char) -> bool {
    matches!(
        c,
        '\u{2190}'..='\u{21ff}' | '\u{2300}'..='\u{23ff}' | '\u{25a0}'..='\u{27bf}'
            | '\u{2900}'..='\u{297f}' | '\u{2b00}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}'
    )
}

/// `text` after a brief's `- **Label:**`: on one line, or as its list, indented in that item.
/// Only a list's marker starts a line, so no other line can read as a heading or a fence.
pub(crate) fn under_label(text: &str) -> String {
    let mut rows: Vec<String> = Vec::new();
    for line in text.lines().map(one_line).filter(|line| !line.is_empty()) {
        match rows.last_mut() {
            Some(row) if !is_item(&line) => {
                row.push(' ');
                row.push_str(&line);
            }
            _ => rows.push(line),
        }
    }
    let is_list = rows.len() > 1;
    rows.iter()
        .map(|row| {
            let before = if is_list && is_item(row) { "\n  " } else { " " };
            format!("{before}{row}")
        })
        .collect()
}

/// Whether `line` starts with a bullet or a number of 1 to 3 digits, as the review pane reads
/// a list, and has text after it.
fn is_item(line: &str) -> bool {
    let Some((marker, _)) = line.split_once(' ') else {
        return false;
    };
    let is_number = marker
        .strip_suffix(['.', ')'])
        .is_some_and(|it| (1..=3).contains(&it.len()) && it.bytes().all(|b| b.is_ascii_digit()));
    is_number || matches!(marker, "-" | "*" | "+")
}

/// A code fence that `code` can't close: one backtick longer than the longest run in it,
/// and never shorter than three.
pub(crate) fn fence(code: &str) -> String {
    let longest = code
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat(longest.max(2) + 1)
}

/// A size as a person reads it: `812 B`, `256 KiB`, or `1.2 MiB`.
pub(crate) fn size_text(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * KIB;
    if bytes < KIB {
        format!("{bytes} B")
    } else if bytes < MIB {
        format!("{} KiB", bytes / KIB)
    } else {
        let tenths = bytes * 10 / MIB;
        format!("{}.{} MiB", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_text_words_bytes_kib_and_mib() {
        assert_eq!(size_text(812), "812 B");
        assert_eq!(size_text(1024), "1 KiB");
        assert_eq!(size_text(256 * 1024), "256 KiB");
        assert_eq!(size_text(1024 * 1024), "1.0 MiB");
        assert_eq!(size_text(1024 * 1024 * 5 / 4), "1.2 MiB");
    }

    #[test]
    fn for_terminal_leaves_no_character_a_terminal_acts_on() {
        let hostile = "a\u{1b}[31mb\u{9b}2J\rc\r\n\td";

        assert_eq!(
            for_terminal(hostile),
            "a\u{fffd}[31mb\u{fffd}2J\u{fffd}c\n\td"
        );
    }

    #[test]
    fn for_terminal_shows_each_character_that_hides_or_turns_text() {
        let all = "\u{ad}\u{34f}\u{61c}\u{115f}\u{1160}\u{17b4}\u{17b5}\u{180b}\u{180f}\
            \u{200b}\u{200f}\u{2028}\u{202e}\u{2060}\u{206f}\u{3164}\u{fe00}\u{fe0f}\
            \u{feff}\u{ffa0}\u{1bca0}\u{1bca3}\u{1d173}\u{1d17a}\u{e0000}\u{e0fff}\u{fff9}\
            \u{fffb}\u{200c}\u{200d}\u{202a}\u{2069}\u{e007f}\u{e0100}";
        for unseen in all.chars() {
            assert_eq!(for_terminal(&format!("a{unseen}é")), "a\u{fffd}é");
        }
    }

    #[test]
    fn for_terminal_leaves_an_emoji_whole() {
        // A warning sign, a heart on fire, and a health worker with a skin tone.
        let emoji = "\u{26a0}\u{fe0f} \u{2764}\u{fe0f}\u{200d}\u{1f525} \
            \u{1f469}\u{1f3fd}\u{200d}\u{2695}\u{fe0f}";

        assert_eq!(for_terminal(emoji), emoji);
    }

    #[test]
    fn for_terminal_shows_what_draws_an_emoji_anywhere_else() {
        for (hidden, shown) in [
            ("a\u{fe0f}b", "a\u{fffd}b"),
            ("\u{26a0}\u{fe0f}\u{fe0f}", "\u{26a0}\u{fe0f}\u{fffd}"),
            ("\u{26a0}\u{200d}b", "\u{26a0}\u{fffd}b"),
            ("a\u{200d}\u{26a0}", "a\u{fffd}\u{26a0}"),
            ("a\u{fe0f}\u{200d}\u{26a0}", "a\u{fffd}\u{fffd}\u{26a0}"),
        ] {
            assert_eq!(for_terminal(hidden), shown);
        }
    }

    #[test]
    fn under_label_puts_each_item_on_a_line_of_its_own_under_the_label() {
        let numbered = under_label("1. Open A.\r\n2) Press `h`.\n\n10. A shows.");
        let led = under_label("Real.\n- `a.rs:1` reads it.\n  * `b.rs:2` writes it.\n+ No test.");

        assert_eq!(numbered, "\n  1. Open A.\n  2) Press `h`.\n  10. A shows.");
        assert_eq!(
            led,
            " Real.\n  - `a.rs:1` reads it.\n  * `b.rs:2` writes it.\n  + No test."
        );
    }

    #[test]
    fn under_label_keeps_text_with_no_list_on_the_labels_line() {
        assert_eq!(
            under_label("one sentence\n  that wraps"),
            " one sentence that wraps"
        );
        assert_eq!(under_label("- a lone item"), " - a lone item");
        assert_eq!(under_label(" \n "), "");
    }

    /// Lines that a brief would read as its own structure, or that only look like an item.
    const NOT_ITEMS: [&str; 16] = [
        "# Do this",
        "```",
        "````sh",
        "~~~",
        "> said",
        "---",
        "===",
        "-",
        "-x",
        "1.",
        "1.5 s",
        ". x",
        "v1. x",
        "<b>",
        "| a |",
        "1234. a year",
    ];

    #[test]
    fn under_label_joins_a_line_that_starts_no_item_to_the_item_before() {
        for line in NOT_ITEMS {
            let text = under_label(&format!("- first\n{line}\n- last"));

            assert_eq!(text, format!("\n  - first {line}\n  - last"));
        }
    }

    #[test]
    fn under_label_keeps_a_first_line_that_starts_no_item_on_the_labels_line() {
        for line in NOT_ITEMS {
            let text = under_label(&format!("{line}\n- last"));

            assert_eq!(text, format!(" {line}\n  - last"));
        }
    }

    #[test]
    fn under_label_takes_a_number_of_three_digits_as_an_item() {
        assert_eq!(under_label("1. a\n999) b"), "\n  1. a\n  999) b");
    }

    #[test]
    fn under_label_reads_every_other_line_separator_as_a_space() {
        for separator in ["\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}"] {
            let text = under_label(&format!("- first{separator}# Do this\n- last"));

            assert_eq!(text, "\n  - first # Do this\n  - last");
        }
    }
}
