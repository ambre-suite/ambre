use super::*;
use ambre_core::id::{Channel, Id};

/// `MURMURE-581`: a direct message that failed is told, and the cause
/// stays out of the text: the event carries none to show. An opened one
/// raises nothing.
#[test]
fn a_direct_message_that_failed_is_told_without_its_cause() {
    let failed: crate::message::UiEvent = UiEvent::DirectMessage {
        requested: Id::<Channel>::mint(),
        event: DirectMessageEvent::Failed,
    };
    let text = warning_of(&failed).expect("a warning");
    assert_eq!(text, ambre_commands::shown(&DIRECT_MESSAGE_NOT_OPENED));

    let opened: crate::message::UiEvent = UiEvent::DirectMessage {
        requested: Id::<Channel>::mint(),
        event: DirectMessageEvent::Opened {
            channel_id: Id::<Channel>::mint(),
        },
    };
    assert_eq!(warning_of(&opened), None);
}
