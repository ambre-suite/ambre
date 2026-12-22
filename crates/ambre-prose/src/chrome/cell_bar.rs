//! The bar over a selection of cells
//! (`features/ambre-spec-prose-table-configuration.md section 4`, the context
//! bar).
//!
//! It is the shared format bar, as the text bar is. Each entry is a control
//! of the Cell or the Rows and columns section (`CHROME-208`). The fill, the
//! grid of borders and merge come first (`PROSE-UI-430`). A row below, a
//! column to the right and the delete of the rows follow.

use ambre_chrome::FormatBar;
use ambre_chrome::cell::BorderGrid;
use ambre_chrome::commands::Reach;
use ambre_core::{Css, Point, Px};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel_table::{cell_editor, command_button, fill_field};
use crate::ui::commands as registry;
use crate::ui::panel_table::CELL_BORDERS;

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
    .filter_map(|id| command_button(id, signals))
    .collect_view();
    view! {
        <div class="ambre-prose-format-bar ambre-prose-cell-bar" data-field="closed">
            <FormatBar anchor=anchor cover=cover>
                {fill_field(signals)}
                <span class="ambre-kit-control" data-reach=Reach::Property(CELL_BORDERS).marker()>
                    <BorderGrid line=signals.pen_line colour=signals.pen_colour on_edit=on_edit />
                </span>
                {command_button(registry::TABLE_MERGE, signals)}
                <span class="ambre-format-sep" aria-hidden="true"></span>
                {lines}
            </FormatBar>
        </div>
    }
    .into_any()
}
