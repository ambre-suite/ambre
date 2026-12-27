// ambre-trame/src/chrome/data_panel.rs
// ============================================================================
// The data sections of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-cell-editing.md` section 3). They are the
// validation, the "+" row and the filter views.
//
// The sections hold the texts being typed and nothing else. What they show
// comes from the last `DataRules` and `FilterViews` answers the relay keeps,
// and each press becomes one command in `ui::data_forms` (`TRAME-UI-239`).
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, Field, For, IconButton, IconLook, PanelSection, Select};
use ambre_core::index::Pos;
use ambre_core::{Commands, PanelSections, StaticKey};
use leptos::prelude::*;

use super::panel::{label, reach};
use crate::message::{RuleKind, TrameCommand, ValidationForm};
use crate::ui::data_forms::{ViewList, a1};
use crate::ui::data_tools::{RULE_KINDS, SelectionRules, add_offers, section_of};
use crate::ui::panel;
use crate::ui::validation_form_state::{Ask, Msg, ON_INVALID, State};

/// What the data sections read, which the relay fills and the handler
/// opens. Each field is a signal, so the struct is `Copy`.
#[derive(Clone, Copy)]
pub struct DataSignals {
    /// The data rules over the selection, as the Logic thread last answered.
    pub rules: RwSignal<SelectionRules>,
    /// The filter views of the active sheet.
    pub views: RwSignal<ViewList>,
    /// The defined names of the workbook, which the name box reads too.
    pub names: RwSignal<crate::ui::names::NameList>,
    /// The sections the "+" row or the cell menu opened since the selection
    /// last changed (`TRAME-UI-233`).
    pub opened: RwSignal<Vec<StaticKey<PanelSections>>>,
    /// The dropdown of a list cell (`TRAME-UI-248`).
    pub list: RwSignal<crate::ui::cell_list::CellList>,
    /// The selected chart, which the view publishes. The panel shows it in
    /// place of the cells (`TRAME-UI-328`).
    pub chart: RwSignal<Option<crate::ui::chart_panel::ChartPanel>>,
}

impl DataSignals {
    /// Signals that hold no answer yet.
    pub fn new() -> Self {
        Self {
            rules: RwSignal::new(SelectionRules::default()),
            views: RwSignal::new(ViewList::default()),
            names: RwSignal::new(crate::ui::names::NameList::default()),
            opened: RwSignal::new(Vec::new()),
            list: RwSignal::new(crate::ui::cell_list::CellList::Closed),
            chart: RwSignal::new(None),
        }
    }

    /// Show the section `command` opens, and the panel. False when the
    /// command opens no section.
    pub fn open(&self, command: StaticKey<Commands>) -> bool {
        let Some(section) = section_of(command) else {
            return false;
        };
        self.opened.update(|o| {
            if !o.contains(&section) {
                o.push(section);
            }
        });
        ambre_chrome::show_panel();
        true
    }
}

impl Default for DataSignals {
    fn default() -> Self {
        Self::new()
    }
}

/// A text field of the validation form: the text it shows of the form, and
/// where a typed text goes.
fn typed_field(
    name: String,
    form: RwSignal<State>,
    shown: fn(&ValidationForm) -> String,
    on_typed: impl Fn(String) + 'static,
) -> impl IntoView {
    view! {
        <input
            class="ambre-kit-text"
            type="text"
            aria-label=name
            prop:value=move || form.with(|s| shown(s.form()))
            on:input=move |ev| on_typed(event_target_value(&ev))
        />
    }
}

/// The labels of the two fields a kind of rule reads.
fn field_names(kind: RuleKind) -> [&'static str; 2] {
    match kind {
        RuleKind::List => [ambre_commands::tr!("Values"), ""],
        RuleKind::ListRange => [ambre_commands::tr!("Source"), ""],
        RuleKind::Number | RuleKind::Whole => [
            ambre_commands::tr!("Minimum"),
            ambre_commands::tr!("Maximum"),
        ],
        RuleKind::TextLength => [
            ambre_commands::tr!("Fewest characters"),
            ambre_commands::tr!("Most characters"),
        ],
        RuleKind::Date => [ambre_commands::tr!("From"), ambre_commands::tr!("To")],
    }
}

/// The body of the validation section: the range, the kind, its values,
/// the behaviour under Advanced options, then save and remove
/// (`TRAME-UI-233`, `TRAME-UI-239`).
pub fn validation_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let form = RwSignal::new(State::default());
    let send = move |msg: Msg| {
        if let Some(Some(Ask::Save(form))) = form.try_update(|form| form.update(msg)) {
            on_data.run(TrameCommand::WriteValidation { form });
        }
    };
    // The relay writes the rules at every event of the workbook, so the memo
    // lets through a new selection or a new rule alone.
    let listed = Memo::new(move |_| data.rules.with(|r| (r.selection, r.validation.clone())));
    Effect::new(move |_| {
        let (selection, stored) = listed.get();
        send(Msg::Listed(selection, stored));
    });
    // The two fields are built again on a new kind, never on a letter.
    let kind = Memo::new(move |_| form.with(|s| s.form().kind));
    let applies = move || {
        data.rules.with(|r| {
            r.validation
                .as_ref()
                .map(|v| v.range)
                .or(r.selection)
                .map(a1)
                .unwrap_or_default()
        })
    };
    let kinds = RULE_KINDS
        .iter()
        .map(|(_, words)| ChoiceView::text(ambre_commands::shown(words)))
        .collect::<Vec<_>>();
    let kind_at = Signal::derive(move || {
        let k = kind.get();
        RULE_KINDS
            .iter()
            .position(|(r, _)| *r == k)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_kind = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some((k, _)) = p.to_index().and_then(|i| RULE_KINDS.get(i)) {
            send(Msg::KindPicked(*k));
        }
    });
    let invalid_at = Signal::derive(move || {
        let o = form.with(|s| s.form().on_invalid);
        ON_INVALID
            .iter()
            .position(|(v, _)| *v == o)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_invalid = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some((v, _)) = p.to_index().and_then(|i| ON_INVALID.get(i)) {
            send(Msg::OnInvalidPicked(*v));
        }
    });
    let save = Callback::new(move |()| send(Msg::SavePressed));
    let remove = Callback::new(move |()| {
        if let Some(command) = data.rules.with_untracked(SelectionRules::remove_validation) {
            on_data.run(command);
        }
    });
    let behaviours = ON_INVALID
        .iter()
        .map(|(_, words)| ChoiceView::text(ambre_commands::shown(words)))
        .collect::<Vec<_>>();
    let has_rule = move || data.rules.with(|r| r.validation.is_some());
    view! {
        <Field label=ambre_commands::tr!("Applies to")>
            <span class="ambre-trame-applies">{applies}</span>
        </Field>
        <Field label=ambre_commands::tr!("Rule")>
            <Select
                label=label(panel::VALIDATION_RULE)
                choices=kinds
                selected=kind_at
                on_pick=pick_kind
                reach=Reach::Property(panel::VALIDATION_RULE)
            />
        </Field>
        {move || {
            let [a, b] = field_names(kind.get());
            view! {
                <span class="ambre-kit-control" data-reach=reach(panel::VALIDATION_RULE)>
                    <Field label=a>{typed_field(a.to_owned(), form, |f| f.first.clone(), move |v| send(Msg::FirstTyped(v)))}</Field>
                    {(!b.is_empty()).then(|| view! {
                        <Field label=b>{typed_field(b.to_owned(), form, |f| f.second.clone(), move |v| send(Msg::SecondTyped(v)))}</Field>
                    })}
                </span>
            }
        }}
        <details class="ambre-trame-advanced" data-reach=reach(panel::VALIDATION_ON_INVALID)>
            <summary>{ambre_commands::tr!("Advanced options")}</summary>
            <Field label=ambre_commands::tr!("Invalid entry")>
                <Select
                    label=label(panel::VALIDATION_ON_INVALID)
                    choices=behaviours
                    selected=invalid_at
                    on_pick=pick_invalid
                    reach=Reach::Property(panel::VALIDATION_ON_INVALID)
                />
            </Field>
            <Field label=ambre_commands::tr!(ctxt = "data_panel", "Message")>
                {typed_field(
                    ambre_commands::tr!(ctxt = "data_panel", "Message").to_owned(),
                    form,
                    |f| f.message.clone(),
                    move |v| send(Msg::MessageTyped(v)),
                )}
            </Field>
        </details>
        <div class="ambre-trame-rule-actions" data-reach=reach(panel::VALIDATION_RULE)>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuCheck
                label=ambre_commands::tr!("Save the rule")
                on_press=save
            />
            {move || has_rule().then(|| view! {
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuTrash2
                    label=ambre_commands::tr!("Remove the rule")
                    on_press=remove
                />
            })}
        </div>
    }
    .into_any()
}

/// The section `key` of the panel over the data rules, `None` for another key.
pub fn data_section(
    key: StaticKey<PanelSections>,
    data: DataSignals,
    theme: RwSignal<ambre_canvas::Theme>,
    on_data: Callback<TrameCommand>,
) -> Option<PanelSection> {
    Some(match key {
        k if k == panel::VALIDATION => PanelSection::new(
            k,
            ambre_commands::tr!("Data validation"),
            icondata::LuListChecks,
            move || validation_section(data, on_data),
        ),
        k if k == panel::COND_FORMATS => PanelSection::new(
            k,
            ambre_commands::tr!("Conditional formatting"),
            icondata::LuPaintbrush,
            move || super::cond_format_panel::cond_formats_section(data, theme, on_data),
        ),
        k if k == panel::PROTECTIONS => PanelSection::new(
            k,
            ambre_commands::tr!("Protected cells"),
            icondata::LuLock,
            move || super::protection_panel::protection_section(data, on_data),
        ),
        k if k == panel::NAMES => PanelSection::new(
            k,
            ambre_commands::tr!("Names"),
            icondata::LuTag,
            move || super::names_panel::names_section(data, on_data),
        ),
        _ => return None,
    })
}

/// The "+" row: one button per section the panel hides (`TRAME-UI-234`).
pub fn add_row(
    shown: Memo<Vec<StaticKey<PanelSections>>>,
    data: DataSignals,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    (move || {
        add_offers(&shown.get())
            .into_iter()
            .filter_map(|id| ambre_chrome::commands::find(crate::ui::commands::COMMANDS, id))
            .map(|c| {
                let id = c.id;
                let title = ambre_commands::shown(&c.title)
                    .trim_end_matches("...")
                    .to_owned();
                view! {
                    <button
                        type="button"
                        data-reach=Reach::Command(id).marker()
                        on:click=move |_| {
                            if !data.open(id) {
                                on_command.run(id);
                            }
                        }
                    >
                        {format!("+ {title}")}
                    </button>
                }
            })
            .collect_view()
    })
    .into_any()
}

/// The filter views of the sheet, under the sort and filter commands
/// (`TRAME-UI-241`). Each line opens or leaves its view. A name field saves
/// what the sheet shows (`TRAME-UI-238`).
pub fn filter_views(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let name = RwSignal::new(String::new());
    let save = move || {
        let command = data.views.with_untracked(|v| v.save(&name.get_untracked()));
        if let Some(command) = command {
            name.set(String::new());
            on_data.run(command);
        }
    };
    let views = move || data.views.with(|v| (v.views.clone(), v.active.clone()));
    view! {
        <div class="ambre-trame-views" data-reach=reach(panel::FILTER_VIEWS)>
            <For
                each=move || {
                    let (all, active) = views();
                    all.into_iter()
                        .map(|v| {
                            let open = active.as_ref() == Some(&v.id);
                            (v, open)
                        })
                        .collect::<Vec<_>>()
                }
                key=|(v, open)| (v.id.clone(), v.name.clone(), *open)
                children=move |(view_entry, open)| {
                    let id = view_entry.id.clone();
                    let gone = id.clone();
                    view! {
                        <div class="ambre-trame-rule" data-open=open.to_string()>
                            <span>{view_entry.name.clone()}</span>
                            <IconButton
                                look=IconLook::Ghost
                                icon=if open { icondata::LuEyeOff } else { icondata::LuEye }
                                label=if open {
                                    ambre_commands::tr!("Close the view")
                                } else {
                                    ambre_commands::tr!("Open the view")
                                }
                                on_press=Callback::new(move |()| {
                                    if let Some(c) = data.views.with_untracked(|v| v.toggle(&id)) {
                                        on_data.run(c);
                                    }
                                })
                                class="ambre-trame-rule-act"
                            />
                            <ambre_chrome::WriterOnly>
                                <IconButton
                                    look=IconLook::Ghost
                                    icon=icondata::LuTrash2
                                    label=ambre_commands::tr!("Delete the view")
                                    on_press={
                                        let gone = gone.clone();
                                        Callback::new(move |()| {
                                            on_data.run(TrameCommand::DeleteFilterView { view_id: gone.clone() });
                                        })
                                    }
                                    class="ambre-trame-rule-act"
                                />
                            </ambre_chrome::WriterOnly>
                        </div>
                    }
                }
            />
            <ambre_chrome::WriterOnly>
            <Field label=ambre_commands::tr!("New view")>
                <input
                    class="ambre-kit-text"
                    type="text"
                    aria-label=ambre_commands::tr!("Name of the view")
                    placeholder=ambre_commands::tr!("Name, then Enter")
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        if ev.key() == "Enter" {
                            ev.prevent_default();
                            save();
                        }
                    }
                />
            </Field>
            </ambre_chrome::WriterOnly>
        </div>
    }
    .into_any()
}
