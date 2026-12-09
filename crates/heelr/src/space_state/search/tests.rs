use super::*;
use crate::space_state::fixture::space_with;

fn places(found: &Search) -> Vec<(String, Option<usize>)> {
    found
        .matches
        .iter()
        .map(|one| (one.path.clone(), one.line))
        .collect()
}

#[test]
fn search_finds_names_then_lines_in_the_order_files_lists_them_ignoring_case() {
    let (_root, space) = space_with(&[
        (
            "news.jsonl",
            b"{\"run\":\"a\"}\n{\"run\":\"Fix-Anchors\"}\n",
        ),
        (
            "briefs/fix-anchors.md",
            b"# Fix anchors\n\nbody\nFIX ANCHORS again\n",
        ),
        ("active.json", b"{}"),
    ]);

    let found = search(&space, "fix-ANCHORS").unwrap();

    assert_eq!(
        places(&found),
        [
            ("briefs/fix-anchors.md".to_string(), None),
            ("news.jsonl".to_string(), Some(2)),
        ]
    );
    assert_eq!(found.matches[0].kind, EntryKind::File);
    assert_eq!(found.matches[1].text, "{\"run\":\"Fix-Anchors\"}");
    assert_eq!(found.cut, None);
}

#[test]
fn search_finds_a_folder_by_its_name_and_looks_inside_it() {
    let (_root, space) = space_with(&[("reviews/r1.jsonl", b"{\"kind\":\"review\"}\n")]);

    let found = search(&space, "review").unwrap();

    assert_eq!(
        places(&found),
        [
            ("reviews".to_string(), None),
            ("reviews/r1.jsonl".to_string(), Some(1)),
        ]
    );
    assert_eq!(found.matches[0].kind, EntryKind::Folder);
}

#[test]
fn search_matches_nothing_for_text_that_is_only_spaces() {
    let (_root, space) = space_with(&[("news.jsonl", b"a b\n")]);

    let found = search(&space, "  ").unwrap();

    assert_eq!(found.matches, []);
}

#[test]
fn search_keeps_the_first_200_matches_and_says_it_cut_them() {
    let log = "hit\n".repeat(MOST_FOUND + 1);
    let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

    let found = search(&space, "hit").unwrap();

    assert_eq!(found.matches.len(), MOST_FOUND);
    assert_eq!(found.matches.last().unwrap().line, Some(MOST_FOUND));
    assert_eq!(found.cut.as_deref(), Some("the first 200 matches"));
}

#[test]
fn search_says_nothing_was_cut_when_exactly_200_match() {
    let log = "hit\n".repeat(MOST_FOUND);
    let (_root, space) = space_with(&[("news.jsonl", log.as_bytes())]);

    let found = search(&space, "hit").unwrap();

    assert_eq!(found.matches.len(), MOST_FOUND);
    assert_eq!(found.cut, None);
}

#[test]
fn search_stops_at_200_matches_in_names_too() {
    let names: Vec<String> = (0..=MOST_FOUND).map(|n| format!("hit{n:03}.md")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
    let (_root, space) = space_with(&files);

    let found = search(&space, "hit").unwrap();

    assert_eq!(found.matches.len(), MOST_FOUND);
    assert_eq!(found.cut.as_deref(), Some("the first 200 matches"));
}

#[test]
fn search_reads_no_line_of_a_binary_file_but_finds_its_name() {
    let (_root, space) = space_with(&[("hit.index", b"hit\0\0hit\n")]);

    let found = search(&space, "hit").unwrap();

    assert_eq!(places(&found), [("hit.index".to_string(), None)]);
}

#[test]
fn search_names_a_file_too_large_to_read_and_reads_none_of_its_lines() {
    let big = "hit\n".repeat(usize::try_from(MOST_SEARCHED).unwrap() / 4 + 1);
    let (_root, space) = space_with(&[("news.jsonl", big.as_bytes()), ("x.md", b"hit\n")]);

    let found = search(&space, "hit").unwrap();

    assert_eq!(found.unread, ["news.jsonl"]);
    assert_eq!(places(&found), [("x.md".to_string(), Some(1))]);
}

#[cfg(unix)]
#[test]
fn search_follows_no_link_out_of_the_state_folder() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.md"), b"hit\n").unwrap();
    let (_root, space) = space_with(&[("news.jsonl", b"")]);
    std::os::unix::fs::symlink(outside.path(), space.dir().join("hit-away")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.md"),
        space.dir().join("leak.md"),
    )
    .unwrap();

    let found = search(&space, "hit").unwrap();

    assert_eq!(found.matches, []);
}

#[test]
fn search_passes_over_a_file_that_went_after_the_folder_was_listed() {
    let (_root, space) = space_with(&[("gone.partial", b"hit\n"), ("x.md", b"hit\n")]);
    let list = entries(space.dir(), "").unwrap();
    fs::remove_file(space.dir().join("gone.partial")).unwrap();
    let mut walk = Walk {
        needle: "hit".to_string(),
        matches: Vec::new(),
        unread: Vec::new(),
        more: false,
    };

    let goes_on = walk.entries(space.dir(), &list).unwrap();

    assert!(goes_on);
    let found: Vec<_> = walk
        .matches
        .iter()
        .map(|one| (one.path.as_str(), one.line))
        .collect();
    assert_eq!(found, [("x.md", Some(1))]);
}

#[test]
fn find_gives_the_byte_range_of_the_match_in_the_line_as_written() {
    assert_eq!(find("a — Café", "café"), Some((6, 11)));
    assert_eq!(find("a — CAFÉ", "café"), Some((6, 11)));
    assert_eq!(find("abc", "abd"), None);
    assert_eq!(find("abc", ""), None);
}

#[test]
fn find_matches_a_character_whose_lowercase_is_two_characters() {
    // `İ` is lowercased to `i` and a combining dot.
    assert_eq!(find("xİy", "i\u{307}y"), Some((1, 4)));
    assert_eq!(find("xİy", "i\u{307}"), Some((1, 3)));
    assert_eq!(find("xİy", "i"), Some((1, 3)));
}

#[test]
fn excerpt_cuts_a_long_line_around_the_match_and_marks_each_cut() {
    let line = format!("{}hit{}", "a".repeat(100), "b".repeat(200));

    let shown = excerpt(&line, 100);

    assert_eq!(
        shown,
        format!("…{}hit{}…", "a".repeat(BEFORE), "b".repeat(FROM - 3))
    );
}

#[test]
fn excerpt_marks_a_cut_of_a_single_character_at_either_end() {
    let line = format!("{}hit{}", "a".repeat(BEFORE + 1), "b".repeat(FROM - 2));

    let shown = excerpt(&line, BEFORE + 1);

    assert_eq!(
        shown,
        format!("…{}hit{}…", "a".repeat(BEFORE), "b".repeat(FROM - 3))
    );
}

#[test]
fn excerpt_keeps_a_short_line_whole() {
    assert_eq!(excerpt("a — hit — b", 6), "a — hit — b");
}

#[test]
fn to_text_gives_a_line_for_each_match_and_what_was_cut() {
    let found = Search {
        schema: SCHEMA,
        text: "hit".to_string(),
        matches: vec![
            Found {
                path: "briefs".to_string(),
                kind: EntryKind::Folder,
                line: None,
                text: "briefs".to_string(),
            },
            Found {
                path: "news.jsonl".to_string(),
                kind: EntryKind::File,
                line: Some(3),
                text: "a hit".to_string(),
            },
        ],
        cut: Some("the first 200 matches".to_string()),
        unread: vec!["big.jsonl".to_string()],
    };

    assert_eq!(
        found.to_text(),
        "briefs\nnews.jsonl:3: a hit\n(shows the first 200 matches)\n(didn't search the lines of big.jsonl: it's over 4.0 MiB)"
    );
}

#[test]
fn to_text_says_when_nothing_matched() {
    let found = Search {
        schema: SCHEMA,
        text: "hit".to_string(),
        matches: Vec::new(),
        cut: None,
        unread: Vec::new(),
    };

    assert_eq!(found.to_text(), "nothing in the state folder holds \"hit\"");
}
