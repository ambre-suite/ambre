use ambre_bus::interop::InteropAnswer;
use ambre_convert::{Conversion, ConvertError, Converted, Converter};
#[cfg(not(target_arch = "wasm32"))]
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Count, Elements, StopCause, Weight};
use base64::Engine as _;
use kurbo::{Point, Rect, Size};

use super::*;
use crate::logic::command::{ToileCommand, ToileRequest};
use crate::logic::document::values::{ElementStyle, ShapeKind};
use crate::message::{LockState, ToileImportFormat};

const AT: Point = Point::new(400.0, 300.0);

/// What Word and a browser put beside the text: runs, a list, and a picture
/// the page only names.
const PAGE: &str = "<p>a <b>bold</b> word</p><ul><li>one</li><li>two</li></ul>\
                    <img src='https://elsewhere.example/p.png'>";

fn paste(content: ForeignPaste) -> ToileCommand {
    ToileCommand::PasteForeign {
        content,
        at: AT,
        correlate: Some(Token::FIRST),
    }
}

fn typed(text: &str) -> ToileCommand {
    paste(ForeignPaste::Letters(text.into()))
}

fn page(text: &str, html: &str) -> ToileCommand {
    paste(ForeignPaste::Page {
        text: text.to_owned(),
        html: html.to_owned(),
    })
}

fn run(conversion: &Conversion) -> Result<Converted, ConvertError> {
    Converter::load(conversion.family(), &ambre_core::Payload::new(Vec::new()))
        .and_then(|converter| converter.convert(conversion))
}

/// The one element `out` created, which answers the token of the paste.
fn created(out: &ToileOutcome) -> Id<Element> {
    let ids: Vec<_> = out
        .display
        .iter()
        .filter_map(|e| match e {
            ToileEvent::ElementCreated { id, correlate } => {
                assert_eq!(*correlate, Some(Token::FIRST));
                Some(id.clone())
            }
            _ => None,
        })
        .collect();
    let [id] = &ids[..] else {
        panic!("one element: {ids:?}");
    };
    id.clone()
}

fn split(st: &mut ToileState, id: &Id<Element>) -> ToileOutcome {
    st.handle_command(ToileCommand::SplitNote { id: id.clone() })
}

fn notes_of(out: &ToileOutcome) -> Vec<Id<Element>> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::NoteSplit(notes) => Some(notes.clone()),
            _ => None,
        })
        .expect("the split answers its notes")
}

fn body(st: &ToileState, id: &Id<Element>) -> Body {
    super::super::codec::body_of(&st.element_map(id).expect("on the board")).expect("a body")
}

fn texts(st: &ToileState, notes: &[Id<Element>]) -> Vec<String> {
    notes
        .iter()
        .map(|id| body(st, id).text().to_owned())
        .collect()
}

fn refusal(out: &ToileOutcome) -> &ToileError {
    assert!(out.update.is_none(), "a refusal writes nothing");
    match &out.display[..] {
        [ToileEvent::Error(error)] => error,
        other => panic!("one refusal: {other:?}"),
    }
}

/// `TOILE-366`: a text lands as one note centred on the pointer, its line
/// breaks read as one kind, and one undo takes it back.
#[test]
fn a_text_lands_as_one_note_and_one_undo_takes_it_back() {
    let mut st = ToileState::new();
    let out = st.handle_command(typed("one\r\ntwo\rthree\r\n"));
    let id = created(&out);
    assert_eq!(body(&st, &id), "one\ntwo\nthree".into());
    let em = st.element_map(&id).expect("on the board");
    assert_eq!(kind_of(&em), ElementKind::Sticky);
    assert_eq!(st.bounds_of(&id).map(|b| b.center()), Some(AT));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

/// `TOILE-366`: a formatted page gives the runs and the lists its paste in
/// the editor gives.
#[test]
fn a_page_lands_the_body_the_editor_reads() {
    let mut st = ToileState::new();
    let out = st.handle_converted(page("plain", PAGE));
    let read = Conversion::ReadHtmlBody {
        html: PAGE.to_owned(),
    };
    let Ok(Converted::Body(read)) = run(&read) else {
        panic!("the page reads");
    };
    // The picture left out at the end leaves no line.
    assert_eq!(read.text(), "a bold word\none\ntwo\n");
    let expected = read.slice(span_of(&"a bold word\none\ntwo".into()));
    let landed = body(&st, &created(&out));
    assert_eq!(landed, expected);
    assert!(landed.runs().any(|(_, look)| look.weight.is_some()));
    assert_eq!(
        landed
            .paragraphs()
            .filter(|(.., look)| look.list.is_some())
            .count(),
        2
    );
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

/// `TOILE-354`: a page the module refuses, reads no letter of, or never sees
/// lands its plain text.
#[test]
fn a_page_no_module_reads_lands_its_plain_text() {
    for answer in [Err(ConvertError::Absent), Ok(Converted::Body(" \n".into()))] {
        let mut st = ToileState::new();
        st.handle_conversion(page("plain", PAGE));
        let requests = st.take_file_requests();
        let [(ticket, _)] = &requests[..] else {
            panic!("one read owed: {}", requests.len());
        };
        let out = st.handle_file_converted(*ticket, answer).expect("its own");
        assert_eq!(body(&st, &created(&out)), "plain".into());
    }

    let unloaded = |st: &mut ToileState, text: &str| {
        let content = ForeignPaste::Page {
            text: text.to_owned(),
            html: PAGE.to_owned(),
        };
        st.paste_unconverted(
            content,
            AT,
            Some(Token::FIRST),
            StopCause::ConverterUnavailable,
        )
    };
    let mut st = ToileState::new();
    let out = unloaded(&mut st, "plain");
    assert_eq!(body(&st, &created(&out)), "plain".into());
    // With no text beside the page, the user learns why nothing landed.
    let out = unloaded(&mut st, "");
    assert!(out.update.is_none());
    assert!(matches!(
        &out.display[..],
        [ToileEvent::Interop(InteropAnswer::Failed(_))]
    ));
}

fn png() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(8, 4)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a PNG encodes");
    bytes.into_inner()
}

fn picture_page(bytes: &[u8]) -> String {
    let file = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("<img src='data:;base64,{file}'>")
}

/// The boxes, the kinds and the uploads `out` left, for two boards that must
/// match but for their ids.
fn landed(st: &ToileState, out: &ToileOutcome) -> (Vec<(ElementKind, Rect)>, usize) {
    let boxes = st
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            crate::message::NodeId::Element(id) => {
                Some((kind_of(&st.element_map(id)?), st.bounds_of(id)?))
            }
            crate::message::NodeId::Connector(_) => None,
        })
        .collect();
    let uploads = out
        .requests
        .iter()
        .filter(|r| matches!(r, ToileRequest::UploadMedia { .. }))
        .count();
    (boxes, uploads)
}

/// `TOILE-356`: a picture alone lands as the same file dropped at the same
/// point does.
#[test]
fn a_picture_alone_lands_as_a_dropped_one() {
    let mut dropped = ToileState::new();
    let drop = dropped.handle_converted(ToileCommand::import(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::new(png()),
        AT,
    ));
    let mut pasted = ToileState::new();
    let paste = pasted.handle_converted(page("", &picture_page(&png())));
    let expected = landed(&dropped, &drop);
    assert_ne!(expected, (Vec::new(), 0), "the drop did something");
    assert_eq!(landed(&pasted, &paste), expected);
}

/// `TOILE-355`: a sheet copies a picture of its range beside the text. The
/// text lands, one line for each row, and the picture does not.
#[test]
fn a_range_of_a_sheet_lands_its_text_and_no_picture() {
    let mut st = ToileState::new();
    let html = format!(
        "<table><tr><td>a</td><td>1</td></tr><tr><td>b</td><td>2</td></tr></table>{}",
        picture_page(&png())
    );
    let out = st.handle_converted(page("a\t1\r\nb\t2\r\n", &html));
    assert_eq!(body(&st, &created(&out)).text(), "a\t1\nb\t2");
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert!(out.requests.is_empty(), "no picture left for the relay");
}

/// `TOILE-357`: a picture a page names by its address asks for nothing.
#[test]
fn a_remote_picture_asks_for_nothing() {
    let mut st = ToileState::new();
    let out = st.handle_converted(page("", "<img src='https://elsewhere.example/p.png'>"));
    assert_eq!(*refusal(&out), ToileError::NothingToPaste);
    assert!(out.requests.is_empty());
    let out = st.handle_converted(page("text", PAGE));
    assert!(out.requests.is_empty());
    assert!(!body(&st, &created(&out)).text().contains("elsewhere"));
}

/// `TOILE-359`: a page with no plain text and no picture still gives its
/// letters.
#[test]
fn a_page_alone_gives_its_letters() {
    let mut st = ToileState::new();
    let out = st.handle_converted(page("", "<p>only here</p>"));
    assert_eq!(body(&st, &created(&out)), "only here".into());
}

/// `TOILE-358`, `TOILE-359`: a note takes its bound and refuses one letter
/// more, before any module loads. A blank text is refused too.
#[test]
fn a_text_past_the_bound_or_blank_is_refused() {
    let max = PASTED_NOTE_MAX.to_usize();
    let mut st = ToileState::new();
    created(&st.handle_command(typed(&"e".repeat(max))));
    let long = "e".repeat(max + 1);
    assert_eq!(
        *refusal(&st.handle_command(typed(&long))),
        ToileError::NoteTooLong
    );
    let out = st.handle_conversion(page(&long, PAGE));
    assert_eq!(*refusal(&out), ToileError::NoteTooLong);
    assert!(st.take_file_requests().is_empty(), "no module is asked");
    // The page may hold more than the text beside it.
    let out = st.handle_converted(page("short", &format!("<p>{long}</p>")));
    assert_eq!(*refusal(&out), ToileError::NoteTooLong);
    assert_eq!(
        *refusal(&st.handle_command(typed(" \n"))),
        ToileError::NothingToPaste
    );
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
}

/// `TOILE-365`: a paste changes no element the board holds.
#[test]
fn a_paste_changes_no_other_element() {
    let mut st = ToileState::new();
    let _ = st.handle_command(typed("there before"));
    let before = board(&st);
    let _ = st.handle_command(typed("pasted"));
    let after = board(&st);
    assert_eq!(after.len(), 2);
    assert_eq!(after[..1], before);
}

/// `TOILE-363`: a note grows with its text, up to its widest and its tallest.
#[test]
fn a_note_grows_with_its_text() {
    let size = |text: &str| note_size(&text.into());
    assert_eq!(size("short"), Size::new(NOTE_SIDE.get(), NOTE_SIDE.get()));
    let line = "a line of about forty letters in a note\n";
    let (some, many) = (size(&line.repeat(12)), size(&line.repeat(60)));
    assert!(some.width > NOTE_SIDE.get() && some.width <= NOTE_WIDEST.get());
    assert_eq!(many.width, NOTE_WIDEST.get());
    assert!(many.height > some.height);
    assert_eq!(size(&line.repeat(5_000)).height, NOTE_TALLEST.get());
}

/// `TOILE-360`: a split leaves one note per line that holds a letter. The note
/// keeps its first line and its id, the others take its style, and one undo
/// takes the whole split back.
#[test]
fn a_split_makes_one_note_per_line_in_one_undo_step() {
    let mut st = ToileState::new();
    let out = st.handle_converted(page("plain", PAGE));
    let id = created(&out);
    let whole = body(&st, &id);
    let corner = st.bounds_of(&id).expect("placed").origin();
    let style = ElementStyle {
        fill: Some(ambre_core::Rgba::from_bits(0xDFF0_E3FF)),
        ..ElementStyle::for_kind(ElementKind::Sticky)
    };
    st.handle_command(ToileCommand::RestyleElements {
        ids: vec![id.clone()],
        style: style.clone(),
    });

    let out = split(&mut st, &id);
    let notes = notes_of(&out);
    assert_eq!(notes.first(), Some(&id));
    assert_eq!(texts(&st, &notes), ["a bold word", "one", "two"]);
    let bold = body(&st, &id)
        .runs()
        .any(|(_, look)| look.weight == Some(Weight::Bold));
    assert!(bold, "a line keeps its looks");
    let boxes: Vec<Rect> = notes
        .iter()
        .map(|id| st.bounds_of(id).expect("placed"))
        .collect();
    assert_eq!(boxes[0].origin(), corner);
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            assert!(a.intersect(*b).is_zero_area(), "{a:?} covers {b:?}");
        }
    }
    for note in &notes {
        assert_eq!(st.style_of(note).fill, style.fill);
        assert!(
            body(&st, note)
                .paragraphs()
                .all(|(.., look)| look.list.is_none()),
            "a note of one item is no list"
        );
    }

    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(body(&st, &id), whole);
}

/// `TOILE-341`: each note of a split joins the frame it lands in, and one
/// undo takes the notes and their places in the frame back.
#[test]
fn the_notes_of_a_split_join_their_frame() {
    let mut st = ToileState::new();
    let frame = created(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Frame,
        at: Point::new(-1000.0, -1000.0),
        size: Size::new(2000.0, 2000.0),
        content: InitContent::None,
        fill: None,
        correlate: Some(Token::FIRST),
    }));
    let note = created(&st.handle_command(typed("one\ntwo\nthree")));
    assert_eq!(st.membership_of(&frame), std::slice::from_ref(&note));
    let out = split(&mut st, &note);
    assert_eq!(st.membership_of(&frame), notes_of(&out));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.membership_of(&frame), [note]);
}

/// `TOILE-361`: a split takes its bound and refuses one line more, 5,000
/// lines included, with the note left whole.
#[test]
fn a_split_past_the_bound_is_refused_whole() {
    let max = SPLIT_MAX.get() as usize;
    let lines = |n: usize| vec!["ab"; n].join("\n");
    for over in [max + 1, 5_000] {
        let mut st = ToileState::new();
        let id = created(&st.handle_command(typed(&lines(over))));
        assert_eq!(*refusal(&split(&mut st, &id)), ToileError::TooManyNotes);
        assert_eq!(body(&st, &id).text(), lines(over));
    }
    let mut st = ToileState::new();
    let id = created(&st.handle_command(typed(&lines(max))));
    assert_eq!(notes_of(&split(&mut st, &id)).len(), max);
}

/// `TOILE-360`: a note of one line, a locked note and a shape stay as they
/// are.
#[test]
fn a_split_leaves_what_it_cannot_split() {
    let mut st = ToileState::new();
    let one = created(&st.handle_command(typed("one line\n\n  \n")));
    assert!(split(&mut st, &one).update.is_none());

    let two = created(&st.handle_command(typed("one\ntwo")));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![two.clone()],
        lock: LockState::Locked,
    });
    assert!(split(&mut st, &two).update.is_none());

    let shape = created(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: AT,
        size: Size::new(50.0, 50.0),
        content: InitContent::None,
        fill: None,
        correlate: Some(Token::FIRST),
    }));
    assert_eq!(
        *refusal(&split(&mut st, &shape)),
        ToileError::ContentKindMismatch
    );
    assert_eq!(st.element_count(), Count::<Elements>::new(3));
}

/// Every element of `st` with its text and its box, back to front.
fn board(st: &ToileState) -> Vec<(Id<Element>, String, Rect)> {
    st.layer_order()
        .iter()
        .filter_map(|node| match node {
            crate::message::NodeId::Element(id) => Some((
                id.clone(),
                body(st, id).text().to_owned(),
                st.bounds_of(id)?,
            )),
            crate::message::NodeId::Connector(_) => None,
        })
        .collect()
}

/// `TOILE-366`, `TOILE-360`: a second peer reads the pasted note and its
/// split. A letter it types in the first line meanwhile stays in that note.
#[test]
fn two_peers_read_one_paste_and_one_split() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let out = a.handle_command(typed("one\ntwo\nthree"));
    let id = created(&out);
    b.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(board(&a), board(&b));

    let from_a = split(&mut a, &id).update.expect("a split writes");
    let from_b = b
        .handle_command(ToileCommand::SetText {
            id: id.clone(),
            base: "one\ntwo\nthree".into(),
            text: "one!\ntwo\nthree".into(),
        })
        .update
        .expect("an edit writes");
    b.apply_remote(&from_a);
    a.apply_remote(&from_b);
    assert_eq!(board(&a), board(&b));
    let read: Vec<String> = board(&a).into_iter().map(|(_, text, _)| text).collect();
    assert_eq!(read, ["one!", "two", "three"]);
}

/// `TOILE-360`: a letter a peer types meanwhile in a line that moved out is
/// kept, at the end of the first note. No note comes back half empty.
#[test]
fn a_letter_typed_in_a_line_that_moved_out_is_kept() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let id = created(&a.handle_command(typed("one\ntwo")));
    b.apply_remote_snapshot(&a.export_snapshot());
    let from_a = split(&mut a, &id).update.expect("a split writes");
    let from_b = b
        .handle_command(ToileCommand::SetText {
            id: id.clone(),
            base: "one\ntwo".into(),
            text: "one\ntwo!".into(),
        })
        .update
        .expect("an edit writes");
    b.apply_remote(&from_a);
    a.apply_remote(&from_b);
    assert_eq!(board(&a), board(&b));
    let read: Vec<String> = board(&a).into_iter().map(|(_, text, _)| text).collect();
    assert_eq!(read, ["one!", "two"]);
}

/// What `st` holds beside its elements and their order, and the members each
/// group and frame lists.
#[cfg(not(target_arch = "wasm32"))]
fn links(st: &ToileState) -> impl PartialEq + std::fmt::Debug + use<> {
    let loro::LoroValue::Map(board) = st.deep_value() else {
        panic!("a board is a map");
    };
    let mut board = board.unwrap();
    let elements = board.remove(super::super::names::Root::Elements.as_str());
    board.remove(super::super::names::Root::Layers.as_str());
    let Some(loro::LoroValue::Map(elements)) = elements else {
        panic!("the elements are a map");
    };
    let held: std::collections::BTreeMap<_, _> = elements
        .unwrap()
        .into_iter()
        .filter_map(|(id, element)| {
            let element = element.into_map().ok()?;
            Some((id, element.get("children").cloned()?))
        })
        .collect();
    (board, held)
}

/// `TOILE-364`: what points at the note still does after a split: an arrow, a
/// group, a frame and a comment.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_split_keeps_what_points_at_the_note() {
    use crate::message::{Anchor, Cap, CommentAnchor, EndCaps, PathType};
    for holder in [ElementKind::Group, ElementKind::Frame] {
        let mut st = ToileState::new();
        st.set_user_id(Id::<ambre_core::id::User>::mint());
        let id = created(&st.handle_command(typed("one\ntwo")));
        let beside = |kind, at| ToileCommand::CreateElement {
            kind,
            at,
            size: Size::new(50.0, 50.0),
            content: InitContent::None,
            fill: None,
            correlate: Some(Token::FIRST),
        };
        let rect = ElementKind::Shape(ShapeKind::Rect);
        let other = created(&st.handle_command(beside(rect, Point::ZERO)));
        let frame = created(&st.handle_command(beside(ElementKind::Frame, Point::ZERO)));
        for command in [
            ToileCommand::CreateConnector {
                from: other.clone(),
                from_anch: Anchor::Right,
                to: id.clone(),
                to_anch: Anchor::Left,
                path_type: PathType::Straight,
                arrows: EndCaps {
                    start: Cap::Plain,
                    end: Cap::Arrow,
                },
            },
            ToileCommand::CreateComment {
                anchor: CommentAnchor::Element(id.clone()),
                body: "why".to_owned(),
                ts: ambre_core::Instant::<ambre_bus::Authored>::new(1),
            },
            if holder == ElementKind::Group {
                ToileCommand::GroupElements {
                    ids: vec![id.clone(), other],
                }
            } else {
                ToileCommand::SetFrameChildren {
                    frame,
                    add: vec![id.clone()],
                    remove: Vec::new(),
                }
            },
        ] {
            assert!(
                st.handle_command(command).update.is_some(),
                "the board is set"
            );
        }
        let before = links(&st);
        assert!(format!("{before:?}").contains(id.as_str()), "it is linked");
        let notes = notes_of(&split(&mut st, &id));
        assert_eq!(texts(&st, &notes), ["one", "two"]);
        assert_eq!(links(&st), before);
    }
}
