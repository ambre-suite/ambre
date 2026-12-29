//! The controls of a section: a menu of the creation bar, a part of the
//! panel and the names over the pages (`features/ambre-spec-prose-sections.md section 4`).
//!
//! These surfaces show what the view published and hand it one pick. They
//! decide nothing, so they hold no state of their own.

use ambre_chrome::{Choice, CreationSlot, Field, Segmented, Stepper, Switch};
use ambre_commands::Reading;
use ambre_core::{Bounded, Commands, StaticKey};
use leptos::prelude::*;

use super::overlay::{Shape, overlay, overlay_box};
use super::panel::{Pick, prop};
use super::{ProseSignals, icon_of};
use crate::message::{PageNumbering, PageStart, SectionBands};
use crate::ui::commands::{BREAK_MENU, COMMANDS};
use crate::ui::panel;
use crate::ui::section::{PageReach, SectionPick, SectionShown};

/// The break entry of the creation bar: one menu that holds the two breaks,
/// and nothing in the place of the second (`PROSE-UI-770`).
pub fn break_entries(run: Callback<StaticKey<Commands>>) -> Vec<CreationSlot> {
    BREAK_MENU
        .into_iter()
        .map(|command| CreationSlot {
            command,
            view: ViewFn::from(move || {
                (command == BREAK_MENU[0]).then(|| {
                    let commands: Vec<_> = BREAK_MENU
                        .into_iter()
                        .filter_map(|id| ambre_commands::find(COMMANDS, id))
                        .collect();
                    view! {
                        <ambre_chrome::CreationMenu
                            icon=icondata::LuFilePlus
                            label=ambre_commands::tr!("Breaks")
                            named=commands.first().copied()
                            commands=commands
                            resolve=icon_of
                            run=run
                        />
                    }
                    .into_any()
                })
            }),
        })
        .collect()
}

fn pick(signals: ProseSignals, pick: SectionPick) {
    signals.section_pick.set(Some(pick));
}

/// One choice between two answers of the section, in words.
fn two_ways(
    property: &'static ambre_chrome::commands::Property,
    choices: [(Pick, &'static str); 2],
    value: Signal<Reading<Pick>>,
    on_write: Callback<Pick>,
) -> AnyView {
    let choices = choices
        .map(|(value, label)| Choice {
            value,
            label,
            icon: None,
        })
        .to_vec();
    view! {
        <div class="ambre-prose-chips">
            <Segmented property=property choices=choices value=value on_write=on_write />
        </div>
    }
    .into_any()
}

/// What the controls of the page change, in a document of several sections
/// (`PROSE-UI-764`).
pub(super) fn reach_choice(signals: ProseSignals) -> AnyView {
    let several = Memo::new(move |_| signals.section.with(Option::is_some));
    let value = Signal::derive(move || {
        let reach = signals
            .section
            .with(|section| section.map(|section| section.reach));
        Reading::Uniform(Pick::Reach(reach.unwrap_or_default()))
    });
    (move || {
        several.get().then(|| {
            let choices = [
                (
                    Pick::Reach(PageReach::Section),
                    ambre_commands::tr!("This section"),
                ),
                (
                    Pick::Reach(PageReach::Document),
                    ambre_commands::tr!("Whole document"),
                ),
            ];
            let write = Callback::new(move |chosen: Pick| {
                if let Pick::Reach(reach) = chosen {
                    pick(signals, SectionPick::Reach(reach));
                }
            });
            view! {
                <Field label=ambre_commands::tr!("Applies to")>
                    {two_ways(prop(panel::SECTION_REACH), choices, value, write)}
                </Field>
            }
        })
    })
    .into_any()
}

/// The switches of the header and the footer. A later section says first
/// whether it repeats those of the one before (`PROSE-UI-765`), then how it
/// numbers its pages (`PROSE-UI-766`).
pub(super) fn bands_and_numbers(signals: ProseSignals) -> AnyView {
    let later = Memo::new(move |_| {
        signals
            .section
            .get()
            .filter(|section: &SectionShown| !section.is_first())
    });
    let is_later = Memo::new(move |_| later.with(Option::is_some));
    let repeats = Memo::new(move |_| {
        later.with(|section| section.is_some_and(|s| s.bands == SectionBands::AsBefore))
    });
    view! {
        {move || is_later.get().then(|| same_as_before(signals, later, repeats))}
        {move || (!repeats.get()).then(|| super::bands::band_switches(signals))}
        {move || is_later.get().then(|| page_numbers(signals, later))}
    }
    .into_any()
}

fn same_as_before(
    signals: ProseSignals,
    section: Memo<Option<SectionShown>>,
    repeats: Memo<bool>,
) -> AnyView {
    let label = move || {
        let before = section.with(|s| s.map_or(1, |s| s.number.get().saturating_sub(1)));
        ambre_commands::trf!("The header and the footer of section {}", before)
    };
    view! {
        <Switch
            property=prop(panel::SECTION_BANDS)
            on=repeats
            on_turn=Callback::new(move |on| {
                let bands = if on { SectionBands::AsBefore } else { SectionBands::Own };
                pick(signals, SectionPick::Bands(bands));
            })
        />
        <Show when=move || repeats.get()>
            <p class="ambre-prose-hint">{label}</p>
        </Show>
    }
    .into_any()
}

fn page_numbers(signals: ProseSignals, section: Memo<Option<SectionShown>>) -> AnyView {
    // The number a step counts from.
    let start = move || match section.get_untracked() {
        Some(SectionShown {
            numbers: PageNumbering::From(start),
            ..
        }) => u32::from(start.get()),
        Some(section) => section.first_number.get(),
        None => 1,
    };
    let from = move |number: u32| {
        let start = Bounded::<PageStart>::saturating_from(i64::from(number));
        pick(signals, SectionPick::Numbers(PageNumbering::From(start)));
    };
    let starts = Memo::new(move |_| match section.get().map(|s| s.numbers) {
        Some(PageNumbering::From(start)) => Some(start.get()),
        Some(PageNumbering::Continue) | None => None,
    });
    let choices = [
        (
            Pick::Numbers(PageNumbering::Continue),
            ambre_commands::tr!("Continue"),
        ),
        (Pick::StartAt, ambre_commands::tr!("Start at")),
    ];
    let value = Signal::derive(move || {
        Reading::Uniform(match starts.get() {
            Some(_) => Pick::StartAt,
            None => Pick::Numbers(PageNumbering::Continue),
        })
    });
    let write = Callback::new(move |chosen: Pick| match chosen {
        Pick::Numbers(numbers) => pick(signals, SectionPick::Numbers(numbers)),
        Pick::StartAt => from(1),
        _ => {}
    });
    let is_set = Memo::new(move |_| starts.with(Option::is_some));
    view! {
        <Field label=ambre_commands::tr!("Page numbers")>
            {two_ways(prop(panel::SECTION_NUMBERS), choices, value, write)}
        <Show when=move || is_set.get()>
            <Stepper
                label=super::panel::label_of(panel::SECTION_START)
                text=Signal::derive(move || starts.get().map(|number| number.to_string()))
                unit=""
                on_step=Callback::new(move |step: ambre_chrome::Step| {
                    let held = start();
                    from(match step {
                        ambre_chrome::Step::Up => held.saturating_add(1),
                        ambre_chrome::Step::Down => held.saturating_sub(1),
                    });
                })
                on_text=Callback::new(move |text: String| {
                    if let Ok(number) = text.trim().parse() {
                        from(number);
                    }
                })
                reach=ambre_commands::Reach::Property(panel::SECTION_START)
            />
        </Show>
        </Field>
    }
    .into_any()
}

/// The name of each later section over its first page (`PROSE-UI-768`). The
/// canvas clips it, and the pointer passes through it.
#[component]
pub fn ProseSectionNames(signals: ProseSignals) -> impl IntoView {
    move || {
        let shown = signals.section_names.get();
        if shown.names.is_empty() {
            return None;
        }
        let names = shown
            .names
            .into_iter()
            .map(|name| {
                overlay_box(
                    "ambre-prose-section-name",
                    name.at,
                    Shape::Above,
                    name.words.into_any(),
                )
            })
            .collect();
        Some(overlay(signals, shown.canvas, names))
    }
}
