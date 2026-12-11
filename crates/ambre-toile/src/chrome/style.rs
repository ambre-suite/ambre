// ambre-toile/src/chrome/style.rs
// ============================================================================
// The board's sections of the context panel (`ambre-spec-shell.md` section 2,
// `toile-styles`), wasm-only. The shell owns the frame; this module writes the
// content of each section from the kit, and nothing else.
//
// The kind of the selection picks the sections (`ui::panel`). Nothing
// selected shows the board. Elements show a shape's style, its text and its
// arrangement: one element its position, folded, and two or more the Align
// section. An arrow shows a connector's stroke.
//
// Style edits are DEBOUNCED and emitted as ONE `RestyleElements` over the whole
// selection, the style register being written whole (`TOILE-018`). The panel
// keeps a local working `ElementStyle` seeded from the published common style
// and mutates one field per control. After a quiet interval it writes that
// style to the shared `restyle` signal the canvas view drains. Each control
// writes its one field through `StyleEdit`, so a field nobody touched keeps the
// selection's value (`TOILE-UI-172`).
//
// The order, group, lock and align buttons are `StaticKey<Commands>`s the view
// resolves against its selection. They reuse the shared `on_command` path, as
// the context menu does.
// ============================================================================

use std::time::Duration;

use crate::message::{ElementStyle, FontFamily, FontSizeChoice};
use ambre_chrome::commands::Reading;
use ambre_chrome::{
    ActionButton, ActionFace, ActionFlow, ChoiceRow, ChoiceView, ColourField, Debouncer, Field,
    FontField, FontSizeSelect, JoinedGroup, LengthField, PanelContent, PanelSection, Pressed,
    PropertyToggle, Select,
};
use ambre_core::Flag as _;
use ambre_core::{Board, Bounded, Commands, FontSize, Px, Radians, Rgba, StaticKey, StoredBoard};
use leptos::prelude::*;

use super::icon_of;
use crate::ui::commands as registry;
use crate::ui::deck::{DeckIntent, DeckSignals};
use crate::ui::floatbar::StyleEdit;
use crate::ui::menu;
use crate::ui::menu::CtxScope;
use crate::ui::panel::{self, PanelKind, PlaceEdit, PlaceField};
use crate::ui::style::{Mix, StyleModel};

/// How long the panel waits after the last edit before emitting the coalesced
/// `RestyleElements` (`toile-styles`, "edits are debounced"). Short enough to feel
/// live, long enough to fold a slider drag into a single command.
const RESTYLE_DEBOUNCE: Duration = Duration::from_millis(120);

/// The property of `id`. Every id this module names is in the table.
fn prop(id: StaticKey<ambre_core::Properties>) -> &'static ambre_chrome::commands::Property {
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
    /// The whole-style edit the view turns into `RestyleElements`.
    pub restyle: RwSignal<Option<ElementStyle>>,
    /// The write of the position section the view turns into its one
    /// command (`CHROME-248`).
    pub place: RwSignal<Option<PlaceEdit>>,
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

/// The state of a toggle of one field.
fn pressed(on: bool, mix: Mix) -> Pressed {
    if mix.is_mixed() {
        Pressed::Mixed
    } else {
        Pressed::from_bool(on)
    }
}

/// The title and the sections of the board's context panel.
pub fn toile_panel(signals: ToilePanelSignals) -> PanelContent {
    let ToilePanelSignals {
        model,
        scope,
        on_command,
        restyle,
        place,
        board: look,
        deck,
        stats,
    } = signals;
    let kind = Memo::new(move |_| model.with(|m| PanelKind::of(m.as_ref())));

    // The working copy of the whole style register, re-seeded whenever the view
    // publishes a new common style.
    let working = RwSignal::new(ElementStyle::default());
    Effect::new(move |_| {
        if let Some(m) = model.get() {
            working.set(m.base);
        }
    });
    let debouncer = Debouncer::new();
    let commit = move |edit: StyleEdit| {
        working.update(|s| edit.apply_to(s));
        let style = working.get_untracked();
        debouncer.call(RESTYLE_DEBOUNCE, move || restyle.set(Some(style)));
    };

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
            view! { <ActionButton command=c icon_of=icon_of on_command=on_command /> }
        })
    };

    // A command as its icon alone, its name and chord in the tooltip
    // (`CHROME-221`, `CHROME-402`).
    let icon = move |id: StaticKey<Commands>| {
        ambre_chrome::commands::find(registry::COMMANDS, id).map(|c| {
            view! {
                <ActionButton command=c icon_of=icon_of on_command=on_command face=ActionFace::Icon />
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
                if let Some(placement) = placed() {
                    place.set(Some(PlaceEdit {
                        placement,
                        field: make(v),
                    }));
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
        let columns: Vec<AnyView> = vec![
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
            <div class="toile-place">{columns}</div>
            <Field label=ambre_commands::shown(&prop(panel::ROTATION).title)>
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::ROTATION)
                        value=rotation
                        on_write=Callback::new(move |r: Radians| {
                            if let Some(placement) = placed() {
                                place.set(Some(PlaceEdit { placement, field: PlaceField::Rotation(r) }));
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
                return view! { <p class="ambre-kit-empty">"No frames"</p> }.into_any();
            }
            rows.into_iter()
                .map(|f| {
                    let id = f.id.clone();
                    let name = if f.name.is_empty() {
                        ambre_commands::tr!("Untitled frame", "Cadre sans titre").to_owned()
                    } else {
                        f.name
                    };
                    let count = f.items.get();
                    let items = if count == 1 {
                        "1 item".to_owned()
                    } else {
                        format!("{count} items")
                    };
                    view! {
                        <button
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

    // The ground, the grid and the snap of the board, as the mockup draws
    // them (`CHROME-334`). The snap is document state, so it lives here and
    // never in the status bar (`CHROME-163`, `TOILE-UI-429`).
    // The Grid row names the unit the board holds now: the first frame
    // brings it after the mount, and a peer can rewrite it (`CHROME-365`).
    let unit = Memo::new(move |_| look.with(|l| l.unit));
    let grid = Memo::new(move |_| look.with(|l| l.grid));
    let board = move || {
        view! {
            <Field label=ambre_commands::shown(&prop(panel::BACKGROUND).title)>{grounds(look)}</Field>
            <Field label=ambre_commands::tr!("Grid", "Grille")>
                {move || grid_select(look, on_command, unit.get(), grid.get())}
            </Field>
            <Field label=ambre_commands::tr!("Snap", "Aimanter")>{snap_select(look)}</Field>
            <ActionFlow>{further()}</ActionFlow>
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
            <Field label=ambre_commands::tr!("Corners", "Coins")>
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::CORNERS)
                        value=corner
                        on_write=Callback::new(move |r| commit(StyleEdit::Corner(r)))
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
        let size = Signal::derive(move || base().and_then(|(b, _)| b.font.size.as_fixed()));
        let toggle = move |prop_id,
                           icon,
                           on: fn(&ElementStyle) -> bool,
                           mix: fn(&crate::ui::style::MixedFlags) -> Mix,
                           edit: fn(bool) -> StyleEdit| {
            let state = Signal::derive(move || {
                base().map_or(Pressed::Off, |(b, m)| pressed(on(&b), mix(&m)))
            });
            view! {
                <PropertyToggle
                    property=prop(prop_id)
                    icon=icon
                    pressed=state
                    on_toggle=Callback::new(move |()| {
                        let next = state.get_untracked() != Pressed::On;
                        commit(edit(next));
                    })
                />
            }
        };
        view! {
            // The family and the size share the one field of the mockup
            // (`CHROME-493`).
            <Field label=ambre_commands::shown(&prop(panel::FONT).title)>
                <div class="ambre-font-field">
                    <FontField
                        property=prop(panel::FONT)
                        default_label=crate::message::default_face_label()
                        value=font
                        on_write=Callback::new(move |f: Option<FontFamily>| commit(StyleEdit::Font(f)))
                    />
                    <span data-reach=ambre_chrome::commands::Reach::Property(panel::SIZE).marker()>
                        <FontSizeSelect
                            current=size
                            on_pick=Callback::new(move |p: Option<FontSize>| {
                                commit(StyleEdit::Size(FontSizeChoice::picked(p)))
                            })
                            auto_label=ambre_commands::tr!("Auto", "Auto")
                        />
                    </span>
                </div>
            </Field>
            <Field label=ambre_commands::tr!("Colour", "Couleur")>
                <ColourField
                    property=prop(panel::TEXT_COLOUR)
                    icon=icondata::LuBaseline
                    value=colour(|s| s.text_color, |m| m.text_color)
                    default=Signal::derive(|| Rgba::from_bits(0x1a1a_1aff))
                    reset_label=ambre_commands::tr!("Default", "Par d\u{e9}faut")
                    on_write=Callback::new(move |c| commit(StyleEdit::TextColor(c)))
                    layout=ambre_chrome::ColourLayout::Current
                />
            </Field>
            <Field label=ambre_commands::tr!("Style", "Style")>
                {toggle(panel::BOLD, icondata::LuBold, |s| s.font.weight.is_bold(), |m| m.bold,
                    |on| StyleEdit::Bold(ambre_core::Weight::from_bool(on)))}
                {toggle(panel::ITALIC, icondata::LuItalic, |s| s.font.italic.as_bool(), |m| m.italic,
                    |on| StyleEdit::Italic(ambre_core::Slant::from_bool(on)))}
                {toggle(panel::UNDERLINE, icondata::LuUnderline, |s| s.font.underline.as_bool(), |m| m.underline,
                    |on| StyleEdit::Underline(ambre_core::Underline::from_bool(on)))}
                {toggle(panel::STRIKETHROUGH, icondata::LuStrikethrough, |s| s.font.strikethrough.as_bool(), |m| m.strikethrough,
                    |on| StyleEdit::Strikethrough(ambre_core::Strikethrough::from_bool(on)))}
            </Field>
            // The Text entry of the context bar has its home here, for one
            // element alone (`CHROME-208`, `CHROME-340`, `CHROME-433`).
            // The panel names it `Edit the text`, the bar `Text`, as the
            // mockup does (`CHROME-499`).
            {move || kind.get().opens_text().then(|| view! {
                <ActionFlow>
                    {ambre_chrome::commands::find(registry::COMMANDS, menu::EDIT_TEXT).map(|c| view! {
                        <ActionButton
                            command=c
                            icon_of=icon_of
                            on_command=on_command
                            label=Some(ambre_commands::words!("Edit the text", "Modifier le texte"))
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
            <Field label=ambre_commands::tr!("Order", "Ordre")>
                {icon_bar(ambre_commands::tr!("Order", "Ordre"), &panel::ORDER)}
            </Field>
            <Field label=ambre_commands::tr!("Element", "\u{c9}l\u{e9}ment")>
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
            <Field label=ambre_commands::tr!("Horizontal", "Horizontal")>
                {icon_bar(ambre_commands::tr!("Align horizontally", "Aligner horizontalement"), horizontal)}
            </Field>
            <Field label=ambre_commands::tr!("Vertical", "Vertical")>
                {icon_bar(ambre_commands::tr!("Align vertically", "Aligner verticalement"), vertical)}
            </Field>
            <Field label=ambre_commands::tr!("Distribute", "R\u{e9}partir")>
                {icon_bar(ambre_commands::tr!("Distribute", "R\u{e9}partir"), distribute)}
            </Field>
        }
        .into_any()
    };

    let connector = move || {
        view! {
            {stroke_fields(base, commit)}
            {opacity_field(base, commit)}
            <ActionFlow>{icon(menu::DELETE)}</ActionFlow>
        }
        .into_any()
    };

    let sections = Signal::derive(move || {
        kind.get()
            .sections()
            .iter()
            .filter_map(|&key| {
                Some(match key {
                    k if k == panel::BOARD => PanelSection::new(
                        k,
                        ambre_commands::tr!("Board", "Tableau"),
                        icondata::LuLayoutDashboard,
                        board,
                    ),
                    k if k == panel::FRAMES => PanelSection::new(
                        k,
                        ambre_commands::tr!("Frames", "Cadres"),
                        icondata::LuFrame,
                        frames,
                    ),
                    k if k == panel::POSITION => PanelSection::new(
                        k,
                        ambre_commands::tr!("Position", "Position"),
                        icondata::LuMove,
                        position,
                    )
                    // A seldom edited group starts folded (`CHROME-429`).
                    .folded_first(),
                    k if k == panel::SHAPE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Appearance", "Apparence"),
                        icondata::LuShapes,
                        shape,
                    ),
                    k if k == panel::TEXT => PanelSection::new(
                        k,
                        ambre_commands::tr!("Text", "Texte"),
                        icondata::LuType,
                        text,
                    ),
                    k if k == panel::ARRANGE => PanelSection::new(
                        k,
                        ambre_commands::tr!("Arrange", "Disposer"),
                        icondata::LuBringToFront,
                        arrange,
                    )
                    .folded_first(),
                    k if k == panel::ALIGN => PanelSection::new(
                        k,
                        ambre_commands::tr!("Align", "Aligner"),
                        icondata::LuAlignStartVertical,
                        align,
                    ),
                    k if k == panel::CONNECTOR => PanelSection::new(
                        k,
                        ambre_commands::tr!("Connector", "Connecteur"),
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
    PanelContent {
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
                let (lone, kinds) = m
                    .as_ref()
                    .map_or((None, &[][..]), |m| (m.lone.as_ref(), &m.kinds[..]));
                kind.get().subtitle(lone, kinds, count)
            })
        }),
        sections,
    }
}

/// Ask the view for one write of the board section.
fn ask(look: RwSignal<crate::ui::grid::BoardLook>, edit: crate::message::BoardEdit) {
    look.update(|l| l.asked = Some(edit));
}

/// The grounds a board lies on, as three swatches: the ground of the theme,
/// white and the dark ink of the mockup. The board's own is pressed, and a
/// press writes another (`CHROME-334`, `TOILE-UI-430`).
fn grounds(look: RwSignal<crate::ui::grid::BoardLook>) -> AnyView {
    let swatches = crate::ui::grid::GROUNDS
        .iter()
        .map(|g| {
            let ground = g.ground;
            let name = ambre_commands::shown(&g.name);
            view! {
                <button
                    class="ambre-swatch"
                    data-empty="false"
                    aria-label=name
                    title=name
                    aria-pressed=move || Pressed::from_bool(look.with(|l| l.ground) == ground).aria()
                    style:background-color=css_of(g.swatch)
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| ask(look, crate::message::BoardEdit::Ground(ground))
                ></button>
            }
        })
        .collect_view();
    view! {
        <span
            class="ambre-kit-colour toile-swatches"
            data-reach=ambre_chrome::commands::Reach::Property(panel::BACKGROUND).marker()
        >
            {swatches}
        </span>
    }
    .into_any()
}

/// The CSS colour of `c`, opaque.
fn css_of(c: Rgba) -> String {
    let [r, g, b, _] = c.channels();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The grid of this user, named by `unit`, the unit of the board: the dots,
/// or none. A pick of the other choice runs the grid command of the status
/// bar, so both controls show one state (`CHROME-334`, `CHROME-365`).
///
/// The choices are visual, so the button previews `shown`, the grid this user
/// shows now, and each row previews its own (`CHROME-434`).
fn grid_select(
    look: RwSignal<crate::ui::grid::BoardLook>,
    on_command: Callback<StaticKey<Commands>>,
    unit: Px<Board>,
    shown: crate::ui::grid::GridShown,
) -> AnyView {
    use crate::ui::grid::GridShown;
    use ambre_core::index::Pos;
    // The unit the board paints on, the base one when its register holds
    // none. A unit is a whole number of pixels in practice; `f32` prints it
    // with no decimal, and Main already formats `f32`.
    let unit = crate::ui::grid::GridUnit::of_register(unit).get().get() as f32;
    let dots = format!("{} \u{b7} {unit} px", ambre_commands::tr!("Dots", "Points"));
    let none = ambre_commands::tr!("None", "Aucune").to_owned();
    let caption = match shown {
        GridShown::Shown => (GRID_DOTS, dots.clone()),
        GridShown::Hidden => (GRID_NONE, none.clone()),
    };
    let choices = vec![
        ChoiceView::icon(dots, GRID_DOTS),
        ChoiceView::icon(none, GRID_NONE),
    ];
    let place = |g: GridShown| match g {
        GridShown::Shown => 0,
        GridShown::Hidden => 1,
    };
    view! {
        <Select
            label=ambre_commands::tr!("Grid", "Grille").to_owned()
            choices=choices
            selected=Signal::derive(move || Some(Pos::<ChoiceRow>::from_usize(place(look.with(|l| l.grid)))))
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if p.to_usize() != place(look.with_untracked(|l| l.grid)) {
                    on_command.run(crate::ui::menu_bar::GRID);
                }
            })
            reach=ambre_chrome::commands::Reach::Command(crate::ui::menu_bar::GRID)
            caption=Some(caption)
        />
    }
    .into_any()
}

/// The preview of a grid of dots, on the button of the grid list and on its
/// row (`CHROME-434`).
const GRID_DOTS: icondata::Icon = icondata::LuGrip;
/// The preview of no grid: the bare ground.
const GRID_NONE: icondata::Icon = icondata::LuSquare;

/// The snap of the board, as On or Off; a pick writes it (`CHROME-334`,
/// `TOILE-UI-429`).
fn snap_select(look: RwSignal<crate::ui::grid::BoardLook>) -> AnyView {
    use crate::message::GridSnap;
    use ambre_core::index::Pos;
    let values = [GridSnap::Snapped, GridSnap::Free];
    let choices = vec![
        ChoiceView::text(ambre_commands::tr!("On", "Oui")),
        ChoiceView::text(ambre_commands::tr!("Off", "Non")),
    ];
    view! {
        <Select
            label=prop(panel::SNAP).title.pick(&ambre_chrome::language()).into_string()
            choices=choices
            selected=Signal::derive(move || {
                let snap = look.with(|l| l.snap);
                values.iter().position(|v| *v == snap).map(Pos::<ChoiceRow>::from_usize)
            })
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if let Some(&snap) = values.get(p.to_usize()) {
                    ask(look, crate::message::BoardEdit::Snap(snap));
                }
            })
            reach=ambre_chrome::commands::Reach::Property(panel::SNAP)
        />
    }
    .into_any()
}

/// The four fills of the mockup as swatches, the selection's own pressed
/// (`CHROME-335`). The full picker is the Fill entry of the context bar.
fn fills(
    current: Signal<Option<Rgba>>,
    commit: impl Fn(StyleEdit) + Copy + Send + Sync + 'static,
) -> AnyView {
    let swatches = panel::FILLS
        .iter()
        .map(|&(ref name, c)| {
            let name = ambre_commands::shown(name);
            view! {
                <button
                    class="ambre-swatch"
                    data-empty="false"
                    aria-label=name
                    title=name
                    aria-pressed=move || Pressed::from_bool(current.get() == Some(c)).aria()
                    style:background-color=css_of(c)
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| commit(StyleEdit::Fill(Some(c)))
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
    commit: impl Fn(StyleEdit) + Copy + Send + Sync + 'static,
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
        <Field label=ambre_commands::tr!("Stroke", "Contour")>
            <div class="toile-pair">
                <span class="toile-plain">
                    <LengthField
                        property=prop(panel::STROKE_WIDTH)
                        value=width
                        on_write=Callback::new(move |w| commit(StyleEdit::StrokeWidth(w)))
                    />
                </span>
                <ColourField
                    property=prop(panel::STROKE)
                    icon=icondata::LuPenLine
                    value=stroke
                    default=Signal::derive(|| Rgba::from_bits(0x3333_33ff))
                    reset_label=ambre_commands::tr!("No stroke", "Aucun contour")
                    on_write=Callback::new(move |c| commit(StyleEdit::Stroke(c)))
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
    commit: impl Fn(StyleEdit) + Copy + Send + Sync + 'static,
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
                    on_write=Callback::new(move |o: Bounded<ambre_core::Opacity>| commit(StyleEdit::Opacity(o)))
                />
            </span>
        </Field>
    }
}
