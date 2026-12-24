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
    ActionButton, ActionFace, ActionFlow, Choice, ColourField, CommandButton, Field, FontField,
    FontSizeSelect, JoinedGroup, Labelled, LengthField, PanelContent, PanelSection, Pressed,
    Segmented, SelectField,
};
use ambre_core::{Mm, PrintLength, Pt, Rgba};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel_lengths::{Centimetres, Inches};
use super::panel_markers::{MarkerMenu, marker_menu};
use super::panel_style_edit::Inheritable;
use crate::logic::document::{Orientation, PageFormat};
use crate::message::{Align, ParagraphStyle, TriState};
use crate::message::{DefaultFont, IndentStep, ParagraphKind, SelectionValues};
use crate::ui::annotate::review_intent;
use crate::ui::panel::{
    self, CaretSuggestion, PageSetup, PanelKind, Paper, TextSelected, TextValue,
};
use crate::ui::toolbar::state_of;

/// The value of every list and segmented control of the panel. One value
/// type gives one instance of each generic control, which keeps Main
/// small (`ambre-spec-budgets.md` section 5).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pick {
    Paper(Paper),
    Orientation(Orientation),
    Align(Align),
    Spacing(Option<crate::message::LineHeight>),
    Lone(crate::message::LoneLines),
    Place(crate::message::TablePlace),
    DropCap(crate::message::DropCapPlace),
    /// The lines a drop cap spans, from 2 to 5.
    CapLines(u8),
    /// The font of the letter, an index into `panel::DROP_CAP_FONTS`.
    CapFont(usize),
}

/// A reading of one property, as the value the panel's controls take.
fn picked<T>(reading: Reading<T>, wrap: fn(T) -> Pick) -> Reading<Pick> {
    match reading {
        Reading::Uniform(value) => Reading::Uniform(wrap(value)),
        Reading::Mixed => Reading::Mixed,
    }
}

/// The property of `id`. Every id this module names is in the table.
fn prop(
    id: ambre_core::StaticKey<ambre_core::Properties>,
) -> &'static ambre_chrome::commands::Property {
    panel::property(id)
}

/// The label of the property of `id`, as a control names it.
fn label_of(id: ambre_core::StaticKey<ambre_core::Properties>) -> String {
    prop(id).title.pick(&ambre_chrome::language()).into_string()
}

/// The title and the sections of the page's context panel.
pub fn prose_panel(signals: ProseSignals) -> PanelContent {
    let kind = Memo::new(move |_| {
        let selected: TextSelected = signals.toolbar.with(|bar| bar.held);
        PanelKind::of(
            selected,
            signals.caret.get(),
            signals.page_setup.get(),
            signals.table_focus.get(),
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
    let write = move |format: PageFormat| signals.page_write.set(Some(format));

    // The four margins in centimetres, side by side, and the note the
    // mockup writes under them (`PROSE-UI-291`).
    let margins = move || {
        let margin = move |id,
                           label: &'static str,
                           get: fn(&PageFormat) -> PrintLength<Mm>,
                           set: fn(&mut PageFormat, PrintLength<Mm>)| {
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || Reading::Uniform(Centimetres::new(get(&page()))))
                        on_write=Callback::new(move |cm: Centimetres| {
                            let mut format = page();
                            set(&mut format, cm.get());
                            write(format);
                        })
                    />
                </span>
            }
        };
        view! {
            <Field label=ambre_commands::tr!("Margins")><span></span></Field>
            <div class="ambre-prose-minis ambre-prose-minis-4">
                {margin(panel::MARGIN_TOP, ambre_commands::tr!("Top"), |f| f.margin_top, |f, m| f.margin_top = m)}
                {margin(panel::MARGIN_BOTTOM, ambre_commands::tr!("Bottom"), |f| f.margin_bottom, |f, m| f.margin_bottom = m)}
                {margin(panel::MARGIN_LEFT, ambre_commands::tr!("Left"), |f| f.margin_left, |f, m| f.margin_left = m)}
                {margin(panel::MARGIN_RIGHT, ambre_commands::tr!("Right"), |f| f.margin_right, |f, m| f.margin_right = m)}
            </div>
            <p class="ambre-prose-hint">
                {ambre_commands::tr!(
                    "In centimetres. The margins are written to the document: every collaborator sees them change."
                )}
            </p>
        }
        .into_any()
    };

    let page_section = move || {
        let paper = Signal::derive(move || Reading::Uniform(Pick::Paper(Paper::of(&page()))));
        let orientation = Signal::derive(move || {
            Reading::Uniform(Pick::Orientation(panel::orientation_of(&page())))
        });
        let papers = Paper::NAMED
            .into_iter()
            .chain([Paper::Other])
            .map(|p| Choice {
                value: Pick::Paper(p),
                label: p.format_label(),
                icon: None,
            })
            .collect::<Vec<_>>();
        // The paper is a list in text, and the orientation two icons
        // (`PROSE-UI-291`, `CHROME-398`, `CHROME-400`).
        view! {
            <Field label=ambre_commands::tr!("Format")>
                <SelectField
                    property=prop(panel::PAPER)
                    choices=papers
                    value=paper
                    on_write=Callback::new(move |p| {
                        if let Pick::Paper(p) = p
                            && let Some(format) = panel::with_paper(page(), p)
                        {
                            write(format);
                        }
                    })
                />
            </Field>
            <Field label=ambre_commands::tr!("Orientation")>
                <div class="ambre-prose-chips">
                    <Segmented
                        property=prop(panel::ORIENTATION)
                        choices=vec![
                            Choice { value: Pick::Orientation(Orientation::Portrait), label: ambre_commands::tr!("Portrait"), icon: Some(icondata::LuRectangleVertical) },
                            Choice { value: Pick::Orientation(Orientation::Landscape), label: ambre_commands::tr!("Landscape"), icon: Some(icondata::LuRectangleHorizontal) },
                        ]
                        value=orientation
                        on_write=Callback::new(move |o| {
                            if let Pick::Orientation(o) = o {
                                write(panel::with_orientation(page(), o));
                            }
                        })
                    />
                </div>
            </Field>
            {margins()}
        }
        .into_any()
    };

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
    // The selected picture, which the alignment controls act on. The edit
    // view of a style keeps them for the style.
    let picture = Memo::new(move |_| match editing.get() {
        Some(_) => None,
        None => signals.toolbar.with(|bar| bar.picture),
    });
    let on_picture = Memo::new(move |_| picture.with(Option::is_some));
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

    let text_section = move || {
        // Each group of the text section carries a label (`CHROME-218`).
        // The style row holds the three marks of the mockup, then the two
        // marks no other control reaches (`PROSE-UI-292`).
        let all: &'static [ambre_core::StaticKey<ambre_core::Commands>] = &panel::TEXT_COMMANDS;
        let (marks, scripts) = all.split_at(5);
        // A selection that names no font or size of its own reads the
        // document's, as the mockup names the face it sees (`PROSE-UI-300`).
        let defaults = move || signals.fonts.get().unwrap_or_default();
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
                            Reading::Uniform(None) => Reading::Uniform(Some(defaults().body)),
                            reading => reading,
                        }
                    })
                    on_write=Callback::new(move |f| text_write(TextValue::Font(f)))
                />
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
            </Field>
            <Field label=ambre_commands::tr!("Style") from=from(Inheritable::Marks)>
                {command_buttons(marks, Labelled::Icon)}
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
            </Field>
        }
        .into_any()
    };

    let paragraph_section = move || {
        let indent = move |id,
                           label: &'static str,
                           get: fn(&SelectionValues) -> Reading<PrintLength<Pt>>,
                           field: fn(PrintLength<Pt>) -> ParagraphStyle| {
            // The indents read in the unit of the ruler, the measure system
            // of the document locale, whatever holds the focus
            // (`PROSE-UI-293`, `PROSE-UI-391`).
            let length = move || {
                match signals.ruler.with(|r| r.measure) {
                ambre_client_core::MeasureSystem::Metric => view! {
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || match values.with(get) {
                            Reading::Uniform(pt) => Reading::Uniform(Centimetres::new(pt.in_unit::<Mm>())),
                            Reading::Mixed => Reading::Mixed,
                        })
                        on_write=Callback::new(move |cm: Centimetres| paragraph(field(cm.get().in_unit::<Pt>())))
                    />
                }
                .into_any(),
                ambre_client_core::MeasureSystem::UsCustomary => view! {
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || match values.with(get) {
                            Reading::Uniform(pt) => Reading::Uniform(Inches::new(pt)),
                            Reading::Mixed => Reading::Mixed,
                        })
                        on_write=Callback::new(move |inches: Inches| paragraph(field(inches.get())))
                    />
                }
                .into_any(),
            }
            };
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    {length}
                </span>
            }
        };
        let lone_choices = panel::LONE_CHOICES
            .into_iter()
            .map(|(value, label)| Choice {
                value: Pick::Lone(value),
                label: ambre_commands::shown(&label),
                icon: None,
            })
            .collect::<Vec<_>>();
        // The drop cap: its place, its lines and the font of its letter
        // (`PROSE-UI-449`). A paragraph with none reads the defaults.
        let (cap_places, cap_lines, cap_fonts) =
            super::panel_drop_cap::cap_choices(Pick::DropCap, Pick::CapLines, Pick::CapFont);
        let cap = move || values.with(|v| v.drop_cap.clone());
        let cap_reading = move |read: fn(Option<&crate::message::DropCap>) -> Pick| match cap() {
            Reading::Uniform(cap) => Reading::Uniform(read(cap.as_ref())),
            Reading::Mixed => Reading::Mixed,
        };
        let spacings = panel::LINE_SPACINGS
            .into_iter()
            .map(|(value, label)| Choice {
                value: Pick::Spacing(value),
                label: ambre_commands::shown(&label),
                icon: None,
            })
            .collect::<Vec<_>>();
        // One step in or out: a list item changes level, another block moves
        // its left indent (`PROSE-UI-267`).
        let step = move |id, icon: icondata::Icon, step: IndentStep| {
            view! {
                <ambre_chrome::IconButton
                    icon=icon
                    label=label_of(id)
                    reach=Some(Reach::Property(id))
                    on_press=Callback::new(move |()| text_write(TextValue::Indent(step)))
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
                        Reading::Uniform(Some(ParagraphKind::List(
                            crate::message::ListStyle::Bullet
                        ))),
                        crate::message::ListStyle::Bullet
                    ) | (
                        Reading::Uniform(Some(ParagraphKind::List(
                            crate::message::ListStyle::Ordered(_)
                        ))),
                        crate::message::ListStyle::Ordered(_)
                    ) | (
                        Reading::Uniform(Some(ParagraphKind::List(
                            crate::message::ListStyle::Todo(_)
                        ))),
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
                    // the list off, back to a body paragraph.
                    on_press=Callback::new(move |()| {
                        let kind = if pressed.get_untracked() == Pressed::On {
                            ParagraphKind::Body
                        } else {
                            ParagraphKind::List(style)
                        };
                        text_write(TextValue::Kind(kind));
                    })
                />
            }
        };
        // One joined group, the chosen side on the soft accent
        // (`CHROME-495`). With a picture selected it shows and writes the
        // alignment of the picture (`PROSE-UI-494`, `PROSE-UI-495`). Justify
        // names no place for a box, so it goes (`PROSE-UI-498`).
        let alignment = move || {
            let mut choices = vec![
                Choice {
                    value: Pick::Align(Align::Left),
                    label: ambre_commands::tr!("Align left"),
                    icon: Some(icondata::LuAlignLeft),
                },
                Choice {
                    value: Pick::Align(Align::Center),
                    label: ambre_commands::tr!("Centre"),
                    icon: Some(icondata::LuAlignCenter),
                },
                Choice {
                    value: Pick::Align(Align::Right),
                    label: ambre_commands::tr!("Align right"),
                    icon: Some(icondata::LuAlignRight),
                },
            ];
            if !on_picture.get() {
                choices.push(Choice {
                    value: Pick::Align(Align::Justify),
                    label: ambre_commands::tr!("Justify"),
                    icon: Some(icondata::LuAlignJustify),
                });
            }
            view! {
                <Field label=ambre_commands::tr!("Alignment") from=from(Inheritable::Align)>
                    <div class="ambre-prose-align">
                        <Segmented
                            property=prop(panel::ALIGN)
                            choices=choices
                            value=Signal::derive(move || match picture.get() {
                                Some(picture) => picture.align.map_or(Reading::Mixed, |align| {
                                    Reading::Uniform(Pick::Align(align.of_text()))
                                }),
                                None => picked(values.with(|v| v.align), Pick::Align),
                            })
                            on_write=Callback::new(move |a| {
                                let Pick::Align(align) = a else { return };
                                match picture.get_untracked() {
                                    Some(picture) => {
                                        text_write(TextValue::Picture(picture, align));
                                    }
                                    None => paragraph(ParagraphStyle {
                                        align: Some(align),
                                        ..ParagraphStyle::default()
                                    }),
                                }
                            })
                        />
                    </div>
                </Field>
            }
        };
        // The bulleted and the numbered list each carry the arrow of their
        // marker menu.
        let lists = panel::LISTS
            .into_iter()
            .map(|(style, label)| {
                let menu = match style {
                    crate::message::ListStyle::Bullet => {
                        Some(marker_menu(MarkerMenu::Bullets, values, text_write))
                    }
                    crate::message::ListStyle::Ordered(_) => {
                        Some(marker_menu(MarkerMenu::Numbers, values, text_write))
                    }
                    crate::message::ListStyle::Todo(_) => None,
                };
                view! { {list(style, label)}{menu} }
            })
            .collect_view();
        view! {
            {alignment}
            // The lists, then the indent steps, as two joined groups on one
            // line (`PROSE-UI-349`).
            <Field label=ambre_commands::tr!("Lists")>
                <div class="ambre-joined-row">
                    <JoinedGroup label=ambre_commands::tr!("Lists")>{lists}</JoinedGroup>
                    <JoinedGroup label=ambre_commands::tr!("Indent steps")>
                        {step(panel::INDENT_OUT, icondata::LuIndentDecrease, IndentStep::Out)}
                        {step(panel::INDENT_IN, icondata::LuIndentIncrease, IndentStep::In)}
                    </JoinedGroup>
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Line spacing") from=from(Inheritable::LineSpacing)>
                <SelectField
                    property=prop(panel::LINE_SPACING)
                    choices=spacings
                    value=Signal::derive(move || {
                        // A paragraph that names no spacing reads the
                        // document's (`PROSE-UI-300`).
                        // One that matches no choice reads as the default,
                        // never as a mixed selection.
                        let own = values.with(|v| v.line_height);
                        let document = Some(crate::message::LineHeight::Multiple(
                            signals.fonts.get().unwrap_or_default().line_height,
                        ))
                        .filter(|h| panel::LINE_SPACINGS.iter().any(|(c, _)| *c == Some(*h)));
                        match own {
                            Reading::Uniform(h) => Reading::Uniform(Pick::Spacing(h.or(document))),
                            Reading::Mixed => Reading::Mixed,
                        }
                    })
                    on_write=Callback::new(move |h: Pick| {
                        let Pick::Spacing(h) = h else { return };
                        // The default is the document's: the paragraph's own
                        // spacing goes back to single, the seeded default.
                        let height = h.unwrap_or(crate::message::LineHeight::Multiple(
                            crate::message::LineSpacingMultiple::ONE_AND_HALF,
                        ));
                        paragraph(ParagraphStyle { line_height: Some(height), ..ParagraphStyle::default() });
                    })
                />
            </Field>
            <Field label=ambre_commands::tr!("Indents") from=from(Inheritable::Indents)>
                <div class="ambre-prose-minis ambre-prose-minis-2">
                    {indent(panel::INDENT_LEFT, ambre_commands::tr!("Left"), |v| v.indent_left, |pt| ParagraphStyle { indent_left: Some(pt), ..ParagraphStyle::default() })}
                    {indent(panel::INDENT_FIRST, ambre_commands::tr!("First line"), |v| v.indent_first, |pt| ParagraphStyle { indent_first: Some(pt), ..ParagraphStyle::default() })}
                </div>
            </Field>
            // Whether a page break may leave one line of a paragraph alone,
            // as Word's widow and orphan control (`PROSE-UI-410`).
            <Field label=ambre_commands::tr!("Widows and orphans")>
                <SelectField
                    property=prop(panel::LONE_LINES)
                    choices=lone_choices
                    value=Signal::derive(move || picked(values.with(|v| v.lone_lines), Pick::Lone))
                    on_write=Callback::new(move |pick: Pick| {
                        let Pick::Lone(lone) = pick else { return };
                        paragraph(ParagraphStyle { lone_lines: Some(lone), ..ParagraphStyle::default() });
                    })
                />
            </Field>
            <Field label=ambre_commands::tr!("Drop cap")>
                <div class="ambre-prose-chips">
                    <Segmented
                        property=prop(panel::DROP_CAP)
                        choices=cap_places
                        value=Signal::derive(move || cap_reading(|cap| Pick::DropCap(crate::message::DropCapPlace::of(cap))))
                        on_write=Callback::new(move |pick: Pick| {
                            let Pick::DropCap(place) = pick else { return };
                            text_write(panel::drop_cap_write(Some(place), None, None));
                        })
                    />
                </div>
                <div class="ambre-prose-minis ambre-prose-minis-2">
                    <SelectField
                        property=prop(panel::DROP_CAP_LINES)
                        choices=cap_lines
                        value=Signal::derive(move || cap_reading(|cap| {
                            Pick::CapLines(cap.map_or(3, |cap| cap.lines.get()))
                        }))
                        on_write=Callback::new(move |pick: Pick| {
                            let Pick::CapLines(lines) = pick else { return };
                            let lines = ambre_core::Bounded::<crate::message::DropCapLines>::new(lines);
                            text_write(panel::drop_cap_write(None, lines, None));
                        })
                    />
                    <SelectField
                        property=prop(panel::DROP_CAP_FONT)
                        choices=cap_fonts
                        value=Signal::derive(move || cap_reading(|cap| {
                            let font = cap.and_then(|cap| cap.font.clone());
                            let index = panel::DROP_CAP_FONTS.iter().position(|(f, _)| *f == font);
                            Pick::CapFont(index.unwrap_or(0))
                        }))
                        on_write=Callback::new(move |pick: Pick| {
                            let Pick::CapFont(index) = pick else { return };
                            let Some((font, _)) = panel::DROP_CAP_FONTS.get(index) else { return };
                            text_write(panel::drop_cap_write(None, None, Some(font.clone())));
                        })
                    />
                </div>
            </Field>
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
                Some(view! { <ActionButton command=command icon_of=super::icon_of on_command=on_command /> })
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
            .unwrap_or_else(|| panel::sections(kind.get(), at_caret.get()))
            .into_iter()
            .filter_map(|key| {
                Some(match key {
                    k if k == panel::PAGE || k == panel::PAGE_AT_CARET => PanelSection::new(
                        k,
                        ambre_commands::tr!("Page"),
                        icondata::LuFileText,
                        page_section,
                    ),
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
    PanelContent {
        title: Signal::derive(move || match editing.get() {
            Some(_) => ambre_commands::tr!("Edit style").to_owned(),
            None => kind.get().title().to_owned(),
        }),
        subtitle: Signal::derive(move || match editing.get() {
            Some(style) => super::panel_style_edit::name_of(signals, &style),
            None => kind.get().subtitle(
                signals.selection_words.get(),
                signals.caret.get(),
                signals.table_focus.get(),
            ),
        }),
        sections,
    }
}
