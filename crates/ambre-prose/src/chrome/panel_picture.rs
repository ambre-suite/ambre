//! The section of the selected picture in the context panel: its place, its
//! alternative text and its caption
//! (`features/ambre-spec-prose-images.md section 4`).

use ambre_commands::Reach;
use ambre_core::{Properties, StaticKey, Validated};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::ProseSignals;
use crate::message::{SelectionValues, StyleId};
use crate::ui::panel::{self, PictureEdit, TextValue};

/// Which of the two texts of a picture a field holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Words {
    Alt,
    Caption,
}

impl Words {
    fn property(self) -> StaticKey<Properties> {
        match self {
            Self::Alt => panel::PICTURE_ALT,
            Self::Caption => panel::PICTURE_CAPTION,
        }
    }
}

/// The three fields of the selected picture (`PROSE-UI-644`).
pub(super) fn picture_section(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> AnyView {
    // One pair of fields per picture: a draft never moves to another one.
    let block = Memo::new(move |_| signals.picture_words.with(|w| w.as_ref().map(|w| w.block)));
    view! {
        {super::panel_align::alignment_field(signals, editing, values, on_write)}
        {move || {
            block.get().map(|_| view! {
                {words_field(signals, Words::Alt, on_write)}
                {words_field(signals, Words::Caption, on_write)}
            })
        }}
    }
    .into_any()
}

/// One text of the picture. It is written when the user leaves the field or
/// presses Enter, and Escape brings back the text it had (`PROSE-UI-643`).
fn words_field(signals: ProseSignals, words: Words, on_write: Callback<TextValue>) -> AnyView {
    let stored = Memo::new(move |held: Option<&String>| {
        let read = signals.picture_words.with(|picture| {
            picture.as_ref().map(|picture| match words {
                Words::Alt => picture.alt.as_str().to_owned(),
                Words::Caption => picture.caption.as_str().to_owned(),
            })
        });
        // The picture left the pages the view holds: keep what was read last.
        read.or_else(|| held.cloned()).unwrap_or_default()
    });
    let picture = signals
        .picture_words
        .with_untracked(|picture| picture.as_ref().map(|picture| picture.block));
    // What the user typed, until the document holds it.
    let draft = RwSignal::new(None::<String>);
    // What was written last, so leaving after Enter writes once.
    let written = StoredValue::new(None::<String>);
    let focused = StoredValue::new(false);
    Effect::new(move |_| {
        let now = stored.get();
        written.set_value(None);
        let same = draft.with_untracked(|d| d.as_ref() == Some(&now));
        if same || !focused.get_value() {
            draft.set(None);
        }
    });
    let write = move || {
        let (Some(text), Some(block)) = (draft.get_untracked(), picture) else {
            return;
        };
        let known = written
            .get_value()
            .unwrap_or_else(|| stored.get_untracked());
        if text == known {
            return;
        }
        written.set_value(Some(text.clone()));
        on_write.run(TextValue::PictureWords(
            block,
            match words {
                Words::Alt => PictureEdit::Alt(Validated::new(text)),
                Words::Caption => PictureEdit::Caption(Validated::new(text)),
            },
        ));
    };
    let shown = move || draft.get().unwrap_or_else(|| stored.get());
    let on_key = move |ev: web_sys::KeyboardEvent| match ev.key().as_str() {
        // Enter that ends a composition is the input method's own.
        "Enter" if !ev.shift_key() && !ev.is_composing() => {
            ev.prevent_default();
            write();
        }
        "Escape" if draft.with_untracked(Option::is_some) && !ev.is_composing() => {
            // The key acts on the field alone, and closes no sheet.
            ev.stop_propagation();
            draft.set(None);
            if let Some(field) = ev.target() {
                field
                    .unchecked_into::<web_sys::HtmlInputElement>()
                    .set_value(&stored.get_untracked());
            }
        }
        _ => {}
    };
    let property = super::panel::prop(words.property());
    let label = property.title.pick(&ambre_chrome::language()).into_string();
    let marker = Reach::Property(property.id).marker();
    let field = match words {
        Words::Alt => view! {
            <textarea
                class="ambre-prose-words"
                rows="3"
                aria-label=label.clone()
                data-reach=marker
                prop:value=shown
                on:focus=move |_| focused.set_value(true)
                on:input=move |ev| draft.set(Some(event_target_value(&ev)))
                on:keydown=on_key
                on:blur=move |_| {
                    focused.set_value(false);
                    write();
                }
            ></textarea>
            {move || shown().is_empty().then(|| view! {
                <p class="ambre-prose-words-help">
                    {ambre_commands::tr!("Say what the picture shows, for a person who cannot see it.")}
                </p>
            })}
        }
        .into_any(),
        Words::Caption => view! {
            <input
                class="ambre-prose-words"
                type="text"
                aria-label=label.clone()
                data-reach=marker
                prop:value=shown
                on:focus=move |_| focused.set_value(true)
                on:input=move |ev| draft.set(Some(event_target_value(&ev)))
                on:keydown=on_key
                on:blur=move |_| {
                    focused.set_value(false);
                    write();
                }
            />
        }
        .into_any(),
    };
    view! {
        <span class="ambre-kit-label ambre-prose-words-label" aria-hidden="true">{label}</span>
        {field}
    }
    .into_any()
}
