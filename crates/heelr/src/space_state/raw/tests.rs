use super::*;

/// A space whose state folder holds `files`, each a path under it and its bytes.
fn space_with(files: &[(&str, &[u8])]) -> (tempfile::TempDir, Space) {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();
    for (path, bytes) in files {
        let place = space.dir().join(path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(place, bytes).unwrap();
    }
    (root, space)
}

fn refusal(space: &Space, asked: &str) -> &'static str {
    match read(space, Path::new(asked)) {
        Err(Error::StatePath { why, .. }) => why,
        other => panic!("{asked} wasn't refused: {other:?}"),
    }
}

#[test]
fn files_lists_folders_first_then_files_each_by_name() {
    let (_root, space) = space_with(&[
        ("news.jsonl", b"{}\n"),
        ("briefs/b.md", b"b"),
        ("briefs/a.md", b"aa"),
        ("active.json", b"{}"),
        ("reviews/x.jsonl", b""),
    ]);

    let listed = files(&space, "sp1").unwrap();

    let top: Vec<_> = listed.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(top, ["briefs", "reviews", "active.json", "news.jsonl"]);
    let briefs = &listed.entries[0];
    assert_eq!(briefs.kind, EntryKind::Folder);
    let inside: Vec<_> = briefs
        .children
        .iter()
        .map(|e| (e.path.as_str(), e.size))
        .collect();
    assert_eq!(inside, [("briefs/a.md", 2), ("briefs/b.md", 1)]);
    assert_eq!(listed.root, space.dir());
}

#[test]
fn files_of_a_space_with_no_folder_is_empty() {
    let root = tempfile::tempdir().unwrap();
    let space = Space::new(root.path(), "sp1").unwrap();

    let listed = files(&space, "sp1").unwrap();

    assert_eq!(listed.entries, []);
}

#[cfg(unix)]
#[test]
fn files_lists_a_link_and_never_follows_it() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.md"), b"no").unwrap();
    let (_root, space) = space_with(&[("news.jsonl", b"")]);
    std::os::unix::fs::symlink(outside.path(), space.dir().join("away")).unwrap();

    let listed = files(&space, "sp1").unwrap();

    let away = listed.entries.iter().find(|e| e.name == "away").unwrap();
    assert_eq!(away.kind, EntryKind::Link);
    assert_eq!(away.children, []);
}

#[test]
fn read_refuses_a_path_with_dot_dot() {
    let (_root, space) = space_with(&[("news.jsonl", b"")]);

    assert_eq!(
        refusal(&space, "../sp1/news.jsonl"),
        "`..` would leave the state folder"
    );
    assert_eq!(
        refusal(&space, "briefs/../news.jsonl"),
        "`..` would leave the state folder"
    );
}

#[test]
fn read_refuses_an_absolute_path() {
    let (_root, space) = space_with(&[("news.jsonl", b"")]);
    let absolute = space.dir().join("news.jsonl");

    let refused = read(&space, &absolute);

    assert!(
        matches!(
            refused,
            Err(Error::StatePath {
                why: "it isn't relative to the state folder",
                ..
            })
        ),
        "{refused:?}"
    );
}

#[test]
fn read_refuses_a_dot_an_empty_path_a_folder_and_a_missing_file() {
    let (_root, space) = space_with(&[("briefs/a.md", b"a")]);

    assert_eq!(
        refusal(&space, "./briefs/a.md"),
        "`.` isn't a name in the state folder"
    );
    assert_eq!(refusal(&space, ""), "it names no file");
    assert_eq!(refusal(&space, "briefs"), "it isn't a file");
    assert_eq!(
        refusal(&space, "gone.md"),
        "no such file is in the state folder"
    );
}

#[cfg(unix)]
#[test]
fn read_refuses_a_link_that_leaves_the_state_folder() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.md"), b"no").unwrap();
    let (_root, space) = space_with(&[("news.jsonl", b"")]);
    std::os::unix::fs::symlink(
        outside.path().join("secret.md"),
        space.dir().join("leak.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(outside.path(), space.dir().join("away")).unwrap();

    assert_eq!(
        refusal(&space, "leak.md"),
        "a link takes it outside the state folder"
    );
    assert_eq!(
        refusal(&space, "away/secret.md"),
        "a link takes it outside the state folder"
    );
}

#[cfg(unix)]
#[test]
fn read_follows_a_link_that_stays_in_the_state_folder() {
    let (_root, space) = space_with(&[("briefs/a.md", b"the brief")]);
    std::os::unix::fs::symlink(space.dir().join("briefs/a.md"), space.dir().join("a.md")).unwrap();

    let opened = read(&space, Path::new("a.md")).unwrap();

    assert_eq!(opened.text, "the brief");
}

#[test]
fn read_gives_a_file_its_kind_by_its_name() {
    let (_root, space) = space_with(&[
        ("briefs/a.md", b"# A"),
        ("news.jsonl", b"{}"),
        ("demo.json", b"{}"),
        ("reviews/x.round-1.reviewers", b"security"),
    ]);

    let kinds: Vec<_> = [
        "briefs/a.md",
        "news.jsonl",
        "demo.json",
        "reviews/x.round-1.reviewers",
    ]
    .iter()
    .map(|path| read(&space, Path::new(path)).unwrap().kind)
    .collect();

    assert_eq!(
        kinds,
        [
            FileKind::Markdown,
            FileKind::Jsonl,
            FileKind::Json,
            FileKind::Text
        ]
    );
}

#[test]
fn read_gives_a_small_file_whole_with_the_path_asked_for() {
    let (_root, space) = space_with(&[("briefs/a.md", b"# A\n\nThe brief.\n")]);

    let opened = read(&space, Path::new("briefs/a.md")).unwrap();

    assert_eq!(
        opened,
        Opened {
            schema: SCHEMA,
            path: "briefs/a.md".to_string(),
            kind: FileKind::Markdown,
            size: 16,
            text: "# A\n\nThe brief.\n".to_string(),
            cut: None,
        }
    );
}

#[test]
fn read_says_a_file_with_a_nul_or_not_in_utf8_is_binary() {
    let (_root, space) = space_with(&[("work.index", b"head\0\0\x02"), ("odd.txt", b"\xff\xfe a")]);

    let index = read(&space, Path::new("work.index")).unwrap();
    let odd = read(&space, Path::new("odd.txt")).unwrap();

    assert_eq!(index.kind, FileKind::Binary);
    assert_eq!(index.size, 7);
    assert_eq!(index.text, "");
    assert_eq!(odd.kind, FileKind::Binary);
}

#[test]
fn read_gives_the_first_256_kib_of_a_large_file_and_says_so() {
    // One byte first, so the cap falls inside a two-byte character.
    let mut big = format!("a{}", "é".repeat(usize::try_from(MOST_BYTES).unwrap())).into_bytes();
    big.truncate(usize::try_from(MOST_BYTES).unwrap() * 2);
    let (_root, space) = space_with(&[("big.md", &big)]);

    let opened = read(&space, Path::new("big.md")).unwrap();

    assert_eq!(
        opened.kind,
        FileKind::Markdown,
        "a cut character isn't binary"
    );
    assert_eq!(opened.text.len(), usize::try_from(MOST_BYTES).unwrap() - 1);
    assert_eq!(opened.cut.as_deref(), Some("the first 256 KiB of 512 KiB"));
}

#[test]
fn read_gives_the_newest_500_records_of_a_long_log_and_says_so() {
    let log: String = (0..MOST_RECORDS + 20)
        .map(|n| format!("{{\"n\":{n}}}\n"))
        .collect();
    let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

    let opened = read(&space, Path::new("news.jsonl")).unwrap();

    let lines: Vec<_> = opened.text.lines().collect();
    assert_eq!(lines.len(), MOST_RECORDS);
    assert_eq!(lines[0], "{\"n\":20}");
    assert_eq!(lines.last(), Some(&"{\"n\":519}"));
    assert_eq!(opened.cut.as_deref(), Some("the last 500 records of 4 KiB"));
}

#[test]
fn read_drops_the_record_a_log_read_starts_inside() {
    let record = format!("{{\"text\":\"{}\"}}\n", "x".repeat(1000));
    let log = record.repeat(300);
    let (_root, space) = space_with(&[("watch.jsonl", log.as_bytes())]);

    let opened = read(&space, Path::new("watch.jsonl")).unwrap();

    let lines: Vec<_> = opened.text.lines().collect();
    assert!(lines.iter().all(|line| *line == record.trim_end()));
    assert_eq!(
        lines.len(),
        259,
        "256 KiB holds 259 whole records of 1,012 bytes"
    );
    assert_eq!(
        opened.cut.as_deref(),
        Some("the last 259 records of 296 KiB")
    );
}

#[test]
fn read_reads_a_log_whose_cut_falls_inside_a_character_as_text() {
    // The log is 256 KiB and `at` bytes long, so its last 256 KiB starts on the second
    // byte of the `—` in the first record.
    let first = "{\"text\":\"a — b\"}\n";
    let at = first.find('—').unwrap() + 1;
    let rest = format!("{{\"text\":\"{}\"}}\n", "x".repeat(1000));
    let total = at + usize::try_from(MOST_BYTES).unwrap();
    let count = (total - first.len()) / rest.len() - 1;
    let pad = total - first.len() - count * rest.len();
    let last = format!("{{\"p\":\"{}\"}}\n", "y".repeat(pad - 9));
    let log = format!("{first}{}{last}", rest.repeat(count));
    assert_eq!(log.len(), total);
    let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

    let opened = read(&space, Path::new("news.jsonl")).unwrap();

    assert_eq!(opened.kind, FileKind::Jsonl);
    let lines: Vec<_> = opened.text.lines().collect();
    assert_eq!(lines.len(), count + 1);
    assert_eq!(lines.last(), Some(&last.trim_end()));
}

#[test]
fn read_gives_a_short_log_whole_without_its_blank_lines() {
    let (_root, space) = space_with(&[("news.jsonl", b"{\"a\":1}\n\n{\"a\":2}\n")]);

    let opened = read(&space, Path::new("news.jsonl")).unwrap();

    assert_eq!(opened.text, "{\"a\":1}\n{\"a\":2}");
    assert_eq!(opened.cut, None);
}

#[test]
fn size_text_words_bytes_kib_and_mib() {
    assert_eq!(size_text(812), "812 B");
    assert_eq!(size_text(1024), "1 KiB");
    assert_eq!(size_text(MOST_BYTES), "256 KiB");
    assert_eq!(size_text(1024 * 1024), "1.0 MiB");
    assert_eq!(size_text(1024 * 1024 * 5 / 4), "1.2 MiB");
}

#[test]
fn to_text_draws_the_tree_and_a_files_cut() {
    let (_root, space) = space_with(&[("briefs/a.md", b"aa"), ("work.index", b"\0")]);

    let tree = files(&space, "sp1").unwrap().to_text();
    let binary = read(&space, Path::new("work.index")).unwrap().to_text();

    assert!(
        tree.ends_with("  briefs/\n    a.md  2 B\n  work.index  1 B"),
        "{tree}"
    );
    assert_eq!(binary, "a binary file of 1 B");
}
