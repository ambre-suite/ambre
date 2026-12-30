// ambre-prose/src/chrome/panel_styles.rs
// ============================================================================
// The Style section and the Styles section of the context panel
// (`features/ambre-spec-prose-style-management.md section 4`), wasm-only.
//
// Over a caret or a selection, the Style section holds the style list, then
// New style and Update to match. With nothing in focus, the Styles section
// holds one row per live style, with Rename and Delete. A name field opens in
// place for a new style or a rename; Enter writes it and Escape closes it.
// Every write leaves through the one text write of the panel, so the view
// turns it into one command (`PROSE-UI-098`).
// ============================================================================

use ambre_chrome::commands::Reading;
use ambre_chrome::{ActionButton, ActionFace, ActionFlow, Choice, ChoiceView, Segmented};
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use crate::logic::document::sheet::StyleKind;
use crate::message::{SelectionValues, StyleId};
use crate::ui::commands::{
    DELETE_STYLE, EDIT_STYLE, NEW_STYLE, RENAME_STYLE, SHOW_FORMAT_SOURCE, UPDATE_STYLE,
};
use crate::ui::panel::{self, TextValue};
use crate::ui::style_list::{
    STYLE_KIND, STYLE_NAME, StylePanel, StyleRow, StyleTarget, document_rows, inferred_kind,
    style_rows,
};

/// The command of `id` in the table. Every id this module names is in it.
fn command(id: StaticKey<Commands>) -> Option<&'static ambre_commands::Command> {
    ambre_commands::find(crate::ui::commands::COMMANDS, id)
}

/// The style the selection names: its stored style, else its built-in.
fn style_at(values: &SelectionValues) -> Option<StyleId> {
    crate::ui::style_list::style_of_reading(values)
}

/// Act on a style command of the panel or of the palette. A new style and a
/// rename open the name field; an update writes over the selection; a
/// deletion writes at once (`PROSE-STYLE-023`).
pub(super) fn run_style_command(
    signals: ProseSignals,
    id: StaticKey<Commands>,
    style: Option<StyleId>,
) {
    if id == NEW_STYLE {
        let kind = inferred_kind(signals.selection.get_untracked());
        signals.style_panel.set(StylePanel::New(kind));
    } else if id == UPDATE_STYLE {
        signals.pick_text_write(TextValue::UpdateStyle);
    } else if id == EDIT_STYLE {
        if let Some(style) = style {
            super::panel_style_edit::open_edit(signals, style);
        }
    } else if id == RENAME_STYLE {
        if let Some(style) = style {
            signals.style_panel.set(StylePanel::Rename(style));
        }
    } else if id == SHOW_FORMAT_SOURCE {
        // The style panel closes, and Page setup with it, so the section
        // shows the selection.
        signals.style_panel.set(StylePanel::Closed);
        signals.page_setup.set(panel::PageSetup::Closed);
        ambre_chrome::show_section(crate::ui::format_source::FORMAT_SOURCE);
    } else if id == DELETE_STYLE
        && let Some(style) = style
    {
        signals.pick_text_write(TextValue::DeleteStyle(style));
    }
}

/// Resolve each style command the palette leaves, against the style the
/// selection names.
pub(super) fn answer_palette(signals: ProseSignals, values: Memo<SelectionValues>) {
    Effect::new(move |_| {
        let Some(id) = signals.style_ask.get() else {
            return;
        };
        signals.style_ask.set(None);
        let style = values.with_untracked(style_at);
        run_style_command(signals, id, style);
    });
}

/// The place of the row a reading marks: the stored style the selection
/// names, else the built-in its kind reads as.
fn marked_row(rows: &[StyleRow], values: &SelectionValues) -> Option<Pos<ambre_chrome::ChoiceRow>> {
    let target = match (&values.named, values.kind) {
        (Reading::Uniform(Some(id)), _) => StyleTarget::Named(id.clone()),
        (_, Reading::Uniform(kind)) => StyleTarget::Kind(panel::kind_chip(kind)?),
        _ => return None,
    };
    rows.iter()
        .position(|row| row.target == target)
        .map(Pos::<ambre_chrome::ChoiceRow>::from_usize)
}

/// The write a pick of `row` asks for.
fn pick_of(row: &StyleRow) -> TextValue {
    match (&row.target, row.kind) {
        (StyleTarget::Kind(kind), _) => TextValue::Kind(*kind),
        (StyleTarget::Named(id), StyleKind::Paragraph) => TextValue::Named(id.clone()),
        (StyleTarget::Named(id), StyleKind::Character) => {
            TextValue::CharacterStyle(Some(id.clone()))
        }
    }
}

/// The CSS stack of `family`, as the font picker previews it.
fn face_of(family: Option<&ambre_core::FontFamily>) -> Option<&'static str> {
    let family = family?;
    ambre_chrome::FONT_FAMILIES
        .iter()
        .find(|choice| choice.family.as_ref() == Some(family))
        .map(|choice| choice.css)
}

/// The tag a character style shows at the end of its row.
fn kind_tag(kind: StyleKind) -> Option<String> {
    (kind == StyleKind::Character).then(|| ambre_commands::tr!("character").to_owned())
}

/// The chord a row of a built-in shows at its end (`PROSE-UI-589`).
fn row_chord(target: &StyleTarget) -> Option<ambre_commands::KeyBinding> {
    match target {
        StyleTarget::Kind(kind) => crate::ui::commands::kind_chord(*kind),
        StyleTarget::Named(_) => None,
    }
}

/// The Style section: the style list, then New style and Update to match
/// (`PROSE-STYLE-015`). The list reaches the paragraph kind property, as the
/// list of the bar does.
pub(super) fn style_section(signals: ProseSignals, values: Memo<SelectionValues>) -> AnyView {
    let rows = Memo::new(move |_| values.with(|v| style_rows(&v.styles)));
    // A style the list does not offer still names itself: a code block reads
    // Code (`PROSE-UI-683`).
    let unlisted =
        Signal::derive(move || ambre_commands::shown(&values.with(panel::style_words)).to_owned());
    let list = move || {
        let shown = rows.get();
        let looks = values.with(|v| v.looks.clone());
        let choices = shown
            .iter()
            .map(|row| {
                let look = crate::ui::style_list::row_look(row, &looks);
                ChoiceView {
                    hint: kind_tag(row.kind).or_else(|| Some(row_chord(&row.target)?.to_string())),
                    face: look.and_then(|l| face_of(l.family.as_ref())),
                    look: look.map(|l| ambre_chrome::ChoiceLook {
                        size: Some(l.size),
                        weight: l.weight,
                        slant: l.slant,
                        ink: l.ink,
                    }),
                    ..ChoiceView::text(row.label.clone())
                }
            })
            .collect::<Vec<_>>();
        let selected =
            Signal::derive(move || rows.with(|rows| values.with(|v| marked_row(rows, v))));
        let pick = Callback::new(move |p: Pos<ambre_chrome::ChoiceRow>| {
            let row = p
                .to_index()
                .and_then(|at| rows.with_untracked(|rows| rows.get(at).cloned()));
            if let Some(row) = row {
                signals.pick_text_write(pick_of(&row));
            }
        });
        view! {
            <ambre_chrome::Select
                label=ambre_commands::tr!("Style")
                choices=choices
                selected=selected
                on_pick=pick
                placeholder=unlisted
                reach=ambre_commands::Reach::Property(panel::KIND)
            />
        }
    };
    let on_command = Callback::new(move |id| {
        let style = values.with_untracked(style_at);
        run_style_command(signals, id, style);
    });
    let buttons = [NEW_STYLE, UPDATE_STYLE, EDIT_STYLE]
        .into_iter()
        .filter_map(|id| {
            let command = command(id)?;
            // Update to match reads disabled while the first block sets
            // nothing over its style (`PROSE-STYLE-059`).
            let availability = Signal::derive(move || {
                if id == UPDATE_STYLE {
                    values.with(|v| v.matchable)
                } else {
                    ambre_core::Availability::Enabled
                }
            });
            Some(view! {
                <ActionButton command=command icon_of=super::icon_of on_command=on_command face=ActionFace::Text availability=availability />
            })
        })
        .collect_view();
    view! {
        {list}
        <ActionFlow>{buttons}</ActionFlow>
        {name_slot(signals)}
    }
    .into_any()
}

/// The name field of a new style or of a rename, while one is open. A new
/// style shows its kind beside the name, inferred from the selection.
/// The name field while a new style or a rename holds it open. It draws
/// again when the field opens for another style, and not on a toggle of
/// the kind, so the typed name stays.
fn name_slot(signals: ProseSignals) -> impl IntoView {
    let shape = Memo::new(move |_| match signals.style_panel.get() {
        StylePanel::New(_) => Some(None),
        StylePanel::Rename(style) => Some(Some(style)),
        StylePanel::Closed | StylePanel::Edit(_) => None,
    });
    move || shape.get().map(|renamed| name_form(signals, renamed))
}

/// The name field of a new style, or of a rename of `renamed`. A name the
/// Logic thread would refuse stays in the field, and the reason shows
/// under it (`PROSE-STYLE-049`).
fn name_form(signals: ProseSignals, renamed: Option<StyleId>) -> AnyView {
    let open = signals.style_panel.get_untracked();
    let refusal = RwSignal::new(None::<crate::message::StyleRefusal>);
    let property = panel::property(STYLE_NAME);
    let label = property.title.pick(&ambre_chrome::language()).into_string();
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let kind = match &open {
        StylePanel::New(kind) => Some(*kind),
        _ => None,
    };
    let submit = move |text: String| {
        let name = ambre_core::Opaque::new(text);
        let refused = signals.toolbar.with_untracked(|bar| {
            let styles = bar
                .values
                .as_ref()
                .map(|v| v.styles.as_slice())
                .unwrap_or_default();
            crate::ui::style_list::name_refusal(styles, &name, renamed.as_ref())
        });
        if refused.is_some() {
            refusal.set(refused);
            return;
        }
        match signals.style_panel.get_untracked() {
            StylePanel::New(kind) => signals.pick_text_write(TextValue::NewStyle { name, kind }),
            StylePanel::Rename(style) => {
                signals.pick_text_write(TextValue::RenameStyle { style, name });
            }
            StylePanel::Closed | StylePanel::Edit(_) => {}
        }
        signals.style_panel.set(StylePanel::Closed);
    };
    let toggle = kind.map(|_| {
        let value = Signal::derive(move || match signals.style_panel.get() {
            StylePanel::New(kind) => Reading::Uniform(kind),
            _ => Reading::Mixed,
        });
        view! {
            <div class="ambre-prose-chips">
            <Segmented
                property=panel::property(STYLE_KIND)
                choices=vec![
                    Choice { value: StyleKind::Paragraph, label: ambre_commands::tr!("Paragraph"), icon: None },
                    Choice { value: StyleKind::Character, label: ambre_commands::tr!("Character"), icon: None },
                ]
                value=value
                on_write=Callback::new(move |kind| signals.style_panel.set(StylePanel::New(kind)))
            />
            </div>
        }
    });
    let words = move || {
        refusal.get().map(|r| {
            view! { <p class="ambre-prose-style-error" role="alert">{crate::ui::style_list::refusal_words(r)}</p> }
        })
    };
    view! {
            <div class="ambre-prose-style-form" data-reach=ambre_commands::Reach::Property(STYLE_NAME).marker()>
                <input
                    node_ref=field
                    type="text"
                    class="ambre-prose-style-name"
                    aria-label=label.clone()
                    placeholder=label
                    on:keydown=move |ev: web_sys::KeyboardEvent| match ambre_chrome::typed_key(&ev).as_str() {
                        "Enter" => {
                            ev.prevent_default();
                            submit(event_target_value(&ev));
                        }
                        "Escape" => {
                            ev.prevent_default();
                            signals.style_panel.set(StylePanel::Closed);
                        }
                        _ => {}
                    }
                />
                {words}
            </div>
            {toggle}
        }
        .into_any()
}

/// The Styles section: one row per live style, with Rename and Delete
/// (`PROSE-STYLE-016`). F2 on a row renames its style, and Delete deletes it
/// (`PROSE-STYLE-062`, `PROSE-STYLE-069`).
pub(super) fn styles_section(signals: ProseSignals, values: Memo<SelectionValues>) -> AnyView {
    let rows = move || {
        values
            .with(|v| document_rows(&v.styles))
            .into_iter()
            .map(|row| style_row(signals, row))
            .collect_view()
    };
    view! {
        <div class="ambre-prose-style-rows" role="list">{rows}</div>
        {name_slot(signals)}
    }
    .into_any()
}

/// One row of the Styles section.
fn style_row(signals: ProseSignals, row: StyleRow) -> impl IntoView {
    let style = row.style().cloned();
    let spoken = row.spoken();
    let on_command = {
        let style = style.clone();
        Callback::new(move |id| run_style_command(signals, id, style.clone()))
    };
    let keys = {
        let style = style.clone();
        move |ev: web_sys::KeyboardEvent| {
            let id = match ambre_chrome::typed_key(&ev).as_str() {
                "Enter" => EDIT_STYLE,
                "F2" => RENAME_STYLE,
                "Delete" => DELETE_STYLE,
                _ => return,
            };
            ev.prevent_default();
            run_style_command(signals, id, style.clone());
        }
    };
    let buttons = [EDIT_STYLE, RENAME_STYLE, DELETE_STYLE]
        .into_iter()
        .filter_map(|id| {
            let command = command(id)?;
            Some(view! {
                <ActionButton command=command icon_of=super::icon_of on_command=on_command face=ActionFace::Icon />
            })
        })
        .collect_view();
    view! {
        <div
            class="ambre-prose-style-row"
            role="listitem"
            tabindex="0"
            aria-label=spoken
            data-reach=ambre_commands::Reach::Property(panel::KIND).marker()
            on:keydown=keys
        >
            <span class="ambre-prose-style-label">{row.label}</span>
            {kind_tag(row.kind).map(|tag| view! { <span class="ambre-prose-style-kind">{tag}</span> })}
            {buttons}
        </div>
    }
}
