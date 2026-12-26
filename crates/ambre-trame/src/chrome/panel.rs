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

use crate::message::{DecimalsStep, StylePatch};
use ambre_chrome::commands::Reach;
use ambre_chrome::commands::Reading;
use ambre_chrome::{
    ActionButton, ActionFlow, Availability, ChoiceRow, ChoiceView, CommandButton, Field,
    FontSizeSelect, IconButton, JoinedGroup, PanelContent, PanelSection, Pressed, SegmentBar,
    Select,
};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Commands, FontSize, PanelSections, Rgb, StaticKey};
use leptos::prelude::*;

use super::color::{theme_bg_default, theme_fg_default};
use super::popovers::{ColorPopover, FontPopover, WrapList};
use super::style::{Flip, StyleState};
use crate::message::{BorderEdit, CellHAlign};
use crate::ui::commands as registry;
use crate::ui::panel;
use crate::ui::panel::{ActiveSheet, PanelSelection};
use ambre_chrome::cell::{
    BorderColour, BorderGrid, BorderLineList, CellEdit, CellFill, CellHAlignBar, CellVAlignBar,
    MergeGesture, MergeSplit,
};

use super::panel_axis::{axis_group, size_group};
use super::panel_link::link_field;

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
    /// (`TRAME-UI-227`).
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
    /// The sink of a size typed in the Size group (`CHROME-650`).
    pub on_size: Callback<crate::message::LineSize>,
    /// The rename sink, the one the sheet tabs use.
    pub on_rename: Callback<(
        ambre_core::Id<ambre_core::id::Sheet>,
        crate::message::SheetName,
    )>,
    /// The threads of the active sheet, as the Logic thread last sent them.
    pub threads: RwSignal<Vec<crate::message::CellThread>>,
    /// The comment sink: each press of the comments section.
    pub on_comment: Callback<crate::ui::comments::CommentIntent>,
    /// The data rules, the filter views and the sections opened, which the
    /// relay fills.
    pub data: super::data_panel::DataSignals,
    /// The sink of the data sections: each press is one command.
    pub on_data: Callback<crate::message::TrameCommand>,
}

/// The `data-reach` word of a property.
pub(super) fn reach(id: StaticKey<ambre_core::Properties>) -> String {
    Reach::Property(id).marker()
}

/// The label of the property `id`, from its description.
/// The title of the property `id` in the interface language, which a field
/// shows as its label: the field reads the words of its property.
pub(super) fn title(id: StaticKey<ambre_core::Properties>) -> &'static str {
    panel::PROPERTIES
        .iter()
        .find(|p| p.id == id)
        .map_or("", |p| ambre_commands::shown(&p.title))
}

pub(super) fn label(id: StaticKey<ambre_core::Properties>) -> String {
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

pub(super) use super::panel_style::{fill, number_format};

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
        on_size,
        on_rename,
        threads,
        on_comment,
        data,
        on_data,
    } = signals;
    // A new selection asks for its rules and closes the sections opened
    // empty; a new sheet asks for its views (`TRAME-UI-233`).
    Effect::new(move |_| {
        selection.track();
        data.opened.set(Vec::new());
        let scope = data.rules.with_untracked(|r| r.scope);
        on_data.run(crate::message::TrameCommand::RequestDataRules { scope });
    });
    Effect::new(move |_| {
        let sheet_id = active_sheet.get();
        on_data.run(crate::message::TrameCommand::RequestFilterViews { sheet_id });
    });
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
        let none = ambre_commands::tr!("None");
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
            <Field label=ambre_commands::tr!("Name")>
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
            <Field label=ambre_commands::tr!("Freeze")>
                <Select
                    label=label(panel::FROZEN_ROWS)
                    choices=command_choices(
                        &panel::FROZEN_ROWS_COMMANDS,
                        &[none, ambre_commands::tr!("Up to this row")],
                    )
                    selected=place(&panel::FROZEN_ROWS_COMMANDS, |s| Some(panel::frozen_rows_choice(s.frozen)))
                    on_pick=run_place(&panel::FROZEN_ROWS_COMMANDS, on_command)
                    reach=Reach::Property(panel::FROZEN_ROWS)
                />
                <Select
                    label=label(panel::FROZEN_COLS)
                    choices=command_choices(
                        &panel::FROZEN_COLS_COMMANDS,
                        &[none, ambre_commands::tr!("Up to this column")],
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
                    choices=command_choices(&panel::PAPER_COMMANDS, &["A4", "A3", ambre_commands::tr!("Letter"), ambre_commands::tr!("Legal")])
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
                    choices=command_choices(&panel::MARGIN_COMMANDS, &[ambre_commands::tr!("Normal"), ambre_commands::tr!("Narrow"), ambre_commands::tr!("Wide")])
                    selected=place(&panel::MARGIN_COMMANDS, |s| panel::margin_choice(s.page.margins))
                    on_pick=run_place(&panel::MARGIN_COMMANDS, on_command)
                    placeholder=ambre_commands::tr!("Custom")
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
            <Field label=ambre_commands::tr!("Format")>
                <div class="ambre-joined-row">
                    <JoinedGroup label=label(panel::NUMBER_FORMAT)>
                        <IconButton
                            icon=icondata::LuEuro
                            label=ambre_commands::tr!("Currency format")
                            reach=format_reach
                            on_press=set_format(currency)
                        />
                        <IconButton
                            icon=icondata::LuPercent
                            label=ambre_commands::tr!("Percent format")
                            reach=format_reach
                            on_press=set_format(percent)
                        />
                    </JoinedGroup>
                    <JoinedGroup label=label(panel::DECIMALS)>
                        <IconButton
                            icon=icondata::LuDecimalsArrowLeft
                            label=ambre_commands::tr!("Fewer decimals")
                            availability=decimals
                            reach=decimals_reach
                            on_press=Callback::new(move |()| on_style.run(StylePatch { decimals_step: Some(DecimalsStep::FEWER), ..Default::default() }))
                        />
                        <IconButton
                            icon=icondata::LuDecimalsArrowRight
                            label=ambre_commands::tr!("More decimals")
                            availability=decimals
                            reach=decimals_reach
                            on_press=Callback::new(move |()| on_style.run(StylePatch { decimals_step: Some(DecimalsStep::MORE), ..Default::default() }))
                        />
                    </JoinedGroup>
                    {grouping_toggle(grouping)}
                </div>
            </Field>
            <Field label=ambre_commands::tr!("All formats")>{number_format(style, on_style, None)}</Field>
        }
        .into_any()
    };

    // The merge, the last row of the cell section: a split button of its
    // icon (`CHROME-324`, `CHROME-413`). A press merges the range. A lone
    // cell has nothing to merge or split, so both halves are off on it
    // (`CHROME-478`). The arrow opens merge horizontally, merge vertically
    // and unmerge, in text with their icons (`CHROME-419`). Over one merged
    // cell the arrow offers unmerge alone (`TRAME-UI-291`).
    // The shared controls hand one neutral edit, which the sheet turns into
    // one style patch or one command (`CHROME-648`).
    let on_edit = Callback::new(move |edit: CellEdit| match cell_action(edit) {
        CellAction::Style(patch) => on_style.run(patch),
        CellAction::Command(id) => on_command.run(id),
    });
    let lone_merge = Memo::new(move |_| {
        shape.get() == panel::SelectionShape::Cell
            && style.merged.get() == crate::message::Merge::Merged
    });
    let merge_row = move || {
        let lone_merge = lone_merge.get();
        let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
        let options = panel::MERGE_VARIANTS
            .into_iter()
            .zip(MERGE_OPTIONS)
            .filter(|&(id, _)| !lone_merge || id == registry::UNMERGE)
            .filter_map(|(id, gesture)| find(id).map(|c| (c, gesture)))
            .collect::<Vec<_>>();
        let can_merge = Signal::derive(move || match shape.get() {
            panel::SelectionShape::Range => Availability::Enabled,
            panel::SelectionShape::Cell => Availability::Disabled,
        });
        find(registry::MERGE).map(|main| {
            view! {
                <Field label=ambre_commands::tr!("Merge")>
                    <MergeSplit
                        main=main
                        options=options
                        icon_of=super::icons::of
                        availability=can_merge
                        arrow=Signal::derive(move || {
                            if lone_merge { Availability::Enabled } else { can_merge.get() }
                        })
                        on_edit=on_edit
                    />
                </Field>
            }
        })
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
        let h_shown =
            Signal::derive(move || panel::shown_h_align(style.h_align.get(), style.numeric.get()));
        let v_shown = Signal::derive(move || style.v_align.get());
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
                            auto_label=ambre_commands::tr!("Default")
                        />
                    </span>
                </span>
            </Field>
            <Field label=ambre_commands::tr!("Style")>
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
                        reset_label=ambre_commands::tr!("Automatic")
                        on_pick=Callback::new(move |fg: Option<Rgb>| {
                            on_style.run(StylePatch { fg: Some(fg), ..Default::default() })
                        })
                    />
                </span>
            </Field>
            // The sheet alone declares the link. It sits at the head with the
            // font and the style, never between two shared rows (`CHROME-640`).
            {link_field(style, on_link)}
            // The fill opens the colour dropdown of the text colour, and shows
            // no swatch inline (`CHROME-323`).
            <Field label=ambre_commands::tr!("Fill")>
                {property(panel::FILL).map(|fill_property| view! {
                <CellFill
                    property=fill_property
                    value=Signal::derive(move || Reading::Uniform(style.bg.get()))
                    default=Signal::derive(move || theme_bg_default(theme.get()))
                    reset_label=ambre_commands::tr!("No fill (transparent)")
                    on_edit=on_edit
                />
                })}
            </Field>
            // The grid of borders, then the colour and the style of the pen
            // (`CHROME-416`, `CHROME-417`).
            <Field label=title(panel::BORDERS)>
                <span class="ambre-kit-control" data-reach=reach(panel::BORDERS)>
                    <BorderGrid line=style.border_line colour=style.border_color on_edit=on_edit />
                    <BorderColour
                        colour=style.border_color
                        on_pick=Callback::new(move |c| style.border_color.set(c))
                    />
                    <BorderLineList
                        line=style.border_line
                        on_pick=Callback::new(move |l| style.border_line.set(l))
                    />
                </span>
            </Field>
            <Field label=ambre_commands::tr!("Alignment")>
                <CellHAlignBar
                    label=label(panel::H_ALIGN)
                    offered=&SHEET_H_ALIGNS
                    shown=h_shown
                    on_edit=on_edit
                    reach=Reach::Property(panel::H_ALIGN)
                />
            </Field>
            <Field label=ambre_commands::tr!("Vertical")>
                <CellVAlignBar
                    label=label(panel::V_ALIGN)
                    shown=v_shown
                    on_edit=on_edit
                    reach=Reach::Property(panel::V_ALIGN)
                />
                // The wrap is a list whose button previews the current
                // choice (`CHROME-399`).
                <span class="ambre-kit-control" data-reach=reach(panel::WRAP)>
                    <WrapList
                        wrap=style.wrap
                        on_pick=Callback::new(move |wrap| {
                            on_style.run(StylePatch { wrap: Some(wrap), ..Default::default() })
                        })
                    />
                </span>
            </Field>
            {merge_row}
        }
        .into_any()
    };

    // A Row group, then a Column group, each with its caption above its
    // buttons. Each group then fits one line in German (`CHROME-420` to
    // `CHROME-422`, `CHROME-404`). The Size group ends the section
    // (`CHROME-650`).
    let counted = Callback::new(move |id| selection.with(|now| now.counted_title(id)));
    let rows_cols = move || {
        let groups = panel::AXIS_GROUPS
            .iter()
            .map(|&group| axis_group(group, counted, on_command))
            .collect_view();
        view! { {groups}{size_group(selection, on_size)} }.into_any()
    };
    // A text action per command, which leads with its icon (`CHROME-249`).
    // The shape picks the commands (`CHROME-253`, `CHROME-423`,
    // `CHROME-424`).
    let sort_filter = move || {
        view! {
            {super::data_panel::filter_views(data, on_data)}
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

    let section_of = move |key: StaticKey<PanelSections>| {
        Some(key)
            .into_iter()
            .filter_map(|key| {
                let section = match key {
                    k if k == panel::SHEET => PanelSection::new(
                        k,
                        ambre_commands::tr!("Sheet"),
                        icondata::LuTable,
                        sheet_section,
                    ),
                    k if k == panel::NUMBER => PanelSection::new(
                        k,
                        ambre_commands::tr!("Number"),
                        icondata::LuPercent,
                        number_section,
                    ),
                    k if k == panel::CELL => PanelSection::new(
                        k,
                        ambre_commands::tr!("Cell"),
                        icondata::LuPaintBucket,
                        cell_section,
                    ),
                    k if k == panel::ROWS_COLS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Rows and columns"),
                        icondata::LuBetweenHorizontalEnd,
                        rows_cols,
                    ),
                    k if k == panel::SORT_FILTER => PanelSection::new(
                        k,
                        ambre_commands::tr!("Sort and filter"),
                        icondata::LuFunnel,
                        sort_filter,
                    ),
                    k if k == panel::PRINT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Print"),
                        icondata::LuPrinter,
                        print_section,
                    ),
                    k if k == panel::VALIDATION => PanelSection::new(
                        k,
                        ambre_commands::tr!("Data validation"),
                        icondata::LuListChecks,
                        move || super::data_panel::validation_section(data, on_data),
                    ),
                    k if k == panel::COND_FORMATS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Conditional formatting"),
                        icondata::LuPaintbrush,
                        move || {
                            super::cond_format_panel::cond_formats_section(data, theme, on_data)
                        },
                    ),
                    k if k == panel::PROTECTIONS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Protected cells"),
                        icondata::LuLock,
                        move || super::protection_panel::protection_section(data, on_data),
                    ),
                    k if k == panel::NAMES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Names"),
                        icondata::LuTag,
                        move || super::names_panel::names_section(data, on_data),
                    ),
                    k if k == panel::COMMENTS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Comments"),
                        icondata::LuMessageSquare,
                        move || super::comments::comments_section(threads, selection, on_comment),
                    ),
                    _ => return None,
                };
                Some(if panel::FOLDED_FIRST.contains(&key) {
                    section.folded_first()
                } else {
                    section
                })
            })
            .next()
    };
    // One order of sections over a lone cell and a range (`CHROME-436`).
    // The data sections and the comments show over what they edit, and the
    // "+" row before Sheet opens the others.
    let shown = Memo::new(move |_| {
        let thread = threads.with(|all| {
            let at = selection.with(|s| s.active);
            crate::ui::data_tools::ThreadHere::from_bool(
                !crate::ui::comments::threads_at(all, at).is_empty(),
            )
        });
        data.opened.with(|opened| {
            data.rules.with(|rules| {
                data.names
                    .with(|names| crate::ui::data_tools::sections(rules, names, thread, opened))
            })
        })
    });
    let sections = Signal::derive(move || {
        let keys = shown.get();
        // The row keeps its key, so its body reads the sections itself.
        let add = (!crate::ui::data_tools::add_offers(&keys).is_empty()).then(|| {
            PanelSection::bare(panel::ADD_ROW, move || {
                super::data_panel::add_row(shown, data, on_command)
            })
        });
        keys.iter()
            .flat_map(|&key| {
                let row = (key == panel::SHEET).then(|| add.clone()).flatten();
                row.into_iter().chain(section_of(key))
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
    // A reader still opens a filter view, which is theirs alone, and reads
    // the threads of the cell (`CHROME-698`).
    let read = Signal::derive(move || {
        let views = (!data.views.with(|v| v.views.is_empty())).then(|| {
            PanelSection::new(
                panel::SORT_FILTER,
                ambre_commands::tr!("Filter views"),
                icondata::LuFunnel,
                move || super::data_panel::filter_views(data, on_data),
            )
        });
        let threads = shown.with(|keys| keys.contains(&panel::COMMENTS));
        views
            .into_iter()
            .chain(threads.then(|| section_of(panel::COMMENTS)).flatten())
            .collect::<Vec<_>>()
    });
    let written = PanelContent {
        title: Signal::derive(move || selection.with(PanelSelection::title)),
        subtitle: Signal::derive(move || {
            let name = sheet_name();
            selection.with(|s| s.subtitle(&name))
        }),
        sections,
        aside: None,
    };
    ambre_chrome::PageAccess::here().panel(written, read)
}

/// The horizontal alignments a sheet cell offers. Auto shows as the side it
/// draws on, and a sheet cell does not justify.
const SHEET_H_ALIGNS: [CellHAlign; 3] = [CellHAlign::Left, CellHAlign::Centre, CellHAlign::Right];

/// What the sheet does with one neutral edit of a shared cell control
/// (`CHROME-648`): one style patch, or one command of its registry.
#[derive(Debug, Clone, PartialEq)]
pub enum CellAction {
    /// A style patch that names the one property its control names
    /// (`CHROME-649`).
    Style(StylePatch),
    /// A command of the sheet: the merges live in its merge map, not in a
    /// cell style.
    Command(StaticKey<Commands>),
}

/// The one action the sheet takes for `edit` (`CHROME-648`, `CHROME-649`).
#[must_use]
pub fn cell_action(edit: CellEdit) -> CellAction {
    let style = CellAction::Style;
    match edit {
        CellEdit::Fill(bg) => style(StylePatch {
            bg: Some(bg),
            ..Default::default()
        }),
        CellEdit::Borders { preset, pen } => style(StylePatch {
            border: Some(BorderEdit { preset, pen }),
            ..Default::default()
        }),
        CellEdit::HAlign(h_align) => style(StylePatch {
            h_align: Some(h_align),
            ..Default::default()
        }),
        CellEdit::VAlign(v_align) => style(StylePatch {
            v_align: Some(v_align),
            ..Default::default()
        }),
        CellEdit::Merge(gesture) => CellAction::Command(match gesture {
            MergeGesture::Merge => registry::MERGE,
            MergeGesture::Across => registry::MERGE_ACROSS,
            MergeGesture::Down => registry::MERGE_DOWN,
            MergeGesture::Unmerge => registry::UNMERGE,
        }),
    }
}

/// The options of the merge split, each with the gesture it hands, in the
/// order of [`panel::MERGE_VARIANTS`].
const MERGE_OPTIONS: [MergeGesture; 3] = [
    MergeGesture::Across,
    MergeGesture::Down,
    MergeGesture::Unmerge,
];
