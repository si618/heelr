//! The work a demo's repository holds, so a review of a demo's run reads as a review of
//! real work does: a few files of C#, Rust, Markdown, and TypeScript that a fake worker
//! changes, adds, and removes.

/// One file of a demo's repository. `before` is what the repository starts with, and
/// `after` what a fake worker makes of it. A file with no `before` is one the worker adds,
/// and one with no `after` is one it removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sample {
    /// The path from the top of the repository, with `/` between its parts.
    pub path: &'static str,
    pub before: Option<&'static str>,
    pub after: Option<&'static str>,
}

/// The files a fake worker touches at each of its first steps, in the order of the steps.
pub(super) const STEPS: [&[Sample]; 4] = [
    &[
        Sample {
            path: "src/Orders/OrderService.cs",
            before: Some(include_str!("sample/order-service.before.cs.txt")),
            after: Some(include_str!("sample/order-service.after.cs.txt")),
        },
        Sample {
            path: "src/Orders/LegacyTotals.cs",
            before: Some(include_str!("sample/legacy-totals.cs.txt")),
            after: None,
        },
    ],
    &[
        Sample {
            path: "crates/ledger/src/lib.rs",
            before: Some(include_str!("sample/ledger.before.rs.txt")),
            after: Some(include_str!("sample/ledger.after.rs.txt")),
        },
        Sample {
            path: "crates/ledger/src/money.rs",
            before: None,
            after: Some(include_str!("sample/money.rs.txt")),
        },
    ],
    &[
        Sample {
            path: "docs/orders.md",
            before: Some(include_str!("sample/orders.before.md.txt")),
            after: Some(include_str!("sample/orders.after.md.txt")),
        },
        Sample {
            path: "docs/changelog.md",
            before: None,
            after: Some(include_str!("sample/changelog.md.txt")),
        },
        Sample {
            path: "docs/todo.md",
            before: Some(include_str!("sample/todo.md.txt")),
            after: None,
        },
    ],
    &[Sample {
        path: "web/src/orders.ts",
        before: Some(include_str!("sample/orders-client.before.ts.txt")),
        after: Some(include_str!("sample/orders-client.after.ts.txt")),
    }],
];

/// Every file of the sample, in the order of the steps that touch them.
pub(super) fn all() -> impl Iterator<Item = &'static Sample> {
    STEPS.iter().flat_map(|step| step.iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_holds_files_changed_added_and_removed_in_four_languages() {
        let kinds = |extension: &str| -> Vec<(bool, bool)> {
            all()
                .filter(|sample| sample.path.ends_with(extension))
                .map(|sample| (sample.before.is_some(), sample.after.is_some()))
                .collect()
        };

        assert_eq!(kinds(".cs"), [(true, true), (true, false)]);
        assert_eq!(kinds(".rs"), [(true, true), (false, true)]);
        assert_eq!(kinds(".md"), [(true, true), (false, true), (true, false)]);
        assert_eq!(kinds(".ts"), [(true, true)]);
    }

    #[test]
    fn all_changes_every_file_it_keeps_and_leaves_no_whitespace_error() {
        for sample in all() {
            assert_ne!(sample.before, sample.after, "{}", sample.path);
            for text in [sample.before, sample.after].into_iter().flatten() {
                assert!(text.ends_with('\n'), "{} has no last newline", sample.path);
                // The demo's check is `git diff --check`, which a line that ends in a
                // space or holds a tab after a space fails.
                let bad = text.lines().find(|line| line.ends_with([' ', '\t']));
                assert_eq!(bad, None, "{}", sample.path);
            }
        }
    }
}
