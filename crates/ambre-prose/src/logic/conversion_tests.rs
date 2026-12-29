use super::*;
use crate::message::DocChar;
use crate::message::ProseEvent;
use ambre_core::index::Pos;

/// `ARCH-086`: a paste of Ambre's own bytes reads no HTML, so it waits on
/// no module. The same HTML from another application waits on the markup
/// module.
#[test]
fn a_paste_of_ambre_bytes_waits_on_no_module() {
    let mut state = ProseState::new().expect("a document");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "own".to_owned(),
    });
    let copied = state.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor: (block, Pos::<DocChar>::ZERO),
        focus: (block, Pos::<DocChar>::new(3)),
    });
    let Some(ProseEvent::Clipboard { payload, html, .. }) = copied.display.into_iter().next()
    else {
        panic!("a copy answers with the clipboard");
    };
    let paste = |payload| ProseCommand::Paste {
        at: (block, Pos::<DocChar>::ZERO),
        over: None,
        text: "own".to_owned(),
        html: Some(html.clone()),
        payload,
        held: crate::message::HeldMarks::default(),
    };
    assert_eq!(ProseState::conversion_family(&paste(Some(payload))), None);
    assert_eq!(
        ProseState::conversion_family(&paste(None)),
        Some(ConverterFamily::Markup)
    );
}

/// `ARCH-130`, `ARCH-126`: a paste owes the converter thread the read of
/// its HTML half, and changes nothing yet. The request holds the buffer
/// the command held, never a copy. The answer lands the paste formatted.
#[test]
fn a_paste_owes_its_html_read_to_the_converter_thread_and_writes_on_the_answer() {
    let mut state = ProseState::new().expect("a document");
    let block = state.root_blocks()[0];
    let html = "<h1>Title</h1>".to_owned();
    let held = html.as_ptr();
    let converter = host_converter();
    let asked = state.handle_conversion(
        ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: Some(html),
            payload: None,
            held: crate::message::HeldMarks::default(),
        },
        Ok(&converter),
    );
    assert!(asked.update.is_none(), "no delta before the answer");
    assert_eq!(state.text_of(&block).as_deref(), Some(""));
    let [(ticket, request)] = &state.take_file_requests()[..] else {
        panic!("the paste owes one read");
    };
    let Conversion::ReadHtml { html } = request else {
        panic!("the paste owes a read of its HTML half: {request:?}");
    };
    assert_eq!(html.as_ptr(), held, "the request holds the paste's text");
    assert_eq!(state.file_work(*ticket), Some(FileWork::Read));
    let landed = state
        .handle_file_converted(*ticket, converter.convert(request))
        .expect("the ticket is the document's own");
    assert!(landed.update.is_some(), "the answer writes the document");
    assert_eq!(state.text_of(&block).as_deref(), Some("Title"));
}

/// A paste whose read the module refused lands its plain text: the user
/// loses the formatting and keeps the words.
#[test]
fn a_paste_whose_read_fails_lands_its_plain_text() {
    let mut state = ProseState::new().expect("a document");
    let block = state.root_blocks()[0];
    let converter = host_converter();
    let _ = state.handle_conversion(
        ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: Some("<h1>Title</h1>".to_owned()),
            payload: None,
            held: crate::message::HeldMarks::default(),
        },
        Ok(&converter),
    );
    let [(ticket, _)] = &state.take_file_requests()[..] else {
        panic!("the paste owes one read");
    };
    let _ = state.handle_file_converted(*ticket, Err(ConvertError::Absent));
    assert_eq!(state.text_of(&block).as_deref(), Some("plain"));
}
