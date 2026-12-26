//! The unit tests of the `clip_pictures` module.

use super::{BoardCopy, OwedFiles};
use crate::logic::command::{
    ClipFile, ClipboardPayload, ToileCommand, ToileError, ToileEvent, ToileOutcome, ToileRequest,
};
use crate::logic::state::ToileState;
use crate::message::ToileImportFormat;
use ambre_bus::rest::{Request, RestEvent};
use ambre_client_core::COPIED_FILES_MAX;
use ambre_core::id::{Document, Element, Id};
use ambre_core::{ContentHash, Count, Elements, LocalFailure, MediaBytes, Payload, Seq, Validated};
use kurbo::Point;

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 3, image::Rgba([9, 80, 200, 255]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("a png");
    bytes
}

fn address(byte: char) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(byte.to_string().repeat(64)).expect("a hash")
}

fn uploads(out: ToileOutcome) -> Vec<(Seq<Request>, Payload<MediaBytes>)> {
    out.requests
        .into_iter()
        .map(|request| match request {
            ToileRequest::UploadMedia { id, data } => (id, data),
            other => panic!("not an upload: {other:?}"),
        })
        .collect()
}

fn stored(st: &mut ToileState, id: Seq<Request>, hash: &Validated<ContentHash>) -> ToileOutcome {
    st.handle_service_event(
        id,
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash.clone(),
        },
    )
}

/// A board that holds a picture twice, stored under `hash`, and the ids of
/// the two.
fn board(hash: &Validated<ContentHash>) -> (ToileState, Vec<Id<Element>>) {
    let mut st = ToileState::new();
    let out = st.command_decoded(ToileCommand::import(
        ToileImportFormat::Image("image/png".into()),
        Payload::new(png()),
        Point::ZERO,
    ));
    let (id, _) = uploads(out).remove(0);
    stored(&mut st, id, hash);
    let first = picture_ids(&st).remove(0);
    st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![first],
        delta: kurbo::Vec2::new(50.0, 0.0),
    });
    let ids = picture_ids(&st);
    assert_eq!(ids.len(), 2);
    (st, ids)
}

fn picture_ids(st: &ToileState) -> Vec<Id<Element>> {
    st.pictures.keys().cloned().collect()
}

/// The addresses the pictures of a board name.
fn addresses(st: &ToileState) -> Vec<Validated<ContentHash>> {
    st.pictures.values().cloned().collect()
}

fn payload_of(events: Vec<ToileEvent>) -> ClipboardPayload {
    events
        .into_iter()
        .find_map(|event| match event {
            ToileEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a copy answers its payload")
}

/// The first answer of a copy of every picture of `st`, and the copy that
/// waits for its files.
fn copy(st: &mut ToileState, ids: Vec<Id<Element>>) -> (ClipboardPayload, BoardCopy) {
    let out = st.handle_command(ToileCommand::CopyElements { ids, ticket: None });
    let waits = st.take_copied_pictures().expect("a file is owed");
    (payload_of(out.display), waits)
}

/// The copy with `file` for each picture.
fn whole(mut waits: BoardCopy, file: &[u8]) -> ClipboardPayload {
    while waits.next_file().is_some() {
        waits.take_file(Some(Payload::new(file.to_vec())));
    }
    payload_of(vec![waits.completed().expect("a second answer")])
}

fn paste(st: &mut ToileState, payload: ClipboardPayload) -> ToileOutcome {
    st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(500.0, 500.0),
    })
}

/// The errors an outcome tells.
fn told(out: &ToileOutcome) -> Vec<&ToileError> {
    out.display
        .iter()
        .filter_map(|event| match event {
            ToileEvent::Error(error) => Some(error),
            _ => None,
        })
        .collect()
}

/// `TOILE-332`, `TOILE-336`: another board stores each picture under its own
/// address first, once for two that share it. Nothing is written until then,
/// and one undo takes the paste back.
#[test]
fn another_board_stores_the_picture_then_lands_the_paste() {
    let (mut source, ids) = board(&address('a'));
    let (_, waits) = copy(&mut source, ids);
    let mut other = ToileState::new();
    let before = other.doc.oplog_vv();
    let sent = uploads(paste(&mut other, whole(waits, &png())));
    let [(id, data)] = &sent[..] else {
        panic!("one file for the two: {}", sent.len());
    };
    assert_eq!(data.as_bytes(), png());
    assert_eq!(other.doc.oplog_vv(), before, "nothing is written yet");
    let landed = stored(&mut other, *id, &address('b'));
    assert!(landed.update.is_some());
    assert!(told(&landed).is_empty());
    assert_eq!(addresses(&other), [address('b'), address('b')]);
    assert_eq!(
        other.media_meta(address('b').as_str()),
        Some((4, 3, "image/png".to_owned()))
    );
    assert!(other.media_meta(address('a').as_str()).is_none());
    assert!(other.decoded_thumbnail(&address('b')).is_some());
    other.handle_command(ToileCommand::Undo);
    assert_eq!(other.element_count(), Count::<Elements>::ZERO);
}

/// `TOILE-336`: its own board holds the picture, so a paste there stores
/// nothing and lands at once.
#[test]
fn the_board_of_the_copy_stores_nothing() {
    let (mut st, ids) = board(&address('a'));
    let (first, waits) = copy(&mut st, ids);
    for payload in [first, whole(waits, &png())] {
        let out = paste(&mut st, payload);
        assert!(out.update.is_some());
        assert!(out.requests.is_empty());
    }
    assert_eq!(addresses(&st), vec![address('a'); 6]);
}

/// `TOILE-338`: a copy with no file yet, and one the relay does not store,
/// still land, and each picture shows its thumbnail. `TOILE-353`: the user
/// is told once for the two pictures, and never for a paste that lands whole.
#[test]
fn a_picture_not_stored_shows_its_thumbnail() {
    let (mut source, ids) = board(&address('a'));
    let (first, waits) = copy(&mut source, ids);
    let mut early = ToileState::new();
    let out = paste(&mut early, first);
    assert!(out.update.is_some());
    assert!(matches!(told(&out)[..], [ToileError::PictureNotCopied]));
    let mut refused = ToileState::new();
    let sent = uploads(paste(&mut refused, whole(waits, &png())));
    let failure = ambre_core::ApiFailure::Local(LocalFailure::DocumentNotOpen);
    let out = refused.handle_service_error(sent[0].0, failure);
    assert!(out.update.is_some(), "the paste lands without the file");
    assert!(matches!(told(&out)[..], [ToileError::PictureNotStored]));
    for st in [&early, &refused] {
        assert_eq!(addresses(st), [address('a'), address('a')]);
        assert!(st.decoded_thumbnail(&address('a')).is_some());
    }
}

/// `TOILE-337`: any page writes the payload. A file that is no picture is
/// not stored, and a JPEG leaves without its metadata. A picture no element
/// names is ignored. A thumbnail that does not decode is not written.
#[test]
fn a_crafted_picture_is_held_to_the_checks_of_an_import() {
    let (mut source, ids) = board(&address('a'));
    let (_, waits) = copy(&mut source, ids);
    let good = whole(waits, &png());
    let mut text = good.clone();
    text.pictures[0].file = ClipFile::Whole(Payload::new(b"<script>".to_vec()));
    text.pictures[0].thumb = Payload::new(b"no png".to_vec());
    let mut st = ToileState::new();
    let out = paste(&mut st, text);
    assert!(out.requests.is_empty() && out.update.is_some());
    assert_eq!(
        st.media_count().get(),
        0,
        "no entry from a crafted thumbnail"
    );

    let mut unnamed = good.clone();
    unnamed.pictures[0].hash = address('c');
    let mut st = ToileState::new();
    assert!(paste(&mut st, unnamed).requests.is_empty());
    assert_eq!(st.media_count().get(), 0);

    let mut photo = good.clone();
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 6];
    jpeg.extend_from_slice(b"Exif");
    jpeg.extend_from_slice(&[0xFF, 0xC0, 0, 11, 8, 0, 3, 0, 4, 1, 1, 0x11, 0]);
    jpeg.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
    photo.pictures[0].file = ClipFile::Whole(Payload::new(jpeg));
    let sent = uploads(paste(&mut ToileState::new(), photo));
    assert!(!sent[0].1.as_bytes().windows(4).any(|w| w == b"Exif"));

    let mut trailing = good;
    let mut thumb = trailing.pictures[0].thumb.as_bytes().to_vec();
    thumb.extend_from_slice(b"hidden");
    trailing.pictures[0].thumb = Payload::new(thumb);
    trailing.pictures[0].file = ClipFile::Waiting;
    let mut st = ToileState::new();
    paste(&mut st, trailing);
    let kept = st.clip_picture(address('a')).expect("an entry");
    assert!(!kept.thumb.as_bytes().ends_with(b"hidden"));
}

/// `TOILE-335`: the files of one copy share the bound. The one that passes
/// it stays out, and so does each one after it.
#[test]
fn the_files_of_one_copy_share_the_bound() {
    let (mut st, ids) = board(&address('c'));
    let (payload, _) = copy(&mut st, ids);
    let bound = COPIED_FILES_MAX.to_usize();
    let mut waits = BoardCopy {
        ticket: None,
        owed: OwedFiles::of(['c', 'b', 'a', 'c'].map(address).into_iter()).expect("three files"),
        payload,
    };
    waits.take_file(Some(Payload::new(vec![0; bound])));
    assert_eq!(waits.next_file(), Some(&address('b')));
    waits.take_file(Some(Payload::new(vec![0])));
    assert_eq!(waits.next_file(), None, "nothing more is fetched");
    let kept = payload_of(vec![waits.completed().expect("the first file")]);
    assert!(matches!(&kept.pictures[0].file, ClipFile::Whole(f) if f.as_bytes().len() == bound));
}

/// `TOILE-353`: a picture past the bound is told as too large. A new copy
/// would leave it out again, so the notice does not ask for one.
#[test]
fn a_picture_past_the_bound_is_told_as_too_large() {
    let (mut source, ids) = board(&address('a'));
    let (_, mut waits) = copy(&mut source, ids);
    waits.take_file(Some(Payload::new(vec![0; COPIED_FILES_MAX.to_usize() + 1])));
    let payload = payload_of(vec![waits.completed().expect("the reason travels")]);
    let mut other = ToileState::new();
    let out = paste(&mut other, payload);
    assert!(out.update.is_some(), "the paste lands without the file");
    assert!(matches!(told(&out)[..], [ToileError::PictureTooLarge]));
}
