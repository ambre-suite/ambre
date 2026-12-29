// ambre-trame/src/chrome/cond_format_panel.rs
// ============================================================================
// The conditional formats section of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-cell-styles.md` section 3).
//
// The section draws `ui::cond_format_form_state` and decides nothing.
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, ColorPopover, Field, For, IconButton, IconLook, Pressed,
    Select, WriterOnly,
};
use ambre_core::id::{CondFormat, Id};
use ambre_core::index::Pos;
use ambre_core::{Flag as _, Rgb};
use leptos::prelude::*;

use super::color::{theme_bg_default, theme_fg_default};
use super::data_panel::DataSignals;
use super::panel::{label, reach};
use crate::message::{RuleScope, TrameCommand, Weight};
use crate::ui::cond_format_form_state::{Draft, Msg, Operand, Place, Refused, Row, State, Toward};
use crate::ui::data_forms::{format_line, swatch};
use crate::ui::data_tools::{CONDITIONS, Colours, Condition, Stop, StyleChoice};
use crate::ui::panel;

/// The scopes the section lists, in the order of its list.
const SCOPES: [RuleScope; 2] = [RuleScope::Selection, RuleScope::Sheet];

/// The class of the arrow that goes `toward` an end of the list.
const fn arrow_class(toward: Toward) -> &'static str {
    match toward {
        Toward::First => "ambre-trame-rule-act ambre-trame-rule-up",
        Toward::Last => "ambre-trame-rule-act ambre-trame-rule-down",
    }
}

/// The body of the section: the scope, then one line per format in the order
/// they draw in (`TRAME-UI-240`). A press opens one in its place, and a button
/// adds one (`TRAME-UI-316`).
pub fn cond_formats_section(
    data: DataSignals,
    theme: RwSignal<ambre_canvas::Theme>,
    on_data: Callback<TrameCommand>,
) -> AnyView {
    let form = RwSignal::new(State::default());
    // The arrow last pressed. The list moves its line in the page, which drops
    // the focus, so the next list gives it back.
    let pressed = StoredValue::new(None::<(Id<CondFormat>, Toward)>);
    let send = Callback::new(move |msg: Msg| {
        let arrow = match &msg {
            Msg::MovePressed(id, toward) => Some((id.clone(), *toward)),
            _ => None,
        };
        if let Some(Some(command)) = form.try_update(|form| form.update(msg)) {
            pressed.set_value(arrow);
            on_data.run(command);
        }
    });
    // The relay writes the rules at every event of the workbook, so the memo
    // lets through another sheet or another list alone.
    let listed = Memo::new(move |_| {
        data.rules
            .with(|r| (r.sheet_id.clone(), r.cond_formats.clone()))
    });
    Effect::new(move |_| {
        let (sheet, formats) = listed.get();
        send.run(Msg::Listed(sheet, formats));
    });
    let rows = Memo::new(move |_| form.with(State::rows));
    Effect::new(move |_| {
        rows.track();
        if let Some((id, toward)) = pressed.try_update_value(Option::take).flatten() {
            focus_arrow(id, toward);
        }
    });
    let writing = Memo::new(move |_| form.with(|s| s.draft().is_some()));
    let scope_at = Signal::derive(move || {
        let s = data.rules.with(|r| r.scope);
        SCOPES
            .iter()
            .position(|v| *v == s)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_scope = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some(scope) = p.to_index().and_then(|i| SCOPES.get(i)) {
            data.rules.update(|r| r.scope = *scope);
            on_data.run(TrameCommand::RequestDataRules { scope: *scope });
        }
    });
    let add = move || {
        if let Some(range) = data.rules.with_untracked(|r| r.selection) {
            send.run(Msg::AddPressed(range));
        }
    };
    view! {
        <Field label=ambre_commands::tr!("Rules for")>
            <Select
                label=label(panel::COND_FORMAT_RULES)
                choices=vec![
                    ChoiceView::text(ambre_commands::tr!("The selection")),
                    ChoiceView::text(ambre_commands::tr!("The whole sheet")),
                ]
                selected=scope_at
                on_pick=pick_scope
                reach=Reach::Property(panel::COND_FORMAT_RULES)
            />
        </Field>
        <For
            each=move || rows.get()
            key=Row::clone
            children=move |row| match row {
                Row::Line(id) => line_view(id, form, send).into_any(),
                Row::Form => view! { <WriterOnly>{fields(form, theme, send)}</WriterOnly> }.into_any(),
            }
        />
        <WriterOnly>
            {move || (!writing.get()).then(|| view! {
                <button
                    type="button"
                    class="ambre-btn-secondary ambre-trame-protect-add"
                    data-reach=reach(panel::COND_FORMAT_NEW)
                    on:click=move |_| add()
                >
                    {ambre_commands::tr!("Add a format")}
                </button>
            })}
        </WriterOnly>
    }
    .into_any()
}

/// Focus the arrow of the format `id` that goes `toward` an end, or the other
/// one once it stands there. The line is in its new place on the next frame.
fn focus_arrow(id: Id<CondFormat>, toward: Toward) {
    request_animation_frame(move || {
        let other = match toward {
            Toward::First => Toward::Last,
            Toward::Last => Toward::First,
        };
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        for toward in [toward, other] {
            let class = arrow_class(toward).replace(' ', ".");
            let selector = format!("[data-rule=\"{}\"] .{class}:enabled", id.as_str());
            if let Ok(Some(arrow)) = document.query_selector(&selector)
                && let Ok(arrow) =
                    leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(arrow)
            {
                let _ = arrow.focus();
                return;
            }
        }
    });
}

/// One format: a swatch of its fill, the press that opens it, then the arrows
/// and the bin of a user who writes.
fn line_view(id: Id<CondFormat>, form: RwSignal<State>, send: Callback<Msg>) -> impl IntoView {
    let rule = id.as_str().to_owned();
    let line = {
        let id = id.clone();
        Memo::new(move |_| form.with(|s| s.line(&id)))
    };
    let access = ambre_chrome::PageAccess::here();
    let face = move || line.with(|l| l.as_ref().map(|l| swatch(&l.entry)));
    let words = Memo::new(move |_| {
        let language = ambre_chrome::language();
        line.with(|l| l.as_ref().map(|l| format_line(&l.entry, &language)))
            .unwrap_or_default()
    });
    let place = move || line.with(|l| l.as_ref().map_or(Place::Alone, |l| l.place));
    let closed = move || access.writing() != ambre_chrome::Writing::Allowed;
    let opened = id.clone();
    view! {
        <div class="ambre-trame-rule" data-rule=rule data-reach=reach(panel::COND_FORMAT_RULES)>
            <span class="ambre-trame-rule-swatch" style:background=move || face().unwrap_or_default()></span>
            <button
                type="button"
                class="ambre-trame-name-go"
                title=move || words.get()
                disabled=closed
                on:click=move |_| send.run(Msg::EditPressed(opened.clone()))
            >
                <span>{move || words.get()}</span>
                {move || (place() == Place::First).then(|| view! {
                    <small>{ambre_commands::tr!("Wins over the ones below")}</small>
                })}
            </button>
            <WriterOnly>
                {
                    let (up, down, gone) = (id.clone(), id.clone(), id.clone());
                    let stops = move |ends: Place| Signal::derive(move || {
                        Availability::from_bool(!matches!(place(), Place::Alone) && place() != ends)
                    });
                    view! {
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuArrowUp
                            label=ambre_commands::tr!("Move the format up")
                            availability=stops(Place::First)
                            on_press=Callback::new(move |()| send.run(Msg::MovePressed(up.clone(), Toward::First)))
                            class=arrow_class(Toward::First)
                        />
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuArrowDown
                            label=ambre_commands::tr!("Move the format down")
                            availability=stops(Place::Last)
                            on_press=Callback::new(move |()| send.run(Msg::MovePressed(down.clone(), Toward::Last)))
                            class=arrow_class(Toward::Last)
                        />
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuTrash2
                            label=ambre_commands::tr!("Remove the format")
                            on_press=Callback::new(move |()| send.run(Msg::RemovePressed(gone.clone())))
                            class="ambre-trame-rule-act"
                        />
                    }
                }
            </WriterOnly>
        </div>
    }
}

/// The words of a refusal, none while the form reads.
fn refusal(why: Refused) -> Option<&'static str> {
    match why {
        Refused::No => None,
        Refused::Cells => Some(ambre_commands::tr!(
            "These cells do not exist. Write them as C2:C8."
        )),
        Refused::Values => Some(ambre_commands::tr!("Fill in each value.")),
        Refused::Ranks => Some(ambre_commands::tr!("Write a whole number above 0.")),
        Refused::Share => Some(ambre_commands::tr!(
            "Write a percentage above 0, and 100 at most."
        )),
        Refused::Style => Some(ambre_commands::tr!("Pick a fill, a text colour or bold.")),
    }
}

/// The form of the format being written: its cells, a condition with its
/// values (`TRAME-UI-236`), then its colours (`TRAME-UI-345`) or a style. The style is a preset, or Custom with
/// a fill, a text colour and a bold (`TRAME-UI-242`).
fn fields(
    form: RwSignal<State>,
    theme: RwSignal<ambre_canvas::Theme>,
    send: Callback<Msg>,
) -> AnyView {
    let choices = StyleChoice::all().collect::<Vec<_>>();
    // The fields are built again on another condition, never on a letter.
    let condition = Memo::new(move |_| {
        form.with(|s| s.draft().map_or(Condition::GreaterThan, |d| d.condition))
    });
    let choice = Memo::new(move |_| form.with(|s| s.draft().map(|d| d.choice)));
    let refused = Memo::new(move |_| form.with(|s| s.draft().map_or(Refused::No, |d| d.refused)));
    let condition_at = Signal::derive(move || {
        let c = condition.get();
        CONDITIONS
            .iter()
            .position(|(k, _)| *k == c)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_condition = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some((c, _)) = p.to_index().and_then(|i| CONDITIONS.get(i)) {
            send.run(Msg::ConditionPicked(*c));
        }
    });
    let choice_at = {
        let choices = choices.clone();
        Signal::derive(move || {
            let c = choice.get();
            choices
                .iter()
                .position(|v| Some(*v) == c)
                .map(Pos::<ChoiceRow>::from_usize)
        })
    };
    let conditions = CONDITIONS
        .iter()
        .map(|(_, w)| ChoiceView::text(ambre_commands::shown(w)))
        .collect::<Vec<_>>();
    let styles = choices
        .iter()
        .map(|c| ChoiceView::text(ambre_commands::shown(&c.label())))
        .collect::<Vec<_>>();
    let pick_choice = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some(c) = p.to_index().and_then(|i| choices.get(i)) {
            send.run(Msg::StylePicked(*c));
        }
    });
    let wrong_cells = Signal::derive(move || refused.get() == Refused::Cells);
    let sound = Signal::stored(false);
    view! {
        <div class="ambre-trame-form" data-reach=reach(panel::COND_FORMAT_NEW)>
            <Field label=ambre_commands::tr!("Cells")>
                {typed(ambre_commands::tr!("Cells"), form, |d| d.cells.clone(), wrong_cells, Callback::new(move |v| send.run(Msg::CellsTyped(v))))}
            </Field>
            <Field label=ambre_commands::tr!("Format cells if")>
                <Select
                    label=label(panel::COND_FORMAT_NEW)
                    choices=conditions
                    selected=condition_at
                    on_pick=pick_condition
                />
            </Field>
            {move || {
                let operands = condition.get().operands();
                let value = ambre_commands::tr!("Value");
                view! {
                    {(operands > 0).then(|| view! {
                        <Field label=value>
                            {typed(value, form, |d| d.values[0].clone(), sound, Callback::new(move |v| send.run(Msg::ValueTyped(Operand::First, v))))}
                        </Field>
                    })}
                    {(operands > 1).then(|| view! {
                        <Field label=ambre_commands::tr!("And")>
                            {typed(value, form, |d| d.values[1].clone(), sound, Callback::new(move |v| send.run(Msg::ValueTyped(Operand::Second, v))))}
                        </Field>
                    })}
                }
            }}
            {move || {
                let stops = condition.get().stops();
                if stops.is_empty() {
                    let styles = styles.clone();
                    view! {
                        <Field label=ambre_commands::tr!("Style")>
                            <Select
                                label=ambre_commands::tr!("Style")
                                choices=styles
                                selected=choice_at
                                on_pick=pick_choice
                            />
                        </Field>
                        {move || (choice.get() == Some(StyleChoice::Custom)).then(|| custom_style(form, theme, send))}
                    }.into_any()
                } else {
                    let colours = stops.iter().map(|stop| stop_colour(*stop, form, send)).collect_view();
                    view! { <div class="ambre-trame-stops">{colours}</div> }.into_any()
                }
            }}
            {move || refusal(refused.get()).map(|words| view! {
                <p class="ambre-trame-protect-note" role="alert">{words}</p>
            })}
            <div class="ambre-trame-rule-actions">
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuCheck
                    label=ambre_commands::tr!("Save the format")
                    on_press=Callback::new(move |()| send.run(Msg::SavePressed))
                />
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuX
                    label=ambre_commands::tr!("Cancel")
                    on_press=Callback::new(move |()| send.run(Msg::CancelPressed))
                />
            </div>
        </div>
    }
    .into_any()
}

/// A text field of the form: the text it shows of the draft, whether the last
/// Save refused it, and where a typed text goes.
fn typed(
    name: &'static str,
    form: RwSignal<State>,
    shown: fn(&Draft) -> String,
    wrong: Signal<bool>,
    on_typed: Callback<String>,
) -> impl IntoView {
    view! {
        <input
            class="ambre-kit-text"
            type="text"
            aria-label=name
            aria-invalid=move || wrong.get().to_string()
            prop:value=move || form.with(|s| s.draft().map(shown).unwrap_or_default())
            on:input=move |ev| on_typed.run(event_target_value(&ev))
        />
    }
}

/// The field of one colour of a scale or of a bar (`TRAME-UI-345`).
fn stop_colour(stop: Stop, form: RwSignal<State>, send: Callback<Msg>) -> impl IntoView {
    let label = ambre_commands::shown(&stop.label());
    let current = Signal::derive(move || form.with(|s| s.draft().map(|d| d.colours.at(stop))));
    view! {
        <Field label=label>
            <span class="ambre-kit-control ambre-trame-cf-custom">
                <ColorPopover
                    title=label
                    icon=icondata::LuPaintBucket
                    face=ambre_chrome::ColourFace::Dot
                    current=current
                    default=Signal::stored(Colours::default().at(stop))
                    reset_label=ambre_commands::tr!("The usual colour")
                    on_pick=Callback::new(move |c: Option<Rgb>| send.run(Msg::ColourPicked(stop, c)))
                />
            </span>
        </Field>
    }
}

/// The controls of a custom style: the fill and the text colour from the
/// pickers of the cell section, then the bold (`TRAME-UI-242`). A reset
/// leaves the cell's own colour, as an absent field of the style does.
fn custom_style(
    form: RwSignal<State>,
    theme: RwSignal<ambre_canvas::Theme>,
    send: Callback<Msg>,
) -> AnyView {
    let custom = Memo::new(move |_| form.with(|s| s.draft().map(|d| d.custom)));
    let fill = Signal::derive(move || custom.get().and_then(|c| c.bg));
    let text = Signal::derive(move || custom.get().and_then(|c| c.fg));
    let bold = Signal::derive(move || {
        Pressed::from_bool(custom.get().is_some_and(|c| c.bold == Weight::Bold))
    });
    view! {
        <Field label=ambre_commands::tr!("Fill")>
            <span class="ambre-kit-control ambre-trame-cf-custom">
                <ColorPopover
                    title=ambre_commands::tr!("Fill")
                    icon=icondata::LuPaintBucket
                    current=fill
                    default=Signal::derive(move || theme_bg_default(theme.get()))
                    reset_label=ambre_commands::tr!("The cell's own fill")
                    on_pick=Callback::new(move |c: Option<Rgb>| send.run(Msg::FillPicked(c)))
                />
            </span>
        </Field>
        <Field label=ambre_commands::tr!("Text")>
            <span class="ambre-kit-control ambre-trame-cf-custom">
                <ColorPopover
                    title=ambre_commands::tr!("Text colour")
                    icon=icondata::LuBaseline
                    current=text
                    default=Signal::derive(move || theme_fg_default(theme.get()))
                    reset_label=ambre_commands::tr!("The cell's own colour")
                    on_pick=Callback::new(move |c: Option<Rgb>| send.run(Msg::TextPicked(c)))
                />
                <IconButton
                    icon=icondata::LuBold
                    label=ambre_commands::tr!("Bold")
                    pressed=Some(bold)
                    on_press=Callback::new(move |()| send.run(Msg::BoldToggled))
                />
            </span>
        </Field>
    }
    .into_any()
}
