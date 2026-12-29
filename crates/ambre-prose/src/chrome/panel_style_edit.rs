// ambre-prose/src/chrome/panel_style_edit.rs
// ============================================================================
// The edit view of a style (`features/ambre-spec-prose-style-management.md
// section 4`), wasm-only.
//
// Edit style replaces the sections of the panel, as Page setup does. The
// General group holds the name, the parent and the next style. The Text and
// the Paragraph groups are the sections of a selection. Here they read the
// values of the style, and each write goes into it, one field at a time.
// ============================================================================

use ambre_chrome::{ActionButton, ActionFace, ActionFlow, ChoiceView};
use ambre_commands::Reach;
use ambre_core::index::Pos;
use ambre_core::{PanelSections, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use crate::logic::document::BuiltInStyle;
use crate::logic::document::sheet::StyleKind;
use crate::message::{ActiveMarks, SourceProperty, StyleEdit, StyleId, StyleShown};
use crate::ui::commands::{DELETE_STYLE, EDIT_STYLE};
use crate::ui::format_source::{Shows, ValueOwner, sets_own};
use crate::ui::panel::{self, TextValue};
use crate::ui::style_list::{
    GENERAL, STYLE_NAME, STYLE_NEXT, STYLE_PARENT, StylePanel, style_label,
};

/// The style the edit view shows, or `None` while it is closed. The view
/// that closes tells the Logic thread, which then stops reading the style
/// again after each remote change.
pub(super) fn editing(signals: ProseSignals) -> Memo<Option<StyleId>> {
    let editing = Memo::new(move |_| match signals.style_panel.get() {
        StylePanel::Edit(style) => Some(style),
        _ => None,
    });
    Effect::new(move |was: Option<Option<StyleId>>| {
        let now = editing.get();
        // One write waits at a time. A deletion that closes the view is in
        // that slot, and the Logic thread stops reading on it alone.
        if was.flatten().is_some()
            && now.is_none()
            && signals.text_write.with_untracked(Option::is_none)
        {
            signals.pick_text_write(TextValue::StopReadingStyle);
        }
        now
    });
    editing
}

/// The marks the controls read: those of the style the edit view shows,
/// else those of the selection.
pub(super) fn active_marks(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
) -> Memo<Option<ActiveMarks>> {
    Memo::new(move |_| match editing.get() {
        Some(style) => shown(signals, &style).map(|shown| shown.marks),
        None => signals.toolbar.with(|bar| bar.active.clone()),
    })
}

/// A field of the Text and Paragraph groups that can take its value from
/// a parent (`PROSE-STYLE-017`).
#[derive(Clone, Copy, Debug)]
pub(super) enum Inheritable {
    Font,
    Size,
    Marks,
    Colour,
    Align,
    LineSpacing,
    Space,
    Indents,
    KeepNext,
    KeepLines,
    LoneLines,
    SameStyleGap,
}

impl Inheritable {
    /// What the cross of the field reaches.
    const fn reach(self) -> Reach {
        Reach::Property(match self {
            Self::Font => panel::FONT,
            Self::Size => panel::SIZE,
            Self::Marks => return Reach::Command(crate::ui::commands::BOLD),
            Self::Colour => panel::COLOUR,
            Self::Align => panel::ALIGN,
            Self::LineSpacing => panel::LINE_SPACING,
            Self::Space => crate::ui::panel_properties::SPACE_BEFORE,
            Self::Indents => panel::INDENT_LEFT,
            Self::KeepNext => panel::KEEP_NEXT,
            Self::KeepLines => panel::KEEP_LINES,
            Self::LoneLines => panel::LONE_LINES,
            Self::SameStyleGap => panel::SAME_STYLE_GAP,
        })
    }

    /// The properties of the format source the field shows.
    fn properties(self) -> Vec<SourceProperty> {
        use crate::logic::document::mark::MarkRoot;
        use crate::message::ParagraphField as F;
        let marks = |roots: &[MarkRoot]| {
            roots
                .iter()
                .map(|root| SourceProperty::Mark(root.key()))
                .collect()
        };
        let fields = |fields: &[F]| {
            fields
                .iter()
                .map(|f| SourceProperty::Paragraph(*f))
                .collect()
        };
        match self {
            Self::Font => marks(&[MarkRoot::FontFamily]),
            Self::Size => marks(&[MarkRoot::FontSize]),
            Self::Marks => marks(&[
                MarkRoot::Bold,
                MarkRoot::Regular,
                MarkRoot::Italic,
                MarkRoot::Underline,
                MarkRoot::Strike,
                MarkRoot::Upright,
                MarkRoot::NoUnderline,
                MarkRoot::NoStrike,
            ]),
            Self::Colour => marks(&[MarkRoot::Ink, MarkRoot::Highlight]),
            Self::Align => fields(&[F::Align]),
            Self::LineSpacing => fields(&[F::LineHeight]),
            Self::Space => fields(&[F::SpaceBefore, F::SpaceAfter]),
            Self::Indents => fields(&[F::IndentLeft, F::IndentFirst, F::IndentRight]),
            Self::KeepNext => fields(&[F::KeepWithNext]),
            Self::KeepLines => fields(&[F::KeepTogether]),
            Self::LoneLines => fields(&[F::LoneLines]),
            Self::SameStyleGap => fields(&[F::SameStyleGap]),
        }
    }
}

/// What gives field `field` of the edit view, while the style does not set
/// it: the name the field shows in the faint ink (`PROSE-STYLE-017`). Over a
/// selection, `None`.
pub(super) fn inherited(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    field: Inheritable,
) -> Signal<Option<String>> {
    Signal::derive(move || {
        let style = editing.get()?;
        let shown = shown(signals, &style)?;
        let styles = signals.toolbar.with(|bar| {
            bar.values
                .as_ref()
                .map(|v| v.styles.clone())
                .unwrap_or_default()
        });
        crate::ui::format_source::inherited_from(&shown.sources, &field.properties(), &styles)
    })
}

/// The cross that clears the value of `field`, named after `label`, and
/// nothing while a style, a parent or the document gives it. In the edit view
/// the parent decides again, over a selection the style (`PROSE-UI-722`).
pub(super) fn clear_button(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    field: Inheritable,
    label: ambre_commands::TitleWords,
) -> impl IntoView {
    let set = Memo::new(move |_| {
        let properties = field.properties();
        match editing.get() {
            Some(style) => shown(signals, &style).map_or(ValueOwner::Elsewhere, |shown| {
                sets_own(&shown.sources, &properties, Shows::Style)
            }),
            None => signals.toolbar.with(|bar| {
                bar.active.as_ref().map_or(ValueOwner::Elsewhere, |active| {
                    sets_own(&active.source, &properties, Shows::Selection)
                })
            }),
        }
    });
    let clear = Callback::new(move |()| {
        let properties = field.properties();
        signals.pick_text_write(match editing.get_untracked() {
            Some(style) => TextValue::EditStyle {
                style,
                edit: StyleEdit::Reset(properties),
            },
            None => TextValue::ClearSource(properties),
        });
    });
    move || {
        (set.get() == ValueOwner::Shown).then(|| {
            view! {
                <ambre_chrome::IconButton
                    icon=icondata::LuX
                    label=format!("{}: {}", ambre_commands::tr!("Clear"), ambre_commands::shown(&label))
                    on_press=clear
                    size=ambre_chrome::ControlSize::Small
                    look=ambre_chrome::IconLook::Ghost
                    reach=Some(field.reach())
                />
            }
        })
    }
}

/// The line under a field whose value is set here, with its cross
/// (`PROSE-UI-722`).
pub(super) fn set_line(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    field: Inheritable,
    label: ambre_commands::TitleWords,
) -> impl IntoView {
    let words = move || match editing.get() {
        Some(_) => ambre_commands::tr!("Set in this style"),
        None => ambre_commands::tr!("Set here"),
    };
    view! {
        <span class="ambre-prose-set">
            <span>{words}</span>
            {clear_button(signals, editing, field, label)}
        </span>
    }
}

/// The values of `style`, once the Logic thread read them.
fn shown(signals: ProseSignals, style: &StyleId) -> Option<StyleShown> {
    signals
        .style_values
        .with(|shown| shown.as_ref().filter(|s| s.style == *style).cloned())
}

/// The sections of the edit view, or `None` while it is closed.
pub(super) fn edit_sections(editing: Option<StyleId>) -> Option<Vec<StaticKey<PanelSections>>> {
    editing.map(|_| vec![GENERAL, panel::TEXT, panel::PARAGRAPH])
}

/// The name a person reads for `style`.
pub(super) fn name_of(signals: ProseSignals, style: &StyleId) -> String {
    signals.toolbar.with(|bar| {
        let styles = bar
            .values
            .as_ref()
            .map(|v| v.styles.as_slice())
            .unwrap_or_default();
        style_label(styles, style)
    })
}

/// Open the edit view of `style`, and ask the Logic thread for its values.
pub(super) fn open_edit(signals: ProseSignals, style: StyleId) {
    signals.style_values.set(None);
    signals.style_panel.set(StylePanel::Edit(style.clone()));
    signals.pick_text_write(TextValue::ReadStyle(style));
}

/// One choice of a style list of the General group.
#[derive(Clone)]
struct Pickable {
    id: Option<StyleId>,
    label: String,
}

/// The styles a field of the General group offers for `style`. A paragraph
/// style gets the body style first. The live styles of its kind follow.
fn pickable(signals: ProseSignals, style: &StyleId, kind: StyleKind) -> Vec<Pickable> {
    let body = StyleId::new(BuiltInStyle::Body.name().to_owned());
    let choices = signals.toolbar.with(|bar| {
        bar.values
            .as_ref()
            .map(|v| v.styles.clone())
            .unwrap_or_default()
    });
    let mut out: Vec<Pickable> = Vec::new();
    if kind == StyleKind::Paragraph && *style != body {
        out.push(Pickable {
            label: style_label(&choices, &body),
            id: Some(body),
        });
    }
    out.extend(
        crate::ui::style_list::document_rows(&choices)
            .into_iter()
            .filter(|row| row.kind == kind && row.style() != Some(style))
            .filter_map(|row| {
                Some(Pickable {
                    id: Some(row.style()?.clone()),
                    label: row.label,
                })
            }),
    );
    out
}

/// A list of the General group over `choices`, which marks `current` and
/// writes the pick through `write`.
fn style_select(
    property: StaticKey<ambre_core::Properties>,
    choices: Vec<Pickable>,
    current: Option<StyleId>,
    write: impl Fn(Option<StyleId>) + Send + Sync + 'static,
) -> impl IntoView {
    let views = choices
        .iter()
        .map(|c| ChoiceView::text(c.label.clone()))
        .collect::<Vec<_>>();
    let selected = choices
        .iter()
        .position(|c| c.id == current)
        .map(Pos::<ambre_chrome::ChoiceRow>::from_usize);
    let ids = StoredValue::new(choices.into_iter().map(|c| c.id).collect::<Vec<_>>());
    let pick = Callback::new(move |p: Pos<ambre_chrome::ChoiceRow>| {
        let id = p
            .to_index()
            .and_then(|at| ids.with_value(|ids| ids.get(at).cloned()));
        if let Some(id) = id {
            write(id);
        }
    });
    let label = panel::property(property)
        .title
        .pick(&ambre_chrome::language())
        .into_string();
    view! {
        <ambre_chrome::Select
            label=label
            choices=views
            selected=Signal::stored(selected)
            on_pick=pick
            reach=Reach::Property(property)
        />
    }
}

/// The General group: a back arrow, the name, the parent and the next
/// style, then Delete. A field writes at once, as each field of the view
/// does (`PROSE-STYLE-051`).
pub(super) fn general_section(signals: ProseSignals) -> AnyView {
    let body = move || {
        let StylePanel::Edit(style) = signals.style_panel.get() else {
            return None;
        };
        let shown = shown(signals, &style)?;
        let write = move |edit: StyleEdit| {
            signals.pick_text_write(TextValue::EditStyle {
                style: shown.style.clone(),
                edit,
            });
        };
        let parent = {
            let write = write.clone();
            // No edit takes a parent off, so "None" shows only where it is
            // true (`PROSE-STYLE-085`).
            let mut choices: Vec<_> = shown
                .parent
                .is_none()
                .then(|| Pickable {
                    id: None,
                    label: ambre_commands::tr!("None").to_owned(),
                })
                .into_iter()
                .collect();
            choices.extend(pickable(signals, &style, shown.kind));
            style_select(STYLE_PARENT, choices, shown.parent.clone(), move |id| {
                if let Some(id) = id {
                    write(StyleEdit::SetParent(id));
                }
            })
        };
        // A paragraph style alone names a next style; `None` keeps the
        // style (`PROSE-STYLE-007`).
        let next = (shown.kind == StyleKind::Paragraph).then(|| {
            let write = write.clone();
            let mut choices = vec![Pickable {
                id: None,
                label: ambre_commands::tr!("Same style").to_owned(),
            }];
            choices.extend(pickable(
                signals,
                &StyleId::new(String::new()),
                StyleKind::Paragraph,
            ));
            style_select(STYLE_NEXT, choices, shown.next.clone(), move |id| {
                write(StyleEdit::SetNext(id));
            })
        });
        let renamable = BuiltInStyle::of(&style).is_none();
        let name = renamable.then(|| name_field(signals, style.clone()));
        Some(view! {
            {name}
            <ambre_chrome::Field label=ambre_commands::tr!("Based on")>{parent}</ambre_chrome::Field>
            {next.map(|next| view! {
                <ambre_chrome::Field label=ambre_commands::tr!("Next style")>{next}</ambre_chrome::Field>
            })}
        })
    };
    let on_command = Callback::new(move |id| {
        let style = match signals.style_panel.get_untracked() {
            StylePanel::Edit(style) => style,
            _ => return,
        };
        if id == DELETE_STYLE {
            signals.pick_text_write(TextValue::DeleteStyle(style));
        }
        signals.style_panel.set(StylePanel::Closed);
    });
    // Delete reads Reset to built-in on an edited built-in, and a built-in
    // no one edited offers neither (`PROSE-STYLE-018`).
    let buttons = move || {
        let StylePanel::Edit(style) = signals.style_panel.get() else {
            return Vec::new();
        };
        let built_in = BuiltInStyle::of(&style).is_some();
        let stored = shown(signals, &style).and_then(|s| s.stored);
        [EDIT_STYLE, DELETE_STYLE]
            .into_iter()
            .filter(|id| *id != DELETE_STYLE || stored.is_some())
            .filter_map(|id| {
                let command = ambre_commands::find(crate::ui::commands::COMMANDS, id)?;
                let label = if id == EDIT_STYLE {
                    Some(ambre_commands::words!(ctxt = "panel_style_edit", "Done"))
                } else {
                    built_in.then_some(ambre_commands::words!("Reset to built-in"))
                };
                Some(view! {
                    <ActionButton command=command icon_of=super::icon_of on_command=on_command face=ActionFace::Text label=label />
                })
            })
            .collect::<Vec<_>>()
    };
    view! {
        {body}
        <ActionFlow>{buttons}</ActionFlow>
    }
    .into_any()
}

/// The name of `style` in a field: Enter renames it, as F2 does in the
/// Styles section (`PROSE-STYLE-061`).
fn name_field(signals: ProseSignals, style: StyleId) -> impl IntoView {
    let label = panel::property(STYLE_NAME)
        .title
        .pick(&ambre_chrome::language())
        .into_string();
    let current = name_of(signals, &style);
    view! {
        <ambre_chrome::Field label=ambre_commands::tr!("Name")>
            <span data-reach=Reach::Property(STYLE_NAME).marker()>
                <input
                    type="text"
                    class="ambre-prose-style-name"
                    aria-label=label
                    prop:value=current
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        if ambre_chrome::typed_key(&ev) == "Enter" {
                            ev.prevent_default();
                            signals.pick_text_write(TextValue::RenameStyle {
                                style: style.clone(),
                                name: ambre_core::Opaque::new(event_target_value(&ev)),
                            });
                        }
                    }
                />
            </span>
        </ambre_chrome::Field>
    }
}
