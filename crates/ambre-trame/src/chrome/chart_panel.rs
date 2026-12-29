//! The sections of the panel over a selected chart, wasm-only
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).
//!
//! Each control reads the last `ChartPanel` the view published, and its press
//! becomes the command `ui::chart_panel` builds. The two forms of the panel,
//! the cells and the ends of an axis, keep their rules in `ui`.

use ambre_chart::{
    AxisRole, AxisSetting, ChartInks, ChartKind, ChartSetting, FileAcross, GridLines, MarkerDots,
    SeriesSetting, Smoothing, ValueLabels,
};
use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, ColorPopover, Field, For, IconButton, IconLook,
    PanelSection, Readout, SegmentBar, Select, Show, Slider, Switch,
};
use ambre_core::id::{ChartLine, Id};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Commands, PanelSections, Properties, Rgb, StaticKey, UnitFraction};
use leptos::prelude::*;

use super::panel::{label, property, reach, title};
use crate::message::{SeriesChange, SeriesView, TrameCommand};
use crate::ui::chart_axis_form_state as axis_form;
use crate::ui::chart_commands::CHART_ACTS;
use crate::ui::chart_panel::{AxisFormat, ChartPanel, ChartParts, Named, written};
use crate::ui::chart_range_form_state as range_form;
use crate::ui::chart_sections as ids;
use crate::ui::commands as registry;
use crate::ui::floating::kind_name;
use crate::ui::picture_panel::ObjectPanel;

/// The chart on show, and where a command of the panel goes.
#[derive(Clone, Copy)]
pub(super) struct Wires {
    pub(super) object: RwSignal<Option<ObjectPanel>>,
    pub(super) theme: RwSignal<ambre_canvas::Theme>,
    pub(super) on_data: Callback<TrameCommand>,
}

impl Wires {
    /// A value of the chart, once more only when it changed.
    fn read<T: Clone + PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&ChartPanel) -> T + Send + Sync + 'static,
    ) -> Memo<Option<T>> {
        Memo::new(move |_| self.object.with(|object| shown(object).map(&of)))
    }

    /// Send what `command` makes of the chart, if it makes one.
    fn send(self, command: impl FnOnce(&ChartPanel) -> Option<TrameCommand>) {
        let command = self
            .object
            .with_untracked(|object| shown(object).and_then(command));
        if let Some(command) = command {
            self.on_data.run(command);
        }
    }

    fn set(self, setting: ChartSetting) {
        self.send(|chart| Some(chart.set(vec![setting])));
    }
}

/// The chart on show, `None` over a picture.
fn shown(object: &Option<ObjectPanel>) -> Option<&ChartPanel> {
    object.as_ref().and_then(ObjectPanel::chart)
}

/// The sections over the selected chart, for the parts its kind offers.
pub(super) fn chart_sections(
    data: super::data_panel::DataSignals,
    parts: ChartParts,
    theme: RwSignal<ambre_canvas::Theme>,
    on_data: Callback<TrameCommand>,
    on_command: Callback<StaticKey<Commands>>,
) -> Vec<PanelSection> {
    let wires = Wires {
        object: data.object,
        theme,
        on_data,
    };
    let section = |key: StaticKey<PanelSections>, name, icon, body: fn(Wires) -> AnyView| {
        PanelSection::new(key, name, icon, move || body(wires))
    };
    let axes = parts.has_axes().then(|| {
        section(
            ids::CHART_AXES,
            ambre_commands::tr!("Axes"),
            icondata::LuRuler,
            axes_section,
        )
        .folded_first()
    });
    let kind = PanelSection::new(
        ids::CHART,
        ambre_commands::tr!("Chart"),
        icondata::LuChartColumn,
        move || kind_section(wires, on_command),
    );
    let data = PanelSection::new(
        ids::CHART_DATA,
        ambre_commands::tr!("Data"),
        icondata::LuTable,
        move || data_section(wires, on_command),
    );
    let look = section(
        ids::CHART_LOOK,
        ambre_commands::tr!("Look"),
        icondata::LuPaintbrush,
        look_section,
    );
    let said = section(
        ids::CHART_SAID,
        ambre_commands::tr!("Description"),
        icondata::LuAccessibility,
        said_section,
    )
    .folded_first();
    [Some(kind), Some(data), Some(look), axes, Some(said)]
        .into_iter()
        .flatten()
        .collect()
}

/// The icon of a kind.
const fn kind_icon(kind: ChartKind) -> icondata::Icon {
    match kind {
        ChartKind::Columns => icondata::LuChartColumn,
        ChartKind::Bars => icondata::LuChartBar,
        ChartKind::Lines => icondata::LuChartLine,
        ChartKind::Area => icondata::LuChartArea,
        ChartKind::Pie => icondata::LuChartPie,
        ChartKind::Doughnut => icondata::LuDonut,
        ChartKind::Scatter => icondata::LuChartScatter,
        ChartKind::Combined => icondata::LuChartNoAxesCombined,
    }
}

/// The place of the value `held` in `all`.
fn place_in<T: PartialEq>(all: &[T], held: &T) -> Option<Pos<ChoiceRow>> {
    all.iter()
        .position(|one| one == held)
        .map(Pos::<ChoiceRow>::from_usize)
}

/// A row of exclusive choices over one setting of the chart.
fn choices<T: Named + Send + Sync>(
    wires: Wires,
    id: StaticKey<Properties>,
    held: fn(&ChartPanel) -> T,
    setting: fn(T) -> ChartSetting,
) -> impl IntoView {
    let now = wires.read(held);
    view! {
        <Field label=title(id)>
            <SegmentBar
                label=label(id)
                choices=T::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
                selected=Signal::derive(move || now.get().and_then(|now| place_in(T::ALL, &now)))
                on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                    if let Some(one) = at.to_index().and_then(|at| T::ALL.get(at)) {
                        wires.set(setting(*one));
                    }
                })
                reach=Reach::Property(id)
            />
        </Field>
    }
}

/// A line that turns one setting on or off.
fn switch(
    id: StaticKey<Properties>,
    on: impl Fn() -> bool + Send + Sync + 'static,
    turn: impl Fn(bool) + Send + Sync + 'static,
) -> impl IntoView {
    property(id).map(|property| {
        view! { <Switch property=property on=Signal::derive(on) on_turn=Callback::new(turn) /> }
    })
}

/// A field whose text is one setting, written when the user leaves it.
pub(super) fn text_field(
    name: &'static str,
    id: StaticKey<Properties>,
    shown: impl Fn() -> String + Send + Sync + 'static,
    placeholder: Signal<String>,
    write: impl Fn(String) + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <Field label=name>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=name
                data-reach=reach(id)
                placeholder=move || placeholder.get()
                prop:value=shown
                on:change=move |ev| write(event_target_value(&ev))
            />
        </Field>
    }
}

/// The eight kinds, one icon each.
pub(super) fn kind_picker(wires: Wires) -> impl IntoView {
    let kind = wires.read(|chart| chart.choices.look.kind);
    view! {
        <SegmentBar
            label=label(ids::CHART_KIND)
            choices=ChartKind::ALL
                .into_iter()
                .map(|kind| ChoiceView::icon(kind_name(kind).to_owned(), kind_icon(kind)))
                .collect()
            selected=Signal::derive(move || {
                kind.get().and_then(|kind| place_in(&ChartKind::ALL, &kind))
            })
            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                if let Some(kind) = at.to_index().and_then(|at| ChartKind::ALL.get(at)) {
                    wires.set(ChartSetting::Kind(*kind));
                }
            })
            reach=Reach::Property(ids::CHART_KIND)
        />
    }
}

/// The eight kinds, the stacking of the ones that stack, and the commands on
/// the whole chart.
fn kind_section(wires: Wires, on_command: Callback<StaticKey<Commands>>) -> AnyView {
    let kind = wires.read(|chart| chart.choices.look.kind);
    let stacks = move || kind.get().is_some_and(ChartKind::stacks);
    let acts = CHART_ACTS.map(|id| ambre_chrome::commands::find(registry::COMMANDS, id));
    view! {
        <div class="ambre-trame-kinds">
            {kind_picker(wires)}
        </div>
        <Show when=stacks>
            {choices(
                wires,
                ids::CHART_STACKING,
                |chart| chart.choices.look.stacking,
                ChartSetting::Stacking,
            )}
        </Show>
        <div class="ambre-trame-rule ambre-trame-acts">
            {acts.into_iter().flatten().map(|command| view! {
                <ambre_chrome::CommandButton
                    command=command
                    icon=super::icons::of(command)
                    on_command=on_command
                />
            }).collect_view()}
        </div>
    }
    .into_any()
}

/// The cells, the way they are read, the series and the empty cells.
fn data_section(wires: Wires, on_command: Callback<StaticKey<Commands>>) -> AnyView {
    let source = wires.read(|chart| chart.source.is_some());
    let lone = Memo::new(move |_| source.get() != Some(true));
    let left_out = wires.read(ChartPanel::left_out);
    let notes = wires.read(ChartPanel::notes);
    let parts = wires.read(ChartPanel::parts);
    let rows = wires.read(|chart| {
        let rows: Vec<_> = chart.shown().map(|line| line.id.clone()).collect();
        rows
    });
    let more = wires.read(|chart| chart.with_one_more().is_some());
    view! {
        {range_field(wires)}
        {move || left_out.get().flatten().map(|words| view! {
            <p class="ambre-trame-protect-note">{words}</p>
        })}
        <button
            type="button"
            class="ambre-btn-secondary ambre-trame-protect-add"
            data-reach=Reach::Command(registry::SWITCH_CHART).marker()
            disabled=move || lone.get()
            on:click=move |_| on_command.run(registry::SWITCH_CHART)
        >
            {ambre_commands::tr!("Switch rows and columns")}
        </button>
        {move || notes.get().into_iter().flatten().map(|words| view! {
            <p class="ambre-trame-protect-note">{words}</p>
        }).collect_view()}
        <For
            each=move || rows.get().unwrap_or_default()
            key=Id::clone
            children=move |id| series_line(wires, &id, parts)
        />
        <button
            type="button"
            class="ambre-btn-secondary ambre-trame-protect-add"
            data-reach=reach(ids::CHART_SERIES)
            disabled=move || more.get() != Some(true)
            on:click=move |_| wires.send(ChartPanel::with_one_more)
        >
            {ambre_commands::tr!("Add a series")}
        </button>
        {choices(wires, ids::CHART_EMPTY, |chart| chart.choices.look.empty, ChartSetting::Empty)}
    }
    .into_any()
}

/// The field of the cells the chart reads.
fn range_field(wires: Wires) -> impl IntoView {
    let form = RwSignal::new(range_form::State::default());
    let send = move |msg: range_form::Msg| {
        if let Some(Some(range)) = form.try_update(|form| form.update(msg)) {
            wires.send(|chart| chart.over(range));
        }
    };
    let held = wires.read(|chart| (chart.id.clone(), chart.source.as_ref().map(|s| s.range)));
    Effect::new(move |_| {
        if let Some((id, range)) = held.get() {
            send(range_form::Msg::Listed(id, range));
        }
    });
    let refused =
        Memo::new(move |_| form.with(range_form::State::refused) == range_form::Refused::Yes);
    let name = title(ids::CHART_RANGE);
    view! {
        <Field label=name>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=name
                data-reach=reach(ids::CHART_RANGE)
                aria-invalid=move || refused.get().to_string()
                prop:value=move || form.with(|s| s.text().to_owned())
                on:input=move |ev| send(range_form::Msg::Typed(event_target_value(&ev)))
                on:change=move |_| send(range_form::Msg::Left)
            />
        </Field>
        {move || refused.get().then(|| view! {
            <p class="ambre-trame-protect-note" role="alert">
                {ambre_commands::tr!("These cells do not exist. Write them as C2:C8.")}
            </p>
        })}
    }
}

/// One series: its colour, its name, one place up, and out of the chart. In a
/// combined chart, its shape and its axis too. Another name or another kind of
/// chart updates the line and leaves its buttons in place (`CHROME-753`).
fn series_line(wires: Wires, id: &Id<ChartLine>, parts: Memo<Option<ChartParts>>) -> AnyView {
    let id = StoredValue::new(id.clone());
    let of = move |chart: &ChartPanel| {
        let line = |line: &&SeriesView| id.with_value(|id| line.id == *id);
        chart.series.iter().find(line).cloned()
    };
    let line = Memo::new(move |_| wires.object.with(|object| shown(object).and_then(of)));
    let change = move |change: SeriesChange| {
        wires.send(|chart| id.with_value(|id| Some(chart.change(id, change))));
    };
    let look = move |setting: SeriesSetting| change(SeriesChange::Look(setting));
    let can = move |command: fn(&ChartPanel, &Id<ChartLine>) -> Option<TrameCommand>| {
        Signal::derive(move || {
            let there = wires.object.with(|object| {
                shown(object).is_some_and(|chart| id.with_value(|id| command(chart, id)).is_some())
            });
            if there {
                Availability::Enabled
            } else {
                Availability::Disabled
            }
        })
    };
    let run = move |command: fn(&ChartPanel, &Id<ChartLine>) -> Option<TrameCommand>| {
        Callback::new(move |()| wires.send(|chart| id.with_value(|id| command(chart, id))))
    };
    let default = Signal::derive(move || {
        let inks = match wires.theme.get() {
            ambre_canvas::Theme::Light => ChartInks::LIGHT,
            ambre_canvas::Theme::Dark => ChartInks::DARK,
        };
        let slot = line.with(|line| line.as_ref().map(|line| line.slot));
        ambre_draw::list::rgba_of(inks.of_slot(slot.unwrap_or(Pos::ZERO))).rgb()
    });
    // A series that leaves the chart keeps its last name while its line goes.
    let name = Memo::new(move |last: Option<&String>| {
        let now = line.with(|line| line.as_ref().map(|line| line.name.clone().into_string()));
        now.or_else(|| last.cloned()).unwrap_or_default()
    });
    let tints = move || parts.get().is_some_and(ChartParts::tints_series);
    let mixes = move || parts.get().is_some_and(ChartParts::mixes);
    view! {
        <div class="ambre-trame-rule" data-reach=reach(ids::CHART_SERIES)>
            <Show when=tints>
                {move || view! {
                    <ColorPopover
                        title=name.with(|name| ambre_commands::trf!("Colour of {name}", name = name))
                        icon=icondata::LuPaintbrush
                        face=ambre_chrome::ColourFace::Dot
                        current=Signal::derive(move || line.get().and_then(|line| line.look.colour))
                        default=default
                        reset_label=ambre_commands::tr!("Automatic")
                        on_pick=Callback::new(move |colour: Option<Rgb>| look(SeriesSetting::Colour(colour)))
                    />
                }}
            </Show>
            <span title=move || name.get()>{move || name.get()}</span>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowUp
                label=Signal::derive(move || name.with(|name| ambre_commands::trf!("Move {name} up", name = name)))
                availability=can(ChartPanel::raised)
                on_press=run(ChartPanel::raised)
                class="ambre-trame-rule-act"
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuX
                label=Signal::derive(move || {
                    name.with(|name| ambre_commands::trf!("Take {name} out of the chart", name = name))
                })
                availability=can(ChartPanel::without)
                on_press=run(ChartPanel::without)
                class="ambre-trame-rule-act"
            />
        </div>
        <Show when=mixes>
            <div class="ambre-trame-rule">
                {move || series_choice(
                    name.with(|name| ambre_commands::trf!("Shape of {name}", name = name)),
                    Signal::derive(move || line.get().and_then(|line| {
                        wires.object.with(|object| shown(object)?.shape(&line.id))
                    })),
                    move |shape| look(SeriesSetting::Shape(Some(shape))),
                )}
                {move || series_choice(
                    name.with(|name| ambre_commands::trf!("Axis of {name}", name = name)),
                    Signal::derive(move || line.get().map(|line| line.look.side)),
                    move |side| look(SeriesSetting::Side(side)),
                )}
            </div>
        </Show>
    }
    .into_any()
}

/// A list over one setting of a series.
fn series_choice<T: Named + Send + Sync>(
    name: String,
    held: Signal<Option<T>>,
    write: impl Fn(T) + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <Select
            label=name
            choices=T::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
            selected=Signal::derive(move || held.get().and_then(|now| place_in(T::ALL, &now)))
            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                if let Some(one) = at.to_index().and_then(|at| T::ALL.get(at)) {
                    write(*one);
                }
            })
            reach=Reach::Property(ids::CHART_SERIES)
        />
    }
}

/// The title, the legend, the labels, the gap and the lines.
fn look_section(wires: Wires) -> AnyView {
    let parts = wires.read(ChartPanel::parts);
    let bars = move || parts.get().is_some_and(ChartParts::has_bars);
    let lines = move || parts.get().is_some_and(ChartParts::has_lines);
    let name = wires.read(|chart| chart.choices.look.title.clone());
    let gap = wires.read(ChartPanel::gap_place);
    let dots = wires.read(ChartPanel::markers);
    let smooth = wires.read(ChartPanel::smoothing);
    let every = move |setting: SeriesSetting| wires.send(|chart| chart.change_every(setting));
    view! {
        {text_field(
            title(ids::CHART_TITLE),
            ids::CHART_TITLE,
            move || name.get().flatten().map(|name| name.into_string()).unwrap_or_default(),
            Signal::stored(ambre_commands::tr!("No title").to_owned()),
            move |text| wires.set(ChartSetting::Title(written(&text))),
        )}
        {choices(wires, ids::CHART_LEGEND, |chart| chart.choices.look.legend, ChartSetting::Legend)}
        {choices(
            wires,
            ids::CHART_LABELS,
            |chart| chart.choices.look.drawn_labels(),
            |labels: ValueLabels| ChartSetting::Labels(Some(labels)),
        )}
        <Show when=bars>
            <Field label=title(ids::CHART_GAP)>
                <Slider
                    label=label(ids::CHART_GAP)
                    value=Signal::derive(move || gap.get().flatten())
                    on_write=Callback::new(move |place: Bounded<UnitFraction>| {
                        wires.send(|chart| Some(chart.set_gap(place)));
                    })
                    readout=Readout::Hidden
                    reach=Reach::Property(ids::CHART_GAP)
                />
            </Field>
        </Show>
        <Show when=lines>
            {switch(
                ids::CHART_MARKERS,
                move || dots.get() == Some(MarkerDots::Shown),
                move |on| every(SeriesSetting::Markers(if on { MarkerDots::Shown } else { MarkerDots::Hidden })),
            )}
            {switch(
                ids::CHART_SMOOTH,
                move || smooth.get() == Some(Smoothing::Smooth),
                move |on| every(SeriesSetting::Smoothing(if on { Smoothing::Smooth } else { Smoothing::Straight })),
            )}
        </Show>
    }
    .into_any()
}

/// The axes the kind of the chart draws.
fn axes_section(wires: Wires) -> AnyView {
    let parts = wires.read(ChartPanel::parts);
    let across = move || parts.get().is_some_and(ChartParts::measures_across);
    let second = move || parts.get().is_some_and(ChartParts::mixes);
    let days = wires.read(ChartPanel::day_places);
    let dated = move || days.get().flatten().is_some();
    let ordered = move || parts.get().is_some_and(ChartParts::orders_bars);
    view! {
        {axis_title(wires, AxisRole::Across, ambre_commands::tr!("Across"))}
        <Show when=across>{axis_ends(wires, AxisRole::Across)}</Show>
        <Show when=dated>
            {switch(
                ids::CHART_DAYS,
                move || days.get().flatten() == Some(FileAcross::Dates),
                move |on| wires.set(ChartSetting::Places(Some(if on { FileAcross::Dates } else { FileAcross::Labels }))),
            )}
        </Show>
        <Show when=ordered>
            {choices(wires, ids::CHART_ORDER, |chart| chart.choices.look.order, ChartSetting::Order)}
        </Show>
        {axis_title(wires, AxisRole::Main, ambre_commands::tr!("Values"))}
        {axis_ends(wires, AxisRole::Main)}
        {
            let grid = wires.read(|chart| chart.choices.look.main.grid);
            switch(
                ids::CHART_GRID,
                move || grid.get() == Some(GridLines::Shown),
                move |on| wires.set(ChartSetting::Axis(
                    AxisRole::Main,
                    AxisSetting::Grid(if on { GridLines::Shown } else { GridLines::Hidden }),
                )),
            )
        }
        <Show when=second>
            {axis_title(wires, AxisRole::Second, ambre_commands::tr!("Second axis"))}
            {axis_ends(wires, AxisRole::Second)}
        </Show>
    }
    .into_any()
}

/// The title of an axis.
fn axis_title(wires: Wires, role: AxisRole, name: &'static str) -> impl IntoView {
    let held = wires.read(move |chart| chart.axis(role).title.clone());
    text_field(
        name,
        ids::CHART_AXIS,
        move || {
            held.get()
                .flatten()
                .map(|name| name.into_string())
                .unwrap_or_default()
        },
        Signal::stored(ambre_commands::tr!("No title").to_owned()),
        move |text| wires.set(ChartSetting::Axis(role, AxisSetting::Title(written(&text)))),
    )
}

/// The ends, the step and the format of an axis.
fn axis_ends(wires: Wires, role: AxisRole) -> impl IntoView {
    let form = RwSignal::new(axis_form::State::default());
    let send = move |msg: axis_form::Msg| {
        if let Some(Some(setting)) = form.try_update(|form| form.update(role, msg)) {
            wires.set(setting);
        }
    };
    let held = wires.read(move |chart| axis_form::Heard {
        chart: chart.id.clone(),
        look: chart.axis(role).clone(),
        forms: chart.forms,
    });
    Effect::new(move |_| {
        if let Some(heard) = held.get() {
            send(axis_form::Msg::Listed(heard));
        }
    });
    let refused = Memo::new(move |_| form.with(axis_form::State::refused));
    let field = move |end: axis_form::End| {
        let name = match end {
            axis_form::End::Lowest => ambre_commands::tr!("Minimum"),
            axis_form::End::Highest => ambre_commands::tr!("Maximum"),
            axis_form::End::Step => ambre_commands::tr!("Step"),
        };
        view! {
            <Field label=name>
                <input
                    class="ambre-kit-text"
                    type="text"
                    inputmode="decimal"
                    aria-label=name
                    data-reach=reach(ids::CHART_AXIS)
                    placeholder=ambre_commands::tr!("Automatic")
                    aria-invalid=move || (refused.get().at() == Some(end)).to_string()
                    prop:value=move || form.with(|s| s.text(end).to_owned())
                    on:input=move |ev| send(axis_form::Msg::Typed(end, event_target_value(&ev)))
                    on:change=move |_| send(axis_form::Msg::Left(end))
                />
            </Field>
        }
    };
    let format = wires.read(move |chart| chart.format(role));
    view! {
        {axis_form::End::ALL.map(field).collect_view()}
        {move || refusal(refused.get()).map(|words| view! {
            <p class="ambre-trame-protect-note" role="alert">{words}</p>
        })}
        <Field label=ambre_commands::tr!("Format")>
            <Select
                label=label(ids::CHART_AXIS_FORMAT)
                choices=AxisFormat::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
                selected=Signal::derive(move || {
                    format.get().flatten().and_then(|format| place_in(&AxisFormat::ALL, &format))
                })
                on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                    if let Some(format) = at.to_index().and_then(|at| AxisFormat::ALL.get(at)) {
                        wires.send(|chart| Some(chart.set_format(role, *format)));
                    }
                })
                placeholder=ambre_commands::tr!("Custom")
                reach=Reach::Property(ids::CHART_AXIS_FORMAT)
            />
        </Field>
    }
}

/// The words of a refusal, none while the fields read.
fn refusal(why: axis_form::Refused) -> Option<&'static str> {
    match why {
        axis_form::Refused::No => None,
        axis_form::Refused::Number(_) => Some(ambre_commands::tr!("Write a number, or nothing.")),
        axis_form::Refused::Ends(_) => {
            Some(ambre_commands::tr!("The minimum stays under the maximum."))
        }
        axis_form::Refused::Step => Some(ambre_commands::tr!("The step is more than zero.")),
    }
}

/// What a screen reader says. Empty, Ambre writes it from the figures.
fn said_section(wires: Wires) -> AnyView {
    let said = wires.read(|chart| chart.description.clone());
    let built = wires.read(|chart| chart.built.clone());
    view! {
        {text_field(
            ambre_commands::tr!("Said"),
            ids::CHART_DESCRIPTION,
            move || said.get().unwrap_or_default(),
            Signal::derive(move || built.get().unwrap_or_default()),
            move |text| wires.send(|chart| Some(chart.describe(&text))),
        )}
        <p class="ambre-trame-protect-note">
            {ambre_commands::tr!("A screen reader says this text. Left empty, Ambre writes it from the figures.")}
        </p>
    }
    .into_any()
}
