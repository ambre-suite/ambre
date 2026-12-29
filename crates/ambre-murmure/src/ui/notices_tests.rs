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

/// `MURMURE-905`: a 409 and a 429 of the relay each raise their own notice,
/// apart from a plain failure. The logic reads each status so.
#[test]
fn a_cap_of_the_relay_is_told_apart_from_a_failure() {
    let relay = |status: u16| ambre_bus::ApiFailure::Relay {
        status: ambre_bus::HttpStatus::new(status),
        code: None,
    };
    let told = |status: u16| {
        let event: crate::message::UiEvent = UiEvent::DirectMessage {
            requested: Id::<Channel>::mint(),
            event: crate::logic::runtime::refusal_event(&relay(status)),
        };
        warning_of(&event).expect("a warning")
    };
    assert_eq!(told(409), ambre_commands::shown(&DIRECT_MESSAGE_CAPPED));
    assert_eq!(told(429), ambre_commands::shown(&DIRECT_MESSAGE_THROTTLED));
    assert_eq!(told(500), ambre_commands::shown(&DIRECT_MESSAGE_NOT_OPENED));
    assert_eq!(
        crate::logic::runtime::refusal_event(&ambre_bus::ApiFailure::NoAnswer),
        DirectMessageEvent::Failed
    );
}

/// `MURMURE-902`: an answer that failed is told, and one the relay took or
/// found gone raises nothing.
#[test]
fn an_answer_that_failed_is_told() {
    let answered = |outcome| -> crate::message::UiEvent {
        UiEvent::Rest {
            id: None,
            evt: ambre_bus::RestEvent::DirectRequestAnswered {
                channel_id: Id::<Channel>::mint(),
                answer: ambre_bus::DirectAnswer::Accept,
                outcome,
            },
        }
    };
    assert_eq!(
        warning_of(&answered(ambre_bus::AnswerOutcome::Failed)),
        Some(ambre_commands::shown(&REQUEST_NOT_ANSWERED))
    );
    assert_eq!(warning_of(&answered(ambre_bus::AnswerOutcome::Done)), None);
    assert_eq!(warning_of(&answered(ambre_bus::AnswerOutcome::Gone)), None);
}

/// `MURMURE-1005`: a space with no pin asks for its invite link, and any
/// other failure keeps the notice of a space that could not open.
#[test]
fn a_space_with_no_pin_asks_for_its_link() {
    let told = |event| {
        let event: crate::message::UiEvent = UiEvent::Space {
            space_id: Id::<ambre_core::id::Space>::mint(),
            event,
        };
        warning_of(&event)
    };
    assert_eq!(
        told(SpaceEvent::NeedsLink),
        Some(ambre_commands::shown(&SPACE_NEEDS_LINK))
    );
    assert_eq!(
        told(SpaceEvent::OpenFailed),
        Some(ambre_commands::shown(&SPACE_NOT_OPENED))
    );
}
