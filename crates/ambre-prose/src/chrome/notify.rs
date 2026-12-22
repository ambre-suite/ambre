// ambre-prose/src/chrome/notify.rs
// ============================================================================
// Prose's interop notifications (`features/ambre-spec-prose-import-export.md
// section 4`). The launcher relays every event and names no Prose variant, so
// the mapping from event to toast lives here, as Trame's and Toile's do.
// ============================================================================

use crate::message::{ProseCommand, ProseError, ProseEvent, ProseRefusal, RefusedAction};
use ambre_bus::{Embed, UiEvent};
use ambre_chrome::Toasts;

use crate::ui::annotate::LostReply;

/// Surface what a conversion lost, and a file that produced nothing, as a
/// toast (`PROSE-IO-053`). A reply refused for its thread is told too
/// (`PROSE-UI-232`). A no-op for every other event.
pub fn notify_event<S: Embed<ProseEvent>, P: ambre_bus::ChannelPlane>(
    toasts: &Toasts,
    ev: &UiEvent<S, P>,
) {
    let Some(event) = ev.viewport_event::<ProseEvent>() else {
        return;
    };
    match event {
        // The shared sentence (`INTEROP-007`, `INTEROP-011`).
        ProseEvent::Interop(interop) => {
            if let Some(message) = ambre_commands::interop::message(interop) {
                if interop.is_warning() {
                    toasts.warning(message);
                } else {
                    toasts.info(message);
                }
            }
        }
        // A reply sent as a peer deleted its thread (`PROSE-UI-232`).
        ProseEvent::Error(error) if is_refused_reply(error) => {
            toasts.warning(LostReply::Deleted.notice());
        }
        _ => {}
    }
}

/// Whether a refusal turned down a reply because its thread is gone. The
/// engine puts the name of the reply command on that refusal.
fn is_refused_reply(error: &ProseError) -> bool {
    matches!(error.reason, ProseRefusal::NoSuchComment(_))
        && error.refused == RefusedAction::Command(ProseCommand::REPLY_TO_COMMENT_NAME)
}

/// Raise the notice of a local deletion of a style, with its Undo
/// (`PROSE-STYLE-066`). Undo restores the entry the deletion marked, so a
/// later edit stays as it is. A no-op for every other event.
pub fn offer_undo<S: Embed<ProseEvent>, P: ambre_bus::ChannelPlane>(
    toasts: &Toasts,
    signals: super::ProseSignals,
    ev: &UiEvent<S, P>,
) {
    let Some(ProseEvent::StyleDeleted(gone)) = ev.viewport_event::<ProseEvent>() else {
        return;
    };
    let stored = gone.stored.clone();
    toasts.raise_with_action(
        ambre_chrome::ToastKind::Info,
        crate::ui::style_list::deleted_notice(gone),
        ambre_chrome::ToastAction {
            label: ambre_commands::tr!("Undo", "Annuler").to_owned(),
            run: leptos::prelude::Callback::new(move |()| {
                signals.pick_text_write(crate::ui::panel::TextValue::RestoreStyle(stored.clone()));
            }),
        },
    );
}
