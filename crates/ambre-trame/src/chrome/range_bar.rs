// ambre-trame/src/chrome/range_bar.rs
// ============================================================================
// The range bar: the format bar of the sheet over a selection of two cells or
// more (`ambre-spec-shell.md` section 2, `CHROME-236`), wasm-only.
//
// It is the shared `FormatBar` of Prose, so the three applications draw one
// bar. It lists the entries of the mockup's range bar: bold, the fill, the
// `Format` list, a rule, merge and the ascending sort (`CHROME-246`). Bold,
// merge and the sort go through the shared command path, as the context
// panel sends them. The fill and the number format emit a
// `StylePatch`, as the cells section does. Each entry is a control the panel
// shows for a range (`CHROME-208`), and `ui::panel::BAR` declares the list.
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{FormatBar, IconButton, Pressed};
use ambre_core::Flag as _;
use ambre_core::{Commands, Point, Px, StaticKey};
use leptos::prelude::*;

use super::style::StyleState;
use crate::message::StylePatch;
use crate::ui::commands as registry;
use crate::ui::panel::{BarOver, RangeBarAnchor};

/// The room between the bottom of the range bar and the top edge of the
/// range, as the mockup's `.near` leaves it.
const RANGE_BAR_GAP: ambre_core::Px<ambre_core::Css> = ambre_core::Px::<ambre_core::Css>::new(10.0);

/// The range bar over the published anchor. `None` draws nothing.
#[component]
pub fn RangeBar(
    /// Where the bar sits, in view pixels, as the sheet view publishes it.
    anchor: RwSignal<Option<crate::ui::panel::RangeBarAnchor>>,
    /// The style of the active cell, which the controls read.
    style: StyleState,
    /// The light or dark theme, for the default of the fill.
    theme: RwSignal<ambre_canvas::Theme>,
    /// The shared command sink.
    on_command: Callback<StaticKey<Commands>>,
    /// The style patch sink.
    on_style: Callback<StylePatch>,
) -> impl IntoView {
    let command = move |id, pressed| command_button(id, pressed, on_command);
    // The bar ends 10 px above the range, as the mockup hangs it
    // (`CHROME-326`).
    let at = Memo::new(move |_| {
        let bar = anchor.get().filter(|bar| bar.over == BarOver::Range)?;
        let at = super::handler::client_anchor(Some(bar.at));
        Some(ambre_core::Point::new(at.x, at.y - RANGE_BAR_GAP))
    });
    let controls = move || {
        let merge = move || command(registry::merge_command(style.merged.get()), None);
        // One list of erased views: the bar adds no nested view type of its
        // own (`CHROME-246`).
        let bold = Signal::derive(move || Pressed::from_bool(style.bold.get().as_bool()));
        let caption = (
            icondata::LuPercent,
            ambre_commands::tr!("Format").to_owned(),
        );
        let controls: Vec<AnyView> = vec![
            command(registry::BOLD, Some(bold)).into_any(),
            super::panel::fill(style, theme, on_style),
            super::panel::number_format(style, on_style, Some(caption), None),
            view! { <span class="ambre-format-sep" aria-hidden="true"></span> }.into_any(),
            merge.into_any(),
            command(registry::SORT_RANGE_ASC, None).into_any(),
        ];
        controls
    };
    // The wrapper lets a phone hide the bar: the quick sheet carries its
    // entries there (`CHROME-477`).
    view! {
        <ambre_chrome::Show when=move || at.get().is_some()>
            <div class="ambre-range-bar">
                <FormatBar anchor=held(at) sides=canvas_sides(anchor)>{controls()}</FormatBar>
            </div>
        </ambre_chrome::Show>
    }
}

/// The sides of the canvas `anchor` stands on: a bar covers no panel beside it
/// (`CHROME-705`).
pub(super) fn canvas_sides(
    anchor: RwSignal<Option<RangeBarAnchor>>,
) -> Signal<ambre_chrome::BarSides> {
    Signal::derive(move || {
        let right = anchor.get().map(|bar| bar.right).unwrap_or_default();
        let side = |x| super::handler::client_anchor(Some(Point::new(x, Px::ZERO))).x;
        ambre_chrome::BarSides {
            left: side(Px::ZERO),
            right: side(right),
        }
    })
}

/// The point of a bar that shows. The bar leaves the page when `at` holds
/// none, so the point of then is never drawn.
pub(super) fn held(
    at: Memo<Option<ambre_core::Point<ambre_core::Px<ambre_core::Css>>>>,
) -> Signal<ambre_core::Point<ambre_core::Px<ambre_core::Css>>> {
    Signal::derive(move || at.get().unwrap_or_default())
}

/// A command button with the glyph, the name and the chord its command
/// declares (`UI-THREAD-019`).
pub(super) fn command_button(
    id: StaticKey<Commands>,
    pressed: Option<Signal<Pressed>>,
    on_command: Callback<StaticKey<Commands>>,
) -> Option<impl IntoView> {
    ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
        let label = c.title.pick(&ambre_chrome::language()).into_string();
        let icon = super::icons::of(c).unwrap_or(icondata::LuSquare);
        view! {
            <IconButton
                icon=icon
                label=label
                chord=c.chord()
                pressed=pressed
                size=ambre_chrome::ControlSize::Large
                reach=Some(Reach::Command(id))
                on_press=Callback::new(move |()| on_command.run(id))
            />
        }
    })
}

/// The entry of the quick sheet that runs the command `id`.
fn quick_command(id: StaticKey<Commands>) -> Option<ambre_chrome::QuickEntry> {
    ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| ambre_chrome::QuickEntry {
        reach: Reach::Command(id),
        title: c.title,
        icon: super::icons::of(c),
    })
}

/// Whether the sheet holds a selection, as a phone reads it: a range of cells
/// or a chart. A lone cell is the cursor (`CHROME-268`, `TRAME-UI-377`).
pub fn selection_held(
    cells: RwSignal<crate::ui::panel::PanelSelection>,
    data: super::DataSignals,
) -> ambre_chrome::Selection {
    if cells.with(|cells| cells.cells.get() > 1) || data.object.with(Option::is_some) {
        ambre_chrome::Selection::Held
    } else {
        ambre_chrome::Selection::Empty
    }
}

/// The entries of the quick sheet of a phone (`CHROME-474`). Over a selected
/// chart they are those of its bar, and over cells those of the range bar
/// (`TRAME-UI-377`).
pub fn quick_entries(
    style: StyleState,
    data: super::DataSignals,
) -> Signal<Vec<ambre_chrome::QuickEntry>> {
    let cells = range_entries(style);
    let chart = Memo::new(move |_| data.object.with(Option::is_some));
    let picture = super::picture_panel::picture_selected(data);
    Signal::derive(move || {
        if !chart.get() {
            return cells.get();
        }
        let bar: &[Reach] = if picture.get() {
            &crate::ui::picture_panel::PICTURE_BAR
        } else {
            &crate::ui::chart_commands::CHART_BAR
        };
        bar.iter()
            .filter_map(|&reach| match reach {
                Reach::Command(id) => quick_command(id),
                Reach::Property(_) => Some(ambre_chrome::QuickEntry {
                    reach,
                    title: ambre_commands::words!("Chart"),
                    icon: Some(icondata::LuChartColumn),
                }),
            })
            .collect()
    })
}

/// The entries of the range bar: the entries of the range bar,
/// with merge or unmerge as the active cell reads (`CHROME-474`). A property
/// has no glyph in its table, so the entry takes the glyph the bar draws.
fn range_entries(style: StyleState) -> Signal<Vec<ambre_chrome::QuickEntry>> {
    Signal::derive(move || {
        let hidden = match style.merged.get() {
            crate::message::Merge::Single => registry::UNMERGE,
            crate::message::Merge::Merged => registry::MERGE,
        };
        crate::ui::panel::BAR
            .iter()
            .filter(|&&reach| reach != Reach::Command(hidden))
            .filter_map(|&reach| match reach {
                Reach::Command(id) => quick_command(id),
                // A property takes the short name and the glyph the bar
                // draws, as the mockup's chips read `Fill` and `Format`.
                Reach::Property(id) => {
                    ambre_chrome::commands::find_property(crate::ui::panel::PROPERTIES, id).map(
                        |_| {
                            let fill = id == crate::ui::panel::FILL;
                            ambre_chrome::QuickEntry {
                                reach,
                                title: if fill {
                                    ambre_commands::words!("Fill")
                                } else {
                                    ambre_commands::words!("Format")
                                },
                                icon: Some(if fill {
                                    icondata::LuPaintBucket
                                } else {
                                    icondata::LuPercent
                                }),
                            }
                        },
                    )
                }
            })
            .collect()
    })
}
