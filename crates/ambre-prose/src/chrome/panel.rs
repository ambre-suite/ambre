// ambre-prose/src/chrome/panel.rs
// ============================================================================
// The page's sections of the context panel (`ambre-spec-shell.md` section 2),
// wasm-only. The shell owns the frame; this module writes the content of each
// section from the kit, and nothing else (`view::panel` holds the rules).
//
// Every control hands its command id or its page format back to the view
// through a signal, as the format bar does. The panel holds no document state,
// and no path of its own into the document (`PROSE-UI-098`).
// ============================================================================

use ambre_chrome::commands::{Reach, Reading};
use ambre_chrome::{
    ActionButton, ActionFace, ActionFlow, ColourField, CommandButton, Field, FontField,
    FontSizeSelect, JoinedGroup, Labelled, PanelContent, PanelSection, Pressed,
};
use ambre_core::Flag as _;
use ambre_core::{PrintLength, Pt, Rgba};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel_lengths::{points_length, ruler_length};
use super::panel_style_edit::{Inheritable, set_line};
use crate::logic::document::Orientation;
use crate::message::{Align, ParagraphStyle, TriState};
use crate::message::{DefaultFont, SelectionValues};
use crate::ui::annotate::review_intent;
use crate::ui::panel::{
    self, CaretSuggestion, LostNotes, PageSetup, PanelKind, Paper, TextSelected, TextValue,
};
use crate::ui::panel_properties::{SPACE_AFTER, SPACE_BEFORE};
use crate::ui::toolbar::state_of;

/// The value of every list and segmented control of the panel. One value
/// type gives one instance of each generic control, which keeps Main
/// small (`ambre-spec-budgets.md` section 5).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pick {
    Paper(Paper),
    Orientation(Orientation),
    /// What the controls of the page change.
    Reach(crate::ui::section::PageReach),
    Numbers(crate::message::PageNumbering),
    /// A section starts its page numbers at a number of its own.
    StartAt,
    /// How many levels a table of contents lists.
    Depth(crate::message::HeadingLevel),
    Align(Align),
    StopAlign(crate::message::TabAlignment),
    StopLeader(crate::message::TabLeader),
    Place(crate::message::TablePlace),
    DropCap(crate::message::DropCapPlace),
    /// The lines a drop cap spans, from 2 to 5.
    CapLines(u8),
    /// The font of the letter, an index into `panel::DROP_CAP_FONTS`.
    CapFont(usize),
}

/// How a length field of a paragraph reads its value, and what it writes.
type ReadLength = fn(&SelectionValues) -> Reading<PrintLength<Pt>>;
type LengthStyle = fn(PrintLength<Pt>) -> ParagraphStyle;

/// A reading of one property, as the value the panel's controls take.
pub(super) fn picked<T>(reading: Reading<T>, wrap: fn(T) -> Pick) -> Reading<Pick> {
    match reading {
        Reading::Uniform(value) => Reading::Uniform(wrap(value)),
        Reading::Mixed => Reading::Mixed,
    }
}

/// The property of `id`. Every id this module names is in the table.
pub(super) fn prop(
    id: ambre_core::StaticKey<ambre_core::Properties>,
) -> &'static ambre_chrome::commands::Property {
    panel::property(id)
}

/// The label of the property of `id`, as a control names it.
pub(super) fn label_of(id: ambre_core::StaticKey<ambre_core::Properties>) -> String {
    prop(id).title.pick(&ambre_chrome::language()).into_string()
}

/// The title and the sections of the page's context panel.
pub fn prose_panel(signals: ProseSignals) -> PanelContent {
    let band = Memo::new(move |_| signals.band.get().map(|band| (band.side, band.target)));
    let note = Memo::new(move |_| signals.notes.with(|notes| notes.focus.map(|f| f.ordinal)));
    let lost = Memo::new(move |_| {
        LostNotes::from_bool(signals.notes.with(|notes| !notes.lost.is_empty()))
    });
    let kind = Memo::new(move |_| {
        let selected: TextSelected = signals.toolbar.with(|bar| bar.held);
        PanelKind::of(
            selected,
            signals.caret.get(),
            signals.page_setup.get(),
            signals.table_focus.get(),
        )
        .in_band(signals.page_setup.get(), band.get())
        .in_note(signals.page_setup.get(), note.get())
        .in_contents(signals.toolbar.with(|bar| bar.contents))
        .in_code(
            signals
                .code_names
                .with(|names| names.focus.clone())
                .as_ref(),
        )
        .on_picture(
            signals.page_setup.get(),
            signals.toolbar.with(|bar| bar.picture),
        )
    });
    // Page setup... moves the keyboard focus to the first control of the
    // page section, once the panel draws it (`PROSE-UI-324`).
    Effect::new(move |_| {
        if signals.page_setup.get() == PageSetup::Shown {
            request_animation_frame(super::panel_focus::focus_page_first);
        }
    });
    let page = move || signals.page.get().unwrap_or_default();

    // What the Logic thread read for this selection. While its answer is on
    // its way, what it read last (`PROSE-UI-409`). Before any answer, the
    // defaults (`PROSE-UI-258`).
    // The edit view shows the values of its style in the same controls, and
    // their writes go into that style.
    let editing = super::panel_style_edit::editing(signals);
    let active = super::panel_style_edit::active_marks(signals, editing);
    let values = Memo::new(move |_| match editing.get() {
        Some(_) => active
            .with(|m| m.as_ref().map(|m| m.values.clone()))
            .unwrap_or_default(),
        None => signals
            .toolbar
            .with(|bar| bar.values.clone().unwrap_or_default()),
    });
    let from = move |field| super::panel_style_edit::inherited(signals, editing, field);
    let text_write = move |value: TextValue| match editing.get_untracked() {
        Some(style) => signals.pick_text_write(TextValue::InStyle(style, Box::new(value))),
        None => signals.pick_text_write(value),
    };
    let paragraph = move |style: ParagraphStyle| text_write(TextValue::Paragraph(style));
    let command_buttons = move |ids: &'static [ambre_core::StaticKey<ambre_core::Commands>],
                                labelled: Labelled| {
        ids.iter()
                .filter_map(|&id| {
                    let command = ambre_commands::find(crate::ui::commands::COMMANDS, id)?;
                    let mark = crate::ui::commands::mark_key(id);
                    let pressed = mark.map(|key| {
                        Signal::derive(move || {
                            match active.with(|m| m.as_ref().map(|m| state_of(m, key))) {
                                Some(TriState::On) => Pressed::On,
                                Some(TriState::Mixed) => Pressed::Mixed,
                                _ => Pressed::Off,
                            }
                        })
                    });
                    // The link and the comment open their field in the bar;
                    // every other id reaches the view.
                    let on_command = Callback::new(move |id| {
                        if let (Some(style), Some(key)) = (editing.get_untracked(), mark) {
                            let shown = active
                                .with_untracked(|m| m.as_ref().map(|m| state_of(m, key)))
                                .unwrap_or(TriState::Off);
                            let edit = crate::ui::style_list::mark_toggle_of(key, shown);
                            signals.pick_text_write(TextValue::EditStyle { style, edit });
                        } else if signals.open_prompt(id).is_none() {
                            signals.format.set(Some(id));
                        }
                    });
                    Some(match pressed {
                        Some(pressed) => view! {
                            <CommandButton command=command icon=super::icon_of(command) on_command=on_command pressed=Some(pressed) labelled=labelled />
                        }
                        .into_any(),
                        None => view! {
                            <CommandButton command=command icon=super::icon_of(command) on_command=on_command labelled=labelled />
                        }
                        .into_any(),
                    })
                })
                .collect_view()
    };

    // Over a selection, the Format source section clears what the text sets.
    let own_text = move |field, label| {
        move || {
            let shown = editing.with(Option::is_some);
            shown.then(|| set_line(signals, editing, field, label))
        }
    };
    let text_section = move || {
        // Each group of the text section carries a label (`CHROME-218`).
        // The style row holds the three marks of the mockup, then the two
        // marks no other control reaches (`PROSE-UI-292`).
        let all: &'static [ambre_core::StaticKey<ambre_core::Commands>] = &panel::TEXT_COMMANDS;
        let (marks, scripts) = all.split_at(5);
        // A selection that names no font or size of its own reads the
        // document's, as the mockup names the face it sees (`PROSE-UI-300`).
        let defaults = move || signals.fonts.get().unwrap_or_default();
        // The code names its own face, which is not the document's
        // (`PROSE-UI-679`).
        let face = move || match signals.code_names.with(|names| names.focus.is_some()) {
            true => crate::logic::document::style::MONOSPACE,
            false => defaults().body,
        };
        let size = Signal::derive(move || {
            values
                .with(|v| v.font_size.uniform())
                .map(|own| own.unwrap_or_else(|| defaults().size))
        });
        view! {
            <Field label=ambre_commands::tr!("Font") from=from(Inheritable::Font)>
                <FontField
                    property=prop(panel::FONT)
                    value=Signal::derive(move || {
                        match values.with(|v| v.font_family.clone()) {
                            Reading::Uniform(None) => Reading::Uniform(Some(face())),
                            reading => reading,
                        }
                    })
                    on_write=Callback::new(move |f| text_write(TextValue::Font(f)))
                />
                {own_text(Inheritable::Font, ambre_commands::words!("Font"))}
            </Field>
            <Field label=ambre_commands::tr!("Size") from=from(Inheritable::Size)>
                <div class="ambre-prose-pair">
                    // The size names its unit, as the mockup's `11 pt`
                    // (`PROSE-UI-348`).
                    <span data-reach=Reach::Property(panel::SIZE).marker()>
                        <FontSizeSelect
                            current=size
                            on_pick=Callback::new(move |s| text_write(TextValue::Size(s)))
                            auto_label=ambre_commands::tr!("Default")
                            unit="pt"
                        />
                    </span>
                    // Superscript and subscript end the size row, as two
                    // icons of one joined group (`PROSE-UI-315`).
                    <div class="ambre-prose-chips" data-reach=Reach::Property(panel::SCRIPT).marker()>
                        <JoinedGroup label=ambre_commands::tr!("Script")>
                            {command_buttons(scripts, Labelled::Icon)}
                        </JoinedGroup>
                    </div>
                </div>
                {own_text(Inheritable::Size, ambre_commands::words!("Size"))}
            </Field>
            <Field label=ambre_commands::tr!("Style") from=from(Inheritable::Marks)>
                {command_buttons(marks, Labelled::Icon)}
                {own_text(Inheritable::Marks, ambre_commands::words!("Style"))}
                {move || editing.with(Option::is_none).then(|| super::case_menu::case_menu(signals))}
            </Field>
            // The swatches of the text colour, then the highlight as an icon
            // (`PROSE-UI-301`, `PROSE-UI-316`).
            <Field label=ambre_commands::tr!("Colour") from=from(Inheritable::Colour)>
                <div class="ambre-prose-chips">
                    <ColourField
                        property=prop(panel::COLOUR)
                        icon=icondata::LuBaseline
                        value=Signal::derive(move || values.with(|v| v.color))
                        default=Signal::stored(Rgba::from_bits(0x0000_00ff))
                        reset_label=ambre_commands::tr!("Automatic")
                        on_write=Callback::new(move |c| text_write(TextValue::Colour(c)))
                        // The colour of text has no opacity to set.
                        alpha_edit=ambre_chrome::AlphaEdit::Absent
                        face=ambre_chrome::ColourFace::Strip
                        used=Signal::derive(move || values.with(|v| v.used_inks.clone()))
                    />
                    <ColourField
                        property=prop(panel::HIGHLIGHT)
                        icon=icondata::LuHighlighter
                        value=Signal::derive(move || values.with(|v| v.highlight))
                        default=Signal::stored(Rgba::from_bits(0xffff_00ff))
                        reset_label=ambre_commands::tr!("No highlight")
                        on_write=Callback::new(move |c| text_write(TextValue::Highlight(c)))
                        face=ambre_chrome::ColourFace::Strip
                        used=Signal::derive(move || values.with(|v| v.used_highlights.clone()))
                        swatches=ambre_chrome::SwatchSet::Highlight
                    />
                </div>
                {own_text(Inheritable::Colour, ambre_commands::words!("Colour"))}
            </Field>
        }
        .into_any()
    };

    // The fold keeps its state from one paragraph to the next.
    let more_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let paragraph_section = move || {
        // The indents read in the unit of the ruler, whatever holds the focus,
        // and the space in points, as the size of a font does.
        let mini = |label: &'static str, field: AnyView| {
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    {field}
                </span>
            }
        };
        let indent = move |id, label, get: ReadLength, field: LengthStyle| {
            let value = Signal::derive(move || values.with(get));
            let write = Callback::new(move |pt| paragraph(field(pt)));
            mini(label, ruler_length(signals, id, value, write).into_any())
        };
        let space = move |id, label, get: ReadLength, field: LengthStyle| {
            let value = Signal::derive(move || values.with(get));
            let write = Callback::new(move |pt| paragraph(field(pt)));
            mini(label, points_length(id, value, write).into_any())
        };
        let write = Callback::new(text_write);
        let more = super::panel_more::more_fold(signals, editing, values, more_open, write);
        let spacing = super::panel_more::spacing_field(signals, editing, values, write);
        let alignment = {
            super::panel_align::alignment_field(signals, editing, values, Callback::new(text_write))
        };
        let lists_row = super::panel_lists::lists_row(values, Callback::new(text_write));
        view! {
            {alignment}
            {lists_row}
            {spacing}
            // The space above and under each paragraph (`PROSE-UI-668`).
            <Field label=ambre_commands::tr!("Space") from=from(Inheritable::Space)>
                <div class="ambre-prose-minis ambre-prose-minis-2">
                    {space(SPACE_BEFORE, ambre_commands::tr!("Before"), |v| v.space_before, |pt| ParagraphStyle { space_before: Some(pt), ..ParagraphStyle::default() })}
                    {space(SPACE_AFTER, ambre_commands::tr!("After"), |v| v.space_after, |pt| ParagraphStyle { space_after: Some(pt), ..ParagraphStyle::default() })}
                </div>
                {set_line(signals, editing, Inheritable::Space, ambre_commands::words!("Space"))}
            </Field>
            <Field label=ambre_commands::tr!("Indents") from=from(Inheritable::Indents)>
                <div class="ambre-prose-minis ambre-prose-minis-2">
                    {indent(panel::INDENT_LEFT, ambre_commands::tr!("Left"), |v| v.indent_left, |pt| ParagraphStyle { indent_left: Some(pt), ..ParagraphStyle::default() })}
                    {indent(panel::INDENT_FIRST, ambre_commands::tr!("First line"), |v| v.indent_first, |pt| ParagraphStyle { indent_first: Some(pt), ..ParagraphStyle::default() })}
                </div>
                {set_line(signals, editing, Inheritable::Indents, ambre_commands::words!("Indents"))}
            </Field>
            {more}
        }
        .into_any()
    };

    let style_section = move || super::panel_styles::style_section(signals, values);
    let styles_section = move || super::panel_styles::styles_section(signals, values);
    super::panel_styles::answer_palette(signals, values);

    // The link, the comment and clearing the formatting, each a text action
    // that leads with its icon; the tooltip names the chord
    // (`PROSE-UI-314`, `CHROME-401`, `CHROME-409`).
    let actions_section = move || {
        let on_command = Callback::new(move |id| {
            if signals.open_prompt(id).is_none() {
                signals.format.set(Some(id));
            }
        });
        let buttons = panel::ACTION_COMMANDS
            .iter()
            .filter_map(|&id| {
                let command = ambre_commands::find(crate::ui::commands::COMMANDS, id)?;
                // The panel is the one surface of a phone that shows the mode
                // of the format copy (`PROSE-UI-535`).
                let pressed = (id == crate::ui::commands::COPY_FORMAT).then(|| {
                    Signal::derive(move || {
                        super::format_bar::copy_pressed(signals.toolbar.with(|bar| bar.copying))
                    })
                });
                Some(view! { <ActionButton command=command icon_of=super::icon_of on_command=on_command pressed=pressed /> })
            })
            .collect_view();
        view! { <ActionFlow>{buttons}</ActionFlow> }.into_any()
    };

    let defaults_section = move || {
        let fonts = move || signals.fonts.get().unwrap_or_default();
        // Each field names its face, then the size the body draws at or the
        // weight the headings draw at, as the mockup reads them.
        let body_size = Signal::derive(move || Some(ambre_chrome::size_label(fonts().size, None)));
        let heading_weight = Signal::derive(|| {
            let weight = ambre_core::Bounded::<ambre_core::FontWeight>::of(
                crate::logic::layout::pass::HEADING_WEIGHT,
            );
            Some(weight.get().to_string())
        });
        view! {
            <Field label=ambre_commands::tr!("Body")>
                <FontField
                    property=prop(panel::BODY_FONT)
                    value=Signal::derive(move || Reading::Uniform(Some(fonts().body)))
                    detail=body_size
                    on_write=Callback::new(move |f: Option<ambre_core::FontFamily>| {
                        if let Some(f) = f {
                            text_write(TextValue::DefaultFont(DefaultFont::Body(f)));
                        }
                    })
                />
            </Field>
            // The entry that names no family deletes the key, so the
            // headings follow the body font (`PROSE-UI-266`).
            <Field label=ambre_commands::tr!("Headings")>
                <FontField
                    property=prop(panel::HEADING_FONT)
                    value=Signal::derive(move || Reading::Uniform(fonts().heading))
                    on_write=Callback::new(move |f: Option<ambre_core::FontFamily>| {
                        text_write(TextValue::DefaultFont(DefaultFont::Heading(f)));
                    })
                    default_label=ambre_commands::tr!("Body font")
                    detail=heading_weight
                />
            </Field>
        }
        .into_any()
    };

    // Accept and reject of the suggestion at the caret, so a key or a tap
    // reaches them with no hover (`PROSE-UI-273`, `CHROME-183`).
    let suggestion_section = move || {
        let on_command = Callback::new(move |id| {
            if let Some(intent) = review_intent(id, signals.at_caret.get_untracked()) {
                signals.intent.set(Some(intent));
            }
        });
        let buttons = panel::SUGGESTION_COMMANDS
            .iter()
            .filter_map(|&id| {
                let command = ambre_commands::find(crate::ui::commands::COMMANDS, id)?;
                Some(view! {
                    <ActionButton command=command icon_of=super::icon_of on_command=on_command face=ActionFace::Text />
                })
            })
            .collect_view();
        // Accept and reject differ by a direction alone: two text actions
        // that lead with their icons (`PROSE-UI-318`, `CHROME-401`).
        view! { <ActionFlow>{buttons}</ActionFlow> }.into_any()
    };

    let at_caret = Memo::new(move |_| {
        if signals.at_caret.with(Option::is_some) {
            CaretSuggestion::Held
        } else {
            CaretSuggestion::Outside
        }
    });
    let general_section = move || super::panel_style_edit::general_section(signals);
    let sections = Signal::derive(move || {
        super::panel_style_edit::edit_sections(editing.get())
            .unwrap_or_else(|| panel::sections(kind.get(), at_caret.get(), lost.get()))
            .into_iter()
            .filter_map(|key| {
                Some(match key {
                    k if k == panel::PAGE || k == panel::PAGE_AT_CARET => PanelSection::new(
                        k,
                        ambre_commands::tr!("Page"),
                        icondata::LuFileText,
                        move || super::panel_page::page_section(signals),
                    ),
                    k if k == panel::BAND => {
                        let title = ambre_commands::tr!("Header and footer");
                        PanelSection::new(k, title, icondata::LuPanelTop, move || {
                            super::bands::band_section(signals)
                        })
                    }
                    k if k == panel::CODE_BLOCK => PanelSection::new(
                        k,
                        ambre_commands::tr!("Code"),
                        icondata::LuCode,
                        move || super::code_names::code_section(signals),
                    ),
                    k if k == panel::PICTURE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Picture"),
                        icondata::LuImage,
                        move || {
                            let write = Callback::new(text_write);
                            super::panel_picture::picture_section(signals, editing, values, write)
                        },
                    ),
                    k if k == panel::CONTENTS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Table of contents"),
                        icondata::LuTableOfContents,
                        move || super::panel_contents::contents_section(signals),
                    ),
                    k if k == panel::LOST_NOTES => {
                        let title = ambre_commands::tr!("Notes with no number");
                        PanelSection::new(k, title, icondata::LuAsterisk, move || {
                            super::notes::lost_section(signals)
                        })
                    }
                    k if k == panel::TEXT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Text"),
                        icondata::LuType,
                        text_section,
                    ),
                    k if k == panel::PARAGRAPH => PanelSection::new(
                        k,
                        ambre_commands::tr!("Paragraph"),
                        icondata::LuAlignLeft,
                        paragraph_section,
                    ),
                    k if k == panel::PARAGRAPH_STYLE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Style"),
                        icondata::LuHeading,
                        style_section,
                    ),
                    k if k == crate::ui::style_list::GENERAL => PanelSection::new(
                        k,
                        ambre_commands::tr!(ctxt = "panel", "General"),
                        icondata::LuSlidersHorizontal,
                        general_section,
                    ),
                    k if k == crate::ui::style_list::STYLES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Styles"),
                        icondata::LuPalette,
                        styles_section,
                    ),
                    k if k == panel::ACTIONS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Actions"),
                        icondata::LuLink,
                        actions_section,
                    ),
                    k if k == panel::DEFAULT_STYLES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Default styles"),
                        icondata::LuALargeSmall,
                        defaults_section,
                    ),
                    k if k == crate::ui::format_source::FORMAT_SOURCE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Format source"),
                        icondata::LuLayers,
                        move || super::panel_format_source::source_section(signals, values),
                    ),
                    k if k == panel::SUGGESTION => PanelSection::new(
                        k,
                        ambre_commands::tr!("Suggestion"),
                        icondata::LuFilePen,
                        suggestion_section,
                    ),
                    k => super::panel_table::section_of(k, signals)?,
                })
                .map(|section| {
                    if kind.get().folds_first(key) {
                        section.folded_first()
                    } else {
                        section
                    }
                })
            })
            .collect::<Vec<_>>()
    });
    // A reader gets the page as one line of text (`CHROME-698`).
    let read = Signal::derive(move || {
        vec![PanelSection::new(
            panel::PAGE,
            ambre_commands::tr!("Page"),
            icondata::LuFileText,
            move || {
                view! { <p class="ambre-read-only">{move || panel::page_words(&page(), signals.ruler.with(|r| r.measure))}</p> }.into_any()
            },
        )]
    });
    let written = PanelContent {
        title: Signal::derive(move || match editing.get() {
            Some(_) => ambre_commands::tr!("Edit style").to_owned(),
            None => kind.get().title().into_owned(),
        }),
        subtitle: Signal::derive(move || match editing.get() {
            Some(style) => super::panel_style_edit::name_of(signals, &style),
            None => {
                let kind = kind.get();
                // The page is the one of a section, which the head names
                // (`PROSE-UI-763`).
                let section = signals.section.get().filter(|_| kind.names_section());
                section.map_or_else(
                    || {
                        kind.subtitle(
                            signals.selection_count.get().map(|count| count.words),
                            signals.caret.get(),
                            signals.table_focus.get(),
                        )
                    },
                    |section| section.subtitle(),
                )
            }
        }),
        sections,
        aside: None,
    };
    let shown = super::selected_count::panel_of(signals, written, read);
    super::review::over(signals, shown)
}
