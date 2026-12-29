//! A board as its page mounts it, for the tests of what a user reaches.
//!
//! The page holds the real shell, the real board view and its input pipe, and
//! a Toile document behind them. A test presses a button, a menu entry or a
//! key, and reads what the board shows. As on the page of a sheet, the view
//! paints on a recording surface, and [`Page::settle`] hands each command to
//! the document in place.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::Embed;
use ambre_bus::conduit::{self, Receiver};
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, User};
use ambre_core::{DisplayName, Flags, Instant, PageLoad, Point, Px, Validated, View};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_toile::ToileState;
use ambre_toile::message::{
    DisplayElement, DisplayNode, DisplayViewport, ElementKind, InitContent, LockState, ShapeKind,
    ToileCommand, ToileEvent,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::page::{
    Listeners, Shown, clear_body, document, el, fill, labelled, mount, pipe, send_key, set_address,
    slots, toile_signals, wait,
};
use crate::host::{AppView, FrameHost};

/// The canvas of the page, and the size of each rectangle of [`Page::open`].
const CANVAS: (f64, f64) = (1200.0, 800.0);
const RECT: (f64, f64) = (100.0, 80.0);
/// Where [`Page::open`] puts its three rectangles, `a`, `b` and `c`. The middle
/// of the three is the origin of the board, which the page shows at its centre.
const AT: [(f64, f64); 3] = [(-275.0, -65.0), (-75.0, -15.0), (175.0, -45.0)];

/// What the converter thread reads in [`super::page::SQUARE`].
fn decoded_square() -> ambre_convert::images::Pixels {
    ambre_convert::images::Pixels {
        size: ambre_core::Size::new(Px::new(4), Px::new(4)),
        rgba: ambre_core::Payload::new(vec![0; 64]),
    }
}

/// The fonts the page lays text out with. Without a face an open text has no
/// line, so it draws no letter and no caret.
async fn fonts() -> ambre_draw::FontContext {
    let sans = ambre_core::StaticKey::new("/fonts/NotoSans-Regular.ttf");
    let bytes = ambre_canvas::host::fetch_bytes(sans).await.unwrap();
    let mut fonts = ambre_draw::FontContext::new();
    let face = ambre_draw::FontFace::new(ambre_core::Payload::new(bytes));
    ambre_draw::register_face(&mut fonts, &face);
    fonts
}

/// A board and everything around it.
pub(super) struct Page {
    pub(super) state: ToileState,
    host: Rc<RefCell<FrameHost>>,
    outbox: crate::outbox::ShellOutbox,
    to_logic: Receiver<LogicCommand>,
    to_view: conduit::Sender<UiEvent>,
    mirror: crate::chrome_mirror::ChromeMirror,
    fonts: ambre_draw::FontContext,
    cache: ambre_canvas::TextCache,
    id: Id<Document>,
    /// The address the test page had before.
    address: String,
    /// Dropped with the page.
    _listeners: Listeners,
    /// The last frame the document served.
    pub(super) shown: Option<DisplayViewport>,
    /// The commands the document took, in order.
    pub(super) sent: Vec<ToileCommand>,
    /// How many commands left the page for another reader than the document.
    pub(super) others: usize,
    /// How many commands asked the document to change and changed nothing.
    pub(super) idle: usize,
    /// The notices the view raises, which the launcher shows.
    notices: ambre_canvas::NoticePublisher,
    /// What the view told the user in a notice, in order.
    pub(super) told: Vec<String>,
    /// What the last frame drew on the canvas.
    drawn: String,
    commands: super::CommandPath,
    /// The documents the page opened and has not closed.
    pub(super) live: Vec<Id<Document>>,
    /// What follows the address, as the launcher polls it.
    route: crate::route_binding::RouteBinding,
    pub(super) toile: ambre_toile::ui::ToileSignals,
    /// The documents of the user.
    pub(super) docs: RwSignal<Vec<crate::landing::DocItem>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        clear_body();
        set_address(&self.address);
    }
}

impl Page {
    /// The page of a board that holds three rectangles, none selected, at
    /// 100 %.
    pub(super) async fn open() -> Self {
        // Before the page is up: a wait after it lets the bars settle, and
        // the first frame then sets the board beside them.
        let fonts = fonts().await;
        clear_body();
        let listeners = Listeners::record();
        let mut state = ToileState::new();
        state.set_user_id(Id::<User>::mint());
        state.set_display_name(Validated::<DisplayName>::parse("Ada").unwrap());
        for (x, y) in AT {
            let _ = state.handle_command(ToileCommand::CreateElement {
                kind: ElementKind::Shape(ShapeKind::Rect),
                at: ambre_draw::Point::new(x, y),
                size: ambre_draw::Size::new(RECT.0, RECT.1),
                content: InitContent::None,
                fill: None,
                correlate: None,
            });
        }
        let id = Id::<Document>::mint();
        let address = super::page::address();
        set_address(&format!("/toile/{id}"));

        let (ui_tx, to_logic) = conduit::local::<LogicCommand>(slots());
        let outbox = crate::outbox::ShellOutbox::new(ui_tx);
        let (to_view, view_rx) = conduit::local::<UiEvent>(slots());
        let (paste_tx, paste_rx) = conduit::local(slots());
        let theme = ambre_canvas::ThemeControl::default();
        let cover = RwSignal::new(Default::default());
        let toile = toile_signals(cover);
        let prose = crate::host::ProseSignals::new();
        let shell = mount(
            Shown {
                id,
                booted: ambre_bus::DocType::Toile,
                sheets: RwSignal::new(Vec::new()),
                trame: super::page::trame_signals(cover),
                prose,
                toile,
                figures: RwSignal::new(None),
                zoom: RwSignal::new(ambre_core::Scale::ONE),
            },
            &outbox,
            paste_tx,
            &theme,
        );
        let pipe = pipe();
        let notices = ambre_canvas::NoticePublisher::new();
        let view = ambre_toile::ui::ToileView::new(
            id,
            ambre_core::Size::new(Px::new(CANVAS.0), Px::new(CANVAS.1)),
            ambre_toile::ui::ToileWiring {
                to_logic: outbox.port(),
                from_logic: ambre_bus::Feed::embedded(view_rx),
                text_input: pipe.clone(),
                embedding: ambre_canvas::Embedding::Standalone,
                perf_pub: ambre_canvas::PerfPublisher::new(),
                busy_pub: ambre_canvas::BusyPublisher::new(),
                notices: notices.clone(),
                theme_ctl: theme,
                signals: toile,
            },
        );
        let raised = notices.clone();
        let host = Rc::new(RefCell::new(FrameHost::new(
            AppView::Toile(view),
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
        let commands = shell.commands();
        let mut keymap = Keymap::new();
        ambre_toile::chrome::bind_keys(&mut keymap);
        crate::platform::install_command_keys(keymap, commands.clone());
        // An open waits for the inviters this account kept: none.
        let kept = crate::kept::KeptInviters::default();
        let ada = Id::<User>::mint();
        kept.signed_in(ada);
        kept.read(ada, Vec::new());
        let switcher: crate::slot::Slot<_> = Rc::default();
        *switcher.borrow_mut() = Some(crate::host::doc_switcher(Rc::clone(&host), pipe));
        let route = crate::route_binding::RouteBinding::new(
            switcher,
            outbox.clone(),
            ambre_canvas::RafControl::default(),
            RwSignal::new(None),
            RwSignal::new(Default::default()),
            kept,
        );
        let mut page = Self {
            state,
            host,
            outbox,
            to_logic,
            to_view,
            mirror: shell.mirror(prose),
            fonts,
            cache: ambre_canvas::TextCache::new(),
            id,
            address,
            _listeners: listeners,
            shown: None,
            sent: Vec::new(),
            others: 0,
            idle: 0,
            notices: raised,
            told: Vec::new(),
            drawn: String::new(),
            commands,
            live: Vec::new(),
            route,
            toile,
            docs: shell.docs(),
        };
        let whole = page.state.whole_state();
        page.answer(whole);
        page.settle().await;
        toile
            .menu_cmd
            .set(Some(ambre_toile::ui::menu_bar::ZOOM_RESET));
        page.settle().await;
        page.sent.clear();
        page
    }

    /// Hand the events of the document to the chrome and to the view, as the
    /// relay of the launcher does.
    fn answer(&mut self, events: Vec<ToileEvent>) {
        for event in events {
            if let ToileEvent::ViewportData(shown) = &event {
                self.shown = Some(shown.clone());
            }
            let event = UiEvent::Viewport {
                document_id: self.id,
                event: AppEvent::embed(event),
            };
            self.mirror.mirror(&event);
            assert!(self.to_view.try_send(event).is_ok(), "the view hears it");
        }
    }

    /// Another member writes with `write`, on a copy of the board as it stands,
    /// and the page receives it.
    pub(super) fn member(&mut self, write: impl FnOnce(&mut ToileState)) {
        let mut peer = ToileState::with_peer(ambre_core::PeerId::new(77));
        peer.import_snapshot(&self.state.export_snapshot()).unwrap();
        write(&mut peer);
        let events = self.state.apply_remote_snapshot(&peer.export_snapshot());
        self.answer(events);
    }

    /// Hand the page what the document answers. Each picture it stores gets
    /// its address at once, as the relay gives it. Each picture it reads comes
    /// back at once too, as the converter thread gives it.
    fn serve(&mut self, outcome: ambre_toile::ToileOutcome) {
        self.answer(outcome.display);
        for request in outcome.requests {
            let id = match request {
                ambre_toile::ToileRequest::UploadMedia { id, .. } => id,
                ambre_toile::ToileRequest::DecodePicture { id, .. } => {
                    let outcome = self.state.handle_decoded(id, Ok(decoded_square()));
                    self.serve(outcome);
                    continue;
                }
                _ => continue,
            };
            let stored = ambre_bus::RestEvent::MediaUploaded {
                document_id: self.id,
                content_hash: Validated::parse("a".repeat(64)).unwrap(),
            };
            let outcome = self.state.handle_service_event(id, stored);
            self.serve(outcome);
        }
    }

    /// One frame of the page, then what the document answers to it.
    fn frame(&mut self) -> bool {
        {
            let mut host = self.host.borrow_mut();
            let AppView::Toile(view) = host.view_mut() else {
                panic!("the page of a board")
            };
            view.update();
            view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
            let mut surface = ambre_draw::testing::RecordingSurface::new();
            view.paint_content(&mut surface, &mut self.fonts, &mut self.cache, None);
            // The open editor takes its letters and closes in this pass.
            view.paint_overlay(
                &mut surface,
                &mut self.fonts,
                &mut self.cache,
                &ambre_canvas::FrameStats::default(),
            );
            self.drawn = format!("{:?}", surface.ops());
        }
        self.host.borrow_mut().publish_copy();
        self.take_commands()
    }

    /// Hand the document what the page sent, and the page what it answers.
    fn take_commands(&mut self) -> bool {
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
                LogicCommand::OpenDocument { document_id, .. } => {
                    self.live.push(document_id);
                    continue;
                }
                LogicCommand::CloseDocument { document_id } => {
                    self.live.retain(|id| *id != document_id);
                    continue;
                }
                _ => {
                    self.others += 1;
                    continue;
                }
            };
            let Ok(command) = Embed::<ToileCommand>::project(command) else {
                panic!("a command of a board");
            };
            took = true;
            self.sent.push(command.clone());
            let writes = command.is_mutating();
            let outcome = if ToileState::conversion_family(&command).is_some() {
                self.state.handle_conversion(command)
            } else {
                self.state.handle_command(command)
            };
            let changed = outcome.update.is_some() || !outcome.requests.is_empty();
            self.idle += usize::from(writes && !changed);
            self.serve(outcome);
        }
        took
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

    /// Tell the page that the role of its user is now `role`.
    pub(super) async fn give_role(&mut self, role: ambre_bus::Role) {
        let event = UiEvent::DocumentRole {
            document_id: self.id,
            role,
        };
        self.commands.hear_roles(&event, &mut Default::default());
        self.settle().await;
    }

    // -- What a user does ----------------------------------------------------

    /// Press and release `button` at `at`, a point of the board.
    pub(super) fn press_at(
        &self,
        at: (f64, f64),
        button: PointerButton,
        mods: Flags<ModifierKeys>,
    ) {
        let at = on_canvas(at);
        for event in [
            InputEvent::PointerDown { at, button, mods },
            InputEvent::PointerUp { at, button, mods },
        ] {
            let _ = self.host.borrow_mut().handle_input(&event);
        }
    }

    /// Select the rectangles `picked` names, each with a press.
    pub(super) async fn select_shapes(&mut self, picked: &[usize]) {
        self.press_at((0.0, 300.0), PointerButton::Primary, ModifierKeys::NONE);
        self.settle().await;
        for (nth, &index) in picked.iter().enumerate() {
            let mods = if nth == 0 {
                ModifierKeys::NONE
            } else {
                ModifierKeys::SHIFT
            };
            self.press_at(middle(index), PointerButton::Primary, mods);
            self.settle().await;
        }
    }

    /// The address of this board. A test that ran before can still move the
    /// address of the page, so none reads it back.
    pub(super) fn own_address(&self) -> String {
        format!("/toile/{}", self.id)
    }

    /// Go to the address `path`, as a link of the page does. The canvas of the
    /// home is frozen, so no frame of the board runs after it.
    pub(super) fn go_to(&mut self, path: &str) {
        set_address(path);
        self.route.poll();
        self.take_commands();
    }

    /// Give the board a canvas of `size`, laid out by the browser.
    pub(super) async fn resize_canvas(&mut self, size: (u32, u32)) {
        let canvas: web_sys::HtmlCanvasElement = document()
            .create_element("canvas")
            .unwrap()
            .unchecked_into();
        let style = format!("position:fixed;width:{}px;height:{}px", size.0, size.1);
        canvas.set_attribute("style", &style).unwrap();
        document().body().unwrap().append_child(&canvas).unwrap();
        crate::host::watch_size(&canvas, &self.host);
        self.settle_later().await;
        canvas.remove();
    }

    /// Load the letters the application ships. A key that reads a drawn text
    /// needs them: an editor with no letter to draw finds none beside its
    /// caret.
    pub(super) async fn load_letters(&mut self) {
        let path = ambre_core::StaticKey::new("/fonts/NotoSans-Regular.ttf");
        let bytes = ambre_canvas::host::fetch_bytes(path).await.unwrap();
        self.fonts =
            ambre_canvas::fonts::font_context_from_bytes(vec![ambre_core::Payload::new(bytes)]);
    }

    /// Press the board at `at`.
    pub(super) async fn press_board(&mut self, at: (f64, f64)) {
        self.press_at(at, PointerButton::Primary, ModifierKeys::NONE);
        self.settle().await;
    }

    /// Press the board twice at `at`, as the browser reports a double click.
    pub(super) async fn double_press(&mut self, at: (f64, f64)) {
        self.press_board(at).await;
        self.press_board(at).await;
        let at = on_canvas(at);
        let _ = self
            .host
            .borrow_mut()
            .handle_input(&InputEvent::DoubleClick { at });
        self.settle().await;
    }

    /// Drag the pointer over the board from `from` to `to`.
    pub(super) async fn drag_board(&mut self, from: (f64, f64), to: (f64, f64)) {
        let (at, end) = (on_canvas(from), on_canvas(to));
        let (button, mods) = (PointerButton::Primary, ModifierKeys::NONE);
        let half = on_canvas(((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
        for event in [
            InputEvent::PointerDown { at, button, mods },
            InputEvent::PointerMove { at: half },
            InputEvent::PointerMove { at: end },
            InputEvent::PointerUp {
                at: end,
                button,
                mods,
            },
        ] {
            let _ = self.host.borrow_mut().handle_input(&event);
            self.settle().await;
        }
    }

    /// Put a frame on the board, its corner at `at`, as an import does. The
    /// letters of [`Page::board`] do not name it.
    pub(super) async fn put_frame(&mut self, at: (f64, f64), size: (f64, f64)) {
        self.put(ElementKind::Frame, InitContent::None, at, size)
            .await;
    }

    /// Put an element of `kind` on the board, as another member would.
    pub(super) async fn put(
        &mut self,
        kind: ElementKind,
        content: InitContent,
        at: (f64, f64),
        size: (f64, f64),
    ) {
        let outcome = self.state.handle_command(ToileCommand::CreateElement {
            kind,
            at: ambre_draw::Point::new(at.0, at.1),
            size: ambre_draw::Size::new(size.0, size.1),
            content,
            fill: None,
            correlate: None,
        });
        self.answer(outcome.display);
        self.settle().await;
        self.sent.clear();
    }

    /// Open the menu of the board over the rectangle `index`, and press its
    /// entry `label`.
    pub(super) async fn choose_over(&mut self, index: usize, label: &str) {
        self.press_at(middle(index), PointerButton::Secondary, ModifierKeys::NONE);
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_client_x(200);
        init.set_client_y(200);
        let event =
            web_sys::MouseEvent::new_with_mouse_event_init_dict("contextmenu", &init).unwrap();
        el("canvas").dispatch_event(&event).unwrap();
        self.settle().await;
        self.press_labelled(".ambre-ctx-item", label).await;
    }

    /// Open the palette with its chord and press its row `label`.
    pub(super) async fn choose_in_palette(&mut self, label: &str) {
        self.press_key("k", ModifierKeys::PRIMARY).await;
        self.press_labelled(".ambre-palette-row", label).await;
    }

    /// Press the element `selector` names whose text starts with `label`.
    pub(super) async fn press_labelled(&mut self, selector: &str, label: &str) {
        labelled(selector, label).click();
        self.settle().await;
    }

    /// Press the element `selector` names.
    pub(super) async fn press_on(&mut self, selector: &str) {
        el(selector).click();
        self.settle().await;
    }

    /// Press `key` on the board, as the browser sends it to the page.
    pub(super) async fn press_key(&mut self, key: &str, mods: Flags<ModifierKeys>) {
        let _ = send_key(&el(".ambre-input"), key, mods);
        self.settle().await;
    }

    /// Type `text` in the field `selector` names, as the browser reports it.
    pub(super) async fn type_in(&mut self, selector: &str, text: &str) {
        fill(selector, text);
        self.settle().await;
    }

    // -- What a user sees ----------------------------------------------------

    /// The elements the board shows, from the back to the front.
    pub(super) fn elements(&self) -> Vec<DisplayElement> {
        let nodes = self.shown.iter().flat_map(|shown| &shown.nodes);
        nodes
            .filter_map(|node| match node {
                DisplayNode::Element(element) => Some(element.clone()),
                DisplayNode::Connector(_) => None,
            })
            .collect()
    }

    /// The rectangles from the back to the front, one letter each. A copy is a
    /// capital, `*` marks a locked one and `+` a member of a group.
    pub(super) fn board(&self) -> String {
        let mut out = String::new();
        for element in self.elements() {
            if element.kind == ElementKind::Group {
                continue;
            }
            let own = AT.iter().position(|at| at.0 == element.bounds.x0);
            let from = AT.iter().rposition(|at| at.0 <= element.bounds.x0);
            out.push(match (own, from) {
                (Some(index), _) => ['a', 'b', 'c'][index],
                (None, Some(index)) => ['A', 'B', 'C'][index],
                (None, None) => '?',
            });
            if element.locked == LockState::Locked {
                out.push('*');
            }
            if element.group.is_some() {
                out.push('+');
            }
        }
        out
    }

    /// What the canvas shows, as the last frame drew it.
    pub(super) fn drawn(&self) -> &str {
        &self.drawn
    }

    /// Join the first two rectangles by a straight arrow.
    pub(super) async fn put_arrow(&mut self) {
        let ids: Vec<_> = self.elements().into_iter().map(|e| e.id).collect();
        let outcome = self.state.handle_command(ToileCommand::CreateConnector {
            from: ids[0].clone(),
            from_anch: ambre_toile::message::Anchor::Right,
            to: ids[1].clone(),
            to_anch: ambre_toile::message::Anchor::Left,
            path_type: ambre_toile::message::PathType::Straight,
            arrows: ambre_toile::message::EndCaps {
                start: ambre_toile::message::Cap::Plain,
                end: ambre_toile::message::Cap::Arrow,
            },
        });
        self.answer(outcome.display);
        self.settle().await;
        self.sent.clear();
    }

    /// The commands sent since the last call that write, export or import.
    pub(super) fn acts(&mut self) -> Vec<ToileCommand> {
        let sent = std::mem::take(&mut self.sent);
        sent.into_iter()
            .filter(|c| c.is_mutating() || matches!(c, ToileCommand::Interop(_)))
            .collect()
    }
}

/// The middle of the rectangle `index` of [`Page::open`].
pub(super) fn middle(index: usize) -> (f64, f64) {
    (AT[index].0 + RECT.0 / 2.0, AT[index].1 + RECT.1 / 2.0)
}

/// The point of the canvas that shows `at`, a point of the board, at 100 %.
fn on_canvas((x, y): (f64, f64)) -> Point<Px<View>> {
    Point::new(
        Px::new((CANVAS.0 / 2.0 + x) as f32),
        Px::new((CANVAS.1 / 2.0 + y) as f32),
    )
}
