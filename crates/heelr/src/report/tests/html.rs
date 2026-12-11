//! The page as HTML.

use super::*;

#[test]
fn to_html_shows_each_run_with_its_status_progress_and_time() {
    let page = Page {
        drover: seat("idle"),
        runs: vec![Run {
            name: "fix-anchors".to_string(),
            worker: seat("working"),
            progress: Some(progress(
                "fix-anchors",
                1_795_000_320_000,
                "Moved two anchors",
                Some(40),
            )),
        }],
        at: 1_795_000_380_000,
        ..empty_page()
    };

    let html = page.to_html();

    assert!(html.contains("<h1>Space sp1</h1>"), "{html}");
    assert!(
        html.contains("<p class=\"meta\">Rendered 2026-11-18 11:13 UTC. Drover: idle.</p>"),
        "{html}"
    );
    assert!(
        html.contains(
            "<span class=\"name\">fix-anchors</span><span class=\"status working\">working</span>"
        ),
        "{html}"
    );
    assert!(
        html.contains("<p class=\"text\">Moved two anchors</p>"),
        "{html}"
    );
    assert!(html.contains("<span style=\"width:40%\">"), "{html}");
    assert!(
        html.contains("<div class=\"when\">40% done. Reported 2026-11-18 11:12 UTC</div>"),
        "{html}"
    );
}

#[test]
fn to_html_says_when_a_run_or_the_drover_has_no_terminal() {
    let page = Page {
        runs: vec![Run {
            name: "abandoned".to_string(),
            worker: None,
            progress: None,
        }],
        ..empty_page()
    };

    let html = page.to_html();

    assert!(html.contains("Drover: not running."), "{html}");
    assert!(
        html.contains(
            "<span class=\"name\">abandoned</span><span class=\"status \">not running</span>"
        ),
        "{html}"
    );
}

#[test]
fn to_html_shows_each_piece_of_news_with_its_kind_and_leaves_out_its_detail() {
    let page = Page {
        news: vec![news(
            1_795_000_320_000,
            Kind::NeedsYou,
            "add-tests",
            Some("Waiting for a permission"),
        )],
        ..empty_page()
    };

    let html = page.to_html();

    assert!(
        html.contains(
            "<span class=\"name\">add-tests</span><span class=\"status needs-you\">needs you</span>"
        ),
        "{html}"
    );
    assert!(!html.contains("Waiting for a permission"), "{html}");
    assert!(
        html.contains("<div class=\"when\">2026-11-18 11:12 UTC</div>"),
        "{html}"
    );
}

#[test]
fn to_html_labels_a_turn_that_ended_without_run_deliver() {
    let page = Page {
        news: vec![news(0, Kind::TurnEnded, "add-tests", None)],
        ..empty_page()
    };

    let html = page.to_html();

    assert!(
        html.contains(
            "<span class=\"name\">add-tests</span><span class=\"status turn-ended\">ended its turn</span>"
        ),
        "{html}"
    );
}

#[test]
fn to_html_heads_the_page_of_a_space_in_a_demo_with_demo() {
    let page = Page {
        demo: true,
        ..empty_page()
    };

    let html = page.to_html();

    assert!(html.contains("<h1>Demo: space sp1</h1>"), "{html}");
}

#[test]
fn to_html_says_when_there_are_no_runs_and_no_news() {
    let html = empty_page().to_html();

    assert!(html.contains("No runs yet."), "{html}");
    assert!(html.contains("No news yet."), "{html}");
}

#[test]
fn to_html_escapes_what_an_agent_wrote() {
    let markup = "<script>alert(\"1\" & '2')</script>";
    let page = Page {
        drover: seat(markup),
        runs: vec![Run {
            name: "fix-anchors".to_string(),
            worker: seat(markup),
            progress: Some(progress("fix-anchors", 0, markup, None)),
        }],
        news: vec![news(0, Kind::Failed, markup, Some(markup))],
        ..empty_page()
    };

    let html = page.to_html();

    let escaped = "&lt;script&gt;alert(&quot;1&quot; &amp; &#39;2&#39;)&lt;/script&gt;";
    assert_eq!(html.matches(escaped).count(), 4, "{html}");
    assert!(!html.contains("<script>alert"), "{html}");
}

#[test]
fn to_html_gives_each_status_hc_reports_its_own_class() {
    for word in ["working", "blocked", "idle", "done", "error"] {
        assert_eq!(
            status_html(word),
            format!("<span class=\"status {word}\">{word}</span>")
        );
    }
}

#[test]
fn to_html_gives_a_status_no_class_unless_hc_reports_that_word() {
    let html = status_html("themes");

    assert_eq!(html, "<span class=\"status \">themes</span>");
}

#[test]
fn to_html_caps_a_progress_figure_at_100() {
    let page = Page {
        runs: vec![Run {
            name: "fix-anchors".to_string(),
            worker: None,
            progress: Some(progress("fix-anchors", 0, "Done twice", Some(250))),
        }],
        ..empty_page()
    };

    let html = page.to_html();

    assert!(html.contains("width:100%"), "{html}");
    assert!(html.contains("100% done. Reported"), "{html}");
}

#[test]
fn to_html_has_a_theme_control_that_applies_before_the_first_paint() {
    let html = empty_page().to_html();

    let head = html.split("</head>").next().unwrap();
    assert!(head.contains("heelr.report.theme"), "{head}");
    for theme in ["auto", "dark", "light"] {
        assert!(
            html.contains(&format!("data-set-theme=\"{theme}\"")),
            "{theme}"
        );
    }
}

#[test]
fn to_html_names_the_drover_on_the_news_of_its_end() {
    let page = Page {
        news: vec![News::drover_ended(
            0,
            "t1",
            "exited with code 0".to_string(),
        )],
        ..empty_page()
    };

    let html = page.to_html();

    assert!(
        html.contains(
            "<span class=\"name\">drover</span><span class=\"status failed\">drover ended</span>"
        ),
        "{html}"
    );
}
