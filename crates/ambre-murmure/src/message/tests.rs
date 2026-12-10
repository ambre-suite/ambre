use super::MurmureCommand;
use ambre_bus::ChannelTopic;
use ambre_core::Validated;
use ambre_core::id::{Id, Message, Segment, User};

/// A retry fetches again what the channel already holds: it writes no
/// document, so a read-only member sends it too.
#[test]
fn a_retry_writes_no_document() {
    let retry = MurmureCommand::Retry {
        segment: Id::<Segment>::from_bytes([7; 16]),
    };
    assert!(!retry.is_mutating());
}

/// A topic, a draft, a file's name and a message body print their length
/// in `Debug`. A log of an edit or of a search carries none of the text.
#[test]
fn a_text_of_a_conversation_prints_its_length_alone() {
    use super::{
        Attachment, ContentHash, Deletion, MediaType, MessageAt, MessageDraft, MessageView, Octets,
        Revision,
    };
    use ambre_core::{Authored, Count, Instant};
    let secret = "Q3 layoffs";
    let topic = Validated::<ChannelTopic>::parse(secret).expect("a topic");
    assert_eq!(format!("{topic:?}"), "10 chars");
    let draft = MessageDraft {
        text: secret.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    let attachment = Attachment {
        media_ref: Validated::<ContentHash>::parse("a".repeat(64)).expect("an address"),
        name: secret.to_owned(),
        media_type: MediaType::new("text/plain".to_owned()),
        size: Count::<Octets>::new(1),
    };
    let view = MessageView {
        id: Id::<Message>::mint(),
        author: Id::<User>::mint(),
        ts: Instant::<Authored>::default(),
        text: secret.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: vec![attachment.clone()],
        reactions: Vec::new(),
        notice: None,
        edited: Revision::Original,
        deleted: Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: None,
    };
    let edit = MurmureCommand::EditMessage {
        at: MessageAt::Segment(Id::<Segment>::from_bytes([7; 16])),
        message: Id::<Message>::mint(),
        draft: draft.clone(),
        now: Instant::<Authored>::default(),
    };
    for line in [
        format!("{draft:?}"),
        format!("{attachment:?}"),
        format!("{view:?}"),
        format!("{edit:?}"),
    ] {
        assert!(line.contains("10 chars"), "{line}");
        assert!(!line.contains(secret), "{line}");
    }
}
