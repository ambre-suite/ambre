// ambre-trame/src/chrome/formula_bar.rs
// ============================================================================
// The formula bar: the `fx` mark, then an editable HTML `<input>`. The name box
// before it is `chrome::name_box`.
// The input binds to the active cell's raw value or its live edit buffer. Caret, selection, IME and
// clipboard are handled natively by the input element.
// ============================================================================

use ambre_core::index::{Pos, Span};
use ambre_core::text_offset::{
    Byte, Utf16, byte_to_char, char_to_byte, char_to_utf16, utf16_to_char,
};
use leptos::html;
use leptos::prelude::*;

use crate::render::{CommitDirection, FormulaAction, LiveEdit};

/// The bytes of its text the caret or the selection of `input` holds.
pub(crate) fn held_bytes(input: &web_sys::HtmlInputElement) -> Option<Span<Byte>> {
    let text = input.value();
    let byte = |unit: u32| char_to_byte(&text, utf16_to_char(&text, Pos::<Utf16>::new(unit)));
    let start = byte(input.selection_start().ok().flatten()?);
    let end = byte(input.selection_end().ok().flatten()?);
    Some(Span::new(start, end))
}

/// Turn the reference under the caret of `input` to its next anchored form
/// (`TRAME-UI-256`). `None` when the caret is on none, and nothing changes.
fn turn_reference(input: &web_sys::HtmlInputElement) -> Option<()> {
    let (turned, at) = ambre_xlsx::formula::cycle_anchors(&input.value(), held_bytes(input)?)?;
    let unit = |at: Pos<Byte>| char_to_utf16(&turned, byte_to_char(&turned, at)).get();
    input.set_value(&turned);
    let _ = input.set_selection_range(unit(at.start), unit(at.end));
    Some(())
}

/// The formula bar component, on the right of the name box. An HTML
/// `<input>` binds to the active cell's raw value or the live edit buffer. The input is always editable; focus or typed characters
/// open an edit session.
///
/// `on_action` fires on Enter (commit Down), Tab (commit Right), or Escape
/// (cancel). The caret, selection, IME, and clipboard are handled natively by
/// the HTML input element.
#[component]
pub fn FormulaBar(
    content: RwSignal<String>,
    on_action: Callback<FormulaAction>,
    /// The workbook's locale and the reader's half, which the date preview
    /// reads.
    locale: RwSignal<Option<crate::ui::locale::LocaleView>>,
    /// What the open session of the grid holds.
    live: RwSignal<LiveEdit>,
) -> impl IntoView {
    // A reader reads the formula, and types none (`CHROME-696`).
    let access = ambre_chrome::PageAccess::here();
    let input_ref = NodeRef::<html::Input>::new();
    // A date whose day and month could swap shows its long form before the
    // commit (`LOCALE-022`).
    let preview = move || {
        let view = locale.get()?;
        let text = crate::ui::locale::date_preview(&content.get(), &view)?;
        Some(view! { <span class="formula-date-preview" role="status">{text}</span> })
    };

    // When the signal changes from outside, push the new value into the DOM
    // input without resetting the caret. A new cell was selected, or an edit
    // was seeded. The comparison avoids fighting the user's typing.
    Effect::new(move |_| {
        let val = content.get();
        if let Some(input) = input_ref.get()
            && val != input.value()
        {
            // A value set by a script puts the caret at the end. A sign put
            // in front of the text leaves it on its letter (`TRAME-UI-254`).
            let old = input.value();
            let caret = (val.strip_prefix('=') == Some(old.as_str()))
                .then(|| {
                    let start = input.selection_start().ok().flatten()?;
                    let end = input.selection_end().ok().flatten()?;
                    Some((start + 1, end + 1))
                })
                .flatten();
            input.set_value(&val);
            if let Some((start, end)) = caret {
                let _ = input.set_selection_range(start, end);
            }
        }
    });

    // The colours of the references stand under the text of the field, which
    // draws its caret and its selection alone (`TRAME-UI-366`). An input
    // holds one colour, so the layer under it draws the letters.
    let ink_ref = NodeRef::<html::Div>::new();
    let ink = move || {
        (live.get() == LiveEdit::Formula).then(|| {
            crate::ui::formula_refs::inked(&content.get())
                .into_iter()
                .map(|(text, ink)| {
                    // The policy of the page refuses a `style` attribute, and
                    // lets a property through.
                    let colour = ink.map_or("inherit", crate::ui::formula_refs::RefInk::css);
                    view! { <span style:color=colour>{text}</span> }
                })
                .collect_view()
        })
    };
    // A long formula scrolls in the field, and the layer goes with it.
    let follow = move || {
        if let (Some(input), Some(layer)) = (input_ref.get_untracked(), ink_ref.get_untracked()) {
            layer.set_scroll_left(input.scroll_left());
        }
    };
    Effect::new(move |_| {
        content.track();
        live.track();
        follow();
    });
    // The press keeps the focus where it is, so the caret stays on its
    // reference.
    let on_turn = move |_| {
        let bar = input_ref.get_untracked().filter(|input| {
            document()
                .active_element()
                .is_some_and(|el| el.is_same_node(Some(input)))
        });
        match bar {
            Some(input) => {
                if turn_reference(&input).is_some() {
                    content.set(input.value());
                }
            }
            None => on_action.run(FormulaAction::TurnAnchors),
        }
    };

    let on_input = move |ev: web_sys::Event| {
        content.set(event_target_value(&ev));
    };

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        // An input method keeps its own keys, as the `Enter` that accepts a
        // candidate (`TRAME-UI-280`).
        match ambre_chrome::typed_key(&ev).as_str() {
            "Enter" => {
                ev.prevent_default();
                // Ctrl/Cmd+Enter fills the whole selection with the value.
                if ev.ctrl_key() || ev.meta_key() {
                    on_action.run(FormulaAction::CommitFill);
                } else {
                    on_action.run(FormulaAction::Commit(CommitDirection::Down));
                }
            }
            "Tab" => {
                ev.prevent_default();
                on_action.run(FormulaAction::Commit(CommitDirection::Right));
            }
            "Escape" => {
                ev.prevent_default();
                on_action.run(FormulaAction::Cancel);
            }
            "F4" if !(ev.ctrl_key() || ev.meta_key() || ev.alt_key() || ev.shift_key()) => {
                ev.prevent_default();
                if let Some(input) = input_ref.get()
                    && turn_reference(&input).is_some()
                {
                    content.set(input.value());
                }
            }
            _ => {}
        }
    };

    view! {
        // The mark of the content field, as the mockup draws it
        // (`TRAME-UI-202`). It is drawn for the eye: a screen reader skips
        // it.
        <span class="formula-fx" aria-hidden="true">"fx"</span>
        <div
            class="formula-field"
            data-live=move || match live.get() {
                LiveEdit::Closed => None,
                LiveEdit::Text => Some("text"),
                LiveEdit::Formula => Some("formula"),
            }
        >
            <div class="formula-ink" aria-hidden="true" node_ref=ink_ref>{ink}</div>
            <input
                type="text"
                id="ambre-formula-input"
                class="formula-input"
                aria-label=ambre_commands::tr!("Content of the cell")
                node_ref=input_ref
                readonly=move || access.writing() == ambre_chrome::Writing::ReadOnly
                on:input=on_input
                on:keydown=on_keydown
                on:keyup=move |_| follow()
                on:scroll=move |_| follow()
            />
        </div>
        {preview}
        <Show when=move || live.get() == LiveEdit::Formula>
            <button
                type="button"
                class="formula-anchors"
                title=ambre_commands::tr!("Turn the anchors (F4)")
                aria-label=ambre_commands::tr!("Turn the anchors")
                on:mousedown=move |ev| ev.prevent_default()
                on:click=on_turn
            >
                "$"
            </button>
        </Show>
    }
}
