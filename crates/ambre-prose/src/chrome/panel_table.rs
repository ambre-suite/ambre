//! The sections of a table in the context panel: Cell, Rows and columns,
//! and Table (`features/ambre-spec-prose-table-configuration.md section 4`).
//!
//! The cell section mounts the shared cell controls (`CHROME-651`). Every
//! control hands a write over the cells the view shows, and the view turns
//! it into one command (`PROSE-FEAT-397`).

use ambre_chrome::cell::{
    BorderColour, BorderGrid, BorderLineList, CellEdit, CellFill, CellHAlignBar, CellVAlignBar,
    LineGroup, MergeGesture, MergeSplit,
};
use ambre_chrome::commands::{Reach, Reading};
use ambre_chrome::{
    ActionButton, ActionFace, ActionFlow, Availability, Choice, Field, IconButton, LengthField,
    Pressed, Segmented,
};
use ambre_core::{CellHAlign, Mm, PrintLength, Pt, Rgb, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel::Pick;
use super::panel_lengths::{Centimetres, Inches};
use crate::message::{MergeMode, TablePlace};
use crate::ui::commands as registry;
use crate::ui::panel::property;
use crate::ui::panel_table::{
    CELL_BORDERS, CELL_FILL, CELL_H_ALIGN, CELL_PADDING, CELL_V_ALIGN, COL_WIDTH, ROW_HEIGHT,
    TABLE_PLACE, TABLE_WIDTH,
};
use crate::ui::table_write::{CellReading, TableEdit};

/// The horizontal alignments Prose offers: a paragraph has no automatic one.
const H_ALIGNS: [CellHAlign; 4] = [
    CellHAlign::Left,
    CellHAlign::Centre,
    CellHAlign::Right,
    CellHAlign::Justify,
];

/// The fill a cell shows with none of its own.
const NO_FILL: Rgb = Rgb::from_bits(0xff_ffff);
/// The section of a table the panel draws under `key`: Cell, Rows and
/// columns, or Table. Any other key names none of them.
pub(super) fn section_of(
    key: StaticKey<ambre_core::PanelSections>,
    signals: ProseSignals,
) -> Option<ambre_chrome::PanelSection> {
    use crate::ui::panel;
    Some(if key == panel::CELL {
        ambre_chrome::PanelSection::new(
            key,
            ambre_commands::tr!("Cell"),
            icondata::LuSquare,
            move || cell_section(signals),
        )
    } else if key == panel::ROWS_COLS {
        ambre_chrome::PanelSection::new(
            key,
            ambre_commands::tr!("Rows and columns"),
            icondata::LuRows3,
            move || lines_section(signals),
        )
    } else if key == panel::TABLE {
        ambre_chrome::PanelSection::new(
            key,
            ambre_commands::tr!("Table"),
            icondata::LuTable,
            move || table_section(signals),
        )
    } else {
        return None;
    })
}

/// The button of a command of a table, with the icon it declares.
pub(super) fn command_button(
    id: StaticKey<ambre_core::Commands>,
    signals: ProseSignals,
) -> Option<AnyView> {
    let command = ambre_chrome::commands::find(registry::COMMANDS, id)?;
    let on_command = Callback::new(move |id| signals.format.set(Some(id)));
    Some(
        view! { <ActionButton command=command icon_of=super::icon_of on_command=on_command /> }
            .into_any(),
    )
}

/// A length field of a table section.
fn length_field(
    signals: ProseSignals,
    id: StaticKey<ambre_core::Properties>,
    get: fn(&CellReading) -> PrintLength<Pt>,
    edit: fn(PrintLength<Pt>) -> TableEdit,
) -> AnyView {
    measured_field(
        signals,
        id,
        Signal::derive(move || signals.cell_reading.get().map(|r| get(&r))),
        Callback::new(move |pt| signals.pick_table_write(edit(pt))),
    )
}

/// A length field, in the measure of the document locale (`PROSE-UI-293`).
pub(super) fn measured_field(
    signals: ProseSignals,
    id: StaticKey<ambre_core::Properties>,
    reading: Signal<Option<PrintLength<Pt>>>,
    write: Callback<PrintLength<Pt>>,
) -> AnyView {
    match signals.ruler.with(|r| r.measure) {
        ambre_client_core::MeasureSystem::Metric => view! {
            <LengthField
                property=property(id)
                value=Signal::derive(move || reading.get().map_or(Reading::Mixed, |pt| {
                    Reading::Uniform(Centimetres::new(pt.in_unit::<Mm>()))
                }))
                on_write=Callback::new(move |cm: Centimetres| {
                    write.run(cm.get().in_unit::<Pt>());
                })
            />
        }
        .into_any(),
        ambre_client_core::MeasureSystem::UsCustomary => view! {
            <LengthField
                property=property(id)
                value=Signal::derive(move || reading.get().map_or(Reading::Mixed, |pt| {
                    Reading::Uniform(Inches::new(pt))
                }))
                on_write=Callback::new(move |inches: Inches| write.run(inches.get()))
            />
        }
        .into_any(),
    }
}

/// Where a shared cell control hands its edit: one write over the cells
/// the view shows (`PROSE-FEAT-397`).
pub(super) fn cell_editor(signals: ProseSignals) -> Callback<CellEdit> {
    Callback::new(move |edit: CellEdit| {
        signals.pick_table_write(match edit {
            CellEdit::Fill(fill) => TableEdit::Fill(fill),
            CellEdit::Borders { preset, pen } => TableEdit::Borders { preset, pen },
            CellEdit::HAlign(align) => TableEdit::HAlign(align),
            CellEdit::VAlign(align) => TableEdit::VAlign(align),
            CellEdit::Merge(MergeGesture::Merge) => TableEdit::Merge(MergeMode::All),
            CellEdit::Merge(MergeGesture::Across) => TableEdit::Merge(MergeMode::Across),
            CellEdit::Merge(MergeGesture::Down) => TableEdit::Merge(MergeMode::Down),
            CellEdit::Merge(MergeGesture::Unmerge) => TableEdit::Unmerge,
        });
    })
}

/// The fill of the cells: the shared fill of the toolkit (`CHROME-641`).
pub(super) fn fill_field(signals: ProseSignals) -> AnyView {
    view! {
        <CellFill
            property=property(CELL_FILL)
            value=Signal::derive(move || {
                Reading::Uniform(signals.cell_reading.get().and_then(|r| r.fill))
            })
            default=Signal::stored(NO_FILL)
            reset_label=ambre_commands::tr!("No fill")
            on_edit=cell_editor(signals)
        />
    }
    .into_any()
}

/// The Cell section: fill, borders, alignments, merge, then padding
/// (`CHROME-651`, `CHROME-640`).
pub(super) fn cell_section(signals: ProseSignals) -> AnyView {
    let on_edit = cell_editor(signals);
    let reading = move || signals.cell_reading.get();
    // The alignment the paragraph of the caret shows, as the paragraph
    // section reads it.
    let h_shown = Signal::derive(move || {
        let align = signals
            .toolbar
            .with(|bar| bar.values.as_ref().and_then(|v| v.align.uniform()));
        match align {
            Some(crate::message::Align::Center) => CellHAlign::Centre,
            Some(crate::message::Align::Right) => CellHAlign::Right,
            Some(crate::message::Align::Justify) => CellHAlign::Justify,
            _ => CellHAlign::Left,
        }
    });
    let v_shown =
        Signal::derive(move || reading().map_or(ambre_core::CellVAlign::Top, |r| r.valign));
    let label = |id| {
        property(id)
            .title
            .pick(&ambre_chrome::language())
            .into_string()
    };
    let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
    let options = [
        (registry::TABLE_MERGE_ACROSS, MergeGesture::Across),
        (registry::TABLE_MERGE_DOWN, MergeGesture::Down),
        (registry::TABLE_UNMERGE, MergeGesture::Unmerge),
    ]
    .into_iter()
    .filter_map(|(id, gesture)| find(id).map(|c| (c, gesture)))
    .collect::<Vec<_>>();
    // A caret in a merged cell may still unmerge it, so the split stays on.
    let merge = find(registry::TABLE_MERGE).map(|main| {
        view! {
            <MergeSplit
                main=main
                options=options
                icon_of=super::icon_of
                availability=Signal::stored(Availability::Enabled)
                arrow=Signal::stored(Availability::Enabled)
                on_edit=on_edit
            />
        }
    });
    view! {
        <Field label=ambre_commands::tr!("Fill")>
            {fill_field(signals)}
        </Field>
        <Field label=ambre_commands::tr!("Borders")>
            <span class="ambre-kit-control" data-reach=Reach::Property(CELL_BORDERS).marker()>
                <BorderGrid line=signals.pen_line colour=signals.pen_colour on_edit=on_edit />
                <BorderColour
                    colour=signals.pen_colour
                    on_pick=Callback::new(move |c| signals.pen_colour.set(c))
                />
                <BorderLineList
                    line=signals.pen_line
                    on_pick=Callback::new(move |l| signals.pen_line.set(l))
                />
            </span>
        </Field>
        <Field label=ambre_commands::tr!("Alignment")>
            <CellHAlignBar
                label=label(CELL_H_ALIGN)
                offered=&H_ALIGNS
                shown=h_shown
                on_edit=on_edit
                reach=Reach::Property(CELL_H_ALIGN)
            />
        </Field>
        <Field label=ambre_commands::tr!("Vertical")>
            <CellVAlignBar
                label=label(CELL_V_ALIGN)
                shown=v_shown
                on_edit=on_edit
                reach=Reach::Property(CELL_V_ALIGN)
            />
        </Field>
        <Field label=ambre_commands::tr!("Merge")>
            {merge}
        </Field>
        <Field label=ambre_commands::tr!("Padding")>
            {length_field(signals, CELL_PADDING, |r| r.padding, TableEdit::Padding)}
        </Field>
    }
    .into_any()
}

/// The Rows and columns section: the Row group and the Column group, then
/// the Size group (`CHROME-643`, `CHROME-650`).
pub(super) fn lines_section(signals: ProseSignals) -> AnyView {
    let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
    let on_command = Callback::new(move |id| signals.format.set(Some(id)));
    let group = |caption, (first, first_words), (second, second_words), delete| {
        let (Some(first), Some(second), Some(delete)) = (find(first), find(second), find(delete))
        else {
            return ().into_any();
        };
        view! {
            <LineGroup
                caption=caption
                inserts=[(first, first_words), (second, second_words)]
                delete=delete
                icon_of=super::icon_of
                on_command=on_command
            />
        }
        .into_any()
    };
    view! {
        {group(
            ambre_commands::words!("Row"),
            (registry::TABLE_INSERT_ABOVE, ambre_commands::words!("Above")),
            (registry::TABLE_INSERT_BELOW, ambre_commands::words!("Below")),
            registry::TABLE_DELETE_ROWS,
        )}
        {group(
            ambre_commands::words!("Column"),
            (registry::TABLE_INSERT_LEFT, ambre_commands::words!(ctxt = "panel_table", "Left")),
            (registry::TABLE_INSERT_RIGHT, ambre_commands::words!(ctxt = "panel_table", "Right")),
            registry::TABLE_DELETE_COLS,
        )}
        <Field label=ambre_commands::tr!("Column width")>
            {length_field(signals, COL_WIDTH, |r| r.col_width, TableEdit::ColWidth)}
        </Field>
        <Field label=ambre_commands::tr!("Row height")>
            {length_field(signals, ROW_HEIGHT, |r| r.row_height, TableEdit::RowHeight)}
        </Field>
        <ActionFlow>{command_button(registry::TABLE_DISTRIBUTE, signals)}</ActionFlow>
    }
    .into_any()
}

/// The Table section: width, place, header rows, the selects, then the
/// delete of the table (`features/ambre-spec-prose-table-configuration.md
/// section 4`).
pub(super) fn table_section(signals: ProseSignals) -> AnyView {
    let place = Signal::derive(move || {
        signals
            .cell_reading
            .get()
            .map_or(Reading::Mixed, |r| Reading::Uniform(Pick::Place(r.place)))
    });
    let places = vec![
        Choice {
            value: Pick::Place(TablePlace::Left),
            label: ambre_commands::tr!(ctxt = "panel_table", "Left"),
            icon: Some(icondata::LuAlignStartVertical),
        },
        Choice {
            value: Pick::Place(TablePlace::Centre),
            label: ambre_commands::tr!(ctxt = "panel_table", "Centre"),
            icon: Some(icondata::LuAlignCenterVertical),
        },
        Choice {
            value: Pick::Place(TablePlace::Right),
            label: ambre_commands::tr!(ctxt = "panel_table", "Right"),
            icon: Some(icondata::LuAlignEndVertical),
        },
    ];
    let repeated = Signal::derive(move || {
        let on = signals
            .cell_reading
            .get()
            .is_some_and(|r| r.header_rows.get() > 0);
        if on { Pressed::On } else { Pressed::Off }
    });
    let repeat = ambre_chrome::commands::find(registry::COMMANDS, registry::TABLE_REPEAT_HEADER)
        .map(|command| {
            let on_command = Callback::new(move |id| signals.format.set(Some(id)));
            view! {
                <ActionButton command=command icon_of=super::icon_of on_command=on_command pressed=Some(repeated) />
            }
        });
    let selects = [
        registry::TABLE_SELECT_ROW,
        registry::TABLE_SELECT_COL,
        registry::TABLE_SELECT_TABLE,
    ]
    .into_iter()
    .filter_map(|id| command_button(id, signals))
    .collect_view();
    let delete = ambre_chrome::commands::find(registry::COMMANDS, registry::TABLE_DELETE).map(|c| {
        let on_command = Callback::new(move |id| signals.format.set(Some(id)));
        view! { <ActionButton command=c icon_of=super::icon_of on_command=on_command face=ActionFace::Icon /> }
    });
    view! {
        <Field label=ambre_commands::tr!("Width")>
            {length_field(signals, TABLE_WIDTH, |r| r.table_width, |pt| TableEdit::Width(Some(pt)))}
            <IconButton
                icon=icondata::LuMoveHorizontal
                label=ambre_commands::tr!("Full width")
                reach=Some(Reach::Property(TABLE_WIDTH))
                on_press=Callback::new(move |()| signals.pick_table_write(TableEdit::Width(None)))
            />
        </Field>
        <Field label=ambre_commands::tr!("Place")>
            <Segmented
                property=property(TABLE_PLACE)
                choices=places
                value=place
                on_write=Callback::new(move |pick| {
                    if let Pick::Place(place) = pick {
                        signals.pick_table_write(TableEdit::Place(place));
                    }
                })
            />
        </Field>
        <ActionFlow>{repeat}</ActionFlow>
        <ActionFlow>{selects}</ActionFlow>
        <ActionFlow>{delete}</ActionFlow>
    }
    .into_any()
}
