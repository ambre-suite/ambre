// ambre-prose/src/chrome/panel_format_source.rs
// ============================================================================
// The Format source section of the context panel
// (`features/ambre-spec-prose-style-management.md section 3`), wasm-only.
//
// One row per property of the first character of the selection: the
// property, its value, then the level of the cascade that gives it. A direct
// row carries a clear of that one property. The name of a style opens it in
// the edit view.
// ============================================================================

use leptos::prelude::*;

use super::ProseSignals;
use crate::message::{SelectionValues, SourceLevel, SourceRow, StyleChoice, StyleId};
use crate::ui::commands::SHOW_FORMAT_SOURCE;
use crate::ui::format_source::{level_words, property_words, spoken, value_words};
use crate::ui::panel::TextValue;

/// The style a click on the level of a row opens: the parent that gives the
/// property, else the style the text names.
fn opened_by(level: &SourceLevel) -> Option<StyleId> {
    match level {
        SourceLevel::CharacterStyle { style, giver }
        | SourceLevel::ParagraphStyle { style, giver } => {
            Some(giver.clone().unwrap_or_else(|| style.clone()))
        }
        SourceLevel::BuiltIn(style) => Some(style.clone()),
        SourceLevel::Direct | SourceLevel::Default => None,
    }
}

/// One row: the property, the value and the level, then the clear of a
/// direct row (`PROSE-STYLE-022`, `PROSE-STYLE-075`).
fn source_row(signals: ProseSignals, row: SourceRow, styles: &[StyleChoice]) -> impl IntoView {
    let property = property_words(&row.property);
    let value = value_words(&row.value);
    let level = level_words(&row.level, styles);
    let spoken = spoken(&row, styles);
    let direct = row.level == SourceLevel::Direct;
    let level_view = match opened_by(&row.level) {
        Some(style) => view! {
            <button
                class="ambre-prose-source-level"
                on:click=move |_| super::panel_style_edit::open_edit(signals, style.clone())
            >
                {level}
            </button>
        }
        .into_any(),
        None => view! {
            <span class="ambre-prose-source-level" data-direct=direct.then_some("true")>
                {level}
            </span>
        }
        .into_any(),
    };
    let clear = direct.then(|| {
        let label = format!("{}: {}", ambre_commands::tr!("Clear", "Effacer"), property);
        let property = row.property.clone();
        view! {
            <ambre_chrome::IconButton
                icon=icondata::LuX
                label=label
                on_press=Callback::new(move |()| {
                    signals.pick_text_write(TextValue::ClearSource(property.clone()));
                })
                size=ambre_chrome::ControlSize::Small
                look=ambre_chrome::IconLook::Ghost
                class="ambre-prose-source-clear"
            />
        }
    });
    view! {
        <div class="ambre-prose-source-row" role="row" aria-label=spoken>
            <span role="cell">{property}</span>
            <span role="cell" class="ambre-prose-source-value">{value}</span>
            <span role="cell">{level_view}</span>
            <span role="cell">{clear}</span>
        </div>
    }
}

/// The section body: the rows of the first character of the selection, or
/// a line that says there is none.
pub(super) fn source_section(signals: ProseSignals, values: Memo<SelectionValues>) -> AnyView {
    let rows = move || {
        let styles = values.with(|v| v.styles.clone());
        let read = signals
            .toolbar
            .with(|bar| bar.active.as_ref().map(|a| a.source.clone()))
            .unwrap_or_default();
        if read.is_empty() {
            return view! {
                <p class="ambre-ctx-hint">
                    {ambre_commands::tr!("Place the caret in text.", "Placez le curseur dans le texte.")}
                </p>
            }
            .into_any();
        }
        read.into_iter()
            .map(|row| source_row(signals, row, &styles))
            .collect_view()
            .into_any()
    };
    view! {
        <div
            class="ambre-prose-source"
            role="table"
            aria-label=ambre_commands::tr!("Format source", "Source du format")
            data-reach=ambre_commands::Reach::Command(SHOW_FORMAT_SOURCE).marker()
        >
            {rows}
        </div>
    }
    .into_any()
}
