// ambre-trame/src/chrome/panel.rs
// ============================================================================
// The sheet's sections of the context panel (`ambre-spec-shell.md` section
// 2), wasm-only. The shell owns the frame; this module writes the content of
// each section, and `ui::panel` holds what each one shows. The sections and
// the form of each control follow the shared chrome mockup (`CHROME-436`,
// `CHROME-398` to `CHROME-402`).
//
// Every control is a primitive of the chrome toolkit. A list of commands
// names each command on its choice (`CHROME-207`). The panel then reaches the
// ids the context menu and the palette reach. Bold, italic and
// merge go through the shared command path; the other style controls emit a
// `StylePatch` routed as `SetCellStyle` (`trame-cell-styles`).
// ============================================================================

use crate::message::{CellFormat, DecimalsStep, StylePatch};
use ambre_chrome::Show;
use ambre_chrome::commands::Reach;
use ambre_chrome::commands::Reading;
use ambre_chrome::{
    ActionButton, ActionFlow, Availability, ChoiceRow, ChoiceView, ColourField, ColourLayout,
    CommandButton, Field, FontSizeSelect, IconButton, JoinedGroup, PanelContent, PanelSection,
    Pressed, SegmentBar, Select,
};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Commands, FontSize, Rgb, StaticKey};
use leptos::prelude::*;

use super::color::{theme_bg_default, theme_fg_default};
use super::popovers::{
    BorderColour, BorderStyleList, BordersPopover, ColorPopover, FontPopover, H_ALIGNS,
    NUMBER_FORMATS, V_ALIGNS, WrapList,
};
use super::style::{Flip, StyleState};
use crate::ui::commands as registry;
use crate::ui::panel;
use crate::ui::panel::{ActiveSheet, PanelSelection};

use super::panel_axis::axis_group;

/// What the sheet's panel reads and where its controls write.
#[derive(Clone, Copy)]
pub struct TramePanelSignals {
    /// The style of the active cell.
    pub style: StyleState,
    /// The light or dark theme, for the colour pickers' defaults.
    pub theme: RwSignal<ambre_canvas::Theme>,
    /// The shared command sink.
    pub on_command: Callback<StaticKey<Commands>>,
    /// The style patch sink.
    pub on_style: Callback<StylePatch>,
    /// The link sink: the link of the active cell, or `None` to take it off
    /// (`TRAME-UI-247`).
    pub on_link: Callback<Option<ambre_core::LinkUrl>>,
    /// The reference of the selection and the cells it spans, which the
    /// header names and counts.
    pub selection: RwSignal<PanelSelection>,
    /// The page setup and the frozen pane of the active sheet.
    pub sheet: RwSignal<Option<ActiveSheet>>,
    /// The sheets of the workbook, for the name of the active one.
    pub sheets: RwSignal<Vec<crate::message::SheetTab>>,
    /// The active sheet.
    pub active_sheet: RwSignal<ambre_core::Id<ambre_core::id::Sheet>>,
    /// The rename sink, the one the sheet tabs use.
    pub on_rename: Callback<(
        ambre_core::Id<ambre_core::id::Sheet>,
        crate::message::SheetName,
    )>,
}

/// The `data-reach` word of a property.
fn reach(id: StaticKey<ambre_core::Properties>) -> String {
    Reach::Property(id).marker()
}

/// The label of the property `id`, from its description.
/// The title of the property `id` in the interface language, which a field
/// shows as its label: the field reads the words of its property.
fn title(id: StaticKey<ambre_core::Properties>) -> &'static str {
    panel::PROPERTIES
        .iter()
        .find(|p| p.id == id)
        .map_or("", |p| ambre_commands::shown(&p.title))
}

fn label(id: StaticKey<ambre_core::Properties>) -> String {
    panel::PROPERTIES
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.title.pick(&ambre_chrome::language()).into_string())
        .unwrap_or_default()
}

/// One choice per command of `ids`, each labelled by `labels` and naming
/// the command its pick runs.
fn command_choices(ids: &[StaticKey<Commands>], labels: &[&str]) -> Vec<ChoiceView> {
    ids.iter()
        .zip(labels)
        .map(|(&id, &text)| ChoiceView::text(text).reaching(Reach::Command(id)))
        .collect()
}

/// The icon choice of the command `id`. Its tooltip names the command as the
/// registry describes it (`CHROME-186`).
fn icon_choice(id: StaticKey<Commands>, icon: icondata::Icon) -> ChoiceView {
    let name = registry::title(id, &ambre_chrome::language())
        .map(ambre_core::Validated::into_string)
        .unwrap_or_default();
    ChoiceView::icon(name, icon).reaching(Reach::Command(id))
}

/// A pick that runs the command at its place in `ids`.
fn run_place(
    ids: &'static [StaticKey<Commands>],
    on_command: Callback<StaticKey<Commands>>,
) -> Callback<Pos<ChoiceRow>> {
    Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some(&id) = p.to_index().and_then(|i| ids.get(i)) {
            on_command.run(id);
        }
    })
}

/// The number format list of the cells, which the panel and the range bar
/// share: one copy of the view serves both (`CHROME-246`). The panel shows
/// the current format; the bar names the list, as the mockup's `Format`
/// button does (`caption`).
pub(super) fn number_format(
    style: StyleState,
    on_style: Callback<StylePatch>,
    caption: Option<(icondata::Icon, String)>,
) -> AnyView {
    let selected = Signal::derive(move || {
        let format = style.format.get();
        NUMBER_FORMATS
            .iter()
            .position(|(f, _)| *f == format)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some((f, _)) = p.to_index().and_then(|i| NUMBER_FORMATS.get(i)) {
            on_style.run(StylePatch {
                format: Some(f.clone()),
                ..Default::default()
            });
        }
    });
    // The currency names the symbol of the workbook's locale, so a new
    // locale rebuilds the list (`CHROME-381`).
    (move || {
        let currency = style.currency.get();
        let choices = NUMBER_FORMATS
            .iter()
            .map(|(f, l)| {
                let name = ambre_commands::shown(l);
                ChoiceView::text(match f {
                    CellFormat::Currency => format!("{name} \u{b7} {currency}"),
                    _ => name.to_owned(),
                })
            })
            .collect::<Vec<_>>();
        view! {
            <Select
                label=label(panel::NUMBER_FORMAT)
                choices=choices
                selected=selected
                on_pick=pick
                placeholder=ambre_commands::tr!("Custom", "Personnalis\u{e9}")
                reach=Reach::Property(panel::NUMBER_FORMAT)
                caption=caption.clone()
            />
        }
    })
    .into_any()
}

/// The fill of the cells, which the panel and the range bar share.
pub(super) fn fill(
    style: StyleState,
    theme: RwSignal<ambre_canvas::Theme>,
    on_style: Callback<StylePatch>,
) -> AnyView {
    view! {
        <span class="ambre-kit-control" data-reach=reach(panel::FILL)>
            <ColorPopover
                title=label(panel::FILL)
                icon=icondata::LuPaintBucket
                current=style.bg
                default=Signal::derive(move || theme_bg_default(theme.get()))
                reset_label=ambre_commands::tr!("No fill (transparent)", "Aucun remplissage (transparent)")
                on_pick=Callback::new(move |bg: Option<Rgb>| {
                    on_style.run(StylePatch { bg: Some(bg), ..Default::default() })
                })
            />
        </span>
    }
    .into_any()
}

/// The fills the cell section offers inline after no fill: the three of the
/// mockup's fill row (`CHROME-323`).
const FILLS: [ambre_chrome::InlineColour; 3] = [
    (
        ambre_commands::words!("Peach", "P\u{ea}che"),
        "#fbe7d2",
        Rgb::from_bits(0xfb_e7d2),
    ),
    (
        ambre_commands::words!("Light blue", "Bleu clair"),
        "#dbe9f7",
        Rgb::from_bits(0xdb_e9f7),
    ),
    (
        ambre_commands::words!("Light green", "Vert clair"),
        "#dff0e3",
        Rgb::from_bits(0xdf_f0e3),
    ),
];

/// The property `id`, as the panel describes it.
fn property(id: StaticKey<ambre_core::Properties>) -> Option<&'static ambre_commands::Property> {
    panel::PROPERTIES.iter().find(|p| p.id == id)
}

/// The title and the sections of the sheet's context panel.
pub fn trame_panel(signals: TramePanelSignals) -> PanelContent {
    let TramePanelSignals {
        style,
        theme,
        on_command,
        on_style,
        on_link,
        selection,
        sheet,
        sheets,
        active_sheet,
        on_rename,
    } = signals;
    // The shape of the selection picks the sort commands and the reach of the
    // merge, never the content of the cells (`CHROME-253`).
    let shape = Memo::new(move |_| selection.with(|s| panel::SelectionShape::of(&s.reference)));
    // The place in `ids` of the choice the active sheet reads.
    let place = move |ids: &'static [StaticKey<Commands>],
                      f: fn(ActiveSheet) -> Option<StaticKey<Commands>>| {
        Signal::derive(move || {
            let id = sheet.get().and_then(f)?;
            ids.iter()
                .position(|&c| c == id)
                .map(Pos::<ChoiceRow>::from_usize)
        })
    };

    let sheet_section = move || {
        let none = ambre_commands::tr!("None", "Aucun");
        // The name of the active sheet. A name the rule refuses keeps its
        // reason on the field and renames nothing (`TRAME-234`).
        let name = move || {
            let id = active_sheet.get();
            sheets.with(|all| {
                all.iter()
                    .find(|s| s.id == id)
                    .map(|s| s.name.as_str().to_owned())
                    .unwrap_or_default()
            })
        };
        view! {
            <Field label=ambre_commands::tr!("Name", "Nom")>
                <input
                    class="ambre-kit-text"
                    type="text"
                    aria-label=label(panel::SHEET_NAME)
                    data-reach=reach(panel::SHEET_NAME)
                    prop:value=name
                    on:change=move |ev| {
                        let input = event_target::<web_sys::HtmlInputElement>(&ev);
                        match crate::message::SheetName::new(&input.value()) {
                            Ok(next) => {
                                let _ = input.remove_attribute("aria-invalid");
                                input.set_title("");
                                on_rename.run((active_sheet.get_untracked(), next));
                            }
                            Err(refusal) => {
                                input.set_title(&refusal.to_string());
                                let _ = input.set_attribute("aria-invalid", "true");
                            }
                        }
                    }
                />
            </Field>
            // The rows and the columns that stay in view, one list each, as
            // the mockup's freeze row lays them (`CHROME-226`, `CHROME-320`,
            // `CHROME-425`).
            <Field label=ambre_commands::tr!("Freeze", "Figer")>
                <Select
                    label=label(panel::FROZEN_ROWS)
                    choices=command_choices(
                        &panel::FROZEN_ROWS_COMMANDS,
                        &[none, ambre_commands::tr!("Up to this row", "Jusqu'\u{e0} cette ligne")],
                    )
                    selected=place(&panel::FROZEN_ROWS_COMMANDS, |s| Some(panel::frozen_rows_choice(s.frozen)))
                    on_pick=run_place(&panel::FROZEN_ROWS_COMMANDS, on_command)
                    reach=Reach::Property(panel::FROZEN_ROWS)
                />
                <Select
                    label=label(panel::FROZEN_COLS)
                    choices=command_choices(
                        &panel::FROZEN_COLS_COMMANDS,
                        &[none, ambre_commands::tr!("Up to this column", "Jusqu'\u{e0} cette colonne")],
                    )
                    selected=place(&panel::FROZEN_COLS_COMMANDS, |s| Some(panel::frozen_cols_choice(s.frozen)))
                    on_pick=run_place(&panel::FROZEN_COLS_COMMANDS, on_command)
                    reach=Reach::Property(panel::FROZEN_COLS)
                />
            </Field>
        }
        .into_any()
    };

    let print_section = move || {
        view! {
            <Field label=title(panel::PAPER)>
                <Select
                    label=label(panel::PAPER)
                    choices=command_choices(&panel::PAPER_COMMANDS, &["A4", "A3", ambre_commands::tr!("Letter", "Lettre US"), ambre_commands::tr!("Legal", "L\u{e9}gal US")])
                    selected=place(&panel::PAPER_COMMANDS, |s| Some(panel::paper_choice(s.page.paper)))
                    on_pick=run_place(&panel::PAPER_COMMANDS, on_command)
                    reach=Reach::Property(panel::PAPER)
                />
            </Field>
            <Field label=title(panel::ORIENTATION)>
                <SegmentBar
                    label=label(panel::ORIENTATION)
                    choices=vec![
                        icon_choice(registry::PAGE_PORTRAIT, icondata::LuRectangleVertical),
                        icon_choice(registry::PAGE_LANDSCAPE, icondata::LuRectangleHorizontal),
                    ]
                    selected=place(&panel::ORIENTATION_COMMANDS, |s| Some(panel::orientation_choice(s.page.orientation)))
                    on_pick=run_place(&panel::ORIENTATION_COMMANDS, on_command)
                    reach=Reach::Property(panel::ORIENTATION)
                />
            </Field>
            <Field label=title(panel::MARGINS)>
                <Select
                    label=label(panel::MARGINS)
                    choices=command_choices(&panel::MARGIN_COMMANDS, &[ambre_commands::tr!("Normal", "Normales"), ambre_commands::tr!("Narrow", "\u{c9}troites"), ambre_commands::tr!("Wide", "Larges")])
                    selected=place(&panel::MARGIN_COMMANDS, |s| panel::margin_choice(s.page.margins))
                    on_pick=run_place(&panel::MARGIN_COMMANDS, on_command)
                    placeholder=ambre_commands::tr!("Custom", "Personnalis\u{e9}")
                    reach=Reach::Property(panel::MARGINS)
                />
            </Field>
        }
        .into_any()
    };

    // The number section of the mockup. Four icons set the currency, the
    // percent and the two steps of the decimals (`CHROME-414`). One list in
    // text of every format follows them (`CHROME-415`).
    let number_section = move || {
        // A number in General takes a step or a grouping too: the step turns
        // it to Number with the places it shows (`TRAME-104`, `TRAME-332`).
        let decimals = Signal::derive(move || {
            panel::decimals_offered(&style.format.get(), style.numeric.get())
        });
        let grouping = Signal::derive(move || {
            panel::grouping_offered(&style.format.get(), style.numeric.get())
        });
        let set_format = move |format: crate::message::CellFormat| {
            Callback::new(move |()| {
                on_style.run(StylePatch {
                    format: Some(format.clone()),
                    ..Default::default()
                });
            })
        };
        // The grouping toggle, beside the steps: pressed while the active
        // cell groups, its glyph and name from the registry (`TRAME-333`, `TRAME-336`).
        let grouping_toggle = move |availability: Signal<Availability>| {
            ambre_chrome::commands::find(registry::COMMANDS, registry::GROUPING).map(|c| {
                let pressed = Signal::derive(move || {
                    Pressed::from_bool(
                        style.grouping.get() == Some(crate::message::Grouping::Grouped),
                    )
                });
                view! {
                    <IconButton
                        icon=super::icons::of(c).unwrap_or(icondata::LuSquare)
                        label=c.title.pick(&ambre_chrome::language()).into_string()
                        pressed=Some(pressed)
                        availability=availability
                        reach=Some(Reach::Command(registry::GROUPING))
                        on_press=Callback::new(move |()| on_command.run(registry::GROUPING))
                    />
                }
            })
        };
        let [currency, percent] = panel::FORMAT_ICONS;
        let format_reach = Some(Reach::Property(panel::NUMBER_FORMAT));
        let decimals_reach = Some(Reach::Property(panel::DECIMALS));
        // Two joined groups, the formats then the decimals, as the mockup
        // draws them (`CHROME-441`, `CHROME-463`).
        view! {
            <Field label=ambre_commands::tr!("Format", "Format")>
                <div class="ambre-joined-row">
                    <JoinedGroup label=label(panel::NUMBER_FORMAT)>
                        <IconButton
                            icon=icondata::LuEuro
                            label=ambre_commands::tr!("Currency format", "Format mon\u{e9}taire")
                            reach=format_reach
                            on_press=set_format(currency)
                        />
                        <IconButton
                            icon=icondata::LuPercent
                            label=ambre_commands::tr!("Percent format", "Format pourcentage")
                            reach=format_reach
                            on_press=set_format(percent)
                        />
                    </JoinedGroup>
                    <JoinedGroup label=label(panel::DECIMALS)>
                        <IconButton
                            icon=icondata::LuDecimalsArrowLeft
                            label=ambre_commands::tr!("Fewer decimals", "Moins de d\u{e9}cimales")
                            availability=decimals
                            reach=decimals_reach
                            on_press=Callback::new(move |()| on_style.run(StylePatch { decimals_step: Some(DecimalsStep::FEWER), ..Default::default() }))
                        />
                        <IconButton
                            icon=icondata::LuDecimalsArrowRight
                            label=ambre_commands::tr!("More decimals", "Plus de d\u{e9}cimales")
                            availability=decimals
                            reach=decimals_reach
                            on_press=Callback::new(move |()| on_style.run(StylePatch { decimals_step: Some(DecimalsStep::MORE), ..Default::default() }))
                        />
                    </JoinedGroup>
                    {grouping_toggle(grouping)}
                </div>
            </Field>
            <Field label=ambre_commands::tr!("All formats", "Tous les formats")>{number_format(style, on_style, None)}</Field>
        }
        .into_any()
    };

    // The merge, the last row of the cell section: a split button of its
    // icon (`CHROME-324`, `CHROME-413`). A press merges the range. A lone
    // cell has nothing to merge or split, so both halves are off on it
    // (`CHROME-478`). The arrow opens merge horizontally, merge vertically
    // and unmerge, in text with their icons (`CHROME-419`).
    let merge_row = move || {
        let open = RwSignal::new(ambre_chrome::Openness::Closed);
        let menu_ref = NodeRef::<leptos::html::Div>::new();
        let merge = ambre_chrome::commands::find(registry::COMMANDS, registry::MERGE);
        let variants = panel::MERGE_VARIANTS
            .iter()
            .filter_map(|&id| ambre_chrome::commands::find(registry::COMMANDS, id))
            .collect::<Vec<_>>();
        let can_merge = Signal::derive(move || match shape.get() {
            panel::SelectionShape::Range => Availability::Enabled,
            panel::SelectionShape::Cell => Availability::Disabled,
        });
        let icon =
            |id| ambre_chrome::commands::find(registry::COMMANDS, id).and_then(super::icons::of);
        // The arrow moves the focus into the menu it opens (`CHROME-027`).
        Effect::new(move |_| {
            if open.get() == ambre_chrome::Openness::Open
                && let Some(menu) = menu_ref.get()
            {
                ambre_chrome::focus_first_item(&menu);
            }
        });
        view! {
            <Field label=ambre_commands::tr!("Merge", "Fusionner")>
                <span
                    class="ambre-kit-control ambre-split"
                    data-reach=Reach::Command(registry::MERGE).marker()
                >
                    {merge.zip(icon(registry::MERGE)).map(|(c, i)| view! {
                        <IconButton
                            icon=i
                            tip=Signal::stored(ambre_chrome::CommandTip::of(c))
                            availability=can_merge
                            on_press=Callback::new(move |()| on_command.run(registry::MERGE))
                        />
                    })}
                    <IconButton
                        icon=icondata::LuChevronDown
                        label=ambre_commands::tr!("Merge options", "Options de fusion")
                        expanded=Some(Signal::from(open))
                        availability=can_merge
                        on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
                    />
                    <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                        <div
                            class="ambre-split-menu"
                            role="menu"
                            aria-label=ambre_commands::tr!("Merge options", "Options de fusion")
                            node_ref=menu_ref
                            on:keydown=move |ev| {
                                if let Some(menu) = menu_ref.get_untracked() {
                                    ambre_chrome::on_menu_keydown(&ev, &menu, move || open.set(ambre_chrome::Openness::Closed));
                                }
                            }
                        >
                            {variants.iter().map(|&c| {
                                let id = c.id;
                                let name = ambre_chrome::CommandTip::of(c).title().as_str().to_owned();
                                view! {
                                    <button
                                        class="ambre-split-item"
                                        role="menuitem"
                                        data-reach=Reach::Command(id).marker()
                                        on:click=move |_| {
                                            open.set(ambre_chrome::Openness::Closed);
                                            on_command.run(id);
                                        }
                                    >
                                        {icon(id).map(|i| view! { <leptos_icons::Icon icon=i /> })}
                                        <span>{name}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </Show>
                </span>
            </Field>
        }
    };

    // The font, the style, the fill, the borders and the alignment: the
    // mockup's cell section, in its order (`CHROME-321`, `CHROME-322`,
    // `CHROME-331`). The text colour joins the style. The vertical alignment
    // and the wrap take a row of their own: the mockup draws neither, and the
    // panel is their one home.
    let cell_section = move || {
        let toggle = move |id, pressed: Signal<Pressed>| {
            ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
                let icon = super::icons::of(c);
                view! { <CommandButton command=c icon=icon on_command=on_command pressed=Some(pressed) /> }
            })
        };
        let h_place = Signal::derive(move || {
            let at = panel::shown_h_align(style.h_align.get(), style.numeric.get());
            H_ALIGNS
                .iter()
                .position(|(a, _, _)| *a == at)
                .map(Pos::<ChoiceRow>::from_usize)
        });
        let v_place = Signal::derive(move || {
            let at = style.v_align.get();
            V_ALIGNS
                .iter()
                .position(|(a, _, _)| *a == at)
                .map(Pos::<ChoiceRow>::from_usize)
        });
        view! {
            // The family and the size in one field, as the mockup draws
            // `Noto Sans 11` (`CHROME-493`).
            <Field label=title(panel::FONT)>
                <span class="ambre-font-field">
                    <span class="ambre-kit-control" data-reach=reach(panel::FONT)>
                        <FontPopover style=style on_style=on_style />
                    </span>
                    <span class="ambre-kit-control" data-reach=reach(panel::SIZE)>
                        // A cell with no size reads the size the grid draws,
                        // `11` as the mockup's panel does (`TRAME-327`).
                        <FontSizeSelect
                            current=Signal::derive(move || style.size.get().or(Some(crate::render::BODY_FONT)))
                            on_pick=Callback::new(move |size: Option<FontSize>| {
                                on_style.run(StylePatch { size: Some(size), ..Default::default() });
                            })
                            auto_label=ambre_commands::tr!("Default", "Par d\u{e9}faut")
                        />
                    </span>
                </span>
            </Field>
            <Field label=ambre_commands::tr!("Style", "Style")>
                {toggle(registry::BOLD, Signal::derive(move || Pressed::from_bool(style.bold.get().as_bool())))}
                {toggle(registry::ITALIC, Signal::derive(move || Pressed::from_bool(style.italic.get().as_bool())))}
                <span class="ambre-kit-control" data-reach=reach(panel::UNDERLINE)>
                    <IconButton
                        icon=icondata::LuUnderline
                        label=title(panel::UNDERLINE)
                        pressed=Some(Signal::derive(move || Pressed::from_bool(style.underline.get().as_bool())))
                        on_press=Callback::new(move |()| on_style.run(StylePatch {
                            underline: Some(style.underline.get_untracked().flipped()),
                            ..Default::default()
                        }))
                    />
                </span>
                <span class="ambre-kit-control" data-reach=reach(panel::STRIKETHROUGH)>
                    <IconButton
                        icon=icondata::LuStrikethrough
                        label=title(panel::STRIKETHROUGH)
                        pressed=Some(Signal::derive(move || Pressed::from_bool(style.strikethrough.get().as_bool())))
                        on_press=Callback::new(move |()| on_style.run(StylePatch {
                            strikethrough: Some(style.strikethrough.get_untracked().flipped()),
                            ..Default::default()
                        }))
                    />
                </span>
                <span class="ambre-kit-control" data-reach=reach(panel::TEXT_COLOUR)>
                    <ColorPopover
                        title=label(panel::TEXT_COLOUR)
                        icon=icondata::LuBaseline
                        current=style.fg
                        default=Signal::derive(move || theme_fg_default(theme.get()))
                        reset_label=ambre_commands::tr!("Automatic", "Automatique")
                        on_pick=Callback::new(move |fg: Option<Rgb>| {
                            on_style.run(StylePatch { fg: Some(fg), ..Default::default() })
                        })
                    />
                </span>
            </Field>
            // The common fills inline, then the picker, as the mockup's fill
            // row lays them (`CHROME-323`).
            <Field label=ambre_commands::tr!("Fill", "Remplissage")>
                {property(panel::FILL).map(|fill_property| view! {
                <ColourField
                    property=fill_property
                    icon=icondata::LuPaintBucket
                    value=Signal::derive(move || Reading::Uniform(style.bg.get()))
                    default=Signal::derive(move || theme_bg_default(theme.get()))
                    reset_label=ambre_commands::tr!("No fill (transparent)", "Aucun remplissage (transparent)")
                    on_write=Callback::new(move |bg: Option<Rgb>| {
                        on_style.run(StylePatch { bg: Some(bg), ..Default::default() })
                    })
                    layout=ColourLayout::Swatches
                    palette=&FILLS
                />
                })}
            </Field>
            // The grid of borders, then the colour and the style of the pen
            // (`CHROME-416`, `CHROME-417`).
            <Field label=title(panel::BORDERS)>
                <span class="ambre-kit-control" data-reach=reach(panel::BORDERS)>
                    <BordersPopover style=style on_style=on_style />
                    <BorderColour style=style />
                    <BorderStyleList style=style />
                </span>
            </Field>
            <Field label=ambre_commands::tr!("Alignment", "Alignement")>
                <SegmentBar
                    label=label(panel::H_ALIGN)
                    choices=H_ALIGNS.iter().map(|(_, i, l)| ChoiceView::icon(ambre_commands::shown(l), i)).collect()
                    selected=h_place
                    on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                        if let Some((a, _, _)) = p.to_index().and_then(|i| H_ALIGNS.get(i)) {
                            on_style.run(StylePatch { h_align: Some(*a), ..Default::default() });
                        }
                    })
                    reach=Reach::Property(panel::H_ALIGN)
                />
            </Field>
            <Field label=ambre_commands::tr!("Vertical", "Vertical")>
                <SegmentBar
                    label=label(panel::V_ALIGN)
                    choices=V_ALIGNS.iter().map(|(_, i, l)| ChoiceView::icon(ambre_commands::shown(l), i)).collect()
                    selected=v_place
                    on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                        if let Some((a, _, _)) = p.to_index().and_then(|i| V_ALIGNS.get(i)) {
                            on_style.run(StylePatch { v_align: Some(*a), ..Default::default() });
                        }
                    })
                    reach=Reach::Property(panel::V_ALIGN)
                />
                // The wrap is a list whose button previews the current
                // choice (`CHROME-399`).
                <span class="ambre-kit-control" data-reach=reach(panel::WRAP)>
                    <WrapList style=style on_style=on_style />
                </span>
            </Field>
            // The link of the active cell, a field as the link of Prose's
            // format bar is (`TRAME-UI-247`). An address the host opens not
            // keeps its reason on the field and writes nothing.
            <Field label=title(panel::LINK)>
                <input
                    class="ambre-kit-text"
                    type="url"
                    aria-label=label(panel::LINK)
                    data-reach=reach(panel::LINK)
                    placeholder=ambre_commands::tr!(
                        "Paste or type an address",
                        "Collez ou saisissez une adresse"
                    )
                    prop:value=move || {
                        style.link.with(|link| link.as_ref().map(|l| l.as_str().to_owned()).unwrap_or_default())
                    }
                    on:change=move |ev| {
                        let input = event_target::<web_sys::HtmlInputElement>(&ev);
                        match panel::link_entry(&input.value()) {
                            Ok(link) => {
                                let _ = input.remove_attribute("aria-invalid");
                                input.set_title("");
                                on_link.run(link);
                            }
                            Err(reason) => {
                                input.set_title(reason);
                                let _ = input.set_attribute("aria-invalid", "true");
                            }
                        }
                    }
                />
            </Field>
            {merge_row()}
        }
        .into_any()
    };

    // A Row group, then a Column group, each with its caption above its
    // buttons. Each group then fits one line in German (`CHROME-420` to
    // `CHROME-422`, `CHROME-404`).
    let rows_cols = move || {
        panel::AXIS_GROUPS
            .iter()
            .map(|&group| axis_group(group, on_command))
            .collect_view()
            .into_any()
    };
    // A text action per command, which leads with its icon (`CHROME-249`).
    // The shape picks the commands (`CHROME-253`, `CHROME-423`,
    // `CHROME-424`).
    let sort_filter = move || {
        view! {
            <ActionFlow>
                {move || {
                    shape
                        .get()
                        .sort_commands()
                        .iter()
                        .filter_map(|&id| ambre_chrome::commands::find(registry::COMMANDS, id))
                        .map(|c| view! { <ActionButton command=c icon_of=super::icons::of on_command=on_command /> })
                        .collect_view()
                }}
            </ActionFlow>
        }
        .into_any()
    };

    // One order of sections over a lone cell and a range (`CHROME-436`).
    let sections = Signal::derive(move || {
        panel::SECTIONS
            .iter()
            .filter_map(|&key| {
                let section = match key {
                    k if k == panel::SHEET => PanelSection::new(
                        k,
                        ambre_commands::tr!("Sheet", "Feuille"),
                        icondata::LuTable,
                        sheet_section,
                    ),
                    k if k == panel::NUMBER => PanelSection::new(
                        k,
                        ambre_commands::tr!("Number", "Nombre"),
                        icondata::LuPercent,
                        number_section,
                    ),
                    k if k == panel::CELL => PanelSection::new(
                        k,
                        ambre_commands::tr!("Cell", "Cellule"),
                        icondata::LuPaintBucket,
                        cell_section,
                    ),
                    k if k == panel::ROWS_COLS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Rows and columns", "Lignes et colonnes"),
                        icondata::LuBetweenHorizontalEnd,
                        rows_cols,
                    ),
                    k if k == panel::SORT_FILTER => PanelSection::new(
                        k,
                        ambre_commands::tr!("Sort and filter", "Trier et filtrer"),
                        icondata::LuFunnel,
                        sort_filter,
                    ),
                    k if k == panel::PRINT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Print", "Imprimer"),
                        icondata::LuPrinter,
                        print_section,
                    ),
                    _ => return None,
                };
                Some(if panel::FOLDED_FIRST.contains(&key) {
                    section.folded_first()
                } else {
                    section
                })
            })
            .collect::<Vec<_>>()
    });
    // The name of the active sheet, which the title of a lone cell quotes.
    let sheet_name = move || {
        let id = active_sheet.get();
        sheets.with(|all| {
            all.iter()
                .find(|s| s.id == id)
                .map(|s| s.name.as_str().to_owned())
                .unwrap_or_default()
        })
    };
    PanelContent {
        title: Signal::derive(move || selection.with(PanelSelection::title)),
        subtitle: Signal::derive(move || {
            let name = sheet_name();
            selection.with(|s| s.subtitle(&name))
        }),
        sections,
    }
}
