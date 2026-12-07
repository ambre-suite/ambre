// ambre-toile/src/chrome/floatbar.rs
// ============================================================================ The
// content-anchored floating selection toolbar (`toile-styles`), wasm-only. A compact
// `position: fixed` action bar that follows the selection as the board pans / zooms. The
// canvas view recomputes its client anchor from the `ViewportTransform` every frame and
// publishes it (`ui::floatbar::FloatBar`, `None` == hidden). This component only paints
// the resolved bar at that anchor.
//
// It is the board's context bar (`ambre-spec-shell.md` section 2). It reads the fill, the
// stroke and the text, a separator, then duplicate, bring to front, the lock and delete. Two
// elements or more drop the text.
//
// Each entry is a control the context panel shows for a shape, and `ui::panel::PanelKind::bar`
// declares the list (`CHROME-208`, `CHROME-338`). The command buttons are `ui::menu`
// `StaticKey<Commands>`s routed through the shared `on_command` path. The two colours
// reuse the shared picker. They emit a single-field
// `StyleEdit` the view folds into a whole-register `RestyleElements` over the live
// selection.
//
// The style controls seed from the published inspector `StyleModel` (the same
// common-style model the side inspector reads), so the bar mirrors the selection. Each
// control emits ONE changed field (`StyleEdit`); the view re-derives the base live,
// avoiding the inspector's accumulating-working-copy staleness.
//
// Every control does `on:mousedown prevent_default` to keep DOM focus on the canvas text
// pipe, the palette / inspector hazard. A click then never clears the selection the bar
// acts on. ============================================================================

use ambre_chrome::commands::Reach;
use ambre_core::{Commands, Rgba, StaticKey};

use crate::ui::commands as registry;
use ambre_chrome::ColorPopover;
use leptos::prelude::*;

use crate::ui::floatbar::{FloatBar, StyleEdit};
use crate::ui::menu;
use crate::ui::panel;
use crate::ui::style::StyleModel;

/// The name a colour trigger shows in its tooltip: the label the property
/// registry declares, as the context panel shows it (`CHROME-186`).
fn property_title(id: StaticKey<ambre_core::Properties>) -> String {
    panel::property(id)
        .title
        .pick(&ambre_chrome::language())
        .into_string()
}

/// The floating selection toolbar. `bar` is the per-frame published placement +
/// flags (`None` hides it). `model` is the selection's common style: it seeds
/// the text colour, and is the same model the context panel reads.
/// `on_command` is the shared command sink (duplicate / delete / lock,
/// resolved by the view against its selection). `on_style` receives a
/// single-field `StyleEdit` the view turns into a live-based `RestyleElements`.
#[component]
pub fn SelectionToolbar(
    bar: RwSignal<Option<FloatBar>>,
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
    on_style: Callback<StyleEdit>,
    /// Where the bar, the board's context bar, publishes how far it reaches
    /// above the selection (`CHROME-170`, `ZOOM-011`).
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> impl IntoView {
    use ambre_client_core::cover::Surface;
    let node = NodeRef::<leptos::html::Div>::new();
    ambre_chrome::cover::watch_above(node, move || bar.get_untracked().map(|b| b.at.y), cover);
    Effect::new(move |_| {
        if bar.with(Option::is_none) {
            ambre_chrome::cover::clear(cover, Surface::ContextBar);
        }
    });
    let fill = RwSignal::new(None::<Rgba>);
    let stroke = RwSignal::new(None::<Rgba>);
    Effect::new(move |_| {
        if let Some(b) = bar.get() {
            fill.set(b.fill);
        }
    });
    Effect::new(move |_| {
        if let Some(m) = model.get() {
            stroke.set(m.base.stroke);
        }
    });
    let on_fill = Callback::new(move |c: Option<Rgba>| {
        fill.set(c);
        on_style.run(StyleEdit::Fill(c));
    });
    let on_stroke = Callback::new(move |c: Option<Rgba>| {
        stroke.set(c);
        on_style.run(StyleEdit::Stroke(c));
    });

    // A command button routing through the shared sink, as the context menu
    // does. The tooltip, its chord and its description and the glyph are the
    // ones the command declares (`UI-THREAD-019`, `CHROME-186`).
    let cmd_button = move |command: StaticKey<Commands>| {
        ambre_commands::find(registry::COMMANDS, command).map(|described| {
            // The one map of the board, which the panel and the menu read
            // too (`CHROME-450`).
            let icon = super::icon_of(described);
            view! {
                <ambre_chrome::CommandButton
                    command=described
                    icon=icon
                    size=ambre_chrome::ControlSize::Large
                    look=ambre_chrome::IconLook::Ghost
                    on_command=on_command
                />
            }
        })
    };

    // A "Mixed" hint beside a colour that differs across the selection
    // (`TOILE-UI-164`).
    let mixed_hint = move |differs: bool| {
        differs.then(|| view! { <span class="ambre-inspector-mixed">"Mixed"</span> })
    };

    view! {
        {move || {
            bar.get()
                .map(|b| {
                    // Anchor: fixed at the selection's top-edge midpoint; the CSS
                    // lifts the bar above it with a gap (`.ambre-selbar` transform).
                    let (left, top) = (format!("{}px", b.at.x.get()), format!("{}px", b.at.y.get()));
                    view! {
                        <div
                            class="ambre-selbar ambre-commandbar"
                            role="toolbar"
                            aria-label=ambre_commands::tr!("Selection actions", "Actions sur la s\u{e9}lection")
                            node_ref=node
                            style:left=left
                            style:top=top
                        >
                            <span data-reach=Reach::Property(panel::FILL).marker()>
                                <ColorPopover
                                    title=property_title(panel::FILL)
                                    icon=icondata::MdiFormatColorFill
                                    current=fill
                                    default=Signal::derive(|| Rgba::from_bits(0xffff_ffff))
                                    reset_label=ambre_commands::tr!("No fill", "Aucun remplissage")
                                    on_pick=on_fill
                                />
                            </span>
                            {mixed_hint(b.mixed.fill.is_mixed())}
                            <span data-reach=Reach::Property(panel::STROKE).marker()>
                                <ColorPopover
                                    title=property_title(panel::STROKE)
                                    icon=icondata::MdiPencilOutline
                                    current=stroke
                                    default=Signal::derive(|| Rgba::from_bits(0x3333_33ff))
                                    reset_label=ambre_commands::tr!("No stroke", "Aucun contour")
                                    on_pick=on_stroke
                                />
                            </span>
                            {mixed_hint(b.mixed.stroke.is_mixed())}
                            // Two elements or more open no text, as the
                            // panel does (`CHROME-433`, `CHROME-451`).
                            {model
                                .with(|m| panel::PanelKind::of(m.as_ref()).opens_text())
                                .then(|| cmd_button(menu::EDIT_TEXT))}
                            <span class="ambre-selbar-sep" role="separator"></span>
                            {cmd_button(menu::DUPLICATE)}
                            {cmd_button(menu::BRING_FRONT)}
                            {b.locks.any_unlocked().then(|| cmd_button(menu::LOCK))}
                            {b.locks.any_locked().then(|| cmd_button(menu::UNLOCK))}
                            {cmd_button(menu::DELETE)}
                        </div>
                    }
                })
        }}
    }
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
                icondata::MdiPencilOutline
            } else {
                icondata::MdiFormatColorFill
            }),
        }),
    }
}

/// The entries of the quick sheet of a phone: the context bar of the
/// selection, in its order (`CHROME-469`). Lock and unlock show as the
/// selection holds them.
pub fn quick_entries(
    bar: RwSignal<Option<FloatBar>>,
    model: RwSignal<Option<StyleModel>>,
) -> Signal<Vec<ambre_chrome::QuickEntry>> {
    Signal::derive(move || {
        let Some(locks) = bar.with(|b| b.as_ref().map(|b| b.locks)) else {
            return Vec::new();
        };
        model
            .with(|m| panel::PanelKind::of(m.as_ref()))
            .bar()
            .iter()
            .filter(|reach| match reach {
                Reach::Command(id) if *id == menu::LOCK => locks.any_unlocked(),
                Reach::Command(id) if *id == menu::UNLOCK => locks.any_locked(),
                _ => true,
            })
            .filter_map(|&reach| quick_entry(reach))
            .collect()
    })
}
