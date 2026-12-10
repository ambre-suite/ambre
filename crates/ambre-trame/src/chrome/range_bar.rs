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
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use super::style::StyleState;
use crate::message::StylePatch;
use crate::ui::commands as registry;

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
    // A command button with the glyph, the name and the chord its command
    // declares (`UI-THREAD-019`).
    let command = move |id: StaticKey<Commands>, pressed: Option<Signal<Pressed>>| {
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
    };
    move || {
        // The bar ends 10 px above the range, as the mockup hangs it
        // (`CHROME-326`).
        let at = super::handler::client_anchor(Some(anchor.get()?.at));
        let at = ambre_core::Point::new(at.x, at.y - RANGE_BAR_GAP);
        let merge = move || {
            let id = match style.merged.get() {
                crate::message::Merge::Single => registry::MERGE,
                crate::message::Merge::Merged => registry::UNMERGE,
            };
            command(id, None)
        };
        // One list of erased views: the bar adds no nested view type of its
        // own (`CHROME-246`).
        let bold = Signal::derive(move || Pressed::from_bool(style.bold.get().as_bool()));
        let caption = (
            icondata::LuPercent,
            ambre_commands::tr!("Format", "Format").to_owned(),
        );
        let controls: Vec<AnyView> = vec![
            command(registry::BOLD, Some(bold)).into_any(),
            super::panel::fill(style, theme, on_style),
            super::panel::number_format(style, on_style, Some(caption)),
            view! { <span class="ambre-format-sep" aria-hidden="true"></span> }.into_any(),
            merge.into_any(),
            command(registry::SORT_RANGE_ASC, None).into_any(),
        ];
        // The wrapper lets a phone hide the bar: the quick sheet carries its
        // entries there (`CHROME-477`).
        Some(view! {
            <div class="ambre-range-bar">
                <FormatBar anchor=at>{controls}</FormatBar>
            </div>
        })
    }
}

/// The entries of the quick sheet of a phone: the entries of the range bar,
/// with merge or unmerge as the active cell reads (`CHROME-474`). A property
/// has no glyph in its table, so the entry takes the glyph the bar draws.
pub fn quick_entries(style: StyleState) -> Signal<Vec<ambre_chrome::QuickEntry>> {
    Signal::derive(move || {
        let hidden = match style.merged.get() {
            crate::message::Merge::Single => registry::UNMERGE,
            crate::message::Merge::Merged => registry::MERGE,
        };
        crate::ui::panel::BAR
            .iter()
            .filter(|&&reach| reach != Reach::Command(hidden))
            .filter_map(|&reach| match reach {
                Reach::Command(id) => {
                    ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
                        ambre_chrome::QuickEntry {
                            reach,
                            title: c.title,
                            icon: super::icons::of(c),
                        }
                    })
                }
                // A property takes the short name and the glyph the bar
                // draws, as the mockup's chips read `Fill` and `Format`.
                Reach::Property(id) => {
                    ambre_chrome::commands::find_property(crate::ui::panel::PROPERTIES, id).map(
                        |_| {
                            let fill = id == crate::ui::panel::FILL;
                            ambre_chrome::QuickEntry {
                                reach,
                                title: if fill {
                                    ambre_commands::words!("Fill", "Remplissage")
                                } else {
                                    ambre_commands::words!("Format", "Format")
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
