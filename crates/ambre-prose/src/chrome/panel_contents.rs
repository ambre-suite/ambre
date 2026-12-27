//! The section of a table of contents in the context panel: how many levels
//! it lists, and whether it numbers them
//! (`features/ambre-spec-prose-table-of-contents.md section 4`).

use ambre_chrome::{Choice, Field, Segmented, Switch};
use ambre_commands::Reading;
use ambre_core::{Px, View};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel::{Pick, prop};
use crate::message::{HeadingLevel, TocNumbering};
use crate::ui::panel::{self, ContentsEdit, TextValue};

/// The two controls of the table of contents that holds the caret
/// (`PROSE-UI-582`, `PROSE-UI-638`).
pub(super) fn contents_section(signals: ProseSignals) -> AnyView {
    let focus = move || signals.toolbar.with(|bar| bar.contents);
    // The table is the one the panel shows at the press, so a caret that
    // moves before the outbox frees changes no other (`PROSE-UI-281`).
    let write = move |edit: ContentsEdit| {
        if let Some(contents) = signals.toolbar.with_untracked(|bar| bar.contents) {
            signals.pick_text_write(TextValue::Contents(contents.block_id, edit));
        }
    };
    let levels = HeadingLevel::ALL
        .into_iter()
        .zip(["1", "2", "3", "4", "5", "6"])
        .map(|(level, label)| Choice {
            value: Pick::Depth(level),
            label,
            icon: None,
        })
        .collect::<Vec<_>>();
    view! {
        <Field label=ambre_commands::tr!("Levels")>
            <Segmented
                property=prop(panel::CONTENTS_DEPTH)
                choices=levels
                value=Signal::derive(move || {
                    focus().map_or(Reading::Mixed, |c| Reading::Uniform(Pick::Depth(c.max_level)))
                })
                on_write=Callback::new(move |pick: Pick| {
                    let Pick::Depth(level) = pick else { return };
                    write(ContentsEdit::Depth(level));
                })
            />
        </Field>
        <Switch
            property=prop(panel::CONTENTS_NUMBERS)
            on=Signal::derive(move || focus().is_some_and(|c| c.numbered.is_numbered()))
            on_turn=Callback::new(move |on| {
                write(ContentsEdit::Numbering(TocNumbering::numbered_if(on)));
            })
        />
    }
    .into_any()
}

/// The line a user who writes reads in a table of contents that lists nothing
/// (`PROSE-UI-641`). The canvas clips it, and the pointer passes through it.
#[component]
pub fn ProseContentsHint(signals: ProseSignals) -> impl IntoView {
    move || {
        let empty = signals.empty_contents.get();
        if empty.at.is_empty() {
            return None;
        }
        let px = |length: Px<View>| format!("{}px", length.get());
        let lines = empty
            .at
            .into_iter()
            .map(|(at, tall)| {
                view! {
                    <span
                        class="ambre-prose-band-hint"
                        style:left=px(at.x)
                        style:top=px(at.y)
                        style:line-height=px(tall)
                        style:font-size=px(tall * 0.6)
                    >
                        {ambre_commands::tr!("No heading yet. Give a title a heading style, and it shows here.")}
                    </span>
                }
            })
            .collect_view();
        Some(view! {
            <div
                class="ambre-prose-band"
                style:left=move || format!("{}px", signals.canvas_origin.get().x.get())
                style:top=move || format!("{}px", signals.canvas_origin.get().y.get())
                style:width=px(empty.canvas.0)
                style:height=px(empty.canvas.1)
            >
                {lines}
            </div>
        })
    }
}
