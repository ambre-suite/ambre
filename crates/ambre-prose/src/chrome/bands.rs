//! The controls of a header and a footer. They are the frame over the page,
//! the menu of the creation bar, the section of the panel and the phone bar
//! (`features/ambre-spec-prose-headers-footers.md section 4`).
//!
//! These surfaces show what the view published and hand it one pick. They
//! decide nothing, so they hold no state of their own.

use ambre_chrome::{ActionFlow, Choice, CreationSlot, Field, Segmented, Switch};
use ambre_commands::{Reach, Reading};
use ambre_core::{Commands, Px, StaticKey, View};
use leptos::prelude::*;

use super::{ProseSignals, icon_of};
use crate::message::{Align, BandState, DateFieldFormat, FirstPage, HeaderField};
use crate::ui::band::{BandPick, BandSide};
use crate::ui::commands::{BAND_MENU, COMMANDS, INSERT_PICTURE, INSERT_SEPARATOR};
use crate::ui::paint::{DARK_GROUND_SHEET, PAPER};
use crate::ui::panel;
use crate::ui::table_picker::NO_BLOCK_IN_A_BAND;

/// The fields a band takes, in the order the panel offers them.
const FIELDS: [HeaderField; 4] = [
    HeaderField::PageNumber,
    HeaderField::PageCount,
    HeaderField::Date(DateFieldFormat::Long),
    HeaderField::Title,
];

/// The name of a field, in the interface language.
fn field_name(field: HeaderField) -> &'static str {
    match field {
        HeaderField::PageNumber => ambre_commands::tr!("Page number"),
        HeaderField::PageCount => ambre_commands::tr!("Page count"),
        HeaderField::Date(_) => ambre_commands::tr!("Date"),
        HeaderField::Title => ambre_commands::tr!("Title"),
    }
}

/// One text button that hands the view `pick`.
fn pick_button(signals: ProseSignals, label: &'static str, pick: BandPick) -> AnyView {
    view! {
        <button
            class="ambre-icon-button ambre-action ambre-action-text ambre-action-bare"
            data-reach=Reach::Property(panel::BAND_FIELD).marker()
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| signals.band_pick.set(Some(pick))
        >
            {label}
        </button>
    }
    .into_any()
}

/// A colour of the paper as the style sheet reads it. The painter declares
/// the paper, so the veil over a body has the colour of the sheet under it.
fn hex(colour: ambre_draw::Color) -> String {
    let [r, g, b, _] = colour.to_rgba8().to_u8_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The frame around the band the user writes in, its label and the hint of
/// an empty one (`PROSE-UI-605`, `PROSE-UI-606`). The canvas clips it, and
/// the pointer passes through it.
#[component]
pub fn ProseBandFrame(signals: ProseSignals) -> impl IntoView {
    let label = Memo::new(move |_| signals.band.get().map(|focus| focus.label()));
    let px = |length: Px<View>| format!("{}px", length.get());
    let frame = move || signals.band_frame.get();
    move || {
        let label = label.get()?;
        let origin = move || signals.canvas_origin.get();
        let hint = move || {
            let frame = frame()?;
            let (at, tall) = frame.hint?;
            Some(view! {
                <span
                    class="ambre-prose-band-hint"
                    style:left=px(at.x)
                    style:top=px(at.y)
                    style:line-height=px(tall)
                    style:font-size=px(tall * 0.75)
                >
                    {frame.focus.hint()}
                </span>
            })
        };
        Some(view! {
            <div
                class="ambre-prose-band"
                style=("--prose-sheet", hex(PAPER.sheet))
                style=("--prose-sheet-dark", hex(DARK_GROUND_SHEET))
                style=("--prose-ink", hex(PAPER.ink))
                style:left=move || format!("{}px", origin().x.get())
                style:top=move || format!("{}px", origin().y.get())
                style:width=move || frame().map(|f| px(f.canvas.0))
                style:height=move || frame().map(|f| px(f.canvas.1))
            >
                {move || {
                    let bodies = frame().map(|f| f.bodies).unwrap_or_default();
                    bodies
                        .into_iter()
                        .map(|(at, (width, height))| {
                            view! {
                                <i
                                    class="ambre-prose-band-veil"
                                    style:left=px(at.x)
                                    style:top=px(at.y)
                                    style:width=px(width)
                                    style:height=px(height)
                                ></i>
                            }
                        })
                        .collect_view()
                }}
                <div
                    class="ambre-prose-band-frame"
                    style:left=move || frame().map(|f| px(f.at.x))
                    style:top=move || frame().map(|f| px(f.at.y))
                    style:width=move || frame().map(|f| px(f.size.0))
                    style:height=move || frame().map(|f| px(f.size.1))
                >
                    <span class="ambre-prose-band-label" role="status">{label}</span>
                </div>
                {hint}
            </div>
        })
    }
}

/// Why an entry of the creation bar is off while a band holds the caret
/// (`PROSE-UI-610`). `None` for one that runs.
pub fn creation_off(signals: ProseSignals) -> Callback<StaticKey<Commands>, Option<&'static str>> {
    Callback::new(move |id| {
        let blocks = [INSERT_PICTURE, INSERT_SEPARATOR].contains(&id);
        (blocks && signals.band.with(Option::is_some))
            .then(|| ambre_commands::shown(&NO_BLOCK_IN_A_BAND))
    })
}

/// The Header and footer entry of the creation bar: one menu that holds the
/// three commands, and nothing in the place of the other two.
pub fn band_entries(run: Callback<StaticKey<Commands>>) -> Vec<CreationSlot> {
    BAND_MENU
        .into_iter()
        .map(|command| CreationSlot {
            command,
            view: ViewFn::from(move || {
                (command == BAND_MENU[0]).then(|| band_menu(run).into_any())
            }),
        })
        .collect()
}

fn band_menu(run: Callback<StaticKey<Commands>>) -> impl IntoView {
    let commands: Vec<_> = BAND_MENU
        .into_iter()
        .filter_map(|id| ambre_commands::find(COMMANDS, id))
        .collect();
    view! {
        <ambre_chrome::CreationMenu
            icon=icondata::LuPanelTop
            label=ambre_commands::tr!("Header and footer")
            commands=commands
            resolve=icon_of
            run=run
        />
    }
}

/// The section of the band that holds the caret: its alignment and its
/// fields (`PROSE-UI-608`, `PROSE-UI-612`). A band is one line, so it offers
/// no justified text.
pub(super) fn band_section(signals: ProseSignals) -> AnyView {
    let align = |value, label| Choice {
        value,
        label,
        icon: None,
    };
    let fields = FIELDS
        .map(|field| pick_button(signals, field_name(field), BandPick::Field(field)))
        .collect_view();
    view! {
        <div class="ambre-prose-chips ambre-prose-band-align">
            <Segmented
                property=panel::property(panel::ALIGN)
                choices=vec![
                    align(Align::Left, ambre_commands::tr!("Left")),
                    align(Align::Center, ambre_commands::tr!("Centre")),
                    align(Align::Right, ambre_commands::tr!("Right")),
                ]
                value=Signal::derive(move || {
                    signals.band.get().map_or(Reading::Mixed, |band| Reading::Uniform(band.align))
                })
                on_write=Callback::new(move |a| signals.band_pick.set(Some(BandPick::Align(a))))
            />
        </div>
        <Field label=ambre_commands::tr!("Insert")>
            <ActionFlow>{fields}</ActionFlow>
        </Field>
    }
    .into_any()
}

/// The three switches of the Page section: the header, the footer and the
/// bands of the first page (`PROSE-UI-616`).
pub(super) fn band_switches(signals: ProseSignals) -> AnyView {
    let side = move |property, side: BandSide| {
        view! {
            <Switch
                property=panel::property(property)
                on=Signal::derive(move || {
                    signals.bands.with(|bands| match side {
                        BandSide::Header => bands.header_enabled.is_on(),
                        BandSide::Footer => bands.footer_enabled.is_on(),
                    })
                })
                on_turn=Callback::new(move |on| {
                    let shown = if on { BandState::On } else { BandState::Off };
                    signals.band_pick.set(Some(BandPick::Side(side, shown)));
                })
            />
        }
    };
    view! {
        {side(panel::HEADER_SHOWN, BandSide::Header)}
        {side(panel::FOOTER_SHOWN, BandSide::Footer)}
        <Switch
            property=panel::property(panel::FIRST_PAGE)
            on=Signal::derive(move || signals.bands.with(|bands| bands.different_first_page.has_own()))
            on_turn=Callback::new(move |on| {
                let first_page = if on { FirstPage::OwnBands } else { FirstPage::SameAsRest };
                signals.band_pick.set(Some(BandPick::FirstPage(first_page)));
            })
        />
    }
    .into_any()
}

/// The controls of the phone bar while a band holds the caret: three fields,
/// the next alignment and the way back (`PROSE-UI-617`).
pub(super) fn phone_controls(signals: ProseSignals) -> AnyView {
    let fields = FIELDS[..3]
        .iter()
        .map(|&field| pick_button(signals, field_name(field), BandPick::Field(field)))
        .collect_view();
    let turn = move |_| {
        let next = match signals.band.get_untracked().map(|band| band.align) {
            Some(Align::Left) => Align::Center,
            Some(Align::Center) => Align::Right,
            _ => Align::Left,
        };
        signals.band_pick.set(Some(BandPick::Align(next)));
    };
    view! {
        {fields}
        <button
            class="ambre-icon-button ambre-action ambre-action-text ambre-action-bare"
            data-reach=Reach::Property(panel::ALIGN).marker()
            on:mousedown=move |ev| ev.prevent_default()
            on:click=turn
        >
            {ambre_commands::tr!("Alignment")}
        </button>
        <span class="ambre-prose-text-bar-grow"></span>
        {pick_button(signals, ambre_commands::tr!(ctxt = "panel_style_edit", "Done"), BandPick::Leave)}
    }
    .into_any()
}
