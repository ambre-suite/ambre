//! The controls of the footnotes
//! (`features/ambre-spec-prose-footnotes.md section 4`). They are the text of
//! a note over its number and the hint of an empty note. The panel lists the
//! notes that lost their number.
//!
//! These surfaces show what the view published and hand it one ask. They
//! decide nothing, so they hold no state of their own.

use ambre_chrome::ActionFlow;
use ambre_commands::Reach;
use ambre_core::Point;
use leptos::prelude::*;

use super::ProseSignals;
use super::overlay::{Shape, hint_box, overlay, overlay_box};
use super::panel_lengths::length_text;
use crate::message::FootnoteEntry;
use crate::ui::annotate::AnnotationIntent;
use crate::ui::column_edge::ColumnTip;
use crate::ui::commands::{COPY, DELETE_FOOTNOTE, FOOTNOTE_CALL};
use crate::ui::note::NoteTip;

/// One text button of the footnotes and of the review.
pub(super) fn text_button(
    label: &'static str,
    reach: Option<Reach>,
    on_press: Callback<()>,
) -> AnyView {
    view! {
        <button
            r#type="button"
            class="ambre-icon-button ambre-action ambre-action-text ambre-action-bare"
            data-reach=reach.map(|reach| reach.marker())
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| on_press.run(())
        >
            {label}
        </button>
    }
    .into_any()
}

/// Put `text` in the clipboard.
pub(super) fn copy_text(text: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(text);
    }
}

/// The text of a note over its number (`PROSE-UI-626`), and the hint of an
/// empty note (`PROSE-UI-629`). So shows the width of a column during its drag
/// (`PROSE-UI-670`). The canvas clips them, and the pointer passes through.
#[component]
pub fn ProseNoteTip(signals: ProseSignals) -> impl IntoView {
    let shown = Memo::new(move |_| {
        signals
            .notes
            .with(|n| (n.tip.clone(), n.hint, n.column, n.canvas))
    });
    move || {
        let (tip, hint, column, canvas) = shown.get();
        let tip = tip.map(|NoteTip { call, text, .. }| {
            let at = Point::new(call.x0, canvas.1 - call.y0);
            overlay_box("ambre-prose-note-tip", at, Shape::Above, text.into_any())
        });
        let hint = hint.map(|hint| {
            let words = ambre_commands::tr!("Write the note").into_any();
            hint_box(hint, words)
        });
        let column = column.map(|ColumnTip { at, width }| {
            let at = Point::new(at.x, canvas.1 - at.y);
            let words = length_text(signals, width).into_any();
            overlay_box("ambre-prose-note-tip", at, Shape::Above, words)
        });
        let shown: Vec<_> = tip.into_iter().chain(hint).chain(column).collect();
        (!shown.is_empty()).then(|| overlay(signals, canvas, shown))
    }
}

/// The way back of the phone bar while a note holds the caret
/// (`PROSE-UI-634`).
pub(super) fn back_button(signals: ProseSignals) -> AnyView {
    text_button(
        ambre_commands::tr!("Back to the text"),
        Some(Reach::Command(FOOTNOTE_CALL)),
        Callback::new(move |()| signals.format.set(Some(FOOTNOTE_CALL))),
    )
}

/// The section of the notes no number reaches: the text of each, a copy of
/// it and its deletion (`PROSE-UI-633`).
pub(super) fn lost_section(signals: ProseSignals) -> AnyView {
    let lost = Memo::new(move |_| signals.notes.with(|notes| notes.lost.clone()));
    let row = move |note: FootnoteEntry| {
        let FootnoteEntry {
            footnote_id, text, ..
        } = note;
        let copied = text.clone();
        let copy = Callback::new(move |()| copy_text(&copied));
        let delete = Callback::new(move |()| {
            let ask = AnnotationIntent::DeleteNote { footnote_id };
            signals.intent.set(Some(ask));
        });
        view! {
            <div class="ambre-prose-lost-note">
                <p>{text}</p>
                <ActionFlow>
                    {text_button(
                        ambre_commands::tr!("Copy"),
                        Some(Reach::Command(COPY)),
                        copy,
                    )}
                    {text_button(
                        ambre_commands::tr!("Delete"),
                        Some(Reach::Command(DELETE_FOOTNOTE)),
                        delete,
                    )}
                </ActionFlow>
            </div>
        }
    };
    (move || lost.get().into_iter().map(row).collect_view()).into_any()
}
