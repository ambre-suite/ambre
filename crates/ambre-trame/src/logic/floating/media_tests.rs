use ambre_bus::RestEvent;
use ambre_convert::images::Pixels;
use ambre_core::id::Document;
use ambre_core::{PeerId, RgbaPixels};

use super::*;
use crate::logic::gestures;
use crate::logic::test_support::at;
use crate::message::{FloatingBody, FloatingView, FloatingWrite, SheetName};
use crate::{CellPos, Row, TrameCommand};
use ambre_core::index::Pos;

/// A PNG that declares `width` by `height`, with a text chunk that names its
/// author. Nothing here decodes it.
pub(crate) fn png(width: u32, height: u32) -> Payload<MediaBytes> {
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        file.extend((data.len() as u32).to_be_bytes());
        file.extend(kind);
        file.extend(data);
        file.extend([0; 4]);
    };
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"tEXt", b"Author\0Alice at home");
    chunk(b"IEND", b"");
    Payload::new(file)
}

/// The address of 64 times `digit`.
pub(crate) fn address(digit: char) -> Validated<ContentHash> {
    Validated::parse(digit.to_string().repeat(64)).expect("an address")
}

/// Answer each upload `state` waits for with the address of `digit`.
pub(crate) fn store(state: &mut TrameState, digit: char) -> Vec<TrameOutcome> {
    let asked = state.take_media_requests();
    asked
        .into_iter()
        .map(|request| {
            assert!(matches!(request, MediaRequest::Upload { .. }));
            let answer = RestEvent::MediaUploaded {
                document_id: Id::<Document>::from_bytes([7; 16]),
                content_hash: address(digit),
            };
            let landed = state.handle_media_answer(request.id(), Some(answer));
            landed.expect("the workbook asked for it")
        })
        .collect()
}

fn insert(state: &mut TrameState, cell: CellPos, files: Vec<Payload<MediaBytes>>) -> TrameOutcome {
    let sheet_id = state.active_sheet.clone();
    let files = files.into_iter().map(Payload::into_role).collect();
    let at = PictureSpot {
        cell,
        inset: Point::default(),
    };
    let write = FloatingWrite::AddPictures { at, files };
    state.handle_command(TrameCommand::Floating { sheet_id, write })
}

/// Stand a stored picture of 40 by 30 on B3.
pub(in crate::logic) fn add_picture(state: &mut TrameState, digit: char) {
    insert(state, at(2, 1), vec![png(40, 30)]);
    store(state, digit);
}

/// The objects of the active sheet, as a view that opens it reads them.
fn shown(state: &mut TrameState) -> Vec<FloatingView> {
    state.floating = Default::default();
    let mut display = vec![TrameEvent::DataReset];
    state.tell_floating(&mut display);
    match display.pop() {
        Some(TrameEvent::Floating(sheet)) => sheet.changed,
        _ => Vec::new(),
    }
}

fn refusals(outcome: &TrameOutcome) -> Vec<TrameRefusal> {
    let refusal = |event: &TrameEvent| match event {
        TrameEvent::Error { refusal } => Some(refusal.clone()),
        _ => None,
    };
    outcome.display.iter().filter_map(refusal).collect()
}

fn size(width: f32, height: f32) -> Size<Px<Doc>> {
    Size::new(Px::<Doc>::new(width), Px::<Doc>::new(height))
}

/// `TRAME-UI-403`: nothing is written before the file is stored. Then the
/// picture stands on its cell, selected, and one undo takes it away.
#[test]
fn a_picture_stands_once_its_file_is_stored() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let asked = insert(&mut state, at(2, 1), vec![png(40, 30)]);
    assert!(asked.update.is_none());
    assert!(shown(&mut state).is_empty());
    let landed = store(&mut state, 'a').pop().expect("one upload");
    assert!(landed.update.is_some());
    let made = landed.display.iter().find_map(|event| match event {
        TrameEvent::Floating(sheet) => sheet.made.clone(),
        _ => None,
    });
    let [picture] = &shown(&mut state)[..] else {
        panic!("one picture");
    };
    assert_eq!(made.as_ref(), Some(&picture.id));
    assert_eq!(picture.body, FloatingBody::Picture(Some(address('a'))));
    assert_eq!(
        (picture.place.cell, picture.place.size),
        (at(2, 1), size(40.0, 30.0))
    );
    state.handle_command(TrameCommand::Undo);
    assert!(shown(&mut state).is_empty());
    state.handle_command(TrameCommand::Redo);
    assert_eq!(shown(&mut state).len(), 1);
}

/// `TRAME-UI-404`: the file leaves this device without the words it carried.
#[test]
fn a_stored_picture_loses_its_metadata() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let named = |file: &Payload<MediaBytes>| {
        let mut parts = file.as_bytes().windows(5);
        parts.any(|part| part == b"Alice")
    };
    assert!(named(&png(40, 30)));
    insert(&mut state, at(0, 0), vec![png(40, 30)]);
    let [MediaRequest::Upload { data, .. }] = &state.take_media_requests()[..] else {
        panic!("one upload");
    };
    assert!(!named(data));
}

/// `TRAME-UI-403`: a photograph comes in at a size that leaves the sheet in
/// view, its shape kept. A small picture keeps its size.
#[test]
fn a_new_picture_keeps_its_shape_inside_a_bound() {
    let native = |width, height| Size::new(Px::<Image>::new(width), Px::<Image>::new(height));
    assert_eq!(new_size(native(4000, 3000)), size(480.0, 360.0));
    assert_eq!(new_size(native(3000, 4000)), size(360.0, 480.0));
    assert_eq!(new_size(native(480, 480)), size(480.0, 480.0));
    assert_eq!(new_size(native(100, 50)), size(100.0, 50.0));
    // A side never falls under the least side of an object.
    assert_eq!(new_size(native(1, 1)), size(24.0, 24.0));
}

/// `TRAME-UI-405`: the files travel while the user works on. The picture
/// lands on the sheet of the gesture, on the cell it was dropped on.
#[test]
fn a_picture_lands_where_the_user_dropped_it() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let first = state.active_sheet.clone();
    insert(&mut state, at(2, 1), vec![png(40, 30)]);
    state.act(gestures::insert(Pos::<Row>::new(0)));
    let made = state.handle_command(TrameCommand::CreateSheet {
        name: SheetName::new("Other").expect("a name"),
    });
    let tabs = made.display.iter().find_map(|event| match event {
        TrameEvent::SheetList { sheets, .. } => Some(sheets),
        _ => None,
    });
    let other = tabs.and_then(|tabs| tabs.iter().find(|tab| tab.id != first));
    let sheet_id = other.expect("the new sheet").id.clone();
    state.handle_command(TrameCommand::ActivateSheet { sheet_id });
    store(&mut state, 'a');
    assert!(shown(&mut state).is_empty());
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    let [picture] = &shown(&mut state)[..] else {
        panic!("one picture");
    };
    assert_eq!(picture.place.cell, at(3, 1));
}

/// `TRAME-UI-406`: a file that is no picture and an upload that fails each
/// say so once. The other pictures of the gesture stand, a step apart, and
/// one undo takes them all.
#[test]
fn a_file_that_fails_leaves_the_others() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let no_picture = Payload::<MediaBytes>::new(b"%PDF-1.7".to_vec());
    let files = vec![
        png(40, 30),
        no_picture.clone(),
        png(40, 30),
        no_picture,
        png(40, 30),
    ];
    let asked = insert(&mut state, at(0, 0), files);
    assert_eq!(refusals(&asked), [TrameRefusal::PictureUnreadable]);
    let ids: Vec<_> = state
        .take_media_requests()
        .iter()
        .map(MediaRequest::id)
        .collect();
    let [one, two, three] = ids[..] else {
        panic!("three uploads");
    };
    let stored = |digit| {
        Some(RestEvent::MediaUploaded {
            document_id: Id::<Document>::from_bytes([7; 16]),
            content_hash: address(digit),
        })
    };
    // The answers come in any order.
    let waits = state
        .handle_media_answer(three, stored('c'))
        .expect("asked");
    assert!(waits.update.is_none());
    state.handle_media_answer(two, None).expect("asked");
    let landed = state.handle_media_answer(one, stored('a')).expect("asked");
    assert_eq!(refusals(&landed), [TrameRefusal::PictureNotStored]);
    let pictures = shown(&mut state);
    let stands: Vec<_> = pictures.iter().map(|one| one.body.clone()).collect();
    assert_eq!(
        stands,
        ['a', 'c'].map(|digit| FloatingBody::Picture(Some(address(digit))))
    );
    let insets: Vec<_> = pictures.iter().map(|one| one.place.inset.x.get()).collect();
    assert_eq!(insets, [0.0, 24.0]);
    state.handle_command(TrameCommand::Undo);
    assert!(shown(&mut state).is_empty());
}

/// What `outcome` tells the view of the picture `digit`.
fn told(outcome: &TrameOutcome, digit: char) -> Option<PictureShown> {
    outcome.display.iter().rev().find_map(|event| match event {
        TrameEvent::MediaShown { address: of, shown } if *of == address(digit) => {
            Some(shown.clone())
        }
        _ => None,
    })
}

/// `TRAME-UI-408`: a picture in view is fetched once, decoded and told.
#[test]
fn a_picture_in_view_is_fetched_once() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let want = || TrameCommand::WantPictures(vec![address('a')]);
    assert!(state.handle_command(want()).display.is_empty());
    let [MediaRequest::Download { id, content_hash }] = &state.take_media_requests()[..] else {
        panic!("one download");
    };
    assert_eq!(*content_hash, address('a'));
    assert!(state.handle_command(want()).display.is_empty());
    assert!(state.take_media_requests().is_empty(), "asked once");
    let answer = RestEvent::MediaDownloaded {
        document_id: Id::<Document>::from_bytes([7; 16]),
        content_hash: address('a'),
        data: png(1, 1),
    };
    let fetched = state.handle_media_answer(*id, Some(answer)).expect("asked");
    assert!(fetched.display.is_empty());
    let [(ticket, Conversion::DecodePng(_))] = state.take_decode_requests()[..] else {
        panic!("one decode");
    };
    let pixels = Pixels {
        size: Size::new(Px::<Image>::new(1), Px::<Image>::new(1)),
        rgba: Payload::<RgbaPixels>::new(vec![1, 2, 3, 255]),
    };
    let decoded = state.handle_decoded(ticket, Ok(Converted::Pixels(pixels)));
    let ready = told(&decoded.expect("asked"), 'a');
    assert!(matches!(&ready, Some(PictureShown::Ready(one)) if one.size.width.get() == 1));
    // A view that opens again hears at once.
    assert_eq!(told(&state.handle_command(want()), 'a'), ready);
    assert!(state.take_media_requests().is_empty());
}

/// `TRAME-UI-408`: a picture the network lost says so, and is asked again
/// when it next comes into view. A broken file is not.
#[test]
fn a_picture_that_failed_is_asked_again_when_it_may_come() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let want = || TrameCommand::WantPictures(vec![address('a')]);
    let ask = |state: &mut TrameState| {
        state.handle_command(want());
        state.take_media_requests().first().map(MediaRequest::id)
    };
    let first = ask(&mut state).expect("asked");
    let lost = state.handle_media_answer(first, None).expect("asked");
    let failed = |failure| Some(PictureShown::Failed(failure));
    assert_eq!(told(&lost, 'a'), failed(MediaFailure::Unavailable));
    let again = ask(&mut state).expect("asked again");
    let broken = RestEvent::MediaDownloaded {
        document_id: Id::<Document>::from_bytes([7; 16]),
        content_hash: address('a'),
        data: Payload::new(b"no picture".to_vec()),
    };
    let broken = state
        .handle_media_answer(again, Some(broken))
        .expect("asked");
    assert_eq!(told(&broken, 'a'), failed(MediaFailure::Undecodable));
    assert_eq!(ask(&mut state), None);
}

/// `TRAME-UI-409`: a page that holds a picture and no text stands its picture
/// on the cell. A page that holds none says so and writes nothing.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_pasted_page_stands_its_picture() {
    use base64::Engine as _;
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Markup,
        &Payload::new(Vec::new()),
    )
    .expect("the test links the markup engine");
    let mut state = TrameState::with_peer(PeerId::new(1));
    let paste = |state: &mut TrameState, html: String| {
        let command = TrameCommand::Floating {
            sheet_id: state.active_sheet.clone(),
            write: FloatingWrite::PastePicture {
                at: PictureSpot {
                    cell: at(2, 1),
                    inset: Point::default(),
                },
                html,
            },
        };
        assert_eq!(
            command.converter_family(),
            Some(ambre_core::ConverterFamily::Markup)
        );
        state.handle_conversion(command);
        let (ticket, request) = state.take_file_requests().pop().expect("one read");
        let answer = converter.convert(&request);
        state.handle_file_converted(ticket, answer).expect("asked")
    };
    let none = paste(
        &mut state,
        "<img src=\"https://example.com/a.png\">".to_owned(),
    );
    assert_eq!(refusals(&none), [TrameRefusal::NoPictureCopied]);
    assert!(state.take_media_requests().is_empty());
    let file = base64::engine::general_purpose::STANDARD.encode(png(40, 30).as_bytes());
    let page = format!("<img src=\"data:image/png;base64,{file}\">");
    assert!(refusals(&paste(&mut state, page)).is_empty());
    store(&mut state, 'a');
    let [picture] = &shown(&mut state)[..] else {
        panic!("one picture");
    };
    assert_eq!(picture.place.cell, at(2, 1));
}
