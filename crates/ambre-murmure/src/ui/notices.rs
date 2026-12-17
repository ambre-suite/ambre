//! What the user reads when a Murmure step fails, decided on the host.
//!
//! The chrome draws each notice as a toast, and the chrome is wasm-only. The
//! choice of the text lives here, so a native test reads it. Each text is a
//! fixed sentence. The cause stays in the log, where Logic wrote it. So no
//! identifier in a cause reaches the user.

use crate::message::{DirectMessageEvent, MurmureEvent, SpaceEvent};
use ambre_bus::UiEvent;

/// What the user reads when the root of a copy could not be reached. Replying
/// again starts a fresh seek (the Murmure threads spec).
pub const ROOT_LOST: ambre_commands::TitleWords = ambre_commands::words!(
    "This thread cannot open: its first message could not be loaded.",
    "Ce fil ne peut pas s'ouvrir\u{a0}: son premier message n'a pas pu \u{ea}tre charg\u{e9}."
);

/// What the user reads when a channel could not open. The cause stays in the
/// log, where Logic wrote it (`MURMURE-549`).
pub const CHANNEL_NOT_OPENED: ambre_commands::TitleWords = ambre_commands::words!(
    "This channel could not open. Select it again to retry.",
    "Ce canal n'a pas pu s'ouvrir. S\u{e9}lectionnez-le \u{e0} nouveau pour r\u{e9}essayer."
);

/// What the user reads when a channel could not be created, joined, deleted
/// or left. Nothing changed on the relay, and the cause stays in the log
/// (`MURMURE-580`).
pub const CHANNEL_NOT_CHANGED: ambre_commands::TitleWords = ambre_commands::words!(
    "The channel could not be changed. Try again.",
    "Le canal n'a pas pu \u{ea}tre modifi\u{e9}. R\u{e9}essayez."
);

/// What the user reads when a space could not open (`MURMURE-550`).
pub const SPACE_NOT_OPENED: ambre_commands::TitleWords = ambre_commands::words!(
    "A space could not open, so its channels to join are missing for now.",
    "Un espace n'a pas pu s'ouvrir\u{a0}: ses canaux \u{e0} rejoindre manquent pour l'instant."
);

/// What the user reads when a direct message could not open. Nothing changed
/// on the relay, and the cause stays in the log: it can name a member
/// (`MURMURE-581`).
pub const DIRECT_MESSAGE_NOT_OPENED: ambre_commands::TitleWords = ambre_commands::words!(
    "The direct message could not open. Try again.",
    "Le message direct n'a pas pu s'ouvrir. R\u{e9}essayez."
);

/// What the user reads when the relay refused a direct message with a 409.
/// A member holds as many channels or requests as an account may
/// (`MURMURE-904`).
pub const DIRECT_MESSAGE_CAPPED: ambre_commands::TitleWords = ambre_commands::words!(
    "A limit on channels or requests is reached, so this direct message could not open.",
    "Une limite de canaux ou de demandes est atteinte\u{a0}: ce message direct n'a pas pu s'ouvrir."
);

/// What the user reads when the relay refused a direct message with a 429:
/// the cap of a day frees on its own (`MURMURE-904`).
pub const DIRECT_MESSAGE_THROTTLED: ambre_commands::TitleWords = ambre_commands::words!(
    "You opened as many direct messages as a day allows. Try again later.",
    "Vous avez ouvert autant de messages directs qu'une journ\u{e9}e le permet. R\u{e9}essayez plus tard."
);

/// What the user reads when an answer to a direct message request failed.
/// The request stays, so the user may answer again (`MURMURE-901`).
pub const REQUEST_NOT_ANSWERED: ambre_commands::TitleWords = ambre_commands::words!(
    "Your answer could not be sent. Try again.",
    "Votre r\u{e9}ponse n'a pas pu \u{ea}tre envoy\u{e9}e. R\u{e9}essayez."
);

/// The warning `ev` raises, if any. A no-op for every other event.
#[must_use]
pub fn warning_of<S>(ev: &ambre_bus::UiEvent<S, crate::message::Murmure>) -> Option<&'static str> {
    match ev {
        UiEvent::Channel {
            event: MurmureEvent::RootLost { .. },
            ..
        } => Some(ambre_commands::shown(&ROOT_LOST)),
        UiEvent::Channel {
            event: MurmureEvent::OpenFailed,
            ..
        } => Some(ambre_commands::shown(&CHANNEL_NOT_OPENED)),
        UiEvent::Space {
            event: SpaceEvent::OpenFailed,
            ..
        } => Some(ambre_commands::shown(&SPACE_NOT_OPENED)),
        UiEvent::Space {
            event: SpaceEvent::ChannelFailed { .. },
            ..
        } => Some(ambre_commands::shown(&CHANNEL_NOT_CHANGED)),
        UiEvent::DirectMessage {
            event: DirectMessageEvent::Failed,
            ..
        } => Some(ambre_commands::shown(&DIRECT_MESSAGE_NOT_OPENED)),
        UiEvent::DirectMessage {
            event: DirectMessageEvent::Capped,
            ..
        } => Some(ambre_commands::shown(&DIRECT_MESSAGE_CAPPED)),
        UiEvent::DirectMessage {
            event: DirectMessageEvent::Throttled,
            ..
        } => Some(ambre_commands::shown(&DIRECT_MESSAGE_THROTTLED)),
        UiEvent::Rest {
            evt:
                ambre_bus::RestEvent::DirectRequestAnswered {
                    outcome: ambre_bus::AnswerOutcome::Failed,
                    ..
                },
            ..
        } => Some(ambre_commands::shown(&REQUEST_NOT_ANSWERED)),
        _ => None,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
