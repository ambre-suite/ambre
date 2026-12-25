use super::*;
use crate::logic::command::{ToileCommand, ToileRequest};
use crate::message::{CommentAnchor, ToileImport, ToileImportFormat};
use ambre_bus::RestEvent;
use ambre_bus::interop::InteropRequest;
use ambre_core::id::{Document, Id, User};
use ambre_core::{Authored, Instant};

fn hash_of(tag: u8) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(format!("{tag:02x}").repeat(32).as_str()).expect("an address")
}

/// A board with one picture, which the relay keeps at `address`.
fn board_with_picture(address: &Validated<ContentHash>) -> ToileState {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image::RgbaImage::new(8, 8))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("a picture");
    let mut board = ToileState::new();
    let asked = board.handle_command(ToileCommand::Interop(InteropRequest::Import(ToileImport {
        format: ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
        at: kurbo::Point::ZERO,
    })));
    let Some(ToileRequest::UploadMedia { id, .. }) = asked.requests.first() else {
        panic!("an upload: {:?}", asked.requests);
    };
    board.handle_service_event(
        *id,
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: address.clone(),
        },
    );
    board
}

fn copy_of(
    source: &ToileState,
    pictures: &HashMap<Validated<ContentHash>, Validated<ContentHash>>,
) -> ToileState {
    let mut copy = ToileState::new();
    source
        .for_copy()
        .expect("this build reads it")
        .write_copy(&mut copy, pictures)
        .expect("the copy is written");
    copy
}

/// `DUP-006`, `DUP-011`: the thread of a board stays behind, and its text is in no byte
/// of the copy.
#[test]
fn the_comments_of_a_board_stay_behind() {
    let mut board = ToileState::new();
    board.set_user_id(Id::<User>::mint());
    board.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        body: "SECRETWORD".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    assert_eq!(board.comment_thread_ids().len(), 1);
    let copy = copy_of(&board, &HashMap::default());
    assert!(copy.comment_thread_ids().is_empty());
    let bytes = copy
        .doc
        .export(loro::ExportMode::all_updates())
        .expect("an export");
    assert!(!bytes.windows(10).any(|w| w == b"SECRETWORD"));
}

/// `DUP-008`: the picture and its entry in the media table are both under the
/// address the copy gave them.
#[test]
fn a_picture_and_its_entry_take_the_new_address() {
    let (old, new) = (hash_of(0xaa), hash_of(0xbb));
    let board = board_with_picture(&old);
    assert_eq!(board.picture_addresses(), std::slice::from_ref(&old));
    let copy = copy_of(&board, &[(old.clone(), new.clone())].into_iter().collect());
    assert_eq!(copy.picture_addresses(), std::slice::from_ref(&new));
    assert!(copy.media_meta(new.as_str()).is_some());
    assert!(copy.media_meta(old.as_str()).is_none());
}
