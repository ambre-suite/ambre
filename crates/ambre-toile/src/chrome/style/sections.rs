//! The sections of the context panel and the fields of each.

use super::super::text_controls::{MARKS, TextControls};
use super::super::{arrow, combine, icon_of, layout, marks};
use super::board::{css_of, grid_select, grounds};
use super::lock::{held_section, unless_held};
use crate::message::{ElementStyle, FontFamily, LookEdit, PlaceField, TextEdit};
use crate::ui::burst_form_state::{self, Ask, Held};
use crate::ui::commands as registry;
use crate::ui::deck::{DeckIntent, DeckSignals};
use crate::ui::menu;
use crate::ui::menu::CtxScope;
use crate::ui::panel::{self, PanelEdit, PanelKind};
use crate::ui::style::{Mix, StyleModel};
use ambre_chrome::commands::Reading;
use ambre_chrome::{
    ActionButton, ActionFace, ActionFlow, Availability, ColourField, Debouncer, Field, FontField,
    FontSizeSelect, JoinedGroup, LengthField, PanelContent, PanelSection, Pressed,
};
use ambre_core::{Board, Bounded, Commands, FontSize, Px, Radians, Rgba, StaticKey, StoredBoard};
use leptos::prelude::*;
use std::time::Duration;

/// How long the panel waits after the last edit before emitting the coalesced
/// `RestyleElements` (`toile-styles`, "edits are debounced"). Short enough to feel
/// live, long enough to fold a slider drag into a single command.
const RESTYLE_DEBOUNCE: Duration = Duration::from_millis(120);

/// The property of `id`. Every id this module names is in the table.
pub(super) fn prop(
    id: StaticKey<ambre_core::Properties>,
) -> &'static ambre_chrome::commands::Property {
    panel::property(id)
}

/// What the panel reads off the selection and hands back to the view.
#[derive(Clone, Copy)]
pub struct ToilePanelSignals {
    /// The common style of the selection, `None` with nothing selected.
    pub model: RwSignal<Option<StyleModel>>,
    /// The scope of the selection, for the lock and the group buttons.
    pub scope: RwSignal<CtxScope>,
    /// The shared command sink.
    pub on_command: Callback<StaticKey<Commands>>,
    /// The writes of the controls, one field each, which the view turns into
    /// one command apiece (`CHROME-688`).
    pub edits: RwSignal<Vec<PanelEdit>>,
    /// The snap and the ground of the board, which the board section shows,
    /// and the write the view turns into its command.
    pub board: RwSignal<crate::ui::grid::BoardLook>,
    /// The board's frames, which the frames section lists, and the intent
    /// that selects one (`CHROME-251`).
    pub deck: DeckSignals,
    /// The count of the selection, which the subtitle reads.
    pub stats: RwSignal<Option<crate::ui::status::SelStats>>,
}

/// The value of one field, mixed when the selection disagrees on it.
fn reading<T>(value: T, mix: Mix) -> Reading<T> {
    if mix.is_mixed() {
        Reading::Mixed
    } else {
        Reading::Uniform(value)
    }
}

/// The title and the sections of the board's context panel.
pub fn toile_panel(signals: ToilePanelSignals) -> PanelContent {
    let ToilePanelSignals {
        model,
        scope,
        on_command,
        edits,
        board: look,
        deck,
        stats,
    } = signals;
    let kind = Memo::new(move |_| model.with(|m| PanelKind::of(m.as_ref())));

    // A locked element opens no text (`TOILE-UI-564`).
    let opens = Memo::new(move |_| model.with(|m| PanelKind::edits_text(m.as_ref())));

    let unless_held = unless_held(model);
    let free = move |section: AnyView| held_section(unless_held, section);
    let send = move |edit: PanelEdit| edits.update(|e| e.push(edit));

    // The fields a drag or a burst of presses changed. Nothing on the page
    // shows them, so no signal holds them.
    let burst = StoredValue::new(burst_form_state::State::default());
    let debouncer = Debouncer::new();
    let settle = move || {
        for ask in burst
            .try_update_value(|b| b.update(burst_form_state::Msg::Settled))
            .unwrap_or_default()
        {
            if let Ask::Send(waited) = ask {
                edits.update(|e| e.extend(waited.into_iter().map(PanelEdit::from)));
            }
        }
    };
    let hold = move |edit: Held| {
        for ask in burst
            .try_update_value(|b| b.update(burst_form_state::Msg::Changed(edit)))
            .unwrap_or_default()
        {
            if ask == Ask::Wait {
                debouncer.call(RESTYLE_DEBOUNCE, settle);
            }
        }
    };
    let commit = move |edit: LookEdit| {
        if let Some(edit) =
            model.with_untracked(|m| m.as_ref().map(|m| Held::Look(m.on.clone(), vec![edit])))
        {
            hold(edit);
        }
    };

    // A text control writes one change, at once: two presses in a row are two
    // changes.
    let write = super::super::text_controls::writes(model, edits);
    let controls = TextControls { model, write };
    // A drag in the colour picker over whole texts is one command. Under edit
    // the letters follow it.
    let on_ink = Callback::new(move |ink: Option<Rgba>| {
        let edit = TextEdit::Ink(ink);
        if kind.get_untracked() == PanelKind::Text {
            write.run(edit);
        } else if let Some(edit) =
            model.with_untracked(|m| m.as_ref().map(|m| Held::Text(m.on.clone(), edit)))
        {
            hold(edit);
        }
    });

    let base = move || model.get().map(|m| (m.base, m.mixed));
    let colour = move |field: fn(&ElementStyle) -> Option<Rgba>,
                       mix: fn(&crate::ui::style::MixedFlags) -> Mix| {
        Signal::derive(move || {
            base().map_or(Reading::Uniform(None), |(b, m)| reading(field(&b), mix(&m)))
        })
    };
    // A text action: the icon of the command, then its label, in the
    // button system of the panel (`CHROME-405`, `CHROME-406`).
    let labelled = move |id: StaticKey<Commands>| {
        ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
            view! {
                <ActionButton
                    command=c
                    icon_of=icon_of
                    on_command=on_command
                    availability=if [menu::DUPLICATE, menu::GROUP].contains(&id) {
                        unless_held
                    } else {
                        Signal::stored(Availability::Enabled)
                    }
                />
            }
        })
    };

    // A command as its icon alone, its name and chord in the tooltip
    // (`CHROME-221`, `CHROME-402`).
    let icon = move |id: StaticKey<Commands>| {
        ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
            view! {
                <ActionButton
                    command=c
                    icon_of=icon_of
                    on_command=on_command
                    face=ActionFace::Icon
                    availability=if id == menu::UNLOCK {
                        Signal::stored(Availability::Enabled)
                    } else {
                        unless_held
                    }
                />
            }
        })
    };
    // A bar of icons drawn as one segmented control and named for a screen
    // reader. The mockup groups the stacking orders and the alignments so
    // (`CHROME-431`, `CHROME-438`, `CHROME-462`).
    let icon_bar = move |label: &'static str, ids: &'static [StaticKey<Commands>]| {
        let buttons: Vec<_> = ids.iter().filter_map(|&id| icon(id)).collect();
        view! { <JoinedGroup label=label>{buttons}</JoinedGroup> }
    };

    // A row of each command the context menu reaches that the panel shows
    // nowhere else, in the order of the menu (`CHROME-341`).
    let further = move || {
        (move || {
            scope
                .with(panel::further_rows)
                .into_iter()
                .filter_map(labelled)
                .collect_view()
        })
        .into_any()
    };

    // The place and the size of a lone shape take four columns. Each is a
    // label over a field of the number alone, and the rotation follows in
    // degrees. Each write is one command, so one undo step (`CHROME-247`,
    // `CHROME-248`, `CHROME-336`).
    let position = move || {
        let placed = move || model.get().and_then(|m| m.placement);
        let field = move |get: fn(&panel::Placement) -> Px<Board>| {
            Signal::derive(move || placed().map_or(Reading::Mixed, |p| Reading::Uniform(get(&p))))
        };
        let write = move |make: fn(Px<Board>) -> PlaceField| {
            Callback::new(move |v: Px<Board>| {
                if let Some(p) = placed() {
                    send(PanelEdit::Place(p.id, make(v)));
                }
            })
        };
        let rotation = Signal::derive(move || {
            placed().map_or(Reading::Mixed, |p| Reading::Uniform(p.rotation))
        });
        // One column builder serves the four places and sizes, so the
        // section adds one view type, not four.
        let column = move |name: &'static str,
                           id,
                           get: fn(&panel::Placement) -> Px<Board>,
                           make: fn(Px<Board>) -> PlaceField| {
            view! {
                <label class="toile-mini">
                    <span>{name}</span>
                    <LengthField property=prop(id) value=field(get) on_write=write(make) />
                </label>
            }
            .into_any()
        };
        // An element its frame lays out shows its place and does not edit it
        // (`TOILE-UI-578`).
        let laid = Memo::new(move |_| {
            placed().is_some_and(|p| p.placed_by == crate::message::PlacedBy::Rule)
        });
        let corner: Vec<AnyView> = vec![
            column(
                "X",
                panel::X,
                |p| Px::<Board>::new(p.frame.x0),
                PlaceField::X,
            ),
            column(
                "Y",
                panel::Y,
                |p| Px::<Board>::new(p.frame.y0),
                PlaceField::Y,
            ),
        ];
        let size: Vec<AnyView> = vec![
            column(
                "W",
                panel::WIDTH,
                |p| Px::<Board>::new(p.frame.width()),
                PlaceField::Width,
            ),
            column(
                "H",
                panel::HEIGHT,
                |p| Px::<Board>::new(p.frame.height()),
                PlaceField::Height,
            ),
        ];
        view! {
            <div class="toile-place">
                <fieldset class="toile-set" prop:disabled=laid>{corner}</fieldset>
                {size}
            </div>
            {move || laid.get().then(|| view! {
                <p class="toile-hint">
                    {ambre_commands::tr!("The frame gives this element its place. Drag it to change the order.")}
                </p>
            })}
            <Field label=ambre_commands::shown(&prop(panel::ROTATION).title)>
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::ROTATION)
                        value=rotation
                        on_write=Callback::new(move |r: Radians| {
                            if let Some(p) = placed() {
                                send(PanelEdit::Place(p.id, PlaceField::Rotation(r)));
                            }
                        })
                    />
                </span>
            </Field>
        }
        .into_any()
    };

    // The board's frames, each with the count of its items. A press selects
    // the frame (`CHROME-251`).
    let frames = move || {
        let list = move || {
            let view = deck.view.get();
            let rows: Vec<_> = view.slides.into_iter().chain(view.off_deck).collect();
            if rows.is_empty() {
                return view! { <p class="ambre-kit-empty">{ambre_commands::tr!("No frames")}</p> }
                    .into_any();
            }
            rows.into_iter()
                .map(|f| {
                    let id = f.id.clone();
                    let name = if f.name.is_empty() {
                        ambre_commands::tr!("Untitled frame").to_owned()
                    } else {
                        f.name
                    };
                    let count = f.items.get();
                    let items = ambre_commands::trn!("{count} item", "{count} items", count);
                    view! {
                        <button
                            r#type="button"
                            class="ambre-kit-command ambre-kit-frame"
                            on:mousedown=|ev| ev.prevent_default()
                            on:click=move |_| deck.intent.set(Some(DeckIntent::Select(id.clone())))
                        >
                            <leptos_icons::Icon icon=icondata::LuSquare />
                            <span>{name}</span>
                            <span class="ambre-kit-count">{items}</span>
                        </button>
                    }
                })
                .collect_view()
                .into_any()
        };
        view! { <div class="ambre-kit-row">{list}</div> }.into_any()
    };

    // The ground and the grid of the board, as the mockup draws them
    // (`CHROME-334`). The snap is a setting of the user, so it lives in the
    // status bar alone (`TOILE-UI-429`, `TOILE-UI-434`).
    // The Grid row names the unit the board holds now: the first frame
    // brings it after the mount, and a peer can rewrite it (`CHROME-365`).
    let unit = Memo::new(move |_| look.with(|l| l.unit));
    let grid = Memo::new(move |_| look.with(|l| l.grid));
    let board = move || {
        view! {
            <Field label=ambre_commands::shown(&prop(panel::BACKGROUND).title)>{grounds(look)}</Field>
            <Field label=ambre_commands::tr!("Grid")>
                {move || grid_select(look, on_command, unit.get(), grid.get())}
            </Field>
            <ActionFlow>
                {labelled(crate::ui::menu_bar::COMMENTS)}
                {further()}
            </ActionFlow>
        }
        .into_any()
    };

    // The fill, the stroke, the corners and the opacity of the selection
    // (`CHROME-335`, `CHROME-339`).
    let shape = move || {
        let corner = Signal::derive(move || {
            base().map_or(Reading::Uniform(Px::<StoredBoard>::ZERO), |(b, m)| {
                reading(b.corner, m.corner)
            })
        });
        view! {
            <Field label=ambre_commands::shown(&prop(panel::FILL).title)>
                {fills(Signal::derive(move || base().and_then(|(b, m)| (!m.fill.is_mixed()).then_some(b.fill).flatten())), commit)}
            </Field>
            {stroke_fields(base, commit)}
            <Field label=ambre_commands::tr!("Corners")>
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::CORNERS)
                        value=corner
                        on_write=Callback::new(move |r| commit(LookEdit::Corner(r)))
                    />
                </span>
            </Field>
            {opacity_field(base, commit)}
        }
        .into_any()
    };

    let text = move || {
        let font = Signal::derive(move || {
            base().map_or(Reading::Uniform(None), |(b, m)| {
                // A family the picker does not offer shows the default entry.
                reading(
                    b.font.family.filter(|f| f.picker_label().is_some()),
                    m.font_family,
                )
            })
        });
        let size = Signal::derive(move || {
            base()
                .filter(|(_, m)| !m.font_size.is_mixed())
                .and_then(|(b, _)| b.font.size.as_fixed())
        });
        // The size an automatic entry draws, which the closed field shows
        // (`TOILE-UI-397`).
        let drawn = Signal::derive(move || {
            model.with(|m| {
                m.as_ref()
                    .filter(|m| !m.mixed.font_size.is_mixed())
                    .and_then(|m| m.drawn_size)
            })
        });
        view! {
            // The family and the size share the one field of the mockup
            // (`CHROME-493`).
            <Field label=ambre_commands::shown(&prop(panel::FONT).title)>
                <div class="ambre-font-field">
                    <FontField
                        property=prop(panel::FONT)
                        default_label=crate::message::default_face_label()
                        default_name=crate::message::default_face_name()
                        value=font
                        on_write=Callback::new(move |f: Option<FontFamily>| write.run(TextEdit::Family(f)))
                    />
                    <span data-reach=ambre_chrome::commands::Reach::Property(panel::SIZE).marker()>
                        <FontSizeSelect
                            current=size
                            on_pick=Callback::new(move |p: Option<FontSize>| {
                                write.run(TextEdit::Size(p))
                            })
                            auto_label=ambre_commands::tr!("Auto")
                            drawn=drawn
                        />
                    </span>
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Colour")>
                <ColourField
                    property=prop(panel::TEXT_COLOUR)
                    icon=icondata::LuBaseline
                    value=colour(|s| s.text_color, |m| m.text_color)
                    default=Signal::derive(|| Rgba::from_bits(0x1a1a_1aff))
                    reset_label=ambre_commands::tr!("Default")
                    on_write=on_ink
                    layout=ambre_chrome::ColourLayout::Current
                />
            </Field>
            <Field label=ambre_commands::tr!("Style")>
                {controls.buttons(&MARKS)}
            </Field>
            {controls.paragraph_rows()}
            // The Text entry of the context bar has its home here, for one
            // element alone (`CHROME-208`, `CHROME-340`, `CHROME-433`).
            // The panel names it `Edit the text`, the bar `Text`, as the
            // mockup does (`CHROME-499`).
            {move || opens.get().then(|| view! {
                <ActionFlow>
                    {ambre_chrome::commands::find(registry::COMMANDS, menu::EDIT_TEXT).map(|c| view! {
                        <ActionButton
                            command=c
                            icon_of=icon_of
                            on_command=on_command
                            label=Some(ambre_commands::words!("Edit the text"))
                        />
                    })}
                </ActionFlow>
            })}
        }
        .into_any()
    };

    // The four stacking orders as one bar of icons, then the lock and
    // delete as their universal icons (`CHROME-438`, `CHROME-426`).
    // Duplicate and Group follow as text actions, then what the context
    // menu adds (`CHROME-427`, `CHROME-341`).
    let arrange = move || {
        // A control that shows while the scope meets `when`. The predicate
        // is a function pointer, so every such control shares one view type.
        let shown_icon = move |when: fn(&CtxScope) -> bool, id: StaticKey<Commands>| {
            (move || scope.with(when).then(|| icon(id))).into_any()
        };
        let shown_text = move |when: fn(&CtxScope) -> bool, id: StaticKey<Commands>| {
            (move || scope.with(when).then(|| labelled(id))).into_any()
        };
        view! {
            <Field label=ambre_commands::tr!("Order")>
                {icon_bar(ambre_commands::tr!("Order"), &panel::ORDER)}
            </Field>
            <Field label=ambre_commands::tr!("Element")>
                {shown_icon(|s| s.locks.any_unlocked(), menu::LOCK)}
                {shown_icon(|s| s.locks.any_locked(), menu::UNLOCK)}
                {icon(menu::DELETE)}
            </Field>
            <ActionFlow>
                {labelled(menu::DUPLICATE)}
                {shown_text(CtxScope::multi, menu::GROUP)}
                {further()}
            </ActionFlow>
        }
        .into_any()
    };

    // The three alignments of each axis and the two distributions, each a
    // bar of icons, for two elements or more (`CHROME-430`, `CHROME-431`).
    let align = move || {
        let [horizontal, vertical, distribute] = panel::ALIGNED;
        view! {
            <Field label=ambre_commands::tr!("Horizontal")>
                {icon_bar(ambre_commands::tr!("Align horizontally"), horizontal)}
            </Field>
            <Field label=ambre_commands::tr!("Vertical")>
                {icon_bar(ambre_commands::tr!("Align vertically"), vertical)}
            </Field>
            <Field label=ambre_commands::tr!("Distribute")>
                {icon_bar(ambre_commands::tr!("Distribute"), distribute)}
            </Field>
        }
        .into_any()
    };

    // The kinds of line and the arrowheads. The ones the selected arrows
    // share read pressed (`TOILE-UI-559`).
    let wire_bar = move |label: &'static str, ids: &'static [StaticKey<Commands>]| {
        let buttons: Vec<_> = ids
            .iter()
            .filter_map(|&id| {
                let command = ambre_chrome::commands::find(registry::COMMANDS, id)?;
                Some(view! {
                    <ActionButton
                        command=command
                        icon_of=icon_of
                        on_command=on_command
                        face=ActionFace::Icon
                        pressed=Some(arrow::pressed(model, id))
                    />
                })
            })
            .collect();
        view! { <JoinedGroup label=label>{buttons}</JoinedGroup> }
    };
    let connector = move || {
        view! {
            <Field label=ambre_commands::tr!("Line")>
                {wire_bar(ambre_commands::tr!("Line"), &arrow::LINES)}
            </Field>
            <Field label=ambre_commands::tr!("Arrowheads")>
                {wire_bar(ambre_commands::tr!("Arrowheads"), &arrow::HEADS)}
            </Field>
            {stroke_fields(base, commit)}
            {opacity_field(base, commit)}
            <Field label=ambre_commands::tr!("Order")>
                {icon_bar(ambre_commands::tr!("Order"), &[menu::BRING_FRONT, menu::SEND_BACK])}
            </Field>
            <ActionFlow>{labelled(menu::EDIT_TEXT)} {icon(menu::DELETE)}</ActionFlow>
        }
        .into_any()
    };

    let keys = Memo::new(move |_| model.with(|m| PanelKind::sections_for(m.as_ref())));
    let sections = Signal::derive(move || {
        keys.get()
            .into_iter()
            .filter_map(|key| {
                Some(match key {
                    k if k == panel::SLIDES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Slides"),
                        icondata::LuPresentation,
                        move || super::slides::slides(deck),
                    )
                    // The head counts what the show plays (`TOILE-UI-342`).
                    .with_tally(Signal::derive(move || {
                        deck.view
                            .with(|v| format!("{}", crate::ui::deck::rows(v).len()))
                    })),
                    k if k == panel::NOTES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Speaker notes"),
                        icondata::LuNotebookPen,
                        move || super::slides::notes(deck),
                    ),
                    k if k == panel::BOARD => PanelSection::new(
                        k,
                        ambre_commands::tr!("Board"),
                        icondata::LuLayoutDashboard,
                        board,
                    ),
                    k if k == panel::FRAMES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Frames"),
                        icondata::LuFrame,
                        frames,
                    ),
                    k if k == panel::POSITION => PanelSection::new(
                        k,
                        ambre_commands::tr!("Position"),
                        icondata::LuMove,
                        position,
                    )
                    // A seldom edited group starts folded (`CHROME-429`).
                    .folded_first(),
                    k if k == panel::SHAPE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Appearance"),
                        icondata::LuShapes,
                        move || free(shape()),
                    ),
                    k if k == panel::LINK => PanelSection::new(
                        k,
                        ambre_commands::tr!("Link"),
                        icondata::LuLink,
                        move || marks::link_section(model, deck, on_command),
                    ),
                    k if k == panel::REACTIONS => PanelSection::new(
                        k,
                        ambre_commands::tr!("Reactions"),
                        icondata::LuSmile,
                        move || marks::reactions(model, on_command),
                    ),
                    k if k == panel::TEXT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Text"),
                        icondata::LuType,
                        move || free(text()),
                    ),
                    k if k == panel::ARRANGE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Arrange"),
                        icondata::LuBringToFront,
                        arrange,
                    )
                    .folded_first(),
                    k if k == panel::ALIGN => PanelSection::new(
                        k,
                        ambre_commands::tr!("Align"),
                        icondata::LuAlignStartVertical,
                        align,
                    ),
                    k if k == panel::LAYOUT_RULE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Layout"),
                        icondata::LuLayoutGrid,
                        move || layout::section(model, edits),
                    ),
                    k if k == panel::COMBINED => PanelSection::new(
                        k,
                        ambre_commands::tr!("Combine"),
                        icondata::LuCombine,
                        move || combine::entries(model, on_command),
                    ),
                    k if k == panel::CONNECTOR => PanelSection::new(
                        k,
                        ambre_commands::tr!("Connector"),
                        icondata::LuSpline,
                        connector,
                    ),
                    _ => return None,
                })
            })
            .collect::<Vec<_>>()
    });
    // The count of a selection; a count of the board names nothing
    // selected (`TOILE-UI-107`).
    let count = move || {
        stats.with(|s| {
            s.filter(|s| s.tally == crate::ui::status::Tally::Selection)
                .map(|s| s.count)
        })
    };
    let read = Signal::stored(Vec::new());
    let written = PanelContent {
        title: Signal::derive(move || {
            let count = count();
            model.with(|m| {
                let (lone, kinds) = m
                    .as_ref()
                    .map_or((None, &[][..]), |m| (m.lone.as_ref(), &m.kinds[..]));
                kind.get().title(lone, kinds, count)
            })
        }),
        subtitle: Signal::derive(move || {
            let count = count();
            model.with(|m| {
                let m = m.as_ref();
                let (lone, kinds) = m.map_or((None, &[][..]), |m| (m.lone.as_ref(), &m.kinds[..]));
                m.and_then(|m| m.text)
                    .and_then(|text| text.selected())
                    .unwrap_or_else(|| kind.get().subtitle(lone, kinds, count))
            })
        }),
        sections,
        aside: None,
    };
    ambre_chrome::PageAccess::here().panel(written, read)
}

/// The four fills of the mockup as swatches, the selection's own pressed
/// (`CHROME-335`). The full picker is the Fill entry of the context bar.
fn fills(
    current: Signal<Option<Rgba>>,
    commit: impl Fn(LookEdit) + Copy + Send + Sync + 'static,
) -> AnyView {
    let swatches = panel::FILLS
        .iter()
        .map(|&(ref name, c)| {
            let name = ambre_commands::shown(name);
            view! {
                <button
                    r#type="button"
                    class="ambre-swatch"
                    data-empty="false"
                    aria-label=name
                    title=name
                    aria-pressed=move || Pressed::from_bool(current.get() == Some(c)).aria()
                    style:background-color=css_of(c)
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| commit(LookEdit::Fill(Some(c)))
                ></button>
            }
        })
        .collect_view();
    view! {
        <span
            class="ambre-kit-colour toile-swatches"
            data-reach=ambre_chrome::commands::Reach::Property(panel::FILL).marker()
        >
            {swatches}
        </span>
    }
    .into_any()
}

/// The stroke row a shape and a connector share: the width, then the colour.
/// The colour takes the place of the dash style, which the board does not
/// store (`CHROME-335`, `CHROME-342`).
fn stroke_fields(
    base: impl Fn() -> Option<(ElementStyle, crate::ui::style::MixedFlags)>
    + Copy
    + Send
    + Sync
    + 'static,
    commit: impl Fn(LookEdit) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let stroke = Signal::derive(move || {
        base().map_or(Reading::Uniform(None), |(b, m)| reading(b.stroke, m.stroke))
    });
    let width = Signal::derive(move || {
        base().map_or(Reading::Uniform(Px::<StoredBoard>::new(1.0)), |(b, m)| {
            reading(b.stroke_w, m.stroke_w)
        })
    });
    view! {
        <Field label=ambre_commands::tr!("Stroke")>
            <div class="toile-pair">
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::STROKE_WIDTH)
                        value=width
                        on_write=Callback::new(move |w| commit(LookEdit::StrokeWidth(w)))
                    />
                </span>
                <ColourField
                    property=prop(panel::STROKE)
                    icon=icondata::LuPenLine
                    value=stroke
                    default=Signal::derive(|| Rgba::from_bits(0x3333_33ff))
                    reset_label=ambre_commands::tr!("No stroke")
                    on_write=Callback::new(move |c| commit(LookEdit::Stroke(c)))
                    face=ambre_chrome::ColourFace::Dot
                />
            </div>
        </Field>
    }
}

/// The opacity of the selection, which no other control of the board writes
/// (`CHROME-339`).
fn opacity_field(
    base: impl Fn() -> Option<(ElementStyle, crate::ui::style::MixedFlags)>
    + Copy
    + Send
    + Sync
    + 'static,
    commit: impl Fn(LookEdit) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let opacity = Signal::derive(move || {
        base().map_or(
            Reading::Uniform(ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE),
            |(b, m)| reading(b.opacity, m.opacity),
        )
    });
    view! {
        // A number field in percent, as the mockup's `100 %` (`CHROME-500`).
        <Field label=ambre_commands::shown(&prop(panel::OPACITY).title)>
            <span class="toile-plain">
                <LengthField
                    property=prop(panel::OPACITY)
                    value=opacity
                    on_write=Callback::new(move |o: Bounded<ambre_core::Opacity>| commit(LookEdit::Opacity(o)))
                />
            </span>
        </Field>
    }
}
