//! The row of the lists and of the indent steps in the context panel.

use ambre_chrome::commands::Reading;
use ambre_chrome::{Field, JoinedGroup, Pressed};
use ambre_commands::Reach;
use leptos::prelude::*;

use super::panel::label_of;
use super::panel_markers::{MarkerMenu, marker_menu};
use crate::logic::layout::measure::TextKind;
use crate::message::{IndentStep, ListEdit, ParagraphKind, SelectionValues};
use crate::ui::panel::{self, TextValue};

/// The row of the lists and of the indent steps. Each control writes through
/// `on_write`.
pub(super) fn lists_row(
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let write = move |value: TextValue| on_write.run(value);
    // One step in or out: a list item changes level, another block moves
    // its left indent (`PROSE-UI-267`).
    let step = move |id, icon: icondata::Icon, step: IndentStep| {
        view! {
            <ambre_chrome::IconButton
                icon=icon
                label=label_of(id)
                reach=Some(Reach::Property(id))
                on_press=Callback::new(move |()| on_write.run(TextValue::Indent(step)))
            />
        }
    };
    // The alignment shows four icons; the lists and the indent steps
    // share one row of icons (`PROSE-UI-330`, `CHROME-398`).
    let current_kind = move || values.with(|v| v.kind);
    let list = move |style: crate::message::ListStyle, label: ambre_commands::TitleWords| {
        let icon = match style {
            crate::message::ListStyle::Bullet => icondata::LuList,
            crate::message::ListStyle::Ordered(_) => icondata::LuListOrdered,
            crate::message::ListStyle::Todo(_) => icondata::LuListTodo,
        };
        let pressed = Signal::derive(move || {
            let on = matches!(
                (current_kind(), style),
                (
                    Reading::Uniform(Some(ParagraphKind::List(crate::message::ListStyle::Bullet))),
                    crate::message::ListStyle::Bullet
                ) | (
                    Reading::Uniform(Some(ParagraphKind::List(
                        crate::message::ListStyle::Ordered(_)
                    ))),
                    crate::message::ListStyle::Ordered(_)
                ) | (
                    Reading::Uniform(Some(ParagraphKind::List(crate::message::ListStyle::Todo(
                        _
                    )))),
                    crate::message::ListStyle::Todo(_)
                )
            );
            Pressed::from_bool(on)
        });
        view! {
            <ambre_chrome::IconButton
                icon=icon
                label=ambre_commands::shown(&label)
                pressed=Some(pressed)
                reach=Some(Reach::Property(panel::KIND))
                // A press on the list the selection already is takes
                // the list off, and leaves the paragraphs their style.
                on_press=Callback::new(move |()| {
                    let edit = if pressed.get_untracked() == Pressed::On {
                        ListEdit::Off
                    } else {
                        ListEdit::On { style, marker: None }
                    };
                    on_write.run(TextValue::List(edit));
                })
            />
        }
    };
    // The bulleted and the numbered list each carry the arrow of their
    // marker menu. A code block is no list, so it shows none of them
    // (`PROSE-UI-683`).
    let in_code = Memo::new(move |_| values.with(panel::text_kind) == TextKind::Code);
    let lists = move || {
        (!in_code.get()).then(|| {
            let lists = panel::LISTS
                .into_iter()
                .map(|(style, label)| {
                    let menu = match style {
                        crate::message::ListStyle::Bullet => {
                            Some(marker_menu(MarkerMenu::Bullets, values, write))
                        }
                        crate::message::ListStyle::Ordered(_) => {
                            Some(marker_menu(MarkerMenu::Numbers, values, write))
                        }
                        crate::message::ListStyle::Todo(_) => None,
                    };
                    view! { {list(style, label)}{menu} }
                })
                .collect_view();
            view! { <JoinedGroup label=ambre_commands::tr!("Lists")>{lists}</JoinedGroup> }
        })
    };
    // The lists, then the indent steps, as two joined groups in one row
    // (`PROSE-UI-349`). A narrow panel puts the steps on a second line. The
    // steps alone name the row in a code.
    move || {
        let label = if in_code.get() {
            ambre_commands::tr!("Indent steps")
        } else {
            ambre_commands::tr!("Lists")
        };
        view! {
            <Field label=label>
                <div class="ambre-joined-row">
                    {lists}
                    <JoinedGroup label=ambre_commands::tr!("Indent steps")>
                        {step(panel::INDENT_OUT, icondata::LuIndentDecrease, IndentStep::Out)}
                        {step(panel::INDENT_IN, icondata::LuIndentIncrease, IndentStep::In)}
                    </JoinedGroup>
                </div>
            </Field>
        }
    }
}
