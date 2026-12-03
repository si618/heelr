//! Reading git's patch into files, hunks, and rows.

use super::*;

#[test]
fn parse_numbers_each_side_from_the_hunks_heading() {
    let rows = rows_of(PATCH);

    assert_eq!(
        rows,
        [
            (
                Kind::Hunk,
                None,
                None,
                "@@ -3,4 +3,5 @@ fn heading() {".to_string()
            ),
            (Kind::Context, Some(3), Some(3), "three".to_string()),
            (Kind::Removed, Some(4), None, "four".to_string()),
            (Kind::Added, None, Some(4), "4".to_string()),
            (Kind::Added, None, Some(5), "four and a half".to_string()),
            (Kind::Context, Some(5), Some(6), "five".to_string()),
            (Kind::Context, Some(6), Some(7), String::new()),
        ]
    );
}

#[test]
fn parse_starts_each_hunk_at_its_own_numbers() {
    let patch = "diff --git a/a b/a\n@@ -1 +1 @@\n-x\n+y\n@@ -40,2 +50,2 @@\n z\n-old\n+new\n";

    let rows = rows_of(patch);

    assert_eq!(rows[1], (Kind::Removed, Some(1), None, "x".to_string()));
    assert_eq!(rows[2], (Kind::Added, None, Some(1), "y".to_string()));
    assert_eq!(
        rows[4],
        (Kind::Context, Some(40), Some(50), "z".to_string())
    );
    assert_eq!(rows[6], (Kind::Added, None, Some(51), "new".to_string()));
}

#[test]
fn parse_takes_a_changed_line_that_looks_like_a_heading_as_a_line() {
    let patch = "\
diff --git a/notes b/notes
--- a/notes
+++ b/notes
@@ -1,3 +1,3 @@
--- a/removed
+++ b/added
-diff --git a/x b/x
+@@ -1 +1 @@
 Binary files a and b differ
";

    let sections = parse(patch);

    assert_eq!(sections.len(), 1);
    assert!(!sections[0].binary);
    let rows: Vec<(Kind, &str)> = sections[0]
        .rows
        .iter()
        .map(|row| (row.kind, row.text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (Kind::Hunk, "@@ -1,3 +1,3 @@"),
            (Kind::Removed, "-- a/removed"),
            (Kind::Added, "++ b/added"),
            (Kind::Removed, "diff --git a/x b/x"),
            (Kind::Added, "@@ -1 +1 @@"),
            (Kind::Context, "Binary files a and b differ"),
        ]
    );
}

#[test]
fn parse_gives_a_section_to_each_file_and_marks_a_binary_one() {
    let patch = "\
diff --git a/logo.png b/logo.png
index 1111111..2222222 100644
Binary files a/logo.png and b/logo.png differ
diff --git a/old.txt b/new.txt
similarity index 100%
rename from old.txt
rename to new.txt
diff --git a/work.txt b/work.txt
--- a/work.txt
+++ b/work.txt
@@ -1 +1 @@
-x
+y
";

    let sections = parse(patch);

    let shape: Vec<(bool, usize)> = sections
        .iter()
        .map(|section| (section.binary, section.rows.len()))
        .collect();
    assert_eq!(shape, [(true, 0), (false, 0), (false, 3)]);
}

#[test]
fn parse_reads_what_happened_to_each_file_from_its_headings() {
    let patch = "\
diff --git a/added.txt b/added.txt
new file mode 100644
--- /dev/null
+++ b/added.txt
@@ -0,0 +1 @@
+x
diff --git a/gone.txt b/gone.txt
deleted file mode 100644
--- a/gone.txt
+++ /dev/null
@@ -1 +0,0 @@
-x
diff --git a/old.txt b/new.txt
similarity index 90%
rename from old.txt
rename to new.txt
diff --git a/emptied.txt b/emptied.txt
--- a/emptied.txt
+++ b/emptied.txt
@@ -1,2 +0,0 @@
-deleted file mode 100644
-new file mode 100644
";

    let sections = parse(patch);

    let statuses: Vec<Status> = sections.iter().map(|section| section.status).collect();
    assert_eq!(
        statuses,
        [
            Status::Added,
            Status::Deleted,
            Status::Renamed,
            Status::Modified
        ]
    );
}

#[test]
fn parse_takes_the_headings_of_a_file_after_a_hunk_as_headings() {
    let patch = "\
diff --git a/a b/a
--- a/a
+++ b/a
@@ -1 +1 @@
-x
+y
diff --git a/b b/b
--- a/b
+++ b/b
@@ -7 +7 @@
-old
+new
";

    let sections = parse(patch);

    let second: Vec<(Kind, &str)> = sections[1]
        .rows
        .iter()
        .map(|row| (row.kind, row.text.as_str()))
        .collect();
    assert_eq!(
        second,
        [
            (Kind::Hunk, "@@ -7 +7 @@"),
            (Kind::Removed, "old"),
            (Kind::Added, "new"),
        ]
    );
}

#[test]
fn parse_keeps_what_git_says_of_a_missing_newline_as_a_note() {
    let patch = "diff --git a/a b/a\n@@ -1 +1 @@\n-x\n\\ No newline at end of file\n+y\n";

    let rows = rows_of(patch);

    assert_eq!(
        rows[2],
        (
            Kind::Note,
            None,
            None,
            "No newline at end of file".to_string()
        )
    );
    assert_eq!(rows[3], (Kind::Added, None, Some(1), "y".to_string()));
}
