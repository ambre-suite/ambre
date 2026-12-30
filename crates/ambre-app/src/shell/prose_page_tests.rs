//! A text document as its page mounts it, for the tests of what a user
//! reaches.
//!
//! The page holds the real shell, the real page view and its input pipe, and
//! a Prose document behind them. A test presses a button, a menu entry or a
//! key, and reads what the document holds. Two parts of the product stay out.
//! Nothing is painted, for the page paints on the GPU alone. [`Page::settle`]
//! hands each command to the document in place, with no thread.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::Embed;
use ambre_bus::conduit::{self, Receiver};
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, User};
use ambre_core::index::Pos;
use ambre_core::{
    DisplayName, Flags, FracMs, Instant, PageLoad, PeerId, Point, Px, Scale, TimeSpan, Validated,
    View,
};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_prose::ProseState;
use ambre_prose::chrome::ProseSignals;
use ambre_prose::message::{BlockId, BlockInit, DocChar, ProseCommand, ProseEvent};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use super::page::{
    Listeners, Shown, all, clear_body, document, el, fill, labelled, mount, pipe, send_key,
    set_address, slots, texts, trame_signals, wait,
};
use crate::host::{AppView, FrameHost};

/// The faces the tests of the page lay text out with. The runner serves the
/// root of this crate, so each is fetched as the application fetches it.
const FACES: [&str; 4] = [
    "/fonts/DejaVuSansMono.ttf",
    "/fonts/NotoSans-Regular.ttf",
    "/fonts/NotoSerif-Regular.ttf",
    "/fonts/NotoSerif-Bold.ttf",
];

/// A document and everything around it.
pub(super) struct Page {
    pub(super) state: ProseState,
    host: Rc<RefCell<FrameHost>>,
    outbox: crate::outbox::ShellOutbox,
    to_logic: Receiver<LogicCommand>,
    to_view: conduit::Sender<UiEvent>,
    mirror: crate::chrome_mirror::ChromeMirror,
    commands: super::CommandPath,
    pub(super) id: Id<Document>,
    /// The address the test page had before.
    address: String,
    /// Dropped with the page.
    _listeners: Listeners,
    /// The commands the document took, in order, the syncs left out.
    pub(super) sent: Vec<ProseCommand>,
    /// The time each frame reads once a test holds the clock.
    held: Option<Instant<PageLoad>>,
    notices: ambre_canvas::NoticePublisher,
    /// What the view told the user in a notice, in order.
    pub(super) told: Vec<String>,
    /// How many commands left the page for another reader than the document.
    pub(super) others: usize,
    /// How many commands asked the document to change and changed nothing.
    pub(super) idle: usize,
    /// The size of the canvas a page that fits it holds.
    fitted: Option<(u32, u32)>,
    /// The names the page asked for its document, in order.
    pub(super) names: Vec<Validated<ambre_core::Name>>,
    pub(super) prose: ProseSignals,
    pub(super) zoom: RwSignal<Scale<ambre_core::Doc, View>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        clear_body();
        set_address(&self.address);
    }
}

/// The time of the page, as the browser tells it.
fn now() -> Instant<PageLoad> {
    Instant::new(web_sys::window().unwrap().performance().unwrap().now())
}

/// Send `target` the pointer of a press.
pub(super) fn pointer_down(target: &web_sys::HtmlElement) {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    let press = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init).unwrap();
    let _ = target.dispatch_event(&press).unwrap();
}

/// A bubbling event the page may cancel, as the browser raises one.
pub(super) fn mouse(kind: &str) -> web_sys::MouseEvent {
    let init = web_sys::MouseEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(200);
    init.set_client_y(200);
    web_sys::MouseEvent::new_with_mouse_event_init_dict(kind, &init).unwrap()
}

impl Page {
    /// The page of a document that holds one paragraph per entry, the caret at
    /// the start of the first one.
    pub(super) async fn with(paragraphs: &[&str]) -> Self {
        Self::of(|state| {
            for text in paragraphs {
                let _ = append(state, BlockInit::Paragraph, text);
            }
        })
        .await
    }

    /// The page of the document `fill` writes on another peer, opened from its
    /// snapshot as the Logic thread opens a stored one.
    pub(super) async fn of(fill: impl FnOnce(&mut ProseState)) -> Self {
        clear_body();
        let listeners = Listeners::record();
        let mut state = ProseState::with_peer(PeerId::new(1)).unwrap();
        state.set_user_id(Id::<User>::mint());
        state.set_display_name(Validated::<DisplayName>::parse("Ada").unwrap());
        for path in FACES {
            let bytes = ambre_canvas::host::fetch_bytes(ambre_core::StaticKey::new(path)).await;
            let face = ambre_core::Payload::new(bytes.unwrap());
            state.load_faces(&[ambre_draw::FontFace::new(face)]);
        }
        let mut author = ProseState::with_peer(PeerId::new(2)).unwrap();
        fill(&mut author);
        let opened = state.import_snapshot(&author.export_snapshot()).unwrap();
        let id = Id::<Document>::mint();
        let address = super::page::address();
        set_address(&format!("/prose/{id}"));

        let (ui_tx, to_logic) = conduit::local::<LogicCommand>(slots());
        let outbox = crate::outbox::ShellOutbox::new(ui_tx);
        let (to_view, view_rx) = conduit::local::<UiEvent>(slots());
        let (paste_tx, paste_rx) = conduit::local(slots());
        let theme = ambre_canvas::ThemeControl::default();
        let cover = RwSignal::new(Default::default());
        let prose = ProseSignals::new();
        let figures = RwSignal::new(None);
        let zoom = RwSignal::new(Scale::ONE);
        let shell = mount(
            Shown {
                id,
                booted: ambre_bus::DocType::Prose,
                sheets: RwSignal::new(Vec::new()),
                trame: trame_signals(cover),
                prose,
                toile: super::page::toile_signals(cover),
                figures,
                zoom,
            },
            &outbox,
            paste_tx,
            &theme,
        );
        let pipe = pipe();
        let notices = ambre_canvas::NoticePublisher::new();
        let view = crate::host::ProseView::new(
            id,
            ambre_core::Size::new(Px::new(1200), Px::new(800)),
            crate::host::ProseWiring {
                to_logic: outbox.port(),
                from_logic: ambre_bus::Feed::embedded(view_rx),
                text_input: pipe.clone(),
                theme_ctl: theme,
                figures,
                zoom,
                annotations: prose,
                busy_pub: ambre_canvas::BusyPublisher::new(),
                notices: notices.clone(),
            },
        );
        let raised = notices.clone();
        let host = Rc::new(RefCell::new(FrameHost::new(
            AppView::Prose(view),
            web_sys::window().unwrap().performance().unwrap(),
            None,
            ambre_bus::ClipToken::draw([7; 16]),
            crate::host::PasteWiring {
                from_button: paste_rx,
                notices,
                files: Rc::new(|_, _| ()),
            },
            outbox.clone(),
        )));
        crate::host::wire_pipe(&document(), &pipe, &host);
        let mut keymap = Keymap::new();
        ambre_prose::ui::commands::bind_keys(&mut keymap);
        let commands = shell.commands();
        crate::platform::install_command_keys(keymap, commands.clone());
        let mut page = Self {
            state,
            host,
            outbox,
            to_logic,
            to_view,
            mirror: shell.mirror(prose),
            commands,
            id,
            address,
            _listeners: listeners,
            sent: Vec::new(),
            held: None,
            notices: raised,
            told: Vec::new(),
            others: 0,
            idle: 0,
            names: Vec::new(),
            fitted: None,
            prose,
            zoom,
        };
        page.answer(opened);
        page.lay();
        page.settle().await;
        page.view(crate::host::ProseView::start_caret);
        page.settle().await;
        page.sent.clear();
        page
    }

    /// Give the view the size of the canvas on the page from now on, as the
    /// observer of the launcher does.
    pub(super) async fn fit(&mut self) {
        self.fitted = Some((0, 0));
        self.follow_size().await;
    }

    /// Follow a canvas a bar made larger or smaller, on a page that [fits](Self::fit).
    pub(super) async fn follow_size(&mut self) {
        let shown = super::page::el(".ambre-canvas").get_bounding_client_rect();
        let now = (shown.width() as u32, shown.height() as u32);
        if self.fitted.is_some_and(|held| held != now) {
            self.fitted = Some(now);
            let size = ambre_core::Size::new(Px::new(now.0), Px::new(now.1));
            self.view(|view| view.resize(size));
            self.settle().await;
        }
    }

    /// Hand the events of the document to the chrome and to the view, as the
    /// relay of the launcher does.
    pub(super) fn answer(&mut self, events: Vec<ProseEvent>) {
        for event in events {
            let event = UiEvent::Viewport {
                document_id: self.id,
                event: AppEvent::embed(event),
            };
            self.mirror.mirror(&event);
            assert!(self.to_view.try_send(event).is_ok(), "the view hears it");
        }
    }

    /// Another member writes with `write`, on a copy of the document as it
    /// stands, and the page receives it.
    pub(super) fn member(&mut self, write: impl FnOnce(&mut ProseState)) {
        let mut peer = ProseState::with_peer(PeerId::new(77)).unwrap();
        peer.import_snapshot(&self.state.export_snapshot()).unwrap();
        write(&mut peer);
        let events = self.state.apply_remote_snapshot(&peer.export_snapshot());
        self.answer(events);
        self.lay();
    }

    /// The layout the Logic thread answers after its commands.
    fn lay(&mut self) {
        let event = self.state.layout_event();
        self.answer(event.into_iter().collect());
    }

    /// One frame of the page, then what the document answers to it.
    fn frame(&mut self) -> bool {
        let now = self.held.unwrap_or_else(now);
        self.view(|view| {
            view.update();
            view.plan_repaint(now, ambre_canvas::HudTick::Idle);
        });
        self.host.borrow_mut().publish_copy();
        self.outbox.flush();
        // The relay raises the notice of a reader who writes (`CHROME-700`).
        if self.outbox.take_read_only_attempt() {
            self.others += 1;
        }
        // So it does for what the view could not do.
        let told = self.notices.take();
        self.others += told.len();
        self.told.extend(told);
        let mut took = false;
        while let Ok(command) = self.to_logic.try_recv() {
            let command = match command {
                LogicCommand::App { command, .. } => command,
                LogicCommand::Rest {
                    cmd: ambre_bus::RestCommand::RenameDocument { name, .. },
                    ..
                } => {
                    self.names.push(name);
                    self.others += 1;
                    continue;
                }
                _ => {
                    self.others += 1;
                    continue;
                }
            };
            let Ok(command) = Embed::<ProseCommand>::project(command) else {
                panic!("a command of a text document");
            };
            took = true;
            if !matches!(command, ProseCommand::Sync { .. }) {
                self.sent.push(command.clone());
            }
            let writes = command.is_mutating() && !matches!(command, ProseCommand::Sync { .. });
            let outcome = self.state.handle_view_command(command);
            self.idle += usize::from(writes && outcome.update.is_none());
            self.answer(outcome.display);
        }
        if took {
            self.lay();
        }
        took
    }

    /// Stop the clock of the frames. A slow machine then moves no wait of the
    /// view on by itself: [`Self::pass`] alone does.
    pub(super) fn hold_clock(&mut self) {
        self.held = Some(now());
    }

    /// Let `span` pass on a held clock, then run the frames it wakes.
    pub(super) async fn pass(&mut self, span: TimeSpan<FracMs>) {
        let held = self.held.expect("the clock is held");
        self.held = Some(held.after(span));
        self.settle().await;
    }

    /// Run frames until the page is quiet. An effect of the shell sends its
    /// command at the end of a tick, so two frames in a row must take nothing.
    pub(super) async fn settle(&mut self) {
        let mut quiet = 0;
        for _ in 0..12 {
            quiet = if self.frame() { 0 } else { quiet + 1 };
            leptos::task::tick().await;
            if quiet == 2 {
                break;
            }
        }
    }

    /// Let what waits for a frame or a file of the browser happen.
    pub(super) async fn settle_later(&mut self) {
        for _ in 0..10 {
            wait(5).await;
            self.settle().await;
        }
    }

    /// Read or drive the page view.
    pub(super) fn view<T>(&self, act: impl FnOnce(&mut crate::host::ProseView) -> T) -> T {
        let mut host = self.host.borrow_mut();
        let AppView::Prose(view) = host.view_mut() else {
            panic!("the page of a text document")
        };
        act(view)
    }

    // -- What a user does ----------------------------------------------------

    /// Hand `event` to the page, as the canvas does.
    pub(super) async fn raise(&mut self, event: InputEvent) {
        let _ = self.host.borrow_mut().handle_input(&event);
        self.settle().await;
    }

    /// Press and release `button` at `at`, a point of the canvas.
    pub(super) async fn press_at(&mut self, at: Point<Px<View>>, button: PointerButton) {
        let mods = ModifierKeys::NONE;
        self.raise(InputEvent::PointerDown { at, button, mods })
            .await;
        self.raise(InputEvent::PointerUp { at, button, mods }).await;
    }

    /// Open the menu of the page at `at`, with the right button.
    pub(super) async fn right_press(&mut self, at: Point<Px<View>>) {
        self.press_at(at, PointerButton::Secondary).await;
        self.el("canvas")
            .dispatch_event(&mouse("contextmenu"))
            .unwrap();
        self.settle().await;
    }

    /// Press `key` on the page, as the browser sends it.
    pub(super) async fn press_key(&mut self, key: &str, mods: Flags<ModifierKeys>) {
        let target = self.el(".ambre-input");
        let _ = self.press_key_on(&target, key, mods).await;
    }

    /// Press `keys` one after the other, faster than the document answers.
    pub(super) async fn press_at_once(&mut self, keys: &[(&str, Flags<ModifierKeys>)]) {
        self.press_unanswered(keys);
        self.settle().await;
    }

    /// Press `keys` and take no answer of the document yet.
    pub(super) fn press_unanswered(&mut self, keys: &[(&str, Flags<ModifierKeys>)]) {
        let target = self.el(".ambre-input");
        for (key, mods) in keys {
            let _ = send_key(&target, key, *mods);
        }
    }

    /// Press `key` on `target`. Answers whether the page took the key.
    pub(super) async fn press_key_on(
        &mut self,
        target: &web_sys::HtmlElement,
        key: &str,
        mods: Flags<ModifierKeys>,
    ) -> bool {
        let took = send_key(target, key, mods);
        self.settle().await;
        took
    }

    /// Press `key` in the field `selector` names.
    pub(super) async fn press_key_in(
        &mut self,
        selector: &str,
        key: &str,
        mods: Flags<ModifierKeys>,
    ) {
        let _ = send_key(&el(selector), key, mods);
        self.settle().await;
    }

    /// Type `text` in the field `selector` names.
    pub(super) async fn type_in(&mut self, selector: &str, text: &str) {
        fill(selector, text);
        self.settle().await;
    }

    /// Write `text` at the caret.
    pub(super) async fn write(&mut self, text: &str) {
        let _ = self.host.borrow_mut().handle_input(&InputEvent::Text {
            text: text.to_owned(),
        });
        self.settle().await;
    }

    /// Press the element `selector` names whose text starts with `label`.
    pub(super) async fn press_labelled(&mut self, selector: &str, label: &str) {
        labelled(selector, label).click();
        self.settle().await;
    }

    /// Press the element `selector` names. The browser sends the pointer
    /// first, then the click, with no frame between them on a slow page.
    pub(super) async fn press_on(&mut self, selector: &str) {
        pointer_down(&self.el(selector));
        self.el(selector).click();
        self.settle().await;
    }

    /// Open the palette with its chord and press its row `label`.
    pub(super) async fn choose_in_palette(&mut self, label: &str) {
        self.press_key("k", ModifierKeys::PRIMARY).await;
        self.press_labelled(".ambre-palette-row", label).await;
    }

    /// Choose `option` in the list control `label` names.
    pub(super) async fn choose(&mut self, label: &str, option: &str) {
        let list = self.el(&format!(".ambre-select-trigger[aria-label='{label}']"));
        list.click();
        self.settle().await;
        let options = list.parent_element().unwrap();
        let options = options.query_selector_all(".ambre-select-option").unwrap();
        let found = (0..options.length())
            .filter_map(|i| options.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|el| text_of(el).starts_with(option));
        found
            .unwrap_or_else(|| panic!("no {option:?} in {label:?}"))
            .click();
        self.settle().await;
    }

    /// Press the control `label` names in the context panel.
    pub(super) async fn press_control(&mut self, label: &str) {
        self.press_on(&format!(".ambre-ctx-panel [aria-label='{label}']"))
            .await;
    }

    /// Open the menu of the page at the caret with its key, and press its
    /// entry `label`.
    pub(super) async fn choose_in_menu(&mut self, label: &str) {
        self.press_key("ContextMenu", ModifierKeys::NONE).await;
        self.press_labelled(".ambre-ctx-item", label).await;
    }

    /// Tell the page that the role of its user is now `role`.
    pub(super) async fn give_role(&mut self, role: ambre_bus::Role) {
        let event = UiEvent::DocumentRole {
            document_id: self.id,
            role,
        };
        self.commands.hear_roles(&event, &mut Default::default());
        self.settle().await;
    }

    // -- What a user sees ----------------------------------------------------

    /// Every element of the page `selector` names.
    pub(super) fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        all(selector)
    }

    /// The one element `selector` names, or a panic naming it.
    pub(super) fn el(&self, selector: &str) -> web_sys::HtmlElement {
        el(selector)
    }

    /// How many elements `selector` names.
    pub(super) fn count(&self, selector: &str) -> usize {
        all(selector).len()
    }

    /// The trimmed text of each element `selector` names, in order.
    pub(super) fn texts(&self, selector: &str) -> Vec<String> {
        texts(selector)
    }

    /// What the field `selector` names holds.
    pub(super) fn value(&self, selector: &str) -> String {
        use leptos::wasm_bindgen::JsCast as _;
        let field: web_sys::HtmlInputElement = el(selector).unchecked_into();
        field.value()
    }

    /// The text of the document, one line for each paragraph. The empty
    /// paragraph a new document opens on is left out.
    pub(super) fn text(&self) -> String {
        let blocks = self.state.root_blocks();
        let lines = blocks
            .iter()
            .skip(1)
            .filter_map(|block| self.state.text_of(block));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The selected text of one paragraph.
    pub(super) fn selected(&self) -> Option<String> {
        self.prose.selected_text.get_untracked()
    }

    /// Where the offset `at` of `block` is drawn on the canvas, half way down
    /// its line and inside the glyph after it.
    pub(super) fn point_of(&self, block: BlockId, at: u32) -> Point<Px<View>> {
        use ambre_draw::HitTest;
        let target = (block, Pos::<DocChar>::new(at));
        self.view(|view| {
            let state = view.state();
            let (width, height) = (state.viewport.width.get(), state.viewport.height.get());
            let hits = |x: f32, y: f32| {
                let point = Point::new(Px::new(x), Px::new(y));
                (state.hit_test(point) == Some(target)).then_some(point)
            };
            // The first line that answers starts at the top of its text.
            (0..height as u32)
                .rev()
                .step_by(4)
                .find_map(|y| (0..width as u32).find_map(|x| hits(x as f32, y as f32)))
                .unwrap_or_else(|| panic!("{block:?} is not on the canvas"))
        })
    }

    /// The labels of the open menu, in order.
    pub(super) fn menu(&self) -> Vec<String> {
        self.texts(".ambre-ctx-item .ambre-ctx-label")
    }
}

fn text_of(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default().trim().to_owned()
}

/// Append a block that holds `text` to the root.
pub(super) fn append(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    let after = state.root_blocks().last().copied();
    let _ = state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: after,
        init,
        style_id: None,
    });
    let block = *state.root_blocks().last().unwrap();
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
    block
}
