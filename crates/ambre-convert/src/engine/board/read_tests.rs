use ambre_core::Rgb;

use super::*;
use crate::engine::board::values::{has_inline_markup, hex_color, plain_text};

fn read_str(text: &str) -> Result<BoardTree, FileRefusal> {
    read(&Payload::new(text.as_bytes().to_vec()))
}

#[test]
fn json_of_neither_tool_is_another_document() {
    assert_eq!(read_str("{\"name\":1}"), Err(FileRefusal::OtherDocument));
    assert_eq!(read_str("not json"), Err(FileRefusal::Malformed));
}

#[test]
fn miro_html_reads_as_lines_of_plain_text() {
    assert_eq!(
        plain_text("<p>One &amp; <strong>two</strong></p><p>three<br>four</p>"),
        "One & two\nthree\nfour"
    );
    assert!(has_inline_markup("<p>a <strong>b</strong></p>"));
    assert!(!has_inline_markup("<p>a</p>"));
}

#[test]
fn a_cycle_of_miro_parents_reads_from_the_canvas() {
    let board = read_str(
        r#"{"data":[
            {"id":"1","type":"frame","parent":{"id":"2"},"position":{"x":0,"y":0,"relativeTo":"parent_top_left"},"geometry":{"width":10,"height":10}},
            {"id":"2","type":"frame","parent":{"id":"1"},"position":{"x":0,"y":0,"relativeTo":"parent_top_left"},"geometry":{"width":10,"height":10}}
        ]}"#,
    )
    .expect("a board");
    assert_eq!(board.depth, BoardDepth::Exceeded);
}

#[test]
fn hex_colours_read_in_both_lengths() {
    let v = |s: &'static str| Json::Text(std::borrow::Cow::Borrowed(s));
    assert_eq!(
        hex_color(Some(&v("#ff8000"))),
        Some(Rgb::from_channels(255, 128, 0))
    );
    assert_eq!(
        hex_color(Some(&v("#f80"))),
        Some(Rgb::from_channels(255, 136, 0))
    );
    assert_eq!(hex_color(Some(&v("transparent"))), None);
}
