//! Text put into a file an agent reads, so it can't be taken for the file's own structure.

/// `text` with each run of white space as one space, so a claim can't start a line of its
/// own and read as a heading or a list item of the brief.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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
