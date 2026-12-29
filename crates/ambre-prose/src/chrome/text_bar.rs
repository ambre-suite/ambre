// ambre-prose/src/chrome/text_bar.rs
// ============================================================================
// The phone text bar (`features/ambre-spec-prose-toolbar.md section 3`, the
// phone text bar).
//
// While text is selected or the caret is in the page, the bar rests on the
// on-screen keyboard. It shows Bold, Italic, Underline, Link and Bulleted
// list (`PROSE-UI-334`). Then come `Aa`, which opens the context panel as a
// sheet, and the key that hides the keyboard. The stylesheet shows it under the phone width
// alone, so a desktop keeps its layout (`PROSE-UI-338`).
//
// The bar holds no document state, as the format bar holds none. A mark or
// the link hands its command id to the view, the id its chord hands
// (`PROSE-UI-340`). The list hands one write of the context panel
// (`PROSE-UI-341`).
// ============================================================================

use ambre_chrome::keyboard::hide_keyboard;
use ambre_chrome::{ActionButton, ActionFace, PhoneSheet, Pressed};
use ambre_core::{Commands, CssClasses, StaticKey};
use leptos::prelude::*;

use super::{ProseSignals, icon_of};
use crate::message::{ListStyle, TriState};
use crate::ui::toolbar::state_of;

/// The classes of an icon button of the bar that runs no command of the
/// registry. They match the face of an [`ActionButton`] of one icon, so the
/// seven buttons share one box.
const ICON_CLASSES: StaticKey<CssClasses> = StaticKey::new("ambre-action ambre-action-icon");

/// The classes of `Aa`, which the stylesheet sets in the accent.
const AA_CLASSES: StaticKey<CssClasses> =
    StaticKey::new("ambre-action ambre-action-icon ambre-prose-text-bar-aa");

/// The state a mark or the link of the bar shows for the selection: the
/// reading of the Logic thread, off until it answers (`PROSE-UI-335`).
fn pressed_of(signals: ProseSignals, id: StaticKey<Commands>) -> Signal<Pressed> {
    Signal::derive(move || {
        signals.toolbar.with(|bar| {
            let Some(marks) = bar.active.as_ref() else {
                return Pressed::Off;
            };
            if id == crate::ui::commands::LINK {
                return Pressed::from_bool(marks.link.is_some());
            }
            let key = crate::ui::commands::BAR_MARKS
                .iter()
                .find(|(bar_id, _)| *bar_id == id)
                .map(|(_, key)| *key);
            match key.map(|k| state_of(marks, k)) {
                Some(TriState::On) => Pressed::On,
                Some(TriState::Mixed) => Pressed::Mixed,
                _ => Pressed::Off,
            }
        })
    })
}

/// The phone text bar over the keyboard (`PROSE-UI-334`). It shows while
/// text is selected or the caret is in the page, and leaves while the context
/// panel shows as a sheet (`PROSE-UI-336`). It rests on the top edge of the
/// keyboard the visual viewport reports (`PROSE-UI-337`).
#[component]
pub fn ProseTextBar(signals: ProseSignals) -> impl IntoView {
    let inset = ambre_chrome::keyboard::keyboard_inset_signal();
    let in_note = Memo::new(move |_| signals.notes.with(|notes| notes.focus.is_some()));
    let shown = move || {
        // Over a selection of cells the quick sheet takes its place
        // (`PROSE-UI-480`).
        signals.sheet.get() == PhoneSheet::Closed
            && signals.cell_bar.with(Option::is_none)
            && (signals.toolbar.with(|bar| bar.visible())
                || signals.caret.with(Option::is_some)
                || signals.band.with(Option::is_some)
                || in_note.get())
    };
    // The marks come back over a selection of the text of a band.
    let in_band =
        move || signals.band.with(Option::is_some) && !signals.toolbar.with(|bar| bar.visible());
    let on_command = Callback::new(move |id: StaticKey<Commands>| signals.format.set(Some(id)));
    move || {
        shown().then(|| {
            if in_band() {
                return view! {
                    <div
                        class="ambre-prose-text-bar"
                        role="toolbar"
                        aria-label=ambre_commands::tr!("Header and footer")
                        style:bottom=move || format!("{}px", inset.get().get())
                    >
                        {super::bands::phone_controls(signals)}
                    </div>
                }
                .into_any();
            }
            // In a note, the marks it takes and the way back
            // (`PROSE-UI-634`).
            let in_note = in_note.get();
            let marks = crate::ui::commands::BAR_MARKS
                .iter()
                .map(|(id, _)| *id)
                .filter(|id| !in_note || *id != crate::ui::commands::UNDERLINE)
                .chain([crate::ui::commands::LINK])
                .filter_map(|id| ambre_commands::find(crate::ui::commands::COMMANDS, id))
                .map(|command| {
                    view! {
                        <ActionButton
                            command=command
                            icon_of=icon_of
                            on_command=on_command
                            face=ActionFace::Icon
                            pressed=Some(pressed_of(signals, command.id))
                        />
                    }
                })
                .collect_view();
            if in_note {
                return view! {
                    <div
                        class="ambre-prose-text-bar"
                        role="toolbar"
                        aria-label=ambre_commands::tr!("Footnote")
                        style:bottom=move || format!("{}px", inset.get().get())
                    >
                        {marks}
                        <span class="ambre-prose-text-bar-grow"></span>
                        {super::notes::back_button(signals)}
                    </div>
                }
                .into_any();
            }
            let list = move |()| {
                signals.pick_text_write(crate::ui::panel::TextValue::List(
                    crate::message::ListEdit::On {
                        style: ListStyle::Bullet,
                        marker: None,
                    },
                ));
            };
            let open_sheet = move |()| {
                hide_keyboard();
                signals.sheet.set(PhoneSheet::Selection);
                ambre_chrome::show_panel();
            };
            view! {
                <div
                    class="ambre-prose-text-bar"
                    role="toolbar"
                    aria-label=ambre_commands::tr!("Text")
                    style:bottom=move || format!("{}px", inset.get().get())
                >
                    {marks}
                    <ambre_chrome::IconButton
                        icon=icondata::LuList
                        label=ambre_commands::tr!("Bulleted list")
                        reach=Some(ambre_commands::Reach::Property(crate::ui::panel::KIND))
                        availability=Signal::derive(move || {
                            use crate::ui::why_off::Block;
                            use ambre_core::Flag as _;
                            let block = signals.place.with(|place| place.block);
                            ambre_core::Availability::from_bool(
                                !matches!(block, Block::Code | Block::Contents),
                            )
                        })
                        on_press=Callback::new(list)
                        class=ICON_CLASSES.as_str()
                    />
                    <span class="ambre-prose-text-bar-grow"></span>
                    <ambre_chrome::IconButton
                        icon=icondata::LuCaseSensitive
                        label=ambre_commands::tr!("Formatting")
                        on_press=Callback::new(open_sheet)
                        class=AA_CLASSES.as_str()
                    />
                    <ambre_chrome::IconButton
                        icon=icondata::LuKeyboard
                        label=ambre_commands::tr!("Hide the keyboard")
                        on_press=Callback::new(move |()| hide_keyboard())
                        class=ICON_CLASSES.as_str()
                    />
                </div>
            }
            .into_any()
        })
    }
}
