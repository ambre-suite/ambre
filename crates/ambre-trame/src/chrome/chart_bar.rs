//! The bar above the selected chart or picture, wasm-only (`TRAME-UI-376`): the
//! format bar every application shares.

use ambre_chrome::{FORMAT_BAR_LIFT, FormatBar};
use ambre_core::{Commands, Css, Point, Px, StaticKey};
use leptos::prelude::*;

use super::DataSignals;
use super::chart_panel::{Wires, kind_picker};
use super::range_bar::{canvas_sides, command_button, held};
use crate::message::TrameCommand;
use crate::ui::commands::{COPY_CHART_PICTURE, DELETE_CHART, DELETE_PICTURE, DUPLICATE_PICTURE};
use crate::ui::panel::{BarOver, RangeBarAnchor};

/// The room between the bar and the edge of the chart, as the mockup leaves it.
const CHART_BAR_GAP: Px<Css> = Px::<Css>::new(12.0);

/// The bar at the published anchor. Nothing over cells.
#[component]
pub fn ChartBar(
    anchor: RwSignal<Option<RangeBarAnchor>>,
    data: DataSignals,
    theme: RwSignal<ambre_canvas::Theme>,
    /// Where a change of the chart goes.
    on_data: Callback<TrameCommand>,
    /// The shared command sink.
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let wires = Wires {
        object: data.object,
        theme,
        on_data,
    };
    let of_picture = super::picture_panel::picture_selected(data);
    let at = Memo::new(move |_| {
        let bar = anchor.get()?;
        let edge = super::handler::client_anchor(Some(bar.at));
        // The shared bar hangs its whole height above the point it is given.
        let y = match bar.over {
            BarOver::Range => return None,
            BarOver::ChartTop => edge.y - CHART_BAR_GAP,
            BarOver::ChartFoot => edge.y + CHART_BAR_GAP + FORMAT_BAR_LIFT,
        };
        Some(Point::new(edge.x, y))
    });
    view! {
        <ambre_chrome::Show when=move || at.get().is_some()>
            <div class="ambre-range-bar ambre-chart-bar">
                <FormatBar anchor=held(at) sides=canvas_sides(anchor)>
                    <ambre_chrome::Show when=move || !of_picture.get()>
                        {kind_picker(wires)}
                        <span class="ambre-format-sep" aria-hidden="true"></span>
                        {command_button(COPY_CHART_PICTURE, None, on_command)}
                        {command_button(DELETE_CHART, None, on_command)}
                    </ambre_chrome::Show>
                    <ambre_chrome::Show when=move || of_picture.get()>
                        {command_button(DUPLICATE_PICTURE, None, on_command)}
                        {command_button(DELETE_PICTURE, None, on_command)}
                    </ambre_chrome::Show>
                </FormatBar>
            </div>
        </ambre_chrome::Show>
    }
}
