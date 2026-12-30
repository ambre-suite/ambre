//! The line spacing of a paragraph, and the fold that holds its page breaks, its
//! tab stops and its drop cap (`PROSE-UI-719`).

use ambre_chrome::commands::Reading;
use ambre_chrome::{Choice, ChoiceView, Field, Openness, SelectField};
use ambre_commands::{Reach, TitleWords, tr};
use ambre_core::index::Pos;
use ambre_core::{Flag as _, Properties, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel::{Pick, label_of, prop};
use super::panel_lengths::{points_length, ruler_length};
use super::panel_style_edit::{Inheritable, clear_button, inherited, set_line};
use crate::message::{
    KeepTogether, KeepWithNext, LineHeight, LoneLines, ParagraphStyle, SameStyleGap,
    SelectionValues, StyleId, TabStop,
};
use crate::ui::panel::{self, TextValue};
use crate::ui::panel_more::{
    STOP_ALIGNMENTS, STOP_LEADERS, Spacing, StopEdit, hidden_words, next_stop, spacing_choices,
    with_points,
};

/// The list of line spacings, and under it the height a fixed one holds
/// (`PROSE-UI-718`).
pub(super) fn spacing_field(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let fonts = move || signals.fonts.get().unwrap_or_default();
    // A paragraph that names no spacing reads the one of the document
    // (`PROSE-UI-300`).
    let height = Memo::new(move |_| match values.with(|v| v.line_height) {
        Reading::Uniform(own) => Some(own.unwrap_or(LineHeight::Multiple(fonts().line_height))),
        Reading::Mixed => None,
    });
    let write = move |height| {
        on_write.run(TextValue::Paragraph(ParagraphStyle {
            line_height: Some(height),
            ..ParagraphStyle::default()
        }));
    };
    let shown = Memo::new(move |_| height.get().map(Spacing::of));
    let list = move || {
        let (offered, labels): (Vec<Spacing>, Vec<String>) =
            spacing_choices(shown.get()).into_iter().unzip();
        let selected = offered
            .iter()
            .position(|spacing| Some(*spacing) == shown.get())
            .map(Pos::from_usize);
        let pick = Callback::new(move |at: Pos<ambre_chrome::ChoiceRow>| {
            let Some(spacing) = at.to_index().and_then(|at| offered.get(at)) else {
                return;
            };
            let document = fonts();
            let size = values.with_untracked(|v| v.font_size.uniform()).flatten();
            let now = height.get_untracked();
            let now = now.unwrap_or(LineHeight::Multiple(document.line_height));
            write(spacing.height(now, size.unwrap_or(document.size)));
        });
        view! {
            <ambre_chrome::Select
                label=label_of(panel::LINE_SPACING)
                choices=labels.into_iter().map(ChoiceView::text).collect()
                selected=Signal::stored(selected)
                on_pick=pick
                reach=Reach::Property(panel::LINE_SPACING)
            />
        }
    };
    let fixed = Memo::new(move |_| match shown.get() {
        Some(Spacing::Exactly | Spacing::AtLeast) => Openness::Open,
        _ => Openness::Closed,
    });
    let points = move || {
        let value = Signal::derive(move || match height.get() {
            Some(LineHeight::Exact(points) | LineHeight::AtLeast(points)) => {
                Reading::Uniform(points)
            }
            _ => Reading::Mixed,
        });
        let set = Callback::new(move |points| {
            if let Some(now) = height.get_untracked() {
                write(with_points(now, points));
            }
        });
        (fixed.get() == Openness::Open).then(|| points_length(panel::LINE_HEIGHT, value, set))
    };
    view! {
        <Field
            label=tr!("Line spacing")
            from=inherited(signals, editing, Inheritable::LineSpacing)
        >
            {list}
            {points}
            {set_line(signals, editing, Inheritable::LineSpacing, ambre_commands::words!("Line spacing"))}
        </Field>
    }
}

/// The fold named More. Its head says what it hides while it is closed
/// (`PROSE-UI-719`). A style holds no tab stop and no drop cap, so the edit
/// view shows neither.
pub(super) fn more_fold(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    open: RwSignal<Openness>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let stops = Memo::new(move |_| match editing.get() {
        Some(_) => Vec::new(),
        None => signals.ruler.with(|ruler| ruler.tab_stops.clone()),
    });
    let hidden = move || {
        (open.get() == Openness::Closed)
            .then(|| values.with(|values| stops.with(|stops| hidden_words(values, stops))))
    };
    let of_text = move || {
        editing.with(Option::is_none).then(|| {
            view! {
                {tab_stops(signals, stops, on_write)}
                {super::panel_drop_cap::cap_field(values, on_write)}
            }
        })
    };
    view! {
        <details
            class="ambre-prose-more"
            prop:open=move || open.get() == Openness::Open
            on:toggle=move |ev| {
                let details: web_sys::Element = event_target(&ev);
                open.set(Openness::from_bool(details.has_attribute("open")));
            }
        >
            <summary>
                {tr!(ctxt = "panel", "More")}
                <small>{hidden}</small>
            </summary>
            <div class="ambre-prose-more-body">
                <b>{tr!("Spacing")}</b>
                {spacing(signals, editing, values, on_write)}
                <b>{tr!("Page breaks")}</b>
                {page_breaks(signals, editing, values, on_write)}
                {of_text}
            </div>
        </details>
    }
}

/// One choice of a paragraph, as a check box. A mixed selection shows a dash,
/// and a press then sets the choice on every paragraph (`PROSE-UI-720`).
fn check_row(
    (signals, editing): (ProseSignals, Memo<Option<StyleId>>),
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
    (id, field, label): (
        StaticKey<Properties>,
        Inheritable,
        ambre_commands::TitleWords,
    ),
    read: fn(&SelectionValues) -> Reading<ambre_chrome::Checked>,
    set: fn(ambre_chrome::Checked) -> ParagraphStyle,
) -> impl IntoView {
    let state = Memo::new(move |_| values.with(read));
    let on = Reading::Uniform(ambre_chrome::Checked::On);
    view! {
        <div class="ambre-prose-check">
            <label>
                <input
                    type="checkbox"
                    data-reach=Reach::Property(id).marker()
                    prop:checked=move || state.get() == on
                    prop:indeterminate=move || state.get() == Reading::Mixed
                    on:change=move |ev| {
                        let checked = ambre_chrome::Checked::from_bool(event_target_checked(&ev));
                        on_write.run(TextValue::Paragraph(set(checked)));
                    }
                />
                {ambre_commands::shown(&label)}
            </label>
            {clear_button(signals, editing, field, label)}
        </div>
    }
}

/// The choice of the space toward a neighbour of the same style
/// (`PROSE-UI-753`).
fn spacing(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    check_row(
        (signals, editing),
        values,
        on_write,
        (
            panel::SAME_STYLE_GAP,
            Inheritable::SameStyleGap,
            ambre_commands::words!("No space between paragraphs of the same style"),
        ),
        |v| read_flag(v.same_style_gap, SameStyleGap::Closed),
        |on| ParagraphStyle {
            same_style_gap: Some(SameStyleGap::from_bool(on.as_bool())),
            ..ParagraphStyle::default()
        },
    )
}

/// The three choices of a page break.
fn page_breaks(
    signals: ProseSignals,
    editing: Memo<Option<StyleId>>,
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let check = move |id, field, label, read, set| {
        check_row(
            (signals, editing),
            values,
            on_write,
            (id, field, label),
            read,
            set,
        )
    };
    view! {
        {check(
            panel::KEEP_NEXT,
            Inheritable::KeepNext,
            ambre_commands::words!("Keep with the next paragraph"),
            |v| read_flag(v.keep_with_next, KeepWithNext::WithNext),
            |on| ParagraphStyle {
                keep_with_next: Some(KeepWithNext::from_bool(on.as_bool())),
                ..ParagraphStyle::default()
            },
        )}
        {check(
            panel::KEEP_LINES,
            Inheritable::KeepLines,
            ambre_commands::words!("Keep the lines together"),
            |v| read_flag(v.keep_together, KeepTogether::Together),
            |on| ParagraphStyle {
                keep_together: Some(KeepTogether::from_bool(on.as_bool())),
                ..ParagraphStyle::default()
            },
        )}
        {check(
            panel::LONE_LINES,
            Inheritable::LoneLines,
            ambre_commands::words!("Avoid lone lines"),
            |v| read_flag(v.lone_lines, LoneLines::Guarded),
            |on| ParagraphStyle {
                lone_lines: Some(if on.as_bool() {
                    LoneLines::Guarded
                } else {
                    LoneLines::Allowed
                }),
                ..ParagraphStyle::default()
            },
        )}
    }
}

/// A two-valued reading, as the state of the check box that is on at `on`.
fn read_flag<T: PartialEq>(reading: Reading<T>, on: T) -> Reading<ambre_chrome::Checked> {
    match reading {
        Reading::Uniform(value) => Reading::Uniform(ambre_chrome::Checked::from_bool(value == on)),
        Reading::Mixed => Reading::Mixed,
    }
}

/// The tab stops of the paragraph of the caret, one line each, as the ruler
/// shows them (`PROSE-UI-721`).
fn tab_stops(
    signals: ProseSignals,
    stops: Memo<Vec<TabStop>>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    // The rows follow the count alone, so a field keeps the focus while its
    // stop moves.
    let count = Memo::new(move |_| stops.with(Vec::len));
    let add = Callback::new(move |()| {
        let measure = signals.ruler.with_untracked(|ruler| ruler.measure);
        if let Some(stop) = stops.with_untracked(|stops| next_stop(stops, measure)) {
            on_write.run(TextValue::TabStop(StopEdit {
                from: None,
                to: Some(stop),
            }));
        }
    });
    view! {
        <b>{tr!("Tab stops")}</b>
        {move || {
            (0..count.get())
                .map(|at| {
                    let stop = Memo::new(move |_| stops.with(|stops| stops.get(at).cloned()));
                    stop_row(signals, stop, on_write)
                })
                .collect_view()
        }}
        <button
            r#type="button"
            class="ambre-icon-button ambre-action ambre-action-text ambre-action-bare ambre-prose-stop-add"
            data-reach=Reach::Property(panel::STOP_ADD).marker()
            on:click=move |_| add.run(())
        >
            {tr!("Add a tab stop")}
        </button>
    }
}

/// One tab stop: where it stands, its side, its leader and its cross.
fn stop_row(
    signals: ProseSignals,
    stop: Memo<Option<TabStop>>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    let change = move |edit: fn(&mut TabStop, Pick), pick: Pick| {
        if let Some(mut to) = stop.get_untracked() {
            let from = Some(to.position);
            edit(&mut to, pick);
            on_write.run(TextValue::TabStop(StopEdit { from, to: Some(to) }));
        }
    };
    let at = Signal::derive(move || match stop.get() {
        Some(stop) => Reading::Uniform(stop.position),
        None => Reading::Mixed,
    });
    let place = Callback::new(move |position| {
        if let Some(now) = stop.get_untracked() {
            let from = Some(now.position);
            let to = Some(TabStop { position, ..now });
            on_write.run(TextValue::TabStop(StopEdit { from, to }));
        }
    });
    let picked = move |read: fn(TabStop) -> Pick| {
        Signal::derive(move || {
            stop.get()
                .map_or(Reading::Mixed, |s| Reading::Uniform(read(s)))
        })
    };
    let remove = Callback::new(move |()| {
        let from = stop.get_untracked().map(|stop| stop.position);
        on_write.run(TextValue::TabStop(StopEdit { from, to: None }));
    });
    view! {
        <div class="ambre-prose-stop" role="group" aria-label=tr!("Tab stop")>
            {ruler_length(signals, panel::STOP_AT, at, place)}
            <SelectField
                property=prop(panel::STOP_ALIGN)
                choices=choices(&STOP_ALIGNMENTS, Pick::StopAlign)
                value=picked(|stop| Pick::StopAlign(stop.alignment))
                on_write=Callback::new(move |pick| {
                    change(
                        |stop, pick| {
                            if let Pick::StopAlign(alignment) = pick {
                                stop.alignment = alignment;
                            }
                        },
                        pick,
                    );
                })
            />
            <SelectField
                property=prop(panel::STOP_LEADER)
                choices=choices(&STOP_LEADERS, Pick::StopLeader)
                value=picked(|stop| Pick::StopLeader(stop.leader))
                on_write=Callback::new(move |pick| {
                    change(
                        |stop, pick| {
                            if let Pick::StopLeader(leader) = pick {
                                stop.leader = leader;
                            }
                        },
                        pick,
                    );
                })
            />
            <ambre_chrome::IconButton
                icon=icondata::LuX
                label=label_of(panel::STOP_REMOVE)
                on_press=remove
                size=ambre_chrome::ControlSize::Small
                look=ambre_chrome::IconLook::Ghost
                reach=Some(Reach::Property(panel::STOP_REMOVE))
            />
        </div>
    }
}

/// The choices of a list over a table of values and labels.
fn choices<T: Copy>(table: &[(T, TitleWords)], pick: fn(T) -> Pick) -> Vec<Choice<Pick>> {
    table
        .iter()
        .map(|(value, label)| Choice {
            value: pick(*value),
            label: ambre_commands::shown(label),
            icon: None,
        })
        .collect()
}
