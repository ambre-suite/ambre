// ambre-prose/src/chrome/notify.rs
// ============================================================================
// Prose's interop notifications (`features/ambre-spec-prose-import-export.md
// section 4`). The launcher relays every event and names no Prose variant, so
// the mapping from event to toast lives here, as Trame's and Toile's do.
// ============================================================================

use crate::message::{EditMode, ProseCommand, ProseError, ProseEvent, ProseRefusal, RefusedAction};
use ambre_bus::{Embed, UiEvent};
use ambre_chrome::Toasts;

use crate::ui::annotate::LostReply;

/// Surface what a conversion lost, and a file that produced nothing, as a
/// toast (`PROSE-IO-053`). A reply refused for its thread is told too
/// (`PROSE-UI-232`), and so is a paste that lost a picture (`PROSE-UI-532`).
/// A no-op for every other event.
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
        // A newer version wrote the document (`PROSE-UI-596`). An error, as in
        // a sheet: nothing opened, and nothing on the page can help.
        ProseEvent::DocumentRefused { refusal } => {
            toasts.error(ambre_commands::failure::schema(refusal));
        }
        // A text a peer typed as its cell was merged (`PROSE-UI-597`). One
        // merge can hide several cells, and the words are the same for each.
        ProseEvent::MergeConflictDetected { .. } => toasts.raise_once(
            ambre_chrome::ToastKind::Warning,
            ambre_commands::tr!(
                "Some text is hidden under a merged cell. Unmerge it to see the text."
            ),
        ),
        // A reply sent as a peer deleted its thread (`PROSE-UI-232`).
        ProseEvent::Error(error) if is_refused_reply(error) => {
            toasts.warning(LostReply::Deleted.notice());
        }
        ProseEvent::Error(error)
            if error.refused == RefusedAction::Command(ProseCommand::PASTE_NAME) =>
        {
            if let Some(notice) = refused_paste(&error.reason) {
                toasts.warning(notice);
            }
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

/// What the author reads when a paste left a picture out, or was refused for
/// one. `None` for a refusal no paste of the view draws.
fn refused_paste(reason: &ProseRefusal) -> Option<String> {
    use ambre_commands::tr;
    Some(
        match reason {
            ProseRefusal::PicturesLeftOut(count) => {
                return Some(ambre_commands::trn!(
                    "{count} picture was left out of the paste. Insert it from its file.",
                    "{count} pictures were left out of the paste. Insert them from their files.",
                    count.get()
                ));
            }
            ProseRefusal::PictureOfAnotherDocument => {
                tr!("The copied picture was not loaded yet. Copy it again.")
            }
            ProseRefusal::PictureAtAnAddress => {
                tr!("Only the address of this picture was copied. Copy the picture alone.")
            }
            ProseRefusal::CopiedPictureTooLarge | ProseRefusal::PictureUnreadable => {
                tr!("This picture cannot be pasted. Insert it from its file.")
            }
            ProseRefusal::PictureNotStored => {
                tr!("The picture could not be saved. Paste it again.")
            }
            ProseRefusal::PasteTargetGone => {
                tr!("The paragraph you pasted into was deleted. Paste again.")
            }
            ProseRefusal::NestingRefused => {
                tr!("A header, a footer or a note takes one line of text, and no picture.")
            }
            _ => return None,
        }
        .to_owned(),
    )
}

/// Raise the notice of a local deletion of a style, or of a replace-all, with
/// its Undo (`PROSE-STYLE-066`, `PROSE-UI-595`). The Undo of a style restores the entry the deletion marked, so a
/// later edit stays as it is. A no-op for every other event.
pub fn offer_undo<S: Embed<ProseEvent>, P: ambre_bus::ChannelPlane>(
    toasts: &Toasts,
    signals: super::ProseSignals,
    ev: &UiEvent<S, P>,
) {
    let gone = match ev.viewport_event::<ProseEvent>() {
        Some(ProseEvent::StyleDeleted(gone)) => gone,
        Some(ProseEvent::ReplaceDone { replaced, mode }) => {
            let count = replaced.get();
            let words = match mode {
                EditMode::Editing => ambre_commands::trn!(
                    "Replaced {count} match",
                    "Replaced {count} matches",
                    count
                ),
                EditMode::Suggesting => ambre_commands::trn!(
                    "Suggested {count} replacement",
                    "Suggested {count} replacements",
                    count
                ),
            };
            toasts.raise_with_action(
                ambre_chrome::ToastKind::Info,
                words,
                ambre_chrome::ToastAction {
                    label: ambre_commands::tr!("Undo").to_owned(),
                    run: leptos::prelude::Callback::new(move |()| {
                        leptos::prelude::Set::set(&signals.format, Some(crate::ui::commands::UNDO));
                    }),
                },
            );
            return;
        }
        _ => return,
    };
    let stored = gone.stored.clone();
    toasts.raise_with_action(
        ambre_chrome::ToastKind::Info,
        crate::ui::style_list::deleted_notice(gone),
        ambre_chrome::ToastAction {
            label: ambre_commands::tr!("Undo").to_owned(),
            run: leptos::prelude::Callback::new(move |()| {
                signals.pick_text_write(crate::ui::panel::TextValue::RestoreStyle(stored.clone()));
            }),
        },
    );
}
