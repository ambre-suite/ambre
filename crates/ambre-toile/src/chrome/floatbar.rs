// ambre-toile/src/chrome/floatbar.rs
// ============================================================================ The
// content-anchored floating selection toolbar (`toile-styles`), wasm-only. A compact
// `position: fixed` action bar that follows the selection as the board pans / zooms. The
// canvas view recomputes its client anchor from the `ViewportTransform` every frame and
// publishes it (`ui::floatbar::FloatBar`, `None` == hidden). This component only paints
// the resolved bar at that anchor.
//
// It is the board's context bar (`ambre-spec-shell.md` section 2). It reads the fill, the
// stroke, the text, the link and the reactions, a separator, then duplicate, bring to front, the lock and delete. Two
// elements or more drop the text.
//
// Over a text under edit it is the formatting bar (`TOILE-UI-516`). On a phone that bar
// rests on the on-screen keyboard.
//
// Each entry is a control the context panel shows for a shape, and `ui::panel::PanelKind::bar`
// declares the list (`CHROME-208`, `CHROME-338`). The command buttons are `ui::menu`
// `StaticKey<Commands>`s routed through the shared `on_command` path. The two colours
// reuse the shared picker. Each control writes the one field it changed, as the panel
// does (`CHROME-688`).
//
// The style controls seed from the published inspector `StyleModel` (the same
// common-style model the side inspector reads), so the bar mirrors the selection.
//
// Every control does `on:mousedown prevent_default` to keep DOM focus on the canvas text
// pipe, the palette / inspector hazard. A click then never clears the selection the bar
// acts on. ============================================================================

use ambre_chrome::commands::Reach;
use ambre_core::{Commands, Rgba, StaticKey};

use crate::ui::commands as registry;
use ambre_chrome::{ColorPopover, PhoneSheet};
use leptos::prelude::*;

use super::text_controls::TextControls;
use crate::message::{LookEdit, TextEdit};
use crate::ui::floatbar::FloatBar;
use crate::ui::marks::Votable;
use crate::ui::menu;
use crate::ui::menu_bar::LINK_SET;
use crate::ui::panel::{self, PanelEdit};
use crate::ui::style::StyleModel;

/// The name a colour trigger shows in its tooltip: the label the property
/// registry declares, as the context panel shows it (`CHROME-186`).
fn property_title(id: StaticKey<ambre_core::Properties>) -> String {
    panel::property(id)
        .title
        .pick(&ambre_chrome::language())
        .into_string()
}

/// The space between the selection and the bar above it.
const LIFT: ambre_core::Px<ambre_core::Css> = ambre_core::Px::<ambre_core::Css>::new(36.0);

/// The left, the top and the right of the canvas, which hold the bar back (`TOILE-UI-596`), as
/// the stylesheet reads them. Without a canvas the window holds it.
fn edges() -> [String; 3] {
    let canvas = document()
        .query_selector(".ambre-canvas")
        .ok()
        .flatten()
        .map(|el| el.get_bounding_client_rect());
    let px = |at: Option<f64>, none: &str| at.map_or(none.to_owned(), |at| format!("{at}px"));
    [
        px(canvas.as_ref().map(|at| at.left()), "0px"),
        px(canvas.as_ref().map(|at| at.top()), "0px"),
        px(canvas.as_ref().map(|at| at.right()), "100vw"),
    ]
}

/// The floating selection toolbar. `bar` is the per-frame published placement +
/// flags (`None` hides it). `model` is the selection's common style: it seeds
/// the text colour, and is the same model the context panel reads.
/// `on_command` is the shared command sink (duplicate / delete / lock,
/// resolved by the view against its selection). `edits` takes the
/// one field each control changed (`CHROME-688`).
#[component]
pub fn SelectionToolbar(
    bar: RwSignal<Option<FloatBar>>,
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
    edits: RwSignal<Vec<PanelEdit>>,
    /// Where the bar, the board's context bar, publishes how far it reaches
    /// above the selection (`CHROME-170`, `ZOOM-011`).
    cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The sheet of the context panel of a phone, which takes the place of
    /// the bar over a text under edit (`TOILE-UI-517`).
    #[prop(optional)]
    sheet: RwSignal<PhoneSheet>,
) -> impl IntoView {
    use ambre_client_core::cover::Surface;
    let node = NodeRef::<leptos::html::Div>::new();
    let keyboard = ambre_chrome::keyboard::keyboard_inset_signal();
    ambre_chrome::cover::watch_lifted(node, LIFT, cover);
    Effect::new(move |_| {
        if bar.with(Option::is_none) {
            ambre_chrome::cover::clear(cover, Surface::ContextBar);
        }
    });
    // A new kind of selection alone makes a new bar. A press that changes a
    // look then keeps the button under the pointer, and an open picker.
    let kind = Memo::new(move |_| model.with(|m| panel::PanelKind::of(m.as_ref())));
    // A locked element opens no text and takes no link (`TOILE-UI-564`).
    let opens = Memo::new(move |_| model.with(|m| panel::PanelKind::opens(m.as_ref())));
    let edits_text = Memo::new(move |_| model.with(|m| panel::PanelKind::edits_text(m.as_ref())));
    let votes = super::marks::takes_vote(model);
    let controls = TextControls {
        model,
        write: super::text_controls::writes(model, edits),
    };
    // A colour of the bar: its picker, seeded from what `read` finds.
    let colour = move |id: StaticKey<ambre_core::Properties>,
                       icon: icondata::Icon,
                       default: Rgba,
                       reset_label: &'static str,
                       read: fn(&StyleModel) -> Option<Rgba>,
                       edit: fn(&StyleModel, Option<Rgba>) -> PanelEdit| {
        let current = RwSignal::new(None::<Rgba>);
        Effect::new(move |_| current.set(model.with(|m| m.as_ref().and_then(read))));
        view! {
            <span data-reach=Reach::Property(id).marker()>
                <ColorPopover
                    title=property_title(id)
                    icon=icon
                    current=current
                    default=Signal::stored(default)
                    reset_label=reset_label
                    on_pick=Callback::new(move |c: Option<Rgba>| {
                        current.set(c);
                        if let Some(edit) = model.with_untracked(|m| m.as_ref().map(|m| edit(m, c))) {
                            edits.update(|e| e.push(edit));
                        }
                    })
                />
            </span>
        }
        .into_any()
    };

    // A command button routing through the shared sink, as the context menu
    // does. The tooltip, its chord and its description and the glyph are the
    // ones the command declares (`UI-THREAD-019`, `CHROME-186`).
    let button_of = move |command: StaticKey<Commands>,
                          pressed: Option<Signal<ambre_chrome::Pressed>>| {
        ambre_commands::find(registry::COMMANDS, command).map(|described| -> AnyView {
            // The one map of the board, which the panel and the menu read
            // too (`CHROME-450`).
            let icon = super::icon_of(described);
            view! {
                <ambre_chrome::CommandButton
                    command=described
                    icon=icon
                    size=ambre_chrome::ControlSize::Large
                    look=ambre_chrome::IconLook::Ghost
                    pressed=pressed
                    on_command=on_command
                />
            }
            .into_any()
        })
    };
    let cmd_button = move |command| button_of(command, None);
    let linked_button =
        move |command| button_of(command, Some(super::marks::pressed(model, command)));
    // A kind of line or an arrowhead, pressed when each arrow holds it.
    let wire_button = move |&command: &StaticKey<Commands>| {
        button_of(command, Some(super::arrow::pressed(model, command)))
    };

    // The command that follows a paste, with its label: an icon alone would
    // not name an entry the user meets for a moment (`TOILE-UI-532`).
    let lead_button = move |command: StaticKey<Commands>| {
        ambre_commands::find(registry::COMMANDS, command).map(|described| {
            view! {
                <ambre_chrome::CommandButton
                    command=described
                    icon=super::icon_of(described)
                    labelled=ambre_chrome::Labelled::Text
                    on_command=on_command
                />
            }
            .into_any()
        })
    };

    // The stroke, which a shape and an arrow both have.
    let stroke = move || {
        colour(
            panel::STROKE,
            icondata::LuPenLine,
            Rgba::from_bits(0x3333_33ff),
            ambre_commands::tr!("No stroke"),
            |m| m.base.stroke,
            |m, c| m.look(LookEdit::Stroke(c)),
        )
    };

    // A "Mixed" hint beside a colour that differs across the selection
    // (`TOILE-UI-164`).
    let mixed_hint = move |differs: bool| {
        differs.then(|| {
            view! { <span class="ambre-inspector-mixed">{ambre_commands::tr!("Mixed")}</span> }
                .into_any()
        })
    };

    // A bar that only moves keeps its elements (`TOILE-UI-602`).
    let held = Memo::new(move |_| {
        bar.get().map(|b| FloatBar {
            at: Default::default(),
            fill: None,
            ..b
        })
    });
    let at = Memo::new(move |last: Option<&ambre_core::Point<_>>| {
        bar.with(|b| b.as_ref().map(|b| b.at))
            .or(last.copied())
            .unwrap_or_default()
    });
    let along = move || format!("{}px", at.get().x.get());
    let down = move || format!("{}px", at.get().y.get());

    view! {
        {move || {
            held.get()
                .map(|b| {
                    // Anchor: fixed at the selection's top-edge midpoint; the CSS
                    // lifts the bar above it with a gap (`.ambre-selbar` transform),
                    // and keeps it inside the canvas.
                    let edge = move |nth: usize| {
                        at.track();
                        edges().into_iter().nth(nth).unwrap_or_default()
                    };
                    let text = kind.get() == panel::PanelKind::Text;
                    let lead = b.lead.and_then(lead_button);
                    let entries = if text {
                        text_entries(controls, colour, sheet)
                    } else if kind.get() == panel::PanelKind::Connector {
                        super::arrow::LINES
                            .iter()
                            .map(wire_button)
                            .chain([Some(separator())])
                            .chain(super::arrow::HEADS.iter().map(wire_button))
                            .chain([
                                Some(stroke()),
                                mixed_hint(b.mixed.stroke.is_mixed()),
                                Some(separator()),
                                cmd_button(menu::EDIT_TEXT),
                                cmd_button(menu::BRING_FRONT),
                                cmd_button(menu::DELETE),
                            ])
                            .flatten()
                            .collect()
                    } else {
                        // Two elements or more open no text and take no link, as
                        // the panel does (`CHROME-433`, `CHROME-451`). A locked
                        // selection takes no write (`TOILE-UI-591`).
                        let free = b.locks != menu::LockMix::Locked;
                        [
                            lead.is_some().then(separator),
                            free.then(|| colour(
                                panel::FILL,
                                icondata::LuPaintBucket,
                                Rgba::from_bits(0xffff_ffff),
                                ambre_commands::tr!("No fill"),
                                |m| m.base.fill.filter(|_| !m.mixed.fill.is_mixed()),
                                |m, c| m.look(LookEdit::Fill(c)),
                            )),
                            mixed_hint(b.mixed.fill.is_mixed()),
                            free.then(stroke),
                            mixed_hint(b.mixed.stroke.is_mixed()),
                            edits_text.get().then(|| cmd_button(menu::EDIT_TEXT)).flatten(),
                            opens.get().then(|| linked_button(LINK_SET)).flatten(),
                            Some(super::marks::react_button(model, on_command)),
                            (votes.get() == Votable::Yes).then(|| linked_button(menu::VOTE)).flatten(),
                            (kind.get() == panel::PanelKind::Several)
                                .then(|| super::combine::combine_button(model, on_command)),
                            Some(separator()),
                            free.then(|| cmd_button(menu::DUPLICATE)).flatten(),
                            free.then(|| cmd_button(menu::BRING_FRONT)).flatten(),
                            b.locks.any_unlocked().then(|| cmd_button(menu::LOCK)).flatten(),
                            b.locks.any_locked().then(|| cmd_button(menu::UNLOCK)).flatten(),
                            free.then(|| cmd_button(menu::DELETE)).flatten(),
                        ]
                        .into_iter()
                        .flatten()
                        .collect()
                    };
                    view! {
                        <div
                            class=if text {
                                "ambre-selbar ambre-commandbar toile-text-bar"
                            } else {
                                "ambre-selbar ambre-commandbar"
                            }
                            role="toolbar"
                            aria-label=if text {
                                ambre_commands::tr!("Formatting")
                            } else {
                                ambre_commands::tr!("Selection actions")
                            }
                            data-sheet=move || sheet.get().as_str()
                            node_ref=node
                            style=("--x", along)
                            style=("--y", down)
                            style=("--lift", format!("{}px", LIFT.get()))
                            style=("--west", move || edge(0))
                            style=("--roof", move || edge(1))
                            style=("--east", move || edge(2))
                            style:left=along
                            style:top=down
                            style=("--keyboard", move || format!("{}px", keyboard.get().get()))
                        >
                            {lead}
                            {entries}
                        </div>
                    }
                    .into_any()
                })
        }}
    }
}

/// The line between two groups of the bar.
fn separator() -> AnyView {
    view! { <span class="ambre-selbar-sep" role="separator"></span> }.into_any()
}

/// The entries of the bar over a text under edit, in the order of the mockup
/// (`TOILE-UI-516`). The stylesheet shows the last two on a phone alone, and
/// hides there what a narrow bar has no room for.
fn text_entries(
    controls: TextControls,
    colour: impl Fn(
        StaticKey<ambre_core::Properties>,
        icondata::Icon,
        Rgba,
        &'static str,
        fn(&StyleModel) -> Option<Rgba>,
        fn(&StyleModel, Option<Rgba>) -> PanelEdit,
    ) -> AnyView,
    sheet: RwSignal<PhoneSheet>,
) -> Vec<AnyView> {
    let open_sheet = move |()| {
        sheet.set(PhoneSheet::Selection);
        ambre_chrome::show_panel();
    };
    let key = |icon, label: &'static str, on_press| {
        view! { <ambre_chrome::IconButton icon=icon label=label on_press=on_press /> }.into_any()
    };
    // The stylesheet shows or hides a group by its class.
    let group = |class: &'static str, held: Vec<AnyView>| {
        view! { <span class=class>{held}</span> }.into_any()
    };
    let ink = colour(
        panel::TEXT_COLOUR,
        icondata::LuBaseline,
        Rgba::from_bits(0x1a1a_1aff),
        ambre_commands::tr!("Default"),
        |m| m.base.text_color.filter(|_| !m.mixed.text_color.is_mixed()),
        |m, ink| m.text_look(TextEdit::Ink(ink)),
    );
    let mut entries = controls.buttons(&[panel::BOLD, panel::ITALIC, panel::UNDERLINE]);
    entries.push(group(
        "toile-wide",
        vec![controls.button(panel::STRIKETHROUGH), ink, separator()],
    ));
    entries.extend(controls.buttons(&[panel::BULLETS, panel::NUMBERS]));
    entries.push(group(
        "toile-narrow",
        vec![
            key(
                icondata::LuCaseSensitive,
                ambre_commands::tr!("Formatting"),
                Callback::new(open_sheet),
            ),
            key(
                icondata::LuKeyboard,
                ambre_commands::tr!("Hide the keyboard"),
                Callback::new(|()| ambre_chrome::keyboard::hide_keyboard()),
            ),
        ],
    ));
    entries
}

/// The entry of the quick sheet that reaches `reach`. A colour has no glyph
/// in the property table, so the entry takes the glyph of its picker in the
/// context bar.
fn quick_entry(reach: Reach) -> Option<ambre_chrome::QuickEntry> {
    match reach {
        Reach::Command(id) => {
            ambre_commands::find(registry::COMMANDS, id).map(|described| ambre_chrome::QuickEntry {
                reach,
                title: described.title,
                icon: super::icon_of(described),
            })
        }
        Reach::Property(id) => Some(ambre_chrome::QuickEntry {
            reach,
            title: panel::property(id).title,
            icon: Some(if id == panel::STROKE {
                icondata::LuPenLine
            } else {
                icondata::LuPaintBucket
            }),
        }),
    }
}

/// Whether the quick sheet of a phone rises over the selection. A text under
/// edit keeps the formatting bar in its place (`TOILE-UI-517`).
pub fn quick_focus(
    model: RwSignal<Option<StyleModel>>,
    selection: Signal<ambre_chrome::Selection>,
) -> Signal<ambre_chrome::Selection> {
    Signal::derive(move || {
        if model.with(|m| panel::PanelKind::of(m.as_ref())) == panel::PanelKind::Text {
            ambre_chrome::Selection::Empty
        } else {
            selection.get()
        }
    })
}

/// The entries of the quick sheet of a phone: the context bar of the
/// selection, in its order (`CHROME-474`). The emoji and the vote stand above them
/// ([`quick_reactions`](super::quick_reactions)). The combinations show over
/// two closed shapes alone (`TOILE-UI-573`).
pub fn quick_entries(
    bar: RwSignal<Option<FloatBar>>,
    model: RwSignal<Option<StyleModel>>,
) -> Signal<Vec<ambre_chrome::QuickEntry>> {
    Signal::derive(move || {
        let Some((locks, lead)) = bar.with(|b| b.as_ref().map(|b| (b.locks, b.lead))) else {
            return Vec::new();
        };
        let entries = model.with(|m| panel::PanelKind::bar_of(m.as_ref(), locks));
        let combines = model.with(|m| {
            m.as_ref()
                .is_some_and(|m| m.combines == crate::ui::combine::Combinable::Yes)
        });
        let mut shown = Vec::new();
        shown.extend(lead.and_then(|id| quick_entry(Reach::Command(id))));
        shown.extend(
            entries
                .into_iter()
                .flat_map(|reach| match reach {
                    Reach::Property(panel::REACT) | Reach::Command(menu::VOTE) => Vec::new(),
                    Reach::Property(panel::COMBINE) if combines => {
                        crate::ui::combine::ALL.map(Reach::Command).to_vec()
                    }
                    Reach::Property(panel::COMBINE) => Vec::new(),
                    reach => vec![reach],
                })
                .filter_map(quick_entry),
        );
        shown
    })
}
