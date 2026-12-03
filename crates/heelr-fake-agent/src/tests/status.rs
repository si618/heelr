//! The status the agent reports to `hc`.

use super::*;

#[test]
fn report_gives_the_state_and_the_app() {
    let status = Status::of("idle");

    let report = status.report();

    assert_eq!(report, "\x1b]7501;state=idle:app=fake-agent\x1b\\");
}

#[test]
fn report_gives_the_kind_the_progress_and_the_message_in_base64() {
    let status = Status {
        state: "blocked".to_string(),
        msg: Some("hello world".to_string()),
        progress: Some(40),
        kind: Some("question".to_string()),
    };

    let report = status.report();

    assert_eq!(
        report,
        "\x1b]7501;state=blocked:app=fake-agent:kind=question:progress=40:msg=aGVsbG8gd29ybGQ=\x1b\\"
    );
}

#[test]
fn base64_pads_what_is_not_a_multiple_of_three_bytes() {
    let inputs = ["", "a", "ab", "abc", "abcd"];

    let encoded = inputs.map(|input| base64(input.as_bytes()));

    assert_eq!(encoded, ["", "YQ==", "YWI=", "YWJj", "YWJjZA=="]);
}
