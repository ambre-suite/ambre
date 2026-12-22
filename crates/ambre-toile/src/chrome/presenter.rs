// ambre-toile/src/chrome/presenter.rs
// ============================================================================
// The control bar of the show (toile-presentation, section 4): a Leptos chrome
// strip, bottom centre, that is hidden at rest with the pointer. A pointer move
// in the lower third or a touch shows it; it hides 2 s after the pointer stops
// off it (`TOILE-UI-471`, `TOILE-UI-472`). It holds previous, the counter,
// next, the speaker notes, the Live switch and the end. The notes stay behind
// their own toggle, so the audience never reads them unasked.
//
// The same split as the Find panel: a pure model in `ui::presenter`
// (host-tested), and this wasm-only `#[component]`. The launcher feeds it the
// mode, slide, notes and broadcast signals, mirrored from `SlideChanged` and
// `PresentModeChanged`, plus one `on_intent` callback it maps to a command.
// ============================================================================

use crate::message::{Broadcast, PresentMode, SlidePosition};
use ambre_core::Utf16;
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{Px, View};
use leptos::html;
use leptos::prelude::*;

use crate::ui::PanelState;
use crate::ui::presenter::{
    BAR_LINGER, BarShown, PresenterIntent, bar_after_move, caret_through, notes_delta,
    slide_counter_label,
};
use crate::ui::show::{Laser, ShowBar, ShowIntent};

/// The class the body takes while the show is at rest: it hides the pointer
/// (`TOILE-UI-471`).
const IDLE_CLASS: &str = "ambre-show-idle";

/// The control bar of the show. `open` is driven by `PresentModeChanged`;
/// `slide` drives the counter; `notes` is re-seeded on every slide change.
/// `broadcasting` is the Live switch. `on_intent` emits navigation, note edits
/// and the switch. The grid and the laser are the view's: `show_bar` says
/// which is on, and `show_intent` carries a press to the view.
#[component]
pub fn PresenterPanel(
    open: RwSignal<PresentMode>,
    slide: RwSignal<SlidePosition>,
    notes: RwSignal<String>,
    broadcasting: RwSignal<Broadcast>,
    show_bar: RwSignal<ShowBar>,
    show_intent: RwSignal<Option<ShowIntent>>,
    on_intent: Callback<PresenterIntent>,
) -> impl IntoView {
    let notes_ref = NodeRef::<html::Textarea>::new();
    let bar_ref = NodeRef::<html::Div>::new();
    let shown = RwSignal::new(BarShown::Hidden);
    let notes_open = RwSignal::new(PanelState::Closed);
    let timer = StoredValue::new(None::<TimeoutHandle>);

    // Show the bar, and hide it once the pointer has rested off it for
    // `BAR_LINGER`. A bar under the pointer or holding focus stays.
    let linger = move || {
        if let Some(t) = timer.get_value() {
            t.clear();
        }
        let handle = set_timeout_with_handle(
            move || {
                timer.set_value(None);
                let held = bar_ref
                    .get_untracked()
                    .is_some_and(|bar| bar.matches(":hover, :focus-within").unwrap_or(false));
                if !held {
                    shown.set(BarShown::Hidden);
                }
            },
            BAR_LINGER,
        );
        timer.set_value(handle.ok());
    };
    let wake = move || {
        shown.set(BarShown::Shown);
        linger();
    };

    // The show starts with the bar up for one linger, so the presenter sees
    // where it lives. It ends with the bar down and the pointer back.
    Effect::new(move |_| {
        if open.get().is_presenting() {
            wake();
        } else {
            shown.set(BarShown::Hidden);
            notes_open.set(PanelState::Closed);
        }
    });

    // The pointer hides with the bar, during the show alone.
    Effect::new(move |_| {
        let idle = open.get().is_presenting() && !shown.get().is_shown();
        if let Some(body) = document().body() {
            let classes = body.class_list();
            let _ = if idle {
                classes.add_1(IDLE_CLASS)
            } else {
                classes.remove_1(IDLE_CLASS)
            };
        }
    });

    let on_move = window_event_listener(leptos::ev::pointermove, move |ev| {
        if !open.get_untracked().is_presenting() {
            return;
        }
        let height = window()
            .inner_height()
            .ok()
            .and_then(|h| h.as_f64())
            .unwrap_or(0.0);
        // The screen is a few thousand pixels at most: f32 holds it exactly.
        let y = Px::<View>::new(ev.client_y() as f32);
        let height = Px::<View>::new(height as f32);
        if bar_after_move(y, height, BarShown::Hidden).is_shown() {
            wake();
        }
    });
    // A tap shows the bar on a touch screen, which has no hover.
    let on_down = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked().is_presenting() && ev.pointer_type() == "touch" {
            wake();
        }
    });
    on_cleanup(move || {
        on_move.remove();
        on_down.remove();
        if let Some(t) = timer.get_value() {
            t.clear();
        }
        if let Some(body) = document().body() {
            let _ = body.class_list().remove_1(IDLE_CLASS);
        }
    });

    // The last value we pushed into the textarea. A slide change updates `notes`
    // and this effect writes it into the DOM node. Local keystrokes update the
    // same signal, so without a guard the effect would fight the caret. We only
    // rewrite the node when the incoming value differs from what it holds: on
    // a fresh slide, or on a peer's write. Never on the user's own edit. A
    // peer's write keeps the caret where the user left it (`TOILE-UI-316`).
    Effect::new(move |_| {
        let next = notes.get();
        if let Some(area) = notes_ref.get() {
            let shown = area.value();
            if shown != next {
                let start = area.selection_start().ok().flatten();
                let end = area.selection_end().ok().flatten();
                area.set_value(&next);
                if let (Some(start), Some(end)) = (start, end) {
                    let start = caret_through(&shown, Pos::<Utf16>::new(start), &next);
                    let end = caret_through(&shown, Pos::<Utf16>::new(end), &next);
                    let _ = area.set_selection_range(start.get(), end.get());
                }
            }
        }
    });

    move || {
        open.get().is_presenting().then(|| {
            view! {
                <div
                    class="ambre-presenter-panel"
                    class:show=move || shown.get().is_shown()
                    node_ref=bar_ref
                    on:focusin=move |_| wake()
                    on:pointerleave=move |_| linger()
                >
                    <div
                        class="ambre-presenter-notes-box"
                        prop:hidden=move || !notes_open.get().is_open()
                    >
                        <textarea
                            class="ambre-presenter-notes"
                            aria-label=ambre_commands::tr!("Speaker notes", "Notes de l'orateur")
                            placeholder=ambre_commands::tr!("Speaker notes", "Notes de l'orateur")
                            node_ref=notes_ref
                            on:input=move |ev| {
                                let new = event_target_value(&ev);
                                // Diff against the last known value, untracked so the
                                // read does not re-run this handler. Then commit the
                                // splice with the value it was measured against, and
                                // adopt the new text as the baseline.
                                let base = notes.get_untracked();
                                if let Some(delta) = notes_delta(&base, &new) {
                                    notes.set(new);
                                    on_intent.run(PresenterIntent::EditNotes { base, delta });
                                }
                            }
                        ></textarea>
                    </div>
                    <div
                        class="ambre-presenter-nav"
                        role="toolbar"
                        aria-label=ambre_commands::tr!("Show controls", "Commandes du diaporama")
                    >
                        <button
                            class="ambre-presenter-prev"
                            aria-label=ambre_commands::tr!("Previous slide", "Diapositive pr\u{e9}c\u{e9}dente")
                            title=ambre_commands::tr!("Previous (Left)", "Pr\u{e9}c\u{e9}dente (Gauche)")
                            on:click=move |_| on_intent.run(PresenterIntent::Prev)
                        >
                            "\u{2039}"
                        </button>
                        <span class="ambre-presenter-count" aria-live="polite">
                            {move || slide_counter_label(slide.get())}
                        </span>
                        <button
                            class="ambre-presenter-next"
                            aria-label=ambre_commands::tr!("Next slide", "Diapositive suivante")
                            title=ambre_commands::tr!("Next (Right, Space)", "Suivante (Droite, Espace)")
                            on:click=move |_| on_intent.run(PresenterIntent::Next)
                        >
                            "\u{203a}"
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        <button
                            class="ambre-presenter-grid"
                            aria-label=ambre_commands::tr!("Slide grid", "Grille des diapositives")
                            title=ambre_commands::tr!("Slide grid (G)", "Grille des diapositives (G)")
                            aria-pressed=move || if show_bar.get().grid.is_open() { "true" } else { "false" }
                            on:click=move |_| show_intent.set(Some(ShowIntent::Grid))
                        >
                            "\u{25a6}"
                        </button>
                        <button
                            class="ambre-presenter-laser"
                            aria-label=ambre_commands::tr!("Laser pointer", "Pointeur laser")
                            title=ambre_commands::tr!("Laser pointer (L)", "Pointeur laser (L)")
                            aria-pressed=move || if show_bar.get().laser == Laser::On { "true" } else { "false" }
                            on:click=move |_| show_intent.set(Some(ShowIntent::Laser))
                        >
                            "\u{25cf}"
                        </button>
                        <button
                            class="ambre-presenter-notes-toggle"
                            aria-label=ambre_commands::tr!("Show speaker notes", "Afficher les notes")
                            aria-pressed=move || if notes_open.get().is_open() { "true" } else { "false" }
                            on:click=move |_| notes_open.update(|n| {
                                *n = if n.is_open() { PanelState::Closed } else { PanelState::Open };
                            })
                        >
                            {ambre_commands::tr!("Notes", "Notes")}
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        // The Live switch: co-editors may follow this show.
                        <button
                            class="ambre-presenter-broadcast"
                            aria-label=ambre_commands::tr!("Let co-editors follow", "Laisser suivre les co\u{e9}diteurs")
                            aria-pressed=move || if broadcasting.get().is_on() { "true" } else { "false" }
                            on:click=move |_| {
                                let next = if broadcasting.get().is_on() {
                                    Broadcast::Private
                                } else {
                                    Broadcast::Broadcasting
                                };
                                on_intent.run(PresenterIntent::ToggleBroadcast(next))
                            }
                        >
                            {move || if broadcasting.get().is_on() {
                                ambre_commands::tr!("Live", "En direct")
                            } else {
                                ambre_commands::tr!("Private", "Priv\u{e9}")
                            }}
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        <button
                            class="ambre-presenter-exit"
                            aria-label=ambre_commands::tr!("End the show", "Terminer le diaporama")
                            title=ambre_commands::tr!("End the show (Esc)", "Terminer (\u{c9}chap)")
                            on:click=move |_| on_intent.run(PresenterIntent::Exit)
                        >
                            "\u{d7}"
                        </button>
                    </div>
                </div>
            }
        })
    }
}

/// The header chip of a co-editor outside the show while a peer presents
/// live: "Alice is presenting", and Follow (`TOILE-UI-089`). Follow enters the
/// show on the presenter's slide (`TOILE-UI-484`). The chip leaves with the
/// broadcast, and while this user is in the show. `name` is the presenter's,
/// as the member list holds it.
#[component]
pub fn FollowChip(
    presenter: RwSignal<Option<Id<User>>>,
    following: RwSignal<Option<Id<User>>>,
    present: RwSignal<PresentMode>,
    #[prop(into)] name: Signal<Option<String>>,
    on_follow: Callback<Id<User>>,
) -> impl IntoView {
    move || {
        let peer = presenter.get()?;
        if present.get().is_presenting() || following.get() == Some(peer) {
            return None;
        }
        let label = match name.get() {
            Some(name) => format!(
                "{name} {}",
                ambre_commands::tr!("is presenting", "pr\u{e9}sente")
            ),
            None => ambre_commands::tr!(
                "A co-editor is presenting",
                "Un co\u{e9}diteur pr\u{e9}sente"
            )
            .to_owned(),
        };
        Some(view! {
            <span class="ambre-follow-chip" role="status">
                <i class="ambre-follow-dot" aria-hidden="true"></i>
                <span class="ambre-follow-label">{label}</span>
                <button
                    class="ambre-follow-go"
                    aria-label=ambre_commands::tr!("Follow presenter", "Suivre le pr\u{e9}sentateur")
                    on:click=move |_| on_follow.run(peer)
                >
                    {ambre_commands::tr!("Follow", "Suivre")}
                </button>
            </span>
        })
    }
}
