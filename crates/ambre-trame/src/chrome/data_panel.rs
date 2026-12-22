// ambre-trame/src/chrome/data_panel.rs
// ============================================================================
// The data sections of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-cell-editing.md` section 3). They are the
// validation, the conditional formats, the "+" row and the filter views.
//
// The sections hold the texts being typed and nothing else. What they show
// comes from the last `DataRules` and `FilterViews` answers the relay keeps,
// and each press becomes one command in `ui::data_forms` (`TRAME-UI-255`).
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{
    ChoiceRow, ChoiceView, ColorPopover, Field, IconButton, IconLook, Pressed, Select,
};
use ambre_core::index::Pos;
use ambre_core::{Commands, PanelSections, Rgb, StaticKey};
use leptos::prelude::*;

use super::color::{theme_bg_default, theme_fg_default};
use super::panel::{label, reach};
use crate::message::{
    CondStyle, RuleKind, RuleScope, TrameCommand, ValidationForm, ValidationOnInvalid, Weight,
};
use crate::ui::data_forms::{ViewList, a1, form_texts, format_line};
use crate::ui::data_tools::{
    CONDITIONS, Condition, RULE_KINDS, SelectionRules, StyleChoice, add_offers, rule_kind,
    section_of,
};
use crate::ui::panel;

/// What the data sections read, which the relay fills and the handler
/// opens. Each field is a signal, so the struct is `Copy`.
#[derive(Clone, Copy)]
pub struct DataSignals {
    /// The data rules over the selection, as the Logic thread last answered.
    pub rules: RwSignal<SelectionRules>,
    /// The filter views of the active sheet.
    pub views: RwSignal<ViewList>,
    /// The sections the "+" row or the cell menu opened since the selection
    /// last changed (`TRAME-UI-249`).
    pub opened: RwSignal<Vec<StaticKey<PanelSections>>>,
    /// The dropdown of a list cell (`TRAME-UI-264`).
    pub list: RwSignal<crate::ui::cell_list::CellList>,
}

impl DataSignals {
    /// Signals that hold no answer yet.
    pub fn new() -> Self {
        Self {
            rules: RwSignal::new(SelectionRules::default()),
            views: RwSignal::new(ViewList::default()),
            opened: RwSignal::new(Vec::new()),
            list: RwSignal::new(crate::ui::cell_list::CellList::Closed),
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

/// A text field of the panel, bound to `value`.
fn text_field(name: String, value: RwSignal<String>) -> impl IntoView {
    view! {
        <input
            class="ambre-kit-text"
            type="text"
            aria-label=name
            prop:value=move || value.get()
            on:input=move |ev| value.set(event_target_value(&ev))
        />
    }
}

/// The labels of the two fields a kind of rule reads.
fn field_names(kind: RuleKind) -> [&'static str; 2] {
    match kind {
        RuleKind::List => [ambre_commands::tr!("Values", "Valeurs"), ""],
        RuleKind::ListRange => [ambre_commands::tr!("Source", "Source"), ""],
        RuleKind::Number | RuleKind::Whole => [
            ambre_commands::tr!("Minimum", "Minimum"),
            ambre_commands::tr!("Maximum", "Maximum"),
        ],
        RuleKind::TextLength => [
            ambre_commands::tr!("Fewest characters", "Caract\u{e8}res minimum"),
            ambre_commands::tr!("Most characters", "Caract\u{e8}res maximum"),
        ],
        RuleKind::Date => [
            ambre_commands::tr!("From", "Du"),
            ambre_commands::tr!("To", "Au"),
        ],
    }
}

/// What an invalid entry may meet, in the order of its list.
const ON_INVALID: [ValidationOnInvalid; 2] =
    [ValidationOnInvalid::Reject, ValidationOnInvalid::Warn];

/// The body of the validation section: the range, the kind, its values,
/// the behaviour under Advanced options, then save and remove
/// (`TRAME-UI-249`, `TRAME-UI-255`).
pub fn validation_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let kind = RwSignal::new(RuleKind::List);
    let first = RwSignal::new(String::new());
    let second = RwSignal::new(String::new());
    let on_invalid = RwSignal::new(ValidationOnInvalid::Reject);
    let message = RwSignal::new(String::new());
    // A rule the Logic thread lists fills the form; none clears it.
    Effect::new(move |_| {
        let stored = data.rules.with(|r| r.validation.clone());
        let [a, b] = stored
            .as_ref()
            .map(|v| form_texts(&v.kind))
            .unwrap_or_default();
        kind.set(
            stored
                .as_ref()
                .and_then(|v| rule_kind(&v.kind))
                .unwrap_or(RuleKind::List),
        );
        first.set(a);
        second.set(b);
        on_invalid.set(
            stored
                .as_ref()
                .map_or(ValidationOnInvalid::Reject, |v| v.on_invalid),
        );
        message.set(stored.map(|v| v.message).unwrap_or_default());
    });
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
            kind.set(*k);
        }
    });
    let invalid_at = Signal::derive(move || {
        let o = on_invalid.get();
        ON_INVALID
            .iter()
            .position(|v| *v == o)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_invalid = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some(v) = p.to_index().and_then(|i| ON_INVALID.get(i)) {
            on_invalid.set(*v);
        }
    });
    let save = Callback::new(move |()| {
        on_data.run(TrameCommand::WriteValidation {
            form: ValidationForm {
                kind: kind.get_untracked(),
                first: first.get_untracked(),
                second: second.get_untracked(),
                on_invalid: on_invalid.get_untracked(),
                message: message.get_untracked(),
            },
        });
    });
    let remove = Callback::new(move |()| {
        if let Some(command) = data.rules.with_untracked(SelectionRules::remove_validation) {
            on_data.run(command);
        }
    });
    let has_rule = move || data.rules.with(|r| r.validation.is_some());
    view! {
        <Field label=ambre_commands::tr!("Applies to", "S'applique \u{e0}")>
            <span class="ambre-trame-applies">{applies}</span>
        </Field>
        <Field label=ambre_commands::tr!("Rule", "R\u{e8}gle")>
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
                    <Field label=a>{text_field(a.to_owned(), first)}</Field>
                    {(!b.is_empty()).then(|| view! {
                        <Field label=b>{text_field(b.to_owned(), second)}</Field>
                    })}
                </span>
            }
        }}
        <details class="ambre-trame-advanced" data-reach=reach(panel::VALIDATION_ON_INVALID)>
            <summary>{ambre_commands::tr!("Advanced options", "Options avanc\u{e9}es")}</summary>
            <Field label=ambre_commands::tr!("Invalid entry", "Saisie non valide")>
                <Select
                    label=label(panel::VALIDATION_ON_INVALID)
                    choices=vec![
                        ChoiceView::text(ambre_commands::tr!("Refuse it", "La refuser")),
                        ChoiceView::text(ambre_commands::tr!("Show a warning", "Afficher un avertissement")),
                    ]
                    selected=invalid_at
                    on_pick=pick_invalid
                    reach=Reach::Property(panel::VALIDATION_ON_INVALID)
                />
            </Field>
            <Field label=ambre_commands::tr!("Message", "Message")>
                {text_field(ambre_commands::tr!("Message", "Message").to_owned(), message)}
            </Field>
        </details>
        <div class="ambre-trame-rule-actions" data-reach=reach(panel::VALIDATION_RULE)>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuCheck
                label=ambre_commands::tr!("Save the rule", "Enregistrer la r\u{e8}gle")
                on_press=save
            />
            {move || has_rule().then(|| view! {
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuTrash2
                    label=ambre_commands::tr!("Remove the rule", "Supprimer la r\u{e8}gle")
                    on_press=remove
                />
            })}
        </div>
    }
    .into_any()
}

/// The scopes the conditional section lists, in the order of its list.
const SCOPES: [RuleScope; 2] = [RuleScope::Selection, RuleScope::Sheet];

/// The body of the conditional formats section: the scope, then one line per
/// format (`TRAME-UI-256`). A new format follows, from a condition, its
/// values and a style (`TRAME-UI-252`). The style is a preset, or Custom with
/// a fill, a text colour and a bold (`TRAME-UI-258`).
pub fn cond_formats_section(
    data: DataSignals,
    theme: RwSignal<ambre_canvas::Theme>,
    on_data: Callback<TrameCommand>,
) -> AnyView {
    let condition = RwSignal::new(Condition::GreaterThan);
    let first = RwSignal::new(String::new());
    let second = RwSignal::new(String::new());
    let choices = StyleChoice::all().collect::<Vec<_>>();
    let choice = RwSignal::new(choices.first().copied().unwrap_or(StyleChoice::Custom));
    let fill = RwSignal::new(None::<Rgb>);
    let text = RwSignal::new(None::<Rgb>);
    let bold = RwSignal::new(Weight::Regular);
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
    let lines = move || {
        let language = ambre_chrome::language();
        data.rules.with(|r| {
            r.cond_formats
                .iter()
                .map(|entry| (entry.clone(), format_line(entry, &language)))
                .collect::<Vec<_>>()
        })
    };
    let condition_at = Signal::derive(move || {
        let c = condition.get();
        CONDITIONS
            .iter()
            .position(|(k, _)| *k == c)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick_condition = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some((c, _)) = p.to_index().and_then(|i| CONDITIONS.get(i)) {
            condition.set(*c);
        }
    });
    let choice_at = {
        let choices = choices.clone();
        Signal::derive(move || {
            let c = choice.get();
            choices
                .iter()
                .position(|v| *v == c)
                .map(Pos::<ChoiceRow>::from_usize)
        })
    };
    let pick_choice = {
        let choices = choices.clone();
        Callback::new(move |p: Pos<ChoiceRow>| {
            if let Some(c) = p.to_index().and_then(|i| choices.get(i)) {
                choice.set(*c);
            }
        })
    };
    let add = Callback::new(move |()| {
        let values = [first.get_untracked(), second.get_untracked()];
        let custom = CondStyle {
            fg: text.get_untracked(),
            bg: fill.get_untracked(),
            bold: bold.get_untracked(),
        };
        let Some(style) = choice.get_untracked().style(custom) else {
            return;
        };
        let command = data
            .rules
            .with_untracked(|r| r.add_format(condition.get_untracked(), &values, style));
        if let Some(command) = command {
            first.set(String::new());
            second.set(String::new());
            on_data.run(command);
        }
    });
    let value_name = ambre_commands::tr!("Value", "Valeur");
    let conditions = CONDITIONS
        .iter()
        .map(|(_, w)| ChoiceView::text(ambre_commands::shown(w)))
        .collect::<Vec<_>>();
    let styles = choices
        .iter()
        .map(|c| ChoiceView::text(ambre_commands::shown(&c.label())))
        .collect::<Vec<_>>();
    view! {
        <Field label=ambre_commands::tr!("Rules for", "R\u{e8}gles pour")>
            <Select
                label=label(panel::COND_FORMAT_RULES)
                choices=vec![
                    ChoiceView::text(ambre_commands::tr!("The selection", "La s\u{e9}lection")),
                    ChoiceView::text(ambre_commands::tr!("The whole sheet", "Toute la feuille")),
                ]
                selected=scope_at
                on_pick=pick_scope
                reach=Reach::Property(panel::COND_FORMAT_RULES)
            />
        </Field>
        <For
            each=lines
            key=|(entry, line)| (entry.id.clone(), line.clone())
            children=move |(entry, line)| {
                let swatch = entry
                    .style
                    .bg
                    .map(|c| format!("#{:06x}", c.bits()))
                    .unwrap_or_else(|| "transparent".to_owned());
                let id = entry.id.clone();
                let tip = line.clone();
                view! {
                    <div class="ambre-trame-rule" data-reach=reach(panel::COND_FORMAT_RULES)>
                        <span class="ambre-trame-rule-swatch" style:background=swatch></span>
                        <span title=tip>{line}</span>
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuTrash2
                            label=ambre_commands::tr!("Remove the format", "Supprimer la mise en forme")
                            on_press=Callback::new(move |()| {
                                if let Some(c) = data.rules.with_untracked(|r| r.remove_format(id.clone())) {
                                    on_data.run(c);
                                }
                            })
                            class="ambre-trame-rule-act"
                        />
                    </div>
                }
            }
        />
        <span class="ambre-kit-control" data-reach=reach(panel::COND_FORMAT_NEW)>
            <Field label=ambre_commands::tr!("Format cells if", "Mettre en forme si")>
                <Select
                    label=label(panel::COND_FORMAT_NEW)
                    choices=conditions
                    selected=condition_at
                    on_pick=pick_condition
                />
            </Field>
            {move || {
                let operands = condition.get().operands();
                view! {
                    {(operands > 0).then(|| view! {
                        <Field label=value_name>{text_field(value_name.to_owned(), first)}</Field>
                    })}
                    {(operands > 1).then(|| view! {
                        <Field label=ambre_commands::tr!("And", "Et")>{text_field(value_name.to_owned(), second)}</Field>
                    })}
                }
            }}
            <Field label=ambre_commands::tr!("Style", "Style")>
                <Select
                    label=ambre_commands::tr!("Style", "Style")
                    choices=styles
                    selected=choice_at
                    on_pick=pick_choice
                />
            </Field>
            {move || (choice.get() == StyleChoice::Custom).then(|| custom_style(fill, text, bold, theme))}
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuPlus
                label=ambre_commands::tr!("Add the format", "Ajouter la mise en forme")
                on_press=add
            />
        </span>
    }
    .into_any()
}

/// The controls of a custom style: the fill and the text colour from the
/// pickers of the cell section, then the bold (`TRAME-UI-258`). A reset
/// leaves the cell's own colour, as an absent field of the style does.
fn custom_style(
    fill: RwSignal<Option<Rgb>>,
    text: RwSignal<Option<Rgb>>,
    bold: RwSignal<Weight>,
    theme: RwSignal<ambre_canvas::Theme>,
) -> AnyView {
    view! {
        <Field label=ambre_commands::tr!("Fill", "Remplissage")>
            <span class="ambre-kit-control ambre-trame-cf-custom">
                <ColorPopover
                    title=ambre_commands::tr!("Fill", "Remplissage")
                    icon=icondata::LuPaintBucket
                    current=fill
                    default=Signal::derive(move || theme_bg_default(theme.get()))
                    reset_label=ambre_commands::tr!("The cell's own fill", "Le remplissage de la cellule")
                    on_pick=Callback::new(move |c: Option<Rgb>| fill.set(c))
                />
            </span>
        </Field>
        <Field label=ambre_commands::tr!("Text", "Texte")>
            <span class="ambre-kit-control ambre-trame-cf-custom">
                <ColorPopover
                    title=ambre_commands::tr!("Text colour", "Couleur du texte")
                    icon=icondata::LuBaseline
                    current=text
                    default=Signal::derive(move || theme_fg_default(theme.get()))
                    reset_label=ambre_commands::tr!("The cell's own colour", "La couleur de la cellule")
                    on_pick=Callback::new(move |c: Option<Rgb>| text.set(c))
                />
                <IconButton
                    icon=icondata::LuBold
                    label=ambre_commands::tr!("Bold", "Gras")
                    pressed=Some(Signal::derive(move || Pressed::from_bool(bold.get() == Weight::Bold)))
                    on_press=Callback::new(move |()| bold.update(|w| {
                        *w = match w {
                            Weight::Regular => Weight::Bold,
                            Weight::Bold => Weight::Regular,
                        };
                    }))
                />
            </span>
        </Field>
    }
    .into_any()
}

/// The "+" row: one button per section the panel hides (`TRAME-UI-250`).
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
/// (`TRAME-UI-257`). Each line opens or leaves its view. A name field saves
/// what the sheet shows (`TRAME-UI-254`).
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
                                    ambre_commands::tr!("Close the view", "Fermer la vue")
                                } else {
                                    ambre_commands::tr!("Open the view", "Ouvrir la vue")
                                }
                                on_press=Callback::new(move |()| {
                                    if let Some(c) = data.views.with_untracked(|v| v.toggle(&id)) {
                                        on_data.run(c);
                                    }
                                })
                                class="ambre-trame-rule-act"
                            />
                            <IconButton
                                look=IconLook::Ghost
                                icon=icondata::LuTrash2
                                label=ambre_commands::tr!("Delete the view", "Supprimer la vue")
                                on_press=Callback::new(move |()| {
                                    on_data.run(TrameCommand::DeleteFilterView { view_id: gone.clone() });
                                })
                                class="ambre-trame-rule-act"
                            />
                        </div>
                    }
                }
            />
            <Field label=ambre_commands::tr!("New view", "Nouvelle vue")>
                <input
                    class="ambre-kit-text"
                    type="text"
                    aria-label=ambre_commands::tr!("Name of the view", "Nom de la vue")
                    placeholder=ambre_commands::tr!("Name, then Enter", "Nom, puis Entr\u{e9}e")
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
        </div>
    }
    .into_any()
}
