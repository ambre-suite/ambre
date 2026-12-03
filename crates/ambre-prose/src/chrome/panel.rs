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
    Choice, ColourField, CommandButton, Field, FontField, FontSizeSelect, Labelled, LengthField,
    PanelContent, PanelSection, Pressed, Row, Segmented, SelectField,
};
use ambre_core::{Mm, PrintLength, Pt, Rgba};
use leptos::prelude::*;

use super::ProseSignals;
use crate::doc::{Orientation, PageFormat};
use crate::events::{Align, ParagraphStyle, TriState};
use crate::message::{DefaultFont, IndentStep, ParagraphKind, SelectionValues};
use crate::view::annotate::review_intent;
use crate::view::panel::{self, CaretSuggestion, PanelKind, Paper, TextValue};
use crate::view::toolbar::state_of;

/// The value of every list and segmented control of the panel. One value
/// type gives one instance of each generic control, which keeps Main
/// small (`ambre-spec-budgets.md` section 5).
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Paper(Paper),
    Orientation(Orientation),
    Align(Align),
    Spacing(Option<crate::events::LineHeight>),
    Kind(Option<ParagraphKind>),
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
        if signals.toolbar.with(|bar| bar.anchor.is_some()) {
            PanelKind::Text
        } else {
            PanelKind::Page
        }
    });
    let page = move || signals.page.get().unwrap_or_default();
    let write = move |format: PageFormat| signals.page_write.set(Some(format));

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
        // The orientation shows two labelled chips, as the mockup draws
        // them (`PROSE-UI-291`).
        view! {
            <Field label=ambre_commands::tr!("Format", "Format")>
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
            <Field label=ambre_commands::tr!("Orientation", "Orientation")>
                <div class="ambre-prose-chips">
                    <Segmented
                        property=prop(panel::ORIENTATION)
                        choices=vec![
                            Choice { value: Pick::Orientation(Orientation::Portrait), label: ambre_commands::tr!("Portrait", "Portrait"), icon: None },
                            Choice { value: Pick::Orientation(Orientation::Landscape), label: ambre_commands::tr!("Landscape", "Paysage"), icon: None },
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
        }
        .into_any()
    };

    // The four margins in centimetres, side by side, and the note the
    // mockup writes under them (`PROSE-UI-291`).
    let margins_section = move || {
        let margin = move |id,
                           label: &'static str,
                           get: fn(&PageFormat) -> PrintLength<Mm>,
                           set: fn(&mut PageFormat, PrintLength<Mm>)| {
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || Reading::Uniform(Centimetres(get(&page()))))
                        on_write=Callback::new(move |cm: Centimetres| {
                            let mut format = page();
                            set(&mut format, cm.0);
                            write(format);
                        })
                    />
                </span>
            }
        };
        view! {
            <div class="ambre-prose-minis ambre-prose-minis-4">
                {margin(panel::MARGIN_TOP, ambre_commands::tr!("Top", "Haut"), |f| f.margin_top, |f, m| f.margin_top = m)}
                {margin(panel::MARGIN_BOTTOM, ambre_commands::tr!("Bottom", "Bas"), |f| f.margin_bottom, |f, m| f.margin_bottom = m)}
                {margin(panel::MARGIN_LEFT, ambre_commands::tr!("Left", "Gauche"), |f| f.margin_left, |f, m| f.margin_left = m)}
                {margin(panel::MARGIN_RIGHT, ambre_commands::tr!("Right", "Droite"), |f| f.margin_right, |f, m| f.margin_right = m)}
            </div>
            <p class="ambre-prose-hint">
                {ambre_commands::tr!(
                    "In centimetres. The margins are written to the document: every collaborator sees them change.",
                    "En centim\u{e8}tres. Les marges sont \u{e9}crites dans le document : chaque collaborateur les voit changer."
                )}
            </p>
        }
        .into_any()
    };

    // What the Logic thread read for this selection; the defaults before
    // its answer arrives (`PROSE-UI-258`).
    let values = Memo::new(move |_| {
        signals.toolbar.with(|bar| {
            bar.active
                .as_ref()
                .map(|m| m.values.clone())
                .unwrap_or_default()
        })
    });
    let text_write = move |value: TextValue| signals.pick_text_write(value);
    let paragraph = move |style: ParagraphStyle| text_write(TextValue::Paragraph(style));
    let write_kind = move |pick: Pick| {
        if let Pick::Kind(Some(kind)) = pick {
            text_write(TextValue::Kind(kind));
        }
    };
    let command_buttons = move |ids: &'static [ambre_core::StaticKey<ambre_core::Commands>],
                                labelled: Labelled| {
        ids.iter()
                .filter_map(|&id| {
                    let command = ambre_commands::find(crate::commands::COMMANDS, id)?;
                    let mark = crate::commands::mark_key(id);
                    let pressed = mark.map(|key| {
                        Signal::derive(move || {
                            match signals
                                .toolbar
                                .with(|bar| bar.active.as_ref().map(|m| state_of(m, key)))
                            {
                                Some(TriState::On) => Pressed::On,
                                Some(TriState::Mixed) => Pressed::Mixed,
                                _ => Pressed::Off,
                            }
                        })
                    });
                    // The link and the comment open their field in the bar;
                    // every other id reaches the view.
                    let on_command = Callback::new(move |id| {
                        if signals.open_prompt(id).is_none() {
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
        let (marks, _) = all.split_at(5);
        // A selection that names no font or size of its own reads the
        // document's, as the mockup names the face it sees (`PROSE-UI-380`).
        let defaults = move || signals.fonts.get().unwrap_or_default();
        let size = Signal::derive(move || {
            values
                .with(|v| v.font_size.uniform())
                .map(|own| own.unwrap_or_else(|| defaults().size))
        });
        view! {
            <Field label=ambre_commands::tr!("Font", "Police")>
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
            <Field label=ambre_commands::tr!("Size", "Taille")>
                <div class="ambre-prose-pair">
                    <span data-reach=Reach::Property(panel::SIZE).marker()>
                        <FontSizeSelect
                            current=size
                            on_pick=Callback::new(move |s| text_write(TextValue::Size(s)))
                            auto_label=ambre_commands::tr!("Default", "Par d\u{e9}faut")
                        />
                    </span>
                    {script_list(signals)}
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Style", "Style")>
                {command_buttons(marks, Labelled::Icon)}
            </Field>
            // The mockup omits the highlight and `PROSE-UI-295` keeps it.
            // It closes the colour row, so the sections below it keep the
            // place the mockup gives them (`PROSE-UI-381`).
            <Field label=ambre_commands::tr!("Colour", "Couleur")>
                <div class="ambre-prose-chips">
                    {colour_swatches(
                        Signal::derive(move || values.with(|v| v.color.uniform().flatten())),
                        Callback::new(move |c| text_write(TextValue::Colour(c))),
                    )}
                    <ColourField
                        property=prop(panel::HIGHLIGHT)
                        icon=icondata::MdiFormatColorHighlight
                        value=Signal::derive(move || values.with(|v| v.highlight))
                        default=Signal::stored(Rgba::from_bits(0xffff_00ff))
                        reset_label=ambre_commands::tr!("No highlight", "Aucun surlignage")
                        on_write=Callback::new(move |c| text_write(TextValue::Highlight(c)))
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
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || match values.with(get) {
                            Reading::Uniform(pt) => Reading::Uniform(Centimetres(pt.in_unit::<Mm>())),
                            Reading::Mixed => Reading::Mixed,
                        })
                        on_write=Callback::new(move |cm: Centimetres| paragraph(field(cm.0.in_unit::<Pt>())))
                    />
                </span>
            }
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
        // The alignment shows labelled chips; left and right keep their
        // glyph, so the four fit one line (`PROSE-UI-293`).
        view! {
            <Field label=ambre_commands::tr!("Alignment", "Alignement")>
                <div class="ambre-prose-chips">
                    <Segmented
                        property=prop(panel::ALIGN)
                        choices=vec![
                            Choice { value: Pick::Align(Align::Left), label: ambre_commands::tr!("Left", "Gauche"), icon: Some(icondata::MdiFormatAlignLeft) },
                            Choice { value: Pick::Align(Align::Center), label: ambre_commands::tr!("Centre", "Centr\u{e9}"), icon: None },
                            Choice { value: Pick::Align(Align::Right), label: ambre_commands::tr!("Right", "Droite"), icon: Some(icondata::MdiFormatAlignRight) },
                            Choice { value: Pick::Align(Align::Justify), label: ambre_commands::tr!("Justified", "Justifi\u{e9}"), icon: None },
                        ]
                        value=Signal::derive(move || picked(values.with(|v| v.align), Pick::Align))
                        on_write=Callback::new(move |a| {
                            if let Pick::Align(a) = a {
                                paragraph(ParagraphStyle { align: Some(a), ..ParagraphStyle::default() });
                            }
                        })
                    />
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Line spacing", "Interligne")>
                <SelectField
                    property=prop(panel::LINE_SPACING)
                    choices=spacings
                    value=Signal::derive(move || {
                        // A paragraph that names no spacing reads the
                        // document's (`PROSE-UI-380`).
                        let own = values.with(|v| v.line_height);
                        let document = signals.fonts.get().unwrap_or_default().line_height;
                        match own {
                            Reading::Uniform(h) => Reading::Uniform(Pick::Spacing(
                                h.or(Some(crate::events::LineHeight::Multiple(document))),
                            )),
                            Reading::Mixed => Reading::Mixed,
                        }
                    })
                    on_write=Callback::new(move |h: Pick| {
                        let Pick::Spacing(h) = h else { return };
                        // The default is the document's: the paragraph's own
                        // spacing goes back to single, the seeded default.
                        let height = h.unwrap_or(crate::events::LineHeight::Multiple(
                            crate::events::LineSpacingMultiple::ONE_AND_HALF,
                        ));
                        paragraph(ParagraphStyle { line_height: Some(height), ..ParagraphStyle::default() });
                    })
                />
            </Field>
            <Field label=ambre_commands::tr!("Indents", "Retraits")>
                <div class="ambre-prose-minis ambre-prose-minis-2">
                    {indent(panel::INDENT_LEFT, ambre_commands::tr!("Left", "Gauche"), |v| v.indent_left, |pt| ParagraphStyle { indent_left: Some(pt), ..ParagraphStyle::default() })}
                    {indent(panel::INDENT_FIRST, ambre_commands::tr!("First line", "Premi\u{e8}re ligne"), |v| v.indent_first, |pt| ParagraphStyle { indent_first: Some(pt), ..ParagraphStyle::default() })}
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Steps", "Paliers")>
                {step(panel::INDENT_OUT, icondata::MdiFormatIndentDecrease, IndentStep::Out)}
                {step(panel::INDENT_IN, icondata::MdiFormatIndentIncrease, IndentStep::In)}
            </Field>
        }
        .into_any()
    };

    let kind_section = move || {
        let kinds = panel::KINDS
            .into_iter()
            .map(|(kind, label)| Choice {
                value: Pick::Kind(Some(kind)),
                label: ambre_commands::shown(&label),
                // Each style reads as a labelled chip, as the mockup draws
                // it (`PROSE-UI-294`).
                icon: {
                    let _ = kind;
                    None
                },
            })
            .collect::<Vec<_>>();
        view! {
            <div class="ambre-prose-chips">
            <Segmented
                property=prop(panel::KIND)
                choices=kinds
                value=Signal::derive(move || match values.with(|v| v.kind) {
                    Reading::Uniform(kind) => Reading::Uniform(Pick::Kind(panel::kind_chip(kind))),
                    Reading::Mixed => Reading::Mixed,
                })
                on_write=Callback::new(write_kind)
            />
            </div>
        }
        .into_any()
    };

    let actions_section = move || {
        let ids: &'static [ambre_core::StaticKey<ambre_core::Commands>] = &panel::ACTION_COMMANDS;
        view! { <Row>{command_buttons(ids, Labelled::Text)}</Row> }.into_any()
    };

    let defaults_section = move || {
        let fonts = move || signals.fonts.get().unwrap_or_default();
        view! {
            <Field label=ambre_commands::tr!("Body", "Corps")>
                <FontField
                    property=prop(panel::BODY_FONT)
                    value=Signal::derive(move || Reading::Uniform(Some(fonts().body)))
                    on_write=Callback::new(move |f: Option<ambre_core::FontFamily>| {
                        if let Some(f) = f {
                            text_write(TextValue::DefaultFont(DefaultFont::Body(f)));
                        }
                    })
                />
            </Field>
            // The entry that names no family deletes the key, so the
            // headings follow the body font (`PROSE-UI-266`).
            <Field label=ambre_commands::tr!("Headings", "Titres")>
                <FontField
                    property=prop(panel::HEADING_FONT)
                    value=Signal::derive(move || Reading::Uniform(fonts().heading))
                    on_write=Callback::new(move |f: Option<ambre_core::FontFamily>| {
                        text_write(TextValue::DefaultFont(DefaultFont::Heading(f)));
                    })
                    default_label=ambre_commands::tr!("Body font", "Police du corps")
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
                let command = ambre_commands::find(crate::commands::COMMANDS, id)?;
                Some(view! { <CommandButton command=command icon={ Option::<icondata::Icon>::None } on_command=on_command /> })
            })
            .collect_view();
        view! { <Field label=ambre_commands::tr!("Review", "R\u{e9}vision")>{buttons}</Field> }
            .into_any()
    };

    // Suggestion mode, whatever is selected (`PROSE-UI-276`). The control
    // reads the mode the Logic thread reported, so its pressed state is the
    // mode itself (`PROSE-UI-275`).
    let review_section = move || {
        let on_command = Callback::new(move |id| {
            if let Some(intent) = review_intent(id, signals.at_caret.get_untracked()) {
                signals.intent.set(Some(intent));
            }
        });
        let pressed = Signal::derive(move || {
            if signals.mode.get() == crate::events::EditMode::Suggesting {
                Pressed::On
            } else {
                Pressed::Off
            }
        });
        let buttons = panel::REVIEW_COMMANDS
            .iter()
            .filter_map(|&id| {
                let command = ambre_commands::find(crate::commands::COMMANDS, id)?;
                Some(view! {
                    <CommandButton
                        command=command
                        icon=super::icon_of(command)
                        on_command=on_command
                        pressed=Some(pressed)
                        labelled=ambre_chrome::Labelled::Text
                    />
                })
            })
            .collect_view();
        view! { <Field label=ambre_commands::tr!("Mode", "Mode")>{buttons}</Field> }.into_any()
    };

    let at_caret = Memo::new(move |_| {
        if signals.at_caret.with(Option::is_some) {
            CaretSuggestion::Held
        } else {
            CaretSuggestion::Outside
        }
    });
    let sections = Signal::derive(move || {
        panel::sections(kind.get(), at_caret.get())
            .into_iter()
            .filter_map(|key| {
                Some(match key {
                    k if k == panel::PAGE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Page", "Page"),
                        icondata::MdiFileDocumentOutline,
                        page_section,
                    ),
                    k if k == panel::PAGE_MARGINS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Margins", "Marges"),
                        icondata::MdiFileDocumentOutline,
                        margins_section,
                    ),
                    k if k == panel::TEXT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Text", "Texte"),
                        icondata::MdiFormatText,
                        text_section,
                    ),
                    k if k == panel::PARAGRAPH => PanelSection::new(
                        k,
                        ambre_commands::tr!("Paragraph", "Paragraphe"),
                        icondata::MdiFormatAlignLeft,
                        paragraph_section,
                    ),
                    k if k == panel::PARAGRAPH_STYLE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Paragraph style", "Style de paragraphe"),
                        icondata::MdiFormatHeaderPound,
                        kind_section,
                    ),
                    k if k == panel::ACTIONS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Actions", "Actions"),
                        icondata::MdiLink,
                        actions_section,
                    ),
                    k if k == panel::DEFAULT_STYLES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Default styles", "Styles par d\u{e9}faut"),
                        icondata::MdiFormatFont,
                        defaults_section,
                    ),
                    k if k == panel::SUGGESTION => PanelSection::new(
                        k,
                        ambre_commands::tr!("Suggestion", "Suggestion"),
                        icondata::MdiFileDocumentEditOutline,
                        suggestion_section,
                    ),
                    k if k == panel::REVIEW => PanelSection::new(
                        k,
                        ambre_commands::tr!("Review", "R\u{e9}vision"),
                        icondata::MdiFileDocumentEditOutline,
                        review_section,
                    ),
                    _ => return None,
                })
            })
            .collect::<Vec<_>>()
    });
    PanelContent {
        title: Signal::derive(move || kind.get().title().to_owned()),
        subtitle: Signal::derive(move || kind.get().subtitle(signals.selection_words.get())),
        sections,
    }
}

/// A length of the panel in centimetres: a margin or an indent, stored in
/// millimetres (`PROSE-UI-291`).
#[derive(Clone, Copy, PartialEq)]
struct Centimetres(PrintLength<Mm>);

impl ambre_chrome::FieldLength for Centimetres {
    const UNIT: &'static ambre_chrome::LengthUnit = &ambre_chrome::LengthUnit {
        suffix: "cm",
        step: 0.1,
        floor: Some(0.0),
        scale: 0.1,
    };

    fn to_field(self) -> f64 {
        f64::from(self.0.get())
    }

    fn of_field(value: f64) -> Self {
        Self(PrintLength::<Mm>::narrowed(value))
    }
}

/// The four colours of the colour row, as the mockup draws them: the ink of
/// the page first, which writes no colour, then three
/// (`PROSE-UI-292`).
const SWATCHES: [(Option<Rgba>, &str, ambre_commands::TitleWords); 4] = [
    (
        None,
        "#29241e",
        ambre_commands::words!("Automatic", "Automatique"),
    ),
    (
        Some(Rgba::from_bits(0xb453_0bff)),
        "#b4530b",
        ambre_commands::words!("Amber", "Ambre"),
    ),
    (
        Some(Rgba::from_bits(0x2f6f_d6ff)),
        "#2f6fd6",
        ambre_commands::words!("Blue", "Bleu"),
    ),
    (
        Some(Rgba::from_bits(0x2f8f_5bff)),
        "#2f8f5b",
        ambre_commands::words!("Green", "Vert"),
    ),
];

/// The colour row: one swatch per colour, the chosen one pressed.
fn colour_swatches(current: Signal<Option<Rgba>>, on_pick: Callback<Option<Rgba>>) -> AnyView {
    let swatches = SWATCHES
        .into_iter()
        .map(|(colour, css, name)| {
            let label = ambre_commands::shown(&name);
            let pressed = move || Pressed::from_bool(current.get() == colour).aria();
            view! {
                <button
                    class="ambre-swatch"
                    aria-label=label
                    title=label
                    aria-pressed=pressed
                    style:background-color=css
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| on_pick.run(colour)
                ></button>
            }
        })
        .collect_view();
    view! {
        <div class="ambre-prose-chips" data-reach=Reach::Property(panel::COLOUR).marker()>
            {swatches}
        </div>
    }
    .into_any()
}

/// The place of the text on its line: the baseline, raised or lowered
/// (`PROSE-UI-292`). Each of the two last choices runs its command, so the
/// list reaches superscript and subscript (`PROSE-UI-191`).
fn script_list(signals: ProseSignals) -> AnyView {
    use crate::commands::{SUBSCRIPT, SUPERSCRIPT};
    use crate::mark::MarkRoot;
    let state = move |key| {
        signals
            .toolbar
            .with(|bar| bar.active.as_ref().map(|m| state_of(m, key)))
    };
    let choices = vec![
        ambre_chrome::ChoiceView::text(ambre_commands::tr!("Normal", "Normal")),
        ambre_chrome::ChoiceView {
            reach: Some(Reach::Command(SUPERSCRIPT)),
            ..ambre_chrome::ChoiceView::text(ambre_commands::tr!("Superscript", "Exposant"))
        },
        ambre_chrome::ChoiceView {
            reach: Some(Reach::Command(SUBSCRIPT)),
            ..ambre_chrome::ChoiceView::text(ambre_commands::tr!("Subscript", "Indice"))
        },
    ];
    let selected = Signal::derive(move || {
        let raised = state(MarkRoot::Superscript);
        let lowered = state(MarkRoot::Subscript);
        match (raised, lowered) {
            (Some(TriState::On), _) => Some(1),
            (_, Some(TriState::On)) => Some(2),
            (Some(TriState::Mixed), _) | (_, Some(TriState::Mixed)) => None,
            _ => Some(0),
        }
        .map(ambre_core::index::Pos::<ambre_chrome::ChoiceRow>::from_usize)
    });
    // A command toggles its mark, so a pick runs the command that reaches
    // the chosen place and no other.
    let pick = Callback::new(move |p: ambre_core::index::Pos<ambre_chrome::ChoiceRow>| {
        let on = |key| state(key) == Some(TriState::On);
        let run = match p.to_usize() {
            1 if !on(MarkRoot::Superscript) => Some(SUPERSCRIPT),
            2 if !on(MarkRoot::Subscript) => Some(SUBSCRIPT),
            0 if on(MarkRoot::Superscript) => Some(SUPERSCRIPT),
            0 if on(MarkRoot::Subscript) => Some(SUBSCRIPT),
            _ => None,
        };
        if let Some(id) = run {
            signals.format.set(Some(id));
        }
    });
    view! {
        <ambre_chrome::Select
            label=label_of(panel::SCRIPT)
            choices=choices
            selected=selected
            on_pick=pick
            reach=Reach::Property(panel::SCRIPT)
        />
    }
    .into_any()
}
