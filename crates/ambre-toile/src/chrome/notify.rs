// ambre-toile/src/chrome/notify.rs
// ============================================================================
// Toile's user-facing notifications (toile-import-export). The launcher relays
// every event and names no Toile variant itself, so the mapping from event to
// toast lives here, exactly as Trame's does.
//
// The wording is the shared report sentence (`ambre_bus::interop`); this is the
// collage that puts it on screen.
// ============================================================================

use crate::message::ToileEvent;
use ambre_bus::{Embed, UiEvent};
use ambre_chrome::Toasts;

/// Surface a Toile `UiEvent` as a transient toast when it carries something the
/// user must see. That is: what an import brought in and what it dropped
/// (`TOILE-IO-022`), why a file was refused, and that an export produced a file.
/// It also surfaces the two schema notices: a board this build cannot open
/// (`SCHEMA-008`) and a register it cannot decode (`SCHEMA-003`). A no-op for
/// every other event.
pub fn notify_event<S: Embed<ToileEvent>, P: ambre_bus::ChannelPlane>(
    toasts: &Toasts,
    ev: &UiEvent<S, P>,
) {
    let Some(te) = ev.viewport_event::<ToileEvent>() else {
        return;
    };
    match te {
        // The shared sentence (`INTEROP-007`, `INTEROP-011`). A lossy import
        // says so here and nowhere else: the diagnostic log is not a surface a
        // user reads (`TOILE-IO-022`). A refused file leaves the board as it
        // was, and without a word the drop looks like a miss. An export that
        // produced nothing is otherwise silent (`TOILE-IO-029`). The download
        // starts canvas-side on the same event.
        ToileEvent::Interop(interop) => {
            if let Some(message) = ambre_commands::interop::message(interop) {
                if interop.is_warning() {
                    toasts.warning(message);
                } else {
                    toasts.info(message);
                }
            }
        }
        // The board was written by a newer client (`SCHEMA-008`). An error, not
        // a warning: nothing opened, and the remedy is not on this board.
        ToileEvent::DocumentRefused(refusal) => {
            toasts.error(ambre_commands::failure::schema(refusal));
        }
        // Part of the board could not be read and is drawn plain (`SCHEMA-003`).
        // The document is open and usable, so this is a warning. But it must be
        // said: a register that silently reads as the default style is a document
        // that looks intact and is not.
        ToileEvent::UndecodableRecords => {
            toasts.warning(
                ambre_commands::tr!("Some formatting in this board was written by a newer client and could not be read.", "Une partie de la mise en forme de ce tableau vient d'un client plus r\u{e9}cent et n'a pas pu \u{ea}tre lue."),
            );
        }
        // An arrow lost an end, here or under a peer's delete (`TOILE-044`,
        // `TOILE-165`). It stops being painted, so the board cannot show it.
        // The notice is the one surface that says the document still holds it.
        ToileEvent::DanglingConnector(_) => {
            toasts.warning(ambre_commands::tr!(
                "An arrow lost an end and is no longer drawn",
                "Une fl\u{e8}che a perdu une extr\u{e9}mit\u{e9} et n'est plus dessin\u{e9}e"
            ));
        }
        _ => {}
    }
}
