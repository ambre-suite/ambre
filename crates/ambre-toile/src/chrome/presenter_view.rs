// ambre-toile/src/chrome/presenter_view.rs
// ============================================================================
// The presenter view (toile-presentation section 4), in a window of its own.
// It shows the current slide, the next one, the notes, the elapsed time, the
// clock and the slide strip (`TOILE-UI-487`).
//
// The host opens the empty window and this thread mounts its content, on the
// same signals as the control bar. So the window that opened it plays the
// same show, with no transport at all (`TOILE-UI-488`). Nothing of it reaches
// the relay.
// ============================================================================

use crate::chrome::slide_picture::slide_picture;
use crate::message::{DeckView, PresentMode, SlidePictureSize, SlidePosition};
use ambre_chrome::Show;
use ambre_core::index::Pos;
use ambre_core::{Instant, PageLoad, Px, View};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::ui::PanelState;
use crate::ui::deck::{SlidePictures, deck_label};
use crate::ui::presenter::{
    Elapsed, NOTES_START, PresenterIntent, Sizing, clock_label, notes_size, slide_counter_label,
};

/// The page clock, in milliseconds since the page loaded.
fn page_now() -> Instant<PageLoad> {
    Instant::<PageLoad>::new(window().performance().map_or(0.0, |p| p.now()))
}

/// The wall clock as the presenter view prints it, `14:05`.
fn wall_clock() -> String {
    let now = js_sys::Date::new_0();
    format!("{:02}:{:02}", now.get_hours(), now.get_minutes())
}

/// The window of the presenter view while it is open, and what keeps its
/// content and its listeners alive.
struct Opened {
    win: web_sys::Window,
    _mount: Box<dyn std::any::Any>,
    _keys: Closure<dyn Fn(web_sys::KeyboardEvent)>,
    _gone: Closure<dyn Fn()>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = self.win.close();
    }
}

/// Copy the style sheets of this page into `doc`, so the window wears the
/// same theme and the same rules.
fn copy_styles(doc: &web_sys::Document) {
    let page = document();
    let (Some(head), Ok(sheets)) = (
        doc.head(),
        page.query_selector_all("link[rel=stylesheet], style"),
    ) else {
        return;
    };
    for i in 0..sheets.length() {
        if let Some(sheet) = sheets.item(i)
            && let Ok(copy) = doc.import_node_with_deep(&sheet, true)
        {
            let _ = head.append_child(&copy);
        }
    }
    if let (Some(from), Some(to)) = (page.document_element(), doc.document_element()) {
        for name in ["class", "data-theme", "lang"] {
            if let Some(value) = from.get_attribute(name) {
                let _ = to.set_attribute(name, &value);
            }
        }
    }
}

/// The host of the presenter view: it opens the window when `state` opens
/// during the show, and closes it when either ends (`TOILE-UI-487`).
/// Closing the window by hand closes `state`.
#[component]
pub fn PresenterView(
    state: RwSignal<PanelState>,
    present: RwSignal<PresentMode>,
    slide: RwSignal<SlidePosition>,
    notes: RwSignal<String>,
    deck: RwSignal<DeckView>,
    /// The pictures of the slides (`TOILE-UI-495`).
    pictures: RwSignal<SlidePictures>,
    on_intent: Callback<PresenterIntent>,
    /// The host's opener of the empty window (`UI-THREAD-052`). `None`
    /// when the browser refused it.
    open: Callback<(), Option<web_sys::Window>>,
    /// Runs when the browser refused the window, so the page says so. The
    /// show goes on in this window.
    on_blocked: Callback<()>,
) -> impl IntoView {
    let opened = StoredValue::new_local(None::<Opened>);
    Effect::new(move |_| {
        let wanted = state.get().is_open() && present.get().is_presenting();
        let is_open = opened.with_value(Option::is_some);
        if wanted && !is_open {
            let made = open
                .run(())
                .and_then(|win| fill_window(win, state, slide, notes, deck, pictures, on_intent));
            if made.is_none() {
                // A blocked popup leaves the show on this screen.
                state.set(PanelState::Closed);
                on_blocked.run(());
            }
            opened.set_value(made);
        } else if !wanted && is_open {
            opened.set_value(None);
            if state.get_untracked().is_open() {
                state.set(PanelState::Closed);
            }
        }
    });
    on_cleanup(move || opened.set_value(None));
}

/// Mount the presenter view in `win`, the window the host opened.
fn fill_window(
    win: web_sys::Window,
    state: RwSignal<PanelState>,
    slide: RwSignal<SlidePosition>,
    notes: RwSignal<String>,
    deck: RwSignal<DeckView>,
    pictures: RwSignal<SlidePictures>,
    on_intent: Callback<PresenterIntent>,
) -> Option<Opened> {
    let doc = win.document()?;
    doc.set_title(ambre_commands::tr!("Presenter view"));
    copy_styles(&doc);
    let body = doc.body()?;
    body.set_inner_html("");
    let mount = leptos::mount::mount_to(body, move || {
        view! { <PresenterScreen slide=slide notes=notes deck=deck pictures=pictures on_intent=on_intent /> }
    });
    // The keys of the show reach the window too: the presenter looks at it.
    let keys = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
        let intent = match ambre_chrome::typed_key(&ev).as_str() {
            "ArrowRight" | "ArrowDown" | "PageDown" | " " => PresenterIntent::Next,
            "ArrowLeft" | "ArrowUp" | "PageUp" => PresenterIntent::Prev,
            "Escape" => PresenterIntent::Exit,
            _ => return,
        };
        ev.prevent_default();
        on_intent.run(intent);
    });
    let _ = win.add_event_listener_with_callback("keydown", keys.as_ref().unchecked_ref());
    let gone = Closure::<dyn Fn()>::new(move || state.set(PanelState::Closed));
    let _ = win.add_event_listener_with_callback("pagehide", gone.as_ref().unchecked_ref());
    Some(Opened {
        win,
        _mount: Box::new(mount),
        _keys: keys,
        _gone: gone,
    })
}

/// The content of the presenter view's window (`TOILE-UI-487`).
#[component]
pub fn PresenterScreen(
    slide: RwSignal<SlidePosition>,
    notes: RwSignal<String>,
    deck: RwSignal<DeckView>,
    /// The pictures of the slides, which the current and next cards and
    /// the strip draw over their titles (`TOILE-UI-495`).
    pictures: RwSignal<SlidePictures>,
    on_intent: Callback<PresenterIntent>,
) -> impl IntoView {
    let now = RwSignal::new(page_now());
    let clock = RwSignal::new(wall_clock());
    let elapsed = RwSignal::new(Elapsed::started(page_now()));
    let size = RwSignal::new(NOTES_START);
    let tick = set_interval_with_handle(
        move || {
            now.set(page_now());
            clock.set(wall_clock());
        },
        std::time::Duration::from_millis(500),
    )
    .ok();
    on_cleanup(move || {
        if let Some(tick) = tick {
            tick.clear();
        }
    });
    let title_at = move |at: Pos<crate::logic::command::Slide>| {
        deck.with(|d| d.show.get(at.to_usize()).map(|f| deck_label(f, at)))
    };
    let current = move || {
        let at = slide.get().index();
        title_at(at).unwrap_or_default()
    };
    let next = move || {
        let s = slide.get();
        let at = s.index().next();
        if at.within(s.count()) != at || s.count().is_zero() {
            ambre_commands::tr!("End of the show").to_owned()
        } else {
            title_at(at).unwrap_or_default()
        }
    };
    // The best picture of the slide at `at`: the stage one, else the thumbnail.
    let picture_at = move |at: Pos<crate::logic::command::Slide>| {
        let frame = deck.with(|d| d.show.get(at.to_usize()).map(|f| f.id.clone()));
        frame.and_then(|frame| pictures.with(|held| held.best(&frame).cloned()))
    };
    let current_png = Memo::new(move |_| picture_at(slide.get().index()));
    let next_png = Memo::new(move |_| {
        let s = slide.get();
        let at = s.index().next();
        (at.within(s.count()) == at && !s.count().is_zero())
            .then(|| picture_at(at))
            .flatten()
    });
    let step = move |way: Sizing| size.update(|s| *s = notes_size(*s, way));
    view! {
        <div class="ambre-pv">
            <header class="ambre-pv-top">
                <span class="ambre-pv-count">{move || slide_counter_label(slide.get())}</span>
                <span class="ambre-pv-elapsed" role="timer">
                    {move || clock_label(elapsed.get().at(now.get()))}
                </span>
                <button
                    r#type="button"
                    class="ambre-pv-pause"
                    aria-pressed=move || (!elapsed.get().is_running()).to_string()
                    on:click=move |_| elapsed.update(|e| *e = e.toggled(page_now()))
                >
                    {move || {
                        if elapsed.get().is_running() {
                            ambre_commands::tr!("Pause")
                        } else {
                            ambre_commands::tr!("Resume")
                        }
                    }}
                </button>
                <button
                    r#type="button"
                    class="ambre-pv-reset"
                    on:click=move |_| elapsed.update(|e| *e = e.reset(page_now()))
                >
                    {ambre_commands::tr!("Reset")}
                </button>
                <span class="ambre-pv-clock">{move || clock.get()}</span>
                <button r#type="button" class="ambre-pv-end" on:click=move |_| on_intent.run(PresenterIntent::Exit)>
                    {ambre_commands::tr!(ctxt = "presenter_view", "End the show")}
                </button>
            </header>
            <div class="ambre-pv-main">
                <section class="ambre-pv-current" aria-label=ambre_commands::tr!("Current slide")>
                    <div class="ambre-pv-card">
                        {slide_picture(current_png.into())}
                        <span class="ambre-pv-card-title">{current}</span>
                    </div>
                    <div class="ambre-pv-nav">
                        <button
                            r#type="button"
                            aria-label=ambre_commands::tr!("Previous slide")
                            on:click=move |_| on_intent.run(PresenterIntent::Prev)
                        >
                            "\u{2039}"
                            <span class="ambre-pv-step">{ambre_commands::tr!("Back")}</span>
                        </button>
                        <button
                            r#type="button"
                            aria-label=ambre_commands::tr!("Next slide")
                            class="ambre-pv-go"
                            on:click=move |_| on_intent.run(PresenterIntent::Next)
                        >
                            <span class="ambre-pv-step">{ambre_commands::tr!(ctxt = "presenter_view", "Next")}</span>
                            "\u{203a}"
                        </button>
                    </div>
                </section>
                <aside class="ambre-pv-side">
                    <section class="ambre-pv-next" aria-label=ambre_commands::tr!("Next slide")>
                        <span class="ambre-pv-caption">{ambre_commands::tr!(ctxt = "presenter_view", "Next")}</span>
                        <div class="ambre-pv-card small">
                            {slide_picture(next_png.into())}
                            <span class="ambre-pv-card-title">{next}</span>
                        </div>
                    </section>
                    <section class="ambre-pv-notes-box" aria-label=ambre_commands::tr!("Speaker notes")>
                        <div class="ambre-pv-sizes">
                            <button
                                r#type="button"
                                aria-label=ambre_commands::tr!("Smaller notes")
                                on:click=move |_| step(Sizing::Smaller)
                            >
                                "A\u{2212}"
                            </button>
                            <button
                                r#type="button"
                                aria-label=ambre_commands::tr!("Larger notes")
                                on:click=move |_| step(Sizing::Larger)
                            >
                                "A+"
                            </button>
                        </div>
                        <div
                            class="ambre-pv-notes"
                            style:font-size=move || format!("{}px", Px::<View>::get(size.get()))
                        >
                            {move || {
                                let text = notes.get();
                                if text.trim().is_empty() {
                                    ambre_commands::tr!("No notes on this slide.")
                                        .to_owned()
                                } else {
                                    text
                                }
                            }}
                        </div>
                    </section>
                </aside>
            </div>
            <nav class="ambre-pv-strip" aria-label=ambre_commands::tr!("Slides")>
                {move || {
                    let at = slide.get().index();
                    deck.with(|d| {
                        d.show
                            .iter()
                            .enumerate()
                            .map(|(i, frame)| {
                                let rank = Pos::<crate::logic::command::Slide>::from_usize(i);
                                let label = deck_label(frame, rank);
                                let id = frame.id.clone();
                                let png = Memo::new(move |_| {
                                    pictures.with(|held| held.get(&id, SlidePictureSize::Thumb).cloned())
                                });
                                view! {
                                    <button
                                        r#type="button"
                                        class="ambre-pv-thumb"
                                        aria-current=(rank == at).then_some("true")
                                        on:click=move |_| on_intent.run(PresenterIntent::Goto(rank))
                                    >
                                        {slide_picture(png.into())}
                                        <span class="ambre-pv-rank">{rank.number().to_string()}</span>
                                        <span class="ambre-pv-thumb-title">{label}</span>
                                    </button>
                                }
                            })
                            .collect_view()
                    })
                }}
            </nav>
        </div>
    }
}

/// The presenter's remote on a phone held upright during the show
/// (`TOILE-UI-496`). The same screen as the presenter view, laid out for a
/// phone: the stylesheet shows it on a coarse pointer in portrait alone.
#[component]
pub fn PresenterRemote(
    present: RwSignal<PresentMode>,
    slide: RwSignal<SlidePosition>,
    notes: RwSignal<String>,
    deck: RwSignal<DeckView>,
    pictures: RwSignal<SlidePictures>,
    on_intent: Callback<PresenterIntent>,
) -> impl IntoView {
    view! {
        <Show when=move || present.get().is_presenting()>
            <div class="ambre-pv-remote">
                <PresenterScreen slide=slide notes=notes deck=deck pictures=pictures on_intent=on_intent />
            </div>
        </Show>
    }
}
