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
use ambre_commands::CommandTitle;
use ambre_core::Utf16;
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey, Validated};
use ambre_core::{Px, View};
use leptos::html;
use leptos::prelude::*;

use crate::ui::PanelState;
use crate::ui::presenter::{
    BAR_LINGER, BarShown, PresenterIntent, Screen, ShowEnds, after_screen_change, bar_after_move,
    caret_through, notes_delta, slide_counter_label,
};
use crate::ui::show::{Laser, Motion, ShowBar, ShowIntent};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// The class the body takes while the show is at rest: it hides the pointer
/// (`TOILE-UI-471`).
const IDLE_CLASS: &str = "ambre-show-idle";

/// The class on the body while the laser is on (`TOILE-UI-482`). The red dot
/// is the pointer over the slide, so the system cursor hides there.
const LASER_CLASS: &str = "ambre-show-laser";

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
    motion: RwSignal<Motion>,
    presenter_view: RwSignal<PanelState>,
    on_intent: Callback<PresenterIntent>,
) -> impl IntoView {
    // A reader reads the notes, and writes none (`CHROME-696`).
    let access = ambre_chrome::PageAccess::here();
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
            // The motion the user asks for, read on entering the show
            // (`TOILE-UI-474`).
            motion.set(page_motion());
            wake();
        } else {
            shown.set(BarShown::Hidden);
            notes_open.set(PanelState::Closed);
        }
    });

    // The show takes the whole screen on entry and gives it back on exit.
    // The request rides the activation of the key or press that started it.
    // Leaving the whole screen ends the show (`TOILE-UI-469`).
    let screen = StoredValue::new(Screen::Windowed);
    Effect::new(move |_| {
        let doc = document();
        if open.get().is_presenting() {
            if doc.fullscreen_element().is_none()
                && let Some(root) = doc.document_element()
            {
                // A refusal leaves the show in the window.
                let _ = root.request_fullscreen();
            }
        } else if screen.get_value() == Screen::Whole {
            screen.set_value(Screen::Windowed);
            if doc.fullscreen_element().is_some() {
                doc.exit_fullscreen();
            }
        }
    });
    let on_screen = Closure::<dyn Fn()>::new(move || {
        let now = if document().fullscreen_element().is_some() {
            Screen::Whole
        } else {
            Screen::Windowed
        };
        let (held, ends) = after_screen_change(screen.get_value(), now, open.get_untracked());
        screen.set_value(held);
        if ends == ShowEnds::Ends {
            on_intent.run(PresenterIntent::Exit);
        }
    });
    let _ = document()
        .add_event_listener_with_callback("fullscreenchange", on_screen.as_ref().unchecked_ref());
    let on_screen = StoredValue::new_local(on_screen);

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

    // The laser's dot stands in for the cursor over the slide.
    Effect::new(move |_| {
        let laser = open.get().is_presenting() && show_bar.get().laser == Laser::On;
        if let Some(body) = document().body() {
            let classes = body.class_list();
            let _ = if laser {
                classes.add_1(LASER_CLASS)
            } else {
                classes.remove_1(LASER_CLASS)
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
    // A touch screen learns its two gestures once, on entering the show:
    // the first touch dismisses the hint (`TOILE-UI-497`). The stylesheet
    // shows it on a coarse pointer alone.
    let hint = RwSignal::new(PanelState::Closed);
    Effect::new(move |_| {
        hint.set(if open.get().is_presenting() {
            PanelState::Open
        } else {
            PanelState::Closed
        });
    });
    // A tap shows the bar on a touch screen, which has no hover.
    let on_down = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked().is_presenting() && ev.pointer_type() == "touch" {
            hint.set(PanelState::Closed);
            wake();
        }
    });
    on_cleanup(move || {
        on_screen.with_value(|f| {
            let _ = document().remove_event_listener_with_callback(
                "fullscreenchange",
                f.as_ref().unchecked_ref(),
            );
        });
        on_move.remove();
        on_down.remove();
        if let Some(t) = timer.get_value() {
            t.clear();
        }
        if let Some(body) = document().body() {
            let _ = body.class_list().remove_2(IDLE_CLASS, LASER_CLASS);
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
                <div class="ambre-show-hint" prop:hidden=move || !hint.get().is_open()>
                    {ambre_commands::tr!(
                        "Swipe to step \u{b7} tap for the controls"
                    )}
                </div>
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
                            aria-label=ambre_commands::tr!("Speaker notes")
                            placeholder=ambre_commands::tr!("Speaker notes")
                            node_ref=notes_ref
                            readonly=move || access.writing() == ambre_chrome::Writing::ReadOnly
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
                        aria-label=ambre_commands::tr!("Show controls")
                    >
                        <button
                            r#type="button"
                            class="ambre-presenter-prev"
                            aria-label=ambre_commands::tr!("Previous slide")
                            title=ambre_commands::tr!("Previous (Left)")
                            on:click=move |_| on_intent.run(PresenterIntent::Prev)
                        >
                            "\u{2039}"
                        </button>
                        <span class="ambre-presenter-count" aria-live="polite">
                            {move || slide_counter_label(slide.get())}
                        </span>
                        <button
                            r#type="button"
                            class="ambre-presenter-next"
                            aria-label=ambre_commands::tr!("Next slide")
                            title=ambre_commands::tr!("Next (Right, Space)")
                            on:click=move |_| on_intent.run(PresenterIntent::Next)
                        >
                            "\u{203a}"
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        <button
                            r#type="button"
                            class="ambre-presenter-grid"
                            aria-label=ambre_commands::tr!("Slide grid")
                            title=ambre_commands::tr!("Slide grid (G)")
                            aria-pressed=move || if show_bar.get().grid.is_open() { "true" } else { "false" }
                            on:click=move |_| show_intent.set(Some(ShowIntent::Grid))
                        >
                            "\u{25a6}"
                        </button>
                        <button
                            r#type="button"
                            class="ambre-presenter-laser"
                            aria-label=ambre_commands::tr!("Laser pointer")
                            title=ambre_commands::tr!("Laser pointer (L)")
                            aria-pressed=move || if show_bar.get().laser == Laser::On { "true" } else { "false" }
                            on:click=move |_| show_intent.set(Some(ShowIntent::Laser))
                        >
                            "\u{25cf}"
                        </button>
                        <button
                            r#type="button"
                            class="ambre-presenter-view"
                            aria-label=ambre_commands::tr!("Presenter view")
                            title=ambre_commands::tr!("Presenter view (S)")
                            aria-pressed=move || presenter_view.get().is_open().to_string()
                            on:click=move |_| presenter_view.set(PanelState::Open)
                        >
                            "\u{25eb}"
                        </button>
                        <button
                            r#type="button"
                            class="ambre-presenter-notes-toggle"
                            aria-label=ambre_commands::tr!("Show speaker notes")
                            aria-pressed=move || if notes_open.get().is_open() { "true" } else { "false" }
                            on:click=move |_| notes_open.update(|n| {
                                *n = if n.is_open() { PanelState::Closed } else { PanelState::Open };
                            })
                        >
                            {ambre_commands::tr!("Notes")}
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        // The Live switch: co-editors may follow this show.
                        <button
                            r#type="button"
                            class="ambre-presenter-broadcast"
                            aria-label=ambre_commands::tr!("Let co-editors follow")
                            aria-pressed=move || if broadcasting.get().is_on() { "true" } else { "false" }
                            on:click=move |_| {
                                on_intent.run(PresenterIntent::ToggleBroadcast(other(broadcasting.get())))
                            }
                        >
                            {move || if broadcasting.get().is_on() {
                                ambre_commands::tr!("Live")
                            } else {
                                ambre_commands::tr!(ctxt = "presenter", "Private")
                            }}
                        </button>
                        <span class="ambre-presenter-sep"></span>
                        <button
                            r#type="button"
                            class="ambre-presenter-exit"
                            aria-label=ambre_commands::tr!(ctxt = "presenter", "End the show")
                            title=ambre_commands::tr!("End the show (Esc)")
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
        Some(follow_offer(
            peer,
            name.get(),
            on_follow,
            StaticKey::new("ambre-follow-chip"),
        ))
    }
}

/// The offer to follow again, over the show of a follower who moved by hand
/// (`TOILE-UI-486`). It shows while this user is in the show, follows no
/// one, and does not present live.
#[component]
pub fn FollowAgain(
    presenter: RwSignal<Option<Id<User>>>,
    following: RwSignal<Option<Id<User>>>,
    present: RwSignal<PresentMode>,
    broadcasting: RwSignal<Broadcast>,
    #[prop(into)] name: Signal<Option<String>>,
    on_follow: Callback<Id<User>>,
) -> impl IntoView {
    move || {
        let peer = presenter.get()?;
        let offered = present.get().is_presenting()
            && following.get().is_none()
            && !broadcasting.get().is_on();
        offered.then(|| {
            follow_offer(
                peer,
                name.get(),
                on_follow,
                StaticKey::new("ambre-follow-chip ambre-follow-again"),
            )
        })
    }
}

/// The chip that names the presenter and offers Follow. `class` places it.
fn follow_offer(
    peer: Id<User>,
    name: Option<String>,
    on_follow: Callback<Id<User>>,
    class: StaticKey<ambre_core::CssClasses>,
) -> impl IntoView {
    {
        let label = match name {
            Some(name) => format!("{name} {}", ambre_commands::tr!("is presenting")),
            None => ambre_commands::tr!("A co-editor is presenting").to_owned(),
        };
        view! {
            <span class=class.as_str() role="status">
                <i class="ambre-follow-dot" aria-hidden="true"></i>
                <span class="ambre-follow-label">{label}</span>
                <button
                    r#type="button"
                    class="ambre-follow-go"
                    aria-label=ambre_commands::tr!("Follow presenter")
                    on:click=move |_| on_follow.run(peer)
                >
                    {ambre_commands::tr!("Follow")}
                </button>
            </span>
        }
    }
}

/// Present in the header of a board, a split button (`TOILE-UI-493`). Its
/// face starts the show as Start presentation does. Its arrow opens a menu
/// with the start from the selected frame, the presenter view, the slide
/// order and the Live switch (`TOILE-UI-494`).
#[component]
pub fn PresentSplit(
    on_command: Callback<StaticKey<Commands>>,
    /// Whether the next show starts live: the Live switch draws it.
    live_start: RwSignal<Broadcast>,
    /// Where the Live switch sends its choice.
    on_intent: Callback<PresenterIntent>,
) -> impl IntoView {
    use crate::ui::menu_bar::{DECK, PRESENT, PRESENT_FROM, PRESENT_VIEW};
    let access = ambre_chrome::PageAccess::here();
    view! {
        <div
            class="ambre-present-split"
            role="group"
            aria-label=ambre_commands::tr!("Present")
        >
            <button
                r#type="button"
                class="ambre-present-go"
                title=ambre_commands::tr!("Present (F5)")
                on:click=move |_| on_command.run(PRESENT)
            >
                <span class="ambre-present-play" aria-hidden="true">"\u{25b6}"</span>
                <span>{ambre_commands::tr!("Present")}</span>
            </button>
            <ambre_chrome::HeaderMenu
                label=ambre_commands::tr!("More ways to present")
                class={StaticKey::<ambre_core::CssClasses>::new("ambre-present-menu")}
                trigger={|| view! { <span aria-hidden="true">"\u{25be}"</span> }}
            >
                <button
                    r#type="button"
                    class="ambre-menu-item"
                    role="menuitem"
                    on:click=move |_| on_command.run(PRESENT_FROM)
                >
                    {ambre_commands::tr!("From the selected frame")}
                    <span class="ambre-kbd">"Shift+F5"</span>
                </button>
                <button
                    r#type="button"
                    class="ambre-menu-item"
                    role="menuitem"
                    on:click=move |_| on_command.run(PRESENT_VIEW)
                >
                    {ambre_commands::tr!("With the presenter view")}
                    <span class="ambre-kbd">"Alt+F5"</span>
                </button>
                // A reader changes no order (`TOILE-UI-587`).
                {move || access.offers(DECK).then(|| view! {
                    <button
                        r#type="button"
                        class="ambre-menu-item"
                        role="menuitem"
                        on:click=move |_| on_command.run(DECK)
                    >
                        {ambre_commands::tr!("Slide order")}
                    </button>
                })}
                // A choice made before the show: whether co-editors may
                // follow it. The show starts live until this is turned off.
                <button
                    r#type="button"
                    class="ambre-menu-item ambre-present-live"
                    role="menuitemcheckbox"
                    aria-checked=move || if live_start.get().is_on() { "true" } else { "false" }
                    on:click=move |_| {
                        on_intent.run(PresenterIntent::LiveStart(other(live_start.get_untracked())));
                    }
                >
                    {ambre_commands::tr!("Live: co-editors can follow")}
                </button>
            </ambre_chrome::HeaderMenu>
        </div>
    }
}

/// The other side of a Live switch.
pub(super) const fn other(live: Broadcast) -> Broadcast {
    match live {
        Broadcast::Broadcasting => Broadcast::Private,
        Broadcast::Private => Broadcast::Broadcasting,
    }
}

/// The title of the palette row that turns the Live switch, `None` for the
/// `id` of any other command. It says the choice the switch holds, which the
/// palette draws no other way (`TOILE-UI-583`).
#[must_use]
pub fn live_title(
    id: StaticKey<Commands>,
    live_start: RwSignal<Broadcast>,
) -> Option<Validated<CommandTitle>> {
    if id != crate::ui::menu_bar::PRESENT_LIVE {
        return None;
    }
    let title = match live_start.get() {
        Broadcast::Broadcasting => ambre_commands::words!("Present live: on"),
        Broadcast::Private => ambre_commands::words!("Present live: off"),
    };
    Some(title.pick(&ambre_chrome::language()))
}

/// The motion the browser reports for this page (`TOILE-UI-474`).
fn page_motion() -> Motion {
    let reduced = window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|q| q.matches());
    if reduced {
        Motion::Reduced
    } else {
        Motion::Full
    }
}
