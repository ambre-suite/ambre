// ambre-chrome/src/context_panel.rs
// ============================================================================
// The context panel: one frame for Prose, Trame and Toile
// (`ambre-spec-shell.md` section 2, `CHROME-190`).
//
// The frame is the shell's. A header names the selection, sections fold, and
// the panel collapses to a rail of three buttons: show the panel, Formatting
// and Arrange (`CHROME-191`). An application hands the frame its sections and
// writes their content alone, from the kit (`kit`).
//
// Collapsing hides the body and keeps it in the page, so the open sections,
// the scroll and an edit in progress outlive a collapse (`CHROME-177`). The
// frame writes nothing to a document: it holds view state only.
//
// The side, the width and the fold are signals the shell hands in. The frame
// never touches a store: the shell reads and keeps them on the device
// (`ambre-spec-shell.md` section 5), and a store that fails still boots.
// ============================================================================

use std::collections::HashSet;

use crate::{For, Show};
use ambre_commands::{KeyBinding, shared};
use ambre_core::Flag as _;
use ambre_core::{Css, PanelSections, Px, StaticKey};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

/// The side of the window the context panel docks to (`CHROME-193`). One
/// setting for the three applications (`CHROME-194`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockSide {
    /// After the canvas: the default.
    #[default]
    Right,
    /// Before the canvas.
    Left,
}

impl DockSide {
    /// The word the stylesheet reads off `data-side`, and the store keeps.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
        }
    }

    /// The side a stored word names. An unknown word or no word is the
    /// default, so a damaged store still boots.
    pub fn from_stored(word: Option<&str>) -> Self {
        match word {
            Some("left") => Self::Left,
            _ => Self::Right,
        }
    }

    /// The other side.
    #[must_use]
    pub fn flipped(self) -> Self {
        match self {
            Self::Right => Self::Left,
            Self::Left => Self::Right,
        }
    }
}

/// Whether the panel shows its sections or its rail alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fold {
    /// The header and the sections show.
    #[default]
    Open,
    /// The rail shows alone.
    Rail,
}

impl Fold {
    /// The word the stylesheet reads off `data-fold`, and the store keeps.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Rail => "rail",
        }
    }

    /// The fold a stored word names. No word, or an unknown one, is open.
    pub fn from_stored(word: Option<&str>) -> Self {
        match word {
            Some("rail") => Self::Rail,
            _ => Self::Open,
        }
    }

    /// The other fold.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Open => Self::Rail,
            Self::Rail => Self::Open,
        }
    }
}

/// Whether a phone sheet shows: the sheet of a context panel held back
/// (`CHROME-459`), or the Insert sheet (`CHROME-473`). A wider window reads
/// neither value: the stylesheet reads it under the phone width alone, so
/// the desktop keeps its fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhoneSheet {
    /// No request opened the sheet, or its close button hid it.
    #[default]
    Closed,
    /// The sheet of the document: the properties button or a page command
    /// opened it.
    Document,
    /// The sheet of the selection: Show all or a format button opened it.
    Selection,
}

impl PhoneSheet {
    /// The word the stylesheet reads off `data-sheet`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Document => "document",
            Self::Selection => "selection",
        }
    }
}

/// The width of the open panel, held between the narrowest and the widest
/// width of `ambre-spec-shell.md` section 2 (`CHROME-197`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct PanelWidth(Px<Css>);

impl PanelWidth {
    /// The narrowest width.
    pub const MIN: Self = Self(Px::<Css>::new(240.0));
    /// The widest width.
    pub const MAX: Self = Self(Px::<Css>::new(480.0));
    /// The width of a first boot (`CHROME-258`).
    pub const DEFAULT: Self = Self(Px::<Css>::new(284.0));

    /// The width `px` asks for, held between the two bounds.
    #[must_use]
    pub fn clamped(px: Px<Css>) -> Self {
        Self(Px::<Css>::new(
            px.get().clamp(Self::MIN.0.get(), Self::MAX.0.get()),
        ))
    }

    /// The width in CSS pixels.
    #[must_use]
    pub fn get(self) -> Px<Css> {
        self.0
    }

    /// The width a stored number names, held between the bounds. A word that
    /// is no number is the default, so a damaged store still boots.
    pub fn from_stored(word: Option<&str>) -> Self {
        word.and_then(|w| w.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(Self::DEFAULT, |v| Self::clamped(Px::<Css>::new(v)))
    }

    /// The number the store keeps, in whole CSS pixels.
    pub fn to_stored(self) -> String {
        format!("{:.0}", self.0.get())
    }
}

impl Default for PanelWidth {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The view state of one panel, which the shell owns and keeps on the
/// device. `Copy`: each field is a signal.
#[derive(Debug, Clone, Copy)]
pub struct PanelPrefs {
    /// The side, shared by the three applications.
    pub side: RwSignal<DockSide>,
    /// The width of the open panel.
    pub width: RwSignal<PanelWidth>,
    /// The fold, per application (`CHROME-195`).
    pub fold: RwSignal<Fold>,
}

impl PanelPrefs {
    /// Prefs from three values, as the shell read them.
    pub fn new(side: DockSide, width: PanelWidth, fold: Fold) -> Self {
        Self {
            side: RwSignal::new(side),
            width: RwSignal::new(width),
            fold: RwSignal::new(fold),
        }
    }
}

/// One section of the panel: a label for the head of the section, an icon,
/// and the content its application writes.
#[derive(Clone)]
pub struct PanelSection {
    /// The key the rail and the fold state name the section by.
    pub key: StaticKey<PanelSections>,
    /// The label a person reads in the header of the section.
    pub label: &'static str,
    /// The icon of the section. The frame draws it nowhere: the head shows
    /// the label and a fold chevron (`CHROME-260`), and the rail holds three fixed buttons
    /// (`CHROME-191`). It stays so that a section keeps one description.
    pub icon: icondata::Icon,
    /// The content, written by the application from the kit.
    pub body: ViewFn,
    /// Whether the section shows its body the first time the panel shows it.
    /// A group a user seldom edits, such as print setup, starts folded.
    pub opens: crate::Openness,
    /// Whether the section shows a head. A bare row has none, and never
    /// folds (`CHROME-654`).
    pub head: SectionHead,
    /// A count the head shows after the label and a middle dot. `None`
    /// shows the label alone.
    pub tally: Option<Signal<String>>,
}

/// Whether a section of the panel shows a head (`CHROME-654`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionHead {
    /// The label and the fold chevron.
    Labelled,
    /// No head: a row between two sections, such as the row that opens a
    /// section the selection does not show.
    Bare,
}

impl PanelSection {
    /// A section of `key`, its label, its icon and its content.
    pub fn new(
        key: StaticKey<PanelSections>,
        label: &'static str,
        icon: icondata::Icon,
        body: impl Fn() -> AnyView + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            label,
            icon,
            body: ViewFn::from(body),
            opens: crate::Openness::Open,
            head: SectionHead::Labelled,
            tally: None,
        }
    }

    /// A row of the panel with no head, which never folds (`CHROME-654`).
    pub fn bare(
        key: StaticKey<PanelSections>,
        body: impl Fn() -> AnyView + Send + Sync + 'static,
    ) -> Self {
        Self {
            head: SectionHead::Bare,
            ..Self::new(key, "", icondata::LuPlus, body)
        }
    }

    /// The same section, its head counting what `tally` reads after the
    /// label.
    #[must_use]
    pub fn with_tally(self, tally: Signal<String>) -> Self {
        Self {
            tally: Some(tally),
            ..self
        }
    }

    /// The same section, folded the first time the panel shows it. A fold
    /// the user sets afterwards wins.
    #[must_use]
    pub fn folded_first(self) -> Self {
        Self {
            opens: crate::Openness::Closed,
            ..self
        }
    }
}

/// What the panel shows now: a title that names the selection, a subtitle
/// that counts it, and the sections the booted application writes for it.
/// Each application fills the three from the view state its view publishes.
#[derive(Clone, Copy)]
pub struct PanelContent {
    /// The header of the panel.
    pub title: Signal<String>,
    /// The short line under the title: a count read from the view state of
    /// the document, such as "nothing selected" or "4 words". An empty line
    /// shows nothing.
    pub subtitle: Signal<String>,
    /// The sections, in the order the panel shows them.
    pub sections: Signal<Vec<PanelSection>>,
    /// The button of a second view of the panel, such as the review of
    /// Prose. The header of the panel shows it beside the collapse button,
    /// and so does the top bar of a phone (`CHROME-242`).
    pub aside: Option<Callback<(), AnyView>>,
}

impl PanelContent {
    /// A panel that names nothing and shows no section.
    pub fn empty() -> Self {
        Self {
            title: Signal::stored(String::new()),
            subtitle: Signal::stored(String::new()),
            sections: Signal::stored(Vec::new()),
            aside: None,
        }
    }
}

/// How far one arrow key moves the edge of the panel.
const KEY_STEP: Px<Css> = Px::<Css>::new(16.0);

/// The chord the tooltips of the frame name: the first of the toggle chords.
const PANEL_CHORD: KeyBinding = KeyBinding::primary(ambre_commands::KeyChar::new('.'));

/// The icon of the buttons that collapse and show the panel: one panel
/// glyph, its bar on the side the panel docks to.
fn side_icon(side: DockSide) -> icondata::Icon {
    match side {
        DockSide::Right => icondata::LuPanelRight,
        DockSide::Left => icondata::LuPanelLeft,
    }
}

/// The window event that asks a collapsed panel to open.
const SHOW_EVENT: &str = "ambre-show-panel";

/// Open the context panel when it is collapsed. A command that shows its
/// result in the panel, such as Page setup... of Prose, calls it first. The frame keeps the fold, so an application reaches it
/// through this event and never through the store of the shell.
pub fn show_panel() {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(event) = web_sys::Event::new(SHOW_EVENT) {
        let _ = window.dispatch_event(&event);
    }
}

/// Run `ask` each time a command or the panel chord asks for the context
/// panel, for a surface that stands in its place. It ends with the component
/// that calls it.
pub fn on_panel_asked(ask: Callback<()>) {
    let shows = window_event_listener_untyped(SHOW_EVENT, move |_| ask.run(()));
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if crate::keybinding_from_event(&ev).is_some_and(is_toggle) {
            ev.prevent_default();
            ask.run(());
        }
    });
    on_cleanup(move || {
        shows.remove();
        keys.remove();
    });
}

thread_local! {
    /// The section the last [`show_section`] asks to unfold. The UI thread
    /// alone runs the panel.
    static ASKED_SECTION: std::cell::Cell<Option<StaticKey<PanelSections>>> =
        const { std::cell::Cell::new(None) };
}

/// Open the context panel and unfold section `key`, then bring it into
/// view and give it the keyboard focus. A command that opens a section, such
/// as Conditional formatting... of Trame, calls it.
pub fn show_section(key: StaticKey<PanelSections>) {
    // Each panel of the page reads the ask while the event runs, so the
    // ask ends with it.
    ASKED_SECTION.with(|asked| asked.set(Some(key)));
    show_panel();
    ASKED_SECTION.with(|asked| asked.set(None));
}

/// Bring section `key` into view once the panel has drawn it. Its head takes
/// the focus, unless the section holds it already.
fn reveal(panel: NodeRef<leptos::html::Aside>, key: StaticKey<PanelSections>) {
    request_animation_frame(move || {
        // A panel that closed before the frame has no node left to read.
        let Some(aside) = panel.try_get_untracked().flatten() else {
            return;
        };
        let query = format!("[data-section=\"{}\"]", key.as_str());
        if let Ok(Some(section)) = aside.query_selector(&query) {
            let active = section.owner_document().and_then(|d| d.active_element());
            let head = section.query_selector(".ambre-ctx-section-head");
            if !section.contains(active.as_deref())
                && let Ok(Some(head)) = head
                && let Ok(head) = head.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = head.focus();
            }
            section.scroll_into_view();
        }
    });
}

/// Whether `chord` collapses or opens the panel.
fn is_toggle(chord: KeyBinding) -> bool {
    shared::PANEL_TOGGLE_CHORDS.contains(&chord)
}

/// The context panel. `title` names the selection, `subtitle` counts it,
/// and `sections` lists the sections it shows now; the three follow the
/// selection. `prefs` holds the side, the width and the fold the shell
/// keeps. The header holds the collapse button, and before it the button of
/// a second view when the application has one (`CHROME-242`).
/// No control of the frame moves the panel to the other side: the shell
/// hands the side in.
#[component]
pub fn ContextPanel(
    prefs: PanelPrefs,
    #[prop(into)] title: Signal<String>,
    #[prop(into, optional)] subtitle: Signal<String>,
    #[prop(into)] sections: Signal<Vec<PanelSection>>,
    /// The button of a second view of the panel (`CHROME-242`).
    #[prop(optional_no_strip)]
    aside: Option<Callback<(), AnyView>>,
    /// Where the panel publishes the box it covers (`CHROME-171`). A desktop
    /// panel docks beside the canvas and covers none of it; the sheet of a
    /// phone covers its bottom.
    cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The phone sheet of an application that holds its panel back until a
    /// request opens it (`CHROME-459`). With none, a phone shows the open
    /// panel as its sheet.
    #[prop(optional_no_strip)]
    sheet: Option<RwSignal<PhoneSheet>>,
    /// A line that heads the sheet of a phone over its sections, such as
    /// the date the relay deletes the document (`CHROME-481`). A wider
    /// window never shows it.
    #[prop(optional, into)]
    lead: Signal<Option<String>>,
    /// Open while another surface stands in the place of the panel. The panel
    /// then hides, its chord leaves the fold alone, and it comes back as it
    /// was ([`on_panel_asked`]).
    #[prop(optional, into)]
    covered: Signal<crate::Openness>,
) -> impl IntoView {
    let PanelPrefs { side, width, fold } = prefs;
    // A section is drawn again when the right to write changes. A reader and
    // an editor can get two sections under one key (`CHROME-698`).
    let access = crate::PageAccess::here();
    // The sections a person folded. A key outlives the section it names, so a
    // section that leaves and comes back keeps its fold.
    let folded = RwSignal::new(HashSet::<StaticKey<PanelSections>>::new());
    // The sections the panel has shown once: a section that starts folded
    // folds on its first showing alone, so a user's unfold holds.
    let seen = StoredValue::new(HashSet::<StaticKey<PanelSections>>::new());
    let panel_ref = NodeRef::<leptos::html::Aside>::new();
    // The first section names the kind of what is selected. Another kind
    // starts at the top, and the same one keeps its place (`CHROME-746`).
    let scrolled = NodeRef::<leptos::html::Div>::new();
    let kind = Memo::new(move |_| sections.with(|all| all.first().map(|first| first.key)));
    Effect::new(move |_| {
        // A memo nobody reads follows nothing, so read it.
        if let (Some(_), Some(scrolled)) = (kind.get(), scrolled.get()) {
            scrolled.set_scroll_top(0);
        }
    });
    crate::cover::watch_fixed(
        panel_ref,
        ambre_client_core::cover::Surface::ContextPanel,
        cover,
    );

    // `Ctrl+.` collapses an open panel and opens a collapsed one
    // (`CHROME-175`, `CHROME-176`).
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if covered.get_untracked() == crate::Openness::Closed
            && crate::keybinding_from_event(&ev).is_some_and(is_toggle)
        {
            ev.prevent_default();
            fold.update(|f| *f = f.toggled());
        }
    });
    on_cleanup(move || keys.remove());
    let shows = window_event_listener_untyped(SHOW_EVENT, move |_| {
        fold.set(Fold::Open);
        if let Some(key) = ASKED_SECTION.with(std::cell::Cell::get) {
            // A section the panel has not shown yet must not fold on its
            // first showing: the ask outranks its start state.
            seen.update_value(|s| {
                s.insert(key);
            });
            folded.update(|f| {
                f.remove(&key);
            });
            reveal(panel_ref, key);
        }
        if let Some(sheet) = sheet {
            // A request keeps the sheet a format button chose, and opens a
            // closed sheet on the document.
            sheet.update(|s| {
                if *s == PhoneSheet::Closed {
                    *s = PhoneSheet::Document;
                }
            });
        }
    });
    on_cleanup(move || shows.remove());

    // On a phone the open sheet takes the place of the keyboard
    // (`CHROME-212`). Every path that opens it passes here, so no opener
    // has to close the keyboard on its own.
    if let Some(sheet) = sheet {
        Effect::new(move |_| {
            if sheet.get() == PhoneSheet::Closed {
                return;
            }
            if let Some(panel) = panel_ref.get_untracked() {
                crate::phone::hide_keyboard_beside(&panel);
            }
        });
    }

    // A drag of the inner edge sets the width (`CHROME-197`).
    let dragging = StoredValue::new(None::<i32>);
    let on_edge_down = move |ev: web_sys::PointerEvent| {
        ev.prevent_default();
        if let Some(target) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        {
            let _ = target.set_pointer_capture(ev.pointer_id());
        }
        dragging.set_value(Some(ev.pointer_id()));
    };
    let on_edge_move = move |ev: web_sys::PointerEvent| {
        if dragging.get_value() != Some(ev.pointer_id()) {
            return;
        }
        let Some(panel) = panel_ref.get_untracked() else {
            return;
        };
        let rect = panel.get_bounding_client_rect();
        let x = f64::from(ev.client_x());
        let asked = match side.get_untracked() {
            DockSide::Right => rect.right() - x,
            DockSide::Left => x - rect.left(),
        };
        width.set(PanelWidth::clamped(Px::<Css>::new(asked as f32)));
    };
    let on_edge_up = move |_: web_sys::PointerEvent| dragging.set_value(None);
    let on_edge_key = move |ev: web_sys::KeyboardEvent| {
        // The arrow toward the canvas narrows the panel, whatever its side.
        let toward_canvas = match side.get_untracked() {
            DockSide::Right => "ArrowRight",
            DockSide::Left => "ArrowLeft",
        };
        let away = match side.get_untracked() {
            DockSide::Right => "ArrowLeft",
            DockSide::Left => "ArrowRight",
        };
        let step = match crate::typed_key(&ev).as_str() {
            k if k == away => KEY_STEP.get(),
            k if k == toward_canvas => -KEY_STEP.get(),
            _ => return,
        };
        ev.prevent_default();
        width.update(|w| *w = PanelWidth::clamped(Px::<Css>::new(w.get().get() + step)));
    };

    // The rail of the mockup: Formatting and Arrange after the button that
    // shows the panel. Each one opens the panel (`CHROME-191`, `CHROME-192`).
    let rail_button = move |icon: icondata::Icon, label: &'static str, hook: &'static str| {
        view! {
            <crate::IconButton
                look=crate::IconLook::Ghost
                icon=icon
                label=label
                on_press=Callback::new(move |()| fold.set(Fold::Open))
                {..}
                class:ambre-ctx-rail-icon=true
                data-rail=hook
            />
        }
    };

    // A held sheet rises over a scrim, which closes it (`CHROME-476`).
    let sheet_scrim = sheet.map(crate::phone::panel_scrim);
    view! {
        {sheet_scrim}
        <aside
            class="ambre-ctx-panel"
            node_ref=panel_ref
            aria-label=ambre_commands::tr!("Context panel")
            data-side=move || side.get().as_str()
            data-fold=move || fold.get().as_str()
            data-sheet=move || sheet.map(|s| s.get().as_str())
            data-covered=move || covered.get().aria()
            style:--ctx-panel-w=move || format!("{}px", width.get().get().get())
        >
            <div
                class="ambre-ctx-edge"
                role="separator"
                aria-orientation="vertical"
                aria-label=ambre_commands::tr!("Panel width")
                aria-valuemin=PanelWidth::MIN.get().get()
                aria-valuemax=PanelWidth::MAX.get().get()
                aria-valuenow=move || width.get().get().get()
                tabindex="0"
                on:pointerdown=on_edge_down
                on:pointermove=on_edge_move
                on:pointerup=on_edge_up
                on:pointercancel=on_edge_up
                on:keydown=on_edge_key
            ></div>
            <nav class="ambre-ctx-rail" aria-label=ambre_commands::tr!("Panel rail")>
                {move || {
                    view! {
                        <crate::IconButton
                            look=crate::IconLook::Ghost
                            icon=side_icon(side.get())
                            label=ambre_commands::tr!("Show the panel")
                            chord=Some(PANEL_CHORD)
                            on_press=Callback::new(move |()| fold.set(Fold::Open))
                            {..}
                            class:ambre-ctx-open=true
                        />
                    }
                }}
                {rail_button(
                    icondata::LuALargeSmall,
                    ambre_commands::tr!("Formatting"),
                    "formatting",
                )}
                {rail_button(
                    icondata::LuSlidersVertical,
                    ambre_commands::tr!(ctxt = "section", "Arrange"),
                    "arrange",
                )}
            </nav>
            <div class="ambre-ctx-body">
                {sheet.map(|_| crate::phone::panel_grab())}
                <header class="ambre-ctx-head">
                    <div class="ambre-ctx-heading">
                        <h2 class="ambre-ctx-title">{move || title.get()}</h2>
                        <Show when=move || subtitle.with(|s| !s.is_empty())>
                            <p class="ambre-ctx-subtitle">{move || subtitle.get()}</p>
                        </Show>
                    </div>
                    {aside.map(|aside| aside.run(()))}
                    {move || {
                        view! {
                            <crate::IconButton
                                look=crate::IconLook::Ghost
                                icon=side_icon(side.get())
                                label=ambre_commands::tr!("Collapse the panel")
                                chord=Some(PANEL_CHORD)
                                on_press=Callback::new(move |()| fold.set(Fold::Rail))
                                {..}
                                class:ambre-ctx-collapse=true
                            />
                        }
                    }}
                    // The close button of a held sheet, which the stylesheet
                    // shows on a phone alone. It keeps the fold, so a wider
                    // window shows the panel as the person left it
                    // (`CHROME-460`).
                    {sheet.map(|sheet| {
                        view! {
                            <crate::IconButton
                                look=crate::IconLook::Ghost
                                icon=icondata::LuX
                                label=ambre_commands::tr!("Close")
                                on_press=Callback::new(move |()| sheet.set(PhoneSheet::Closed))
                                {..}
                                class:ambre-ctx-sheet-close=true
                            />
                        }
                    })}
                </header>
                {move || lead.get().map(|line| view! { <p class="ambre-ctx-lead">{line}</p> })}
                <div class="ambre-ctx-sections" node_ref=scrolled>
                    <For
                        each=move || {
                            let writing = access.writing();
                            sections.get().into_iter().map(move |section| (writing, section))
                        }
                        key=|(writing, section)| (*writing, section.key)
                        children=move |(_, section)| {
                            let key = section.key;
                            let first = seen.try_update_value(|s| s.insert(key)).unwrap_or(false);
                            if first && section.opens == crate::Openness::Closed {
                                folded.update_untracked(|f| {
                                    f.insert(key);
                                });
                            }
                            let is_folded = move || folded.with(|f| f.contains(&key));
                            if section.head == SectionHead::Bare {
                                return view! {
                                    <div class="ambre-ctx-bare" data-section=key.as_str()>
                                        {section.body.run()}
                                    </div>
                                }
                                .into_any();
                            }
                            view! {
                                <section
                                    class="ambre-ctx-section"
                                    data-section=key.as_str()
                                    data-folded=move || if is_folded() { "true" } else { "false" }
                                >
                                    <button
                                        r#type="button"
                                        class="ambre-ctx-section-head"
                                        aria-expanded=move || crate::Openness::from_bool(!is_folded()).aria()
                                        on:mousedown=move |ev| ev.prevent_default()
                                        on:click=move |_| folded.update(|f| {
                                            if !f.remove(&key) {
                                                f.insert(key);
                                            }
                                        })
                                    >
                                        <span>
                                            {section.label}
                                            {section.tally.map(|tally| view! {
                                                <span class="ambre-ctx-section-tally">
                                                    {move || format!(" \u{b7} {}", tally.get())}
                                                </span>
                                            })}
                                        </span>
                                        // The fold chevron, turned while the
                                        // section is folded (`CHROME-260`).
                                        <leptos_icons::Icon icon=icondata::LuChevronDown />
                                    </button>
                                    <div class="ambre-ctx-section-body">{section.body.run()}</div>
                                </section>
                            }
                            .into_any()
                        }
                    />
                </div>
            </div>
        </aside>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "context_panel_tests.rs"]
mod tests;
