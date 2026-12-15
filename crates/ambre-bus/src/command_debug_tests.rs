use crate::command::SyncCommand;
use ambre_core::id::{Document, Id};

/// The written `Debug` of [`SyncCommand`] reads as the derive did: a unit,
/// a struct and a tuple variant, the pretty form included.
#[test]
fn a_sync_command_debugs_as_its_derive_did() {
    let id = Id::<Document>::mint();
    assert_eq!(format!("{:?}", SyncCommand::Shutdown), "Shutdown");
    assert_eq!(
        format!("{:?}", SyncCommand::CloseDocument { document_id: id }),
        format!("CloseDocument {{ document_id: {id:?} }}")
    );
    assert_eq!(
        format!("{:#?}", SyncCommand::CloseDocument { document_id: id }),
        format!("CloseDocument {{\n    document_id: {id:#?},\n}}")
    );
    let choice = ambre_protocol::signaling::VideoChoice::default();
    assert_eq!(
        format!("{:?}", SyncCommand::ChooseVideos(choice.clone())),
        format!("ChooseVideos({choice:?})")
    );
}
