//! Reading a message from the terminal, pasted or typed.

use super::*;

#[test]
fn next_message_takes_a_paste_of_several_lines_as_one_message() {
    let input = "\x1b[200~<hc>You are a fake.\n\nRead the brief.</hc>\x1b[201~\nnext\n";
    let mut messages = Messages::new(input.as_bytes());

    let read = [messages.next_message(), messages.next_message()];

    assert_eq!(
        read,
        [
            Some("<hc>You are a fake.\n\nRead the brief.</hc>".to_string()),
            Some("next".to_string())
        ]
    );
}

#[test]
fn next_message_skips_blank_lines_and_ends_with_the_input() {
    let mut messages = Messages::new("\n  \nhello\n\n".as_bytes());

    let read = [messages.next_message(), messages.next_message()];

    assert_eq!(read, [Some("hello".to_string()), None]);
}

#[test]
fn next_message_ends_a_paste_that_lost_its_end_where_the_next_one_starts() {
    let input = "\x1b[200~first\nstill first\n\x1b[200~second\x1b[201~\n";
    let mut messages = Messages::new(input.as_bytes());

    let read = [
        messages.next_message(),
        messages.next_message(),
        messages.next_message(),
    ];

    assert_eq!(
        read,
        [
            Some("first\nstill first".to_string()),
            Some("second".to_string()),
            None
        ]
    );
}

#[test]
fn next_message_gives_what_arrived_when_the_input_ends_inside_a_paste() {
    let mut messages = Messages::new("\x1b[200~half a\nmessage".as_bytes());

    let read = [messages.next_message(), messages.next_message()];

    assert_eq!(read, [Some("half a\nmessage".to_string()), None]);
}

#[test]
fn next_message_replaces_a_byte_that_is_not_utf8_and_keeps_reading() {
    let input: &[u8] = b"caf\xff\nnext\n";
    let mut messages = Messages::new(input);

    let read = [messages.next_message(), messages.next_message()];

    assert_eq!(
        read,
        [
            Some(format!("caf{}", char::REPLACEMENT_CHARACTER)),
            Some("next".to_string())
        ]
    );
}

#[test]
fn shown_puts_each_line_of_a_message_after_a_mark() {
    let message = "heelr news, no reply needed:\nrun `alpha` is ready";

    let text = shown(message);

    assert_eq!(
        text,
        "> heelr news, no reply needed:\r\n> run `alpha` is ready\r\n"
    );
}
