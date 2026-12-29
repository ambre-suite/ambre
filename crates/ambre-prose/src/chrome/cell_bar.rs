//! The bar over a selection of cells
//! (`features/ambre-spec-prose-table-configuration.md section 4`, the context
//! bar).
//!
//! It is the shared format bar, as the text bar is. Each entry is a control
//! of the Cell or the Rows and columns section (`CHROME-208`). The fill, the
//! grid of borders and merge come first (`PROSE-UI-478`). A row below, a
//! column to the right and the delete of the rows follow.

use ambre_chrome::FormatBar;
use ambre_chrome::cell::BorderGrid;
use ambre_chrome::commands::Reach;
use ambre_core::Flag as _;
use ambre_core::{Commands, Css, Point, Px, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel_table::{cell_editor, fill_field};
use crate::ui::commands as registry;
use crate::ui::panel_table::CELL_BORDERS;

/// The button of a command in the bar: its glyph alone, as the bar over a text
/// draws its marks. The tooltip holds the name.
fn bar_button(id: StaticKey<Commands>, signals: ProseSignals) -> Option<impl IntoView> {
    let command = ambre_chrome::commands::find(registry::COMMANDS, id)?;
    Some(view! {
        <ambre_chrome::CommandButton
            command=command
            icon=super::icon_of(command)
            on_command=Callback::new(move |id| signals.format.set(Some(id)))
            size=ambre_chrome::ControlSize::Large
            look=ambre_chrome::IconLook::Ghost
        />
    })
}

/// The bar over the cells, at `anchor` on the page.
pub(super) fn cell_bar(
    signals: ProseSignals,
    anchor: Point<Px<Css>>,
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> AnyView {
    let on_edit = cell_editor(signals);
    let lines = [
        registry::TABLE_INSERT_BELOW,
        registry::TABLE_INSERT_RIGHT,
        registry::TABLE_DELETE_ROWS,
    ]
    .into_iter()
    .filter_map(|id| bar_button(id, signals))
    .collect_view();
    view! {
        <div class="ambre-prose-format-bar ambre-prose-cell-bar" data-field="closed">
            <FormatBar anchor=anchor cover=cover>
                {fill_field(signals)}
                <span class="ambre-kit-control" data-reach=Reach::Property(CELL_BORDERS).marker()>
                    <BorderGrid line=signals.pen_line colour=signals.pen_colour on_edit=on_edit />
                </span>
                {bar_button(registry::TABLE_MERGE, signals)}
                <span class="ambre-format-sep" aria-hidden="true"></span>
                {lines}
            </FormatBar>
        </div>
    }
    .into_any()
}

/// Whether the quick sheet of a phone shows: over a selection of cells
/// alone (`PROSE-UI-480`). A caret keeps the text bar.
pub fn quick_focus(signals: ProseSignals) -> Signal<ambre_chrome::Selection> {
    Signal::derive(move || {
        ambre_chrome::Selection::from_bool(signals.cell_bar.with(Option::is_some))
    })
}

/// The entries of the quick sheet over a selection of cells
/// (`PROSE-UI-480`). They are the entries of the bar over them, each with
/// its glyph and its name.
#[must_use]
pub fn quick_entries() -> Vec<ambre_chrome::QuickEntry> {
    crate::ui::panel::CELL_BAR
        .iter()
        .filter_map(|&reach| match reach {
            Reach::Command(id) => {
                ambre_chrome::commands::find(registry::COMMANDS, id).map(|command| {
                    ambre_chrome::QuickEntry {
                        reach,
                        title: command.title,
                        icon: super::icon_of(command),
                    }
                })
            }
            // A property takes the short name and the glyph the bar draws.
            Reach::Property(id) => {
                let fill = id == crate::ui::panel_table::CELL_FILL;
                Some(ambre_chrome::QuickEntry {
                    reach,
                    title: if fill {
                        ambre_commands::words!("Fill")
                    } else {
                        ambre_commands::words!("Borders")
                    },
                    icon: Some(if fill {
                        icondata::LuPaintBucket
                    } else {
                        icondata::LuGrid3x3
                    }),
                })
            }
        })
        .collect()
}
