//! A sheet as its page mounts it, for the tests of what a user reaches.
//!
//! The page holds the real shell, the real grid view and its input pipe, and
//! a Trame document behind them. A test presses a button, a menu entry or a
//! key, and reads what the document holds. Two parts of the product stay out.
//! The view paints on a recording surface, with no GPU. [`Page::settle`] hands
//! each command to the document in place, with no thread.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::conduit::{self, ChannelSlots, Receiver};
use ambre_bus::{Col, Embed, Row};
use ambre_canvas::{InputEvent, PointerButton, TextInput};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, Sheet, User};
use ambre_core::index::Pos;
use ambre_core::{
    Bounded, DisplayName, Flags, Instant, PageLoad, Point, Px, Scale, Seq, Validated, View,
};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_trame::chrome as trame_chrome;
use ambre_trame::message::{DisplayCell, SheetTab, TrameCommand, TrameEvent};
use ambre_trame::{CellPos, TrameState};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::host::{AppView, FrameHost};
use crate::slot::Slot;

/// The sizes the grid takes at zoom 1 (`TRAME-UI-196` to `TRAME-UI-199`).
const COL_WIDTH: f32 = 92.0;
const ROW_HEIGHT: f32 = 26.0;
const HEADER_WIDTH: f32 = 40.0;
const HEADER_HEIGHT: f32 = 26.0;

/// A sheet and everything around it.
pub(super) struct Page {
    pub(super) state: TrameState,
    host: Rc<RefCell<FrameHost>>,
    outbox: crate::outbox::ShellOutbox,
    to_logic: Receiver<LogicCommand>,
    to_view: conduit::Sender<UiEvent>,
    mirror: crate::chrome_mirror::ChromeMirror,
    anchor: crate::anchor::AnchorMirror,
    commands: super::CommandPath,
    /// The chords of the page, off the document when the page drops.
    _chords: Option<crate::platform::ChordListeners>,
    /// The owner of the shell. Its cleanup takes the listeners of the shell
    /// off the window, or each later test would hear them.
    owner: Owner,
    shell: Option<Box<dyn std::any::Any>>,
    filter_open: ambre_canvas::FilterOpenPublisher,
    list_open: ambre_canvas::ListOpenPublisher,
    fonts: ambre_draw::FontContext,
    cache: ambre_canvas::TextCache,
    id: Id<Document>,
    /// The address the test page had before.
    address: String,
    /// Dropped with the page.
    _listeners: Listeners,
    /// The commands the document took, in order.
    pub(super) sent: Vec<TrameCommand>,
    /// What the page asked of the relay, in order. Nothing answers.
    pub(super) asked: Vec<ambre_bus::RestCommand>,
    pub(super) trame: ambre_trame::ui::TrameSignals,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.shell.take();
        self.owner.cleanup();
        clear_body();
        set_address(&self.address);
    }
}

/// The listeners a page puts on the document, the window and the body. The
/// shell keeps them for the life of the browser page. A test that mounts a
/// shell takes them back, or the next test hears its keys.
pub(super) struct Listeners;

impl Listeners {
    /// Record each listener added from now on. A panicked test drops nothing,
    /// so what it recorded is taken back first.
    pub(super) fn record() -> Self {
        Self::take_back();
        let record = js_sys::Function::new_no_args(
            "const real = EventTarget.prototype.addEventListener;
             const kept = [];
             window.ambreListeners = { real, kept };
             EventTarget.prototype.addEventListener = function (...given) {
               const shared = [document, window, document.body].includes(this);
               if (shared) kept.push([this, given]);
               return real.apply(this, given);
             };",
        );
        record.call0(&wasm_bindgen::JsValue::NULL).unwrap();
        Self
    }

    fn take_back() {
        let take_back = js_sys::Function::new_no_args(
            "const held = window.ambreListeners;
             if (!held) return;
             EventTarget.prototype.addEventListener = held.real;
             for (const [on, given] of held.kept) on.removeEventListener(...given);
             delete window.ambreListeners;",
        );
        let _ = take_back.call0(&wasm_bindgen::JsValue::NULL);
    }
}

impl Drop for Listeners {
    fn drop(&mut self) {
        Self::take_back();
    }
}

pub(super) fn document() -> web_sys::Document {
    web_sys::window().and_then(|w| w.document()).unwrap()
}

/// Take what an earlier page left in the body, a panicked test's included. The
/// page mounts after its mark. The comments that hold its place go with it, or
/// it would go on mounting its menus there.
fn clear_body() {
    while let Some(mark) = document().query_selector("[data-trame-page]").unwrap() {
        while let Some(after) = mark.next_sibling() {
            after.parent_node().unwrap().remove_child(&after).unwrap();
        }
        mark.remove();
    }
}

pub(super) fn set_address(path: &str) {
    let history = web_sys::window().unwrap().history().unwrap();
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path))
        .unwrap();
}

pub(super) fn slots() -> Bounded<ChannelSlots> {
    Bounded::<ChannelSlots>::of::<256>()
}

pub(super) fn toile_signals(
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> ambre_toile::ui::ToileSignals {
    use ambre_toile::chrome as toile;
    ambre_toile::ui::ToileSignals {
        ctx_scope: RwSignal::new(Default::default()),
        menu_cmd: RwSignal::new(None),
        active_tool: RwSignal::new(ambre_toile::ui::Tool::default()),
        cursor: RwSignal::new(None),
        zoom: RwSignal::new(Scale::ONE),
        board: RwSignal::new(Default::default()),
        sel_stats: RwSignal::new(None),
        style_model: RwSignal::new(None),
        restyle: RwSignal::new(None),
        place: RwSignal::new(None),
        float_bar: RwSignal::new(None),
        quick_style: RwSignal::new(None),
        comments: toile::CommentSignals {
            panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
            list: RwSignal::new(Vec::new()),
            open: RwSignal::new(None),
            draft: RwSignal::new(None),
            intent: RwSignal::new(None),
        },
        deck: toile::DeckSignals {
            panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
            view: RwSignal::new(Default::default()),
            intent: RwSignal::new(None),
            show_bar: RwSignal::new(Default::default()),
            show_intent: RwSignal::new(None),
            motion: RwSignal::new(Default::default()),
            presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
            notes: RwSignal::new(None),
            pictures: RwSignal::new(Default::default()),
        },
        dropped_file: RwSignal::new(None),
        placed_embed: RwSignal::new(None),
        set_link: RwSignal::new(None),
        followed_link: RwSignal::new(None),
        present_mode: RwSignal::new(ambre_toile::message::PresentMode::Editing),
        find_result: RwSignal::new(None),
        cover,
    }
}

pub(super) fn trame_signals(
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> ambre_trame::ui::TrameSignals {
    ambre_trame::ui::TrameSignals {
        formula_ref: RwSignal::new(String::new()),
        selection_ref: RwSignal::new(Default::default()),
        range_bar: RwSignal::new(None),
        sheet_setup: RwSignal::new(None),
        formula_text: RwSignal::new(String::new()),
        formula_action: RwSignal::new(None),
        sel_stats: RwSignal::new(None),
        ctx_scope: RwSignal::new(Default::default()),
        zoom: RwSignal::new(Scale::ONE),
        look: RwSignal::new(Default::default()),
        active_sheet: RwSignal::new(Id::<Sheet>::from_text(String::new())),
        filter_active: RwSignal::new(Default::default()),
        find_result: RwSignal::new(None),
        view_cmd: RwSignal::new(None),
        cover,
        followed: RwSignal::new(None),
    }
}

pub(super) fn read<T: Clone>(slot: &Slot<T>) -> T {
    slot.borrow().clone().expect("the mount filled the slot")
}

impl Page {
    /// The page of an empty sheet, signed in and open.
    pub(super) async fn open() -> Self {
        Self::with(&[]).await
    }

    /// The page of a sheet that holds `cells`, each a row, a column and a text.
    pub(super) async fn with(cells: &[(u32, u32, &str)]) -> Self {
        clear_body();
        let listeners = Listeners::record();
        let mut state = TrameState::new();
        state.set_user_id(Id::<User>::mint());
        state.set_display_name(Validated::<DisplayName>::parse("Ada").unwrap());
        for (row, col, text) in cells {
            let _ = state.handle_command(TrameCommand::SetCellText {
                row: Pos::<Row>::new(*row),
                col: Pos::<Col>::new(*col),
                text: (*text).to_owned(),
            });
        }
        let id = Id::<Document>::mint();
        let location = web_sys::window().unwrap().location();
        let address = location.pathname().unwrap() + &location.search().unwrap();
        set_address(&format!("/trame/{id}"));

        let (ui_tx, to_logic) = conduit::local::<LogicCommand>(slots());
        let outbox = crate::outbox::ShellOutbox::new(ui_tx);
        let (to_view, view_rx) = conduit::local::<UiEvent>(slots());
        let (paste_tx, paste_rx) = conduit::local(slots());
        let theme = ambre_canvas::ThemeControl::default();
        let anchor_pub = ambre_canvas::AnchorPublisher::new();
        let filter_open = ambre_canvas::FilterOpenPublisher::new();
        let list_open = ambre_canvas::ListOpenPublisher::new();
        let cover = RwSignal::new(Default::default());
        let trame = trame_signals(cover);
        let prose = crate::host::ProseSignals::new();
        let sheets = RwSignal::new(Vec::<SheetTab>::new());
        let shell = super::ShellSlots {
            store: Rc::default(),
            toile_store: Rc::default(),
            anchor: Rc::default(),
            toasts: Rc::default(),
            user: Rc::default(),
            docs: Rc::default(),
            members: Rc::default(),
            devmode: Rc::default(),
            current_doc: Rc::default(),
            relays: Rc::default(),
            style: Rc::default(),
            chrome_status: Rc::default(),
            commands: Rc::default(),
        };
        let [store, toile_store] = [&shell.store, &shell.toile_store].map(Rc::clone);
        let (toasts, anchor) = (Rc::clone(&shell.toasts), Rc::clone(&shell.anchor));
        let (relays, style) = (Rc::clone(&shell.relays), Rc::clone(&shell.style));
        let (status, commands) = (Rc::clone(&shell.chrome_status), Rc::clone(&shell.commands));
        let body = document().body().unwrap();
        let mark = document().create_element("i").unwrap();
        mark.set_attribute("data-trame-page", "").unwrap();
        body.append_child(&mark).unwrap();
        let owner = Owner::new();
        let wiring = super::ShellWiring {
            to_logic: outbox.clone(),
            clipboard_paste: paste_tx,
            raf: ambre_canvas::RafControl::new(),
            theme_ctl: theme.clone(),
            account_settings: RwSignal::new(None),
            boot_doc: Some(id),
            booted: ambre_bus::DocType::Trame,
            slots: shell,
            prose_figures: RwSignal::new(None),
            prose_zoom: RwSignal::new(Scale::ONE),
            prose_signals: prose,
            tofu_prompt: RwSignal::new(None),
            tofu_confirm: RwSignal::new(None),
            opened_file: RwSignal::new(None),
            keys: crate::account::KeysSignals::new(),
            invite_role: RwSignal::new(ambre_bus::Role::Editor),
            invite_link: RwSignal::new(None),
            me: RwSignal::new(None),
            avatars: ambre_chrome::AvatarBook::new(),
            peers: RwSignal::new(None),
            gate: crate::keys_gate::KeysGate::new(),
            home: crate::home::HomeState::new(),
            presenter_slide: RwSignal::new(Default::default()),
            presenter_notes: RwSignal::new(String::new()),
            presenter_frame: RwSignal::new(None),
            broadcasting_toile: RwSignal::new(ambre_toile::message::Broadcast::Private),
            live_start_toile: RwSignal::new(ambre_toile::message::Broadcast::Private),
            following_toile: RwSignal::new(None),
            presenter_peer_toile: RwSignal::new(None),
            perf_snap: RwSignal::new(Default::default()),
            sheets,
            trame,
            toile: toile_signals(cover),
        };
        let mounted = owner.with(|| super::mounted_shell(wiring)).unwrap();
        read(&status).update(|s| {
            s.hydrating = crate::Hydration::Idle;
            s.connected = ambre_core::LinkState::Connected;
        });
        let canvas = document()
            .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            .expect("the shell mounts the canvas");
        let pipe = TextInput::create(&document(), &canvas.parent_element().unwrap());
        let view = ambre_trame::ui::TrameView::new(
            id,
            ambre_core::Size::new(Px::new(1200.0), Px::new(800.0)),
            ambre_trame::ui::TrameWiring {
                to_logic: outbox.port(),
                from_logic: ambre_bus::Feed::embedded(view_rx),
                text_input: pipe.clone(),
                embedding: ambre_canvas::Embedding::Standalone,
                anchor: anchor_pub.clone(),
                perf_pub: ambre_canvas::PerfPublisher::new(),
                busy_pub: ambre_canvas::BusyPublisher::new(),
                filter_open: filter_open.clone(),
                list_open: list_open.clone(),
                theme_ctl: theme,
                clock: Box::new(crate::host::PageClock),
                signals: trame,
            },
        );
        let host = Rc::new(RefCell::new(FrameHost::new(
            AppView::Trame(view),
            web_sys::window().unwrap().performance().unwrap(),
            None,
            ambre_bus::ClipToken::draw([7; 16]),
            crate::host::PasteWiring {
                from_button: paste_rx,
                notices: ambre_canvas::NoticePublisher::new(),
                files: Rc::new(|_, _| ()),
            },
            outbox.clone(),
        )));
        crate::host::wire_pipe(&document(), &pipe, &host);
        let commands = read(&commands);
        let mut keymap = Keymap::new();
        trame_chrome::bind_keys(&mut keymap);
        let chords = crate::platform::command_keys(keymap, commands.clone());
        let (trame_panels, toile_panels, _) = read(&relays);
        let mut page = Self {
            state,
            host,
            outbox,
            to_logic,
            to_view,
            mirror: crate::chrome_mirror::ChromeMirror {
                store: read(&store),
                toile_store: read(&toile_store),
                prose_signals: prose,
                style_state: read(&style),
                toasts: read(&toasts),
                trame_panels,
                toile_panels,
            },
            anchor: crate::anchor::AnchorMirror::new(anchor_pub, read(&anchor)),
            commands,
            _chords: chords,
            owner,
            shell: Some(Box::new(mounted)),
            filter_open,
            list_open,
            fonts: ambre_draw::FontContext::new(),
            cache: ambre_canvas::TextCache::new(),
            id,
            address,
            _listeners: listeners,
            sent: Vec::new(),
            asked: Vec::new(),
            trame,
        };
        let whole = page.state.whole_state();
        page.answer(whole);
        page.settle().await;
        page.press_cell(0, 0);
        page.settle().await;
        page.sent.clear();
        page
    }

    /// Hand the events of the document to the chrome and to the view, as the
    /// relay of the launcher does.
    fn answer(&mut self, events: Vec<TrameEvent>) {
        for event in events {
            let event = UiEvent::Viewport {
                document_id: self.id,
                event: AppEvent::embed(event),
            };
            self.mirror.mirror(&event);
            assert!(self.to_view.try_send(event).is_ok(), "the view hears it");
        }
    }

    /// One frame of the page, then what the document answers to it.
    fn frame(&mut self) -> bool {
        self.anchor.step();
        if self.filter_open.take()
            && let Some(trame) = self.commands.handler.trame()
        {
            self.commands.send(trame.open_filter());
        }
        if let Some(at) = self.list_open.take()
            && let Some(trame) = self.commands.handler.trame()
        {
            self.commands.send(trame.open_cell_list(at));
        }
        {
            let mut host = self.host.borrow_mut();
            let AppView::Trame(view) = host.view_mut() else {
                panic!("the page of a sheet")
            };
            view.update();
            view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
            let mut surface = ambre_draw::testing::RecordingSurface::new();
            view.paint_content(&mut surface, &mut self.fonts, &mut self.cache, None);
            view.paint_overlay(
                &mut surface,
                &mut self.fonts,
                &mut self.cache,
                &ambre_canvas::FrameStats::default(),
            );
        }
        self.host.borrow_mut().publish_copy();
        self.outbox.flush();
        let mut took = false;
        while let Ok(command) = self.to_logic.try_recv() {
            let command = match command {
                LogicCommand::App { command, .. } => command,
                LogicCommand::Rest { cmd, .. } => {
                    self.asked.push(cmd);
                    continue;
                }
                _ => continue,
            };
            let Ok(command) = Embed::<TrameCommand>::project(command) else {
                panic!("a command of a sheet");
            };
            took = true;
            self.sent.push(command.clone());
            let outcome = self.state.handle_command(command);
            self.answer(outcome.display);
        }
        took
    }

    /// Run frames until the page is quiet.
    pub(super) async fn settle(&mut self) {
        for _ in 0..12 {
            let took = self.frame();
            leptos::task::tick().await;
            if !took {
                break;
            }
        }
        self.frame();
        leptos::task::tick().await;
    }

    // -- What a user does ----------------------------------------------------

    fn pointer(&self, event: &InputEvent) {
        let _ = self.host.borrow_mut().handle_input(event);
    }

    /// Press and release `button` at `at`, a point of the canvas.
    fn press_at(&self, at: Point<Px<View>>, button: PointerButton, mods: Flags<ModifierKeys>) {
        self.pointer(&InputEvent::PointerDown { at, button, mods });
        self.pointer(&InputEvent::PointerUp { at, button, mods });
    }

    /// Press the cell at `row` and `col`.
    pub(super) fn press_cell(&self, row: u32, col: u32) {
        self.press_at(cell(row, col), PointerButton::Primary, ModifierKeys::NONE);
    }

    /// Select the cells from `a` to `b`: a press, then a press with Shift.
    pub(super) async fn select_range(&mut self, a: (u32, u32), b: (u32, u32)) {
        self.press_cell(a.0, a.1);
        self.settle().await;
        self.press_at(cell(b.0, b.1), PointerButton::Primary, ModifierKeys::SHIFT);
        self.settle().await;
    }

    /// Press the primary button at `at`, a point of the canvas.
    pub(super) async fn press_point(&mut self, at: Point<Px<View>>) {
        self.press_at(at, PointerButton::Primary, ModifierKeys::NONE);
        self.settle().await;
    }

    /// Drag the primary button from `from` to `to`.
    pub(super) async fn drag_pointer(&mut self, from: Point<Px<View>>, to: Point<Px<View>>) {
        let (button, mods) = (PointerButton::Primary, ModifierKeys::NONE);
        self.pointer(&InputEvent::PointerDown {
            at: from,
            button,
            mods,
        });
        self.pointer(&InputEvent::PointerMove { at: to });
        self.settle().await;
        self.pointer(&InputEvent::PointerUp {
            at: to,
            button,
            mods,
        });
        self.settle().await;
    }

    /// Drag the element `from` over the element `to` and drop it there.
    pub(super) async fn drop_on(&mut self, from: &web_sys::HtmlElement, to: &web_sys::HtmlElement) {
        for (el, kind) in [(from, "dragstart"), (to, "dragover"), (to, "drop")] {
            let init = web_sys::DragEventInit::new();
            init.set_bubbles(true);
            init.set_cancelable(true);
            let event = web_sys::DragEvent::new_with_event_init_dict(kind, &init).unwrap();
            el.dispatch_event(&event).unwrap();
        }
        self.settle().await;
    }

    /// Raise the clipboard event `kind` on the grid, as the browser does after
    /// the chord. Answers whether the grid served it.
    pub(super) async fn raise_clip(&mut self, kind: &str, data: &web_sys::DataTransfer) -> bool {
        let init = web_sys::ClipboardEventInit::new();
        init.set_clipboard_data(Some(data));
        init.set_bubbles(true);
        init.set_cancelable(true);
        let event = web_sys::ClipboardEvent::new_with_event_init_dict(kind, &init).unwrap();
        self.el(".ambre-input").dispatch_event(&event).unwrap();
        self.settle().await;
        event.default_prevented()
    }

    /// Open the menu of the page at `at`, with the right button.
    pub(super) async fn right_press(&mut self, at: Point<Px<View>>) {
        self.press_at(at, PointerButton::Secondary, ModifierKeys::NONE);
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_client_x(200);
        init.set_client_y(200);
        let event =
            web_sys::MouseEvent::new_with_mouse_event_init_dict("contextmenu", &init).unwrap();
        self.el("canvas").dispatch_event(&event).unwrap();
        self.settle().await;
    }

    /// The labels of the open menu, in order.
    pub(super) fn menu(&self) -> Vec<String> {
        self.texts(".ambre-ctx-item .ambre-ctx-label")
    }

    /// Open the menu of the tab `name` and press its entry `label`.
    pub(super) async fn tab_menu(&mut self, name: &str, label: &str) {
        let tabs = self.all(".statusbar-tabs .tab");
        let tab = tabs
            .iter()
            .find(|el| el.text_content().unwrap_or_default().trim() == name);
        let Some(tab) = tab else {
            panic!("no tab {name:?}");
        };
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        let event =
            web_sys::MouseEvent::new_with_mouse_event_init_dict("contextmenu", &init).unwrap();
        tab.dispatch_event(&event).unwrap();
        self.settle().await;
        self.press_labelled(".ambre-tab-menu [role=menuitem]", label)
            .await;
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

    /// Let what waits for a frame or a file of the browser happen.
    pub(super) async fn settle_later(&mut self) {
        for _ in 0..10 {
            wait(5).await;
            self.settle().await;
        }
    }

    /// Press the entry `label` of the open menu.
    pub(super) async fn press_entry(&mut self, label: &str) {
        self.press_labelled(".ambre-ctx-item", label).await;
    }

    /// Open the menu at `at` and press its entry `label`.
    pub(super) async fn choose_at(&mut self, at: Point<Px<View>>, label: &str) {
        self.right_press(at).await;
        self.press_entry(label).await;
    }

    /// Open the palette with its chord and press its row `label`.
    pub(super) async fn choose_in_palette(&mut self, label: &str) {
        self.press_key("k", ModifierKeys::PRIMARY).await;
        self.press_labelled(".ambre-palette-row", label).await;
    }

    /// Press the element `selector` names whose text is `label`.
    pub(super) async fn press_labelled(&mut self, selector: &str, label: &str) {
        let found = self.all(selector).into_iter().find(|el| {
            el.text_content()
                .unwrap_or_default()
                .trim()
                .starts_with(label)
        });
        let Some(el) = found else {
            panic!("no {label:?} among {:?}", self.texts(selector));
        };
        el.click();
        self.settle().await;
    }

    /// Press the element `selector` names.
    pub(super) async fn press_on(&mut self, selector: &str) {
        self.el(selector).click();
        self.settle().await;
    }

    /// Press `key` on the grid, as the browser sends it to the page.
    pub(super) async fn press_key(&mut self, key: &str, mods: Flags<ModifierKeys>) {
        let target = self.el(".ambre-input");
        let _ = self.press_key_on(&target, key, mods).await;
    }

    /// Press `key` on `target`. Answers whether the page took the key.
    pub(super) async fn press_key_on(
        &mut self,
        target: &web_sys::HtmlElement,
        key: &str,
        mods: Flags<ModifierKeys>,
    ) -> bool {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_ctrl_key(mods.contains(ModifierKeys::PRIMARY));
        init.set_shift_key(mods.contains(ModifierKeys::SHIFT));
        init.set_alt_key(mods.contains(ModifierKeys::ALT));
        let event =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        target.dispatch_event(&event).unwrap();
        self.settle().await;
        event.default_prevented()
    }

    /// Type `text` in the field `selector` names, as the browser reports it.
    pub(super) async fn type_in(&mut self, selector: &str, text: &str) {
        let el = self.el(selector);
        let _ = el.focus();
        if let Some(input) = el.dyn_ref::<web_sys::HtmlInputElement>() {
            input.set_value(text);
        } else if let Some(area) = el.dyn_ref::<web_sys::HtmlTextAreaElement>() {
            area.set_value(text);
        } else if let Some(list) = el.dyn_ref::<web_sys::HtmlSelectElement>() {
            list.set_value(text);
        }
        for kind in ["input", "change"] {
            let init = web_sys::EventInit::new();
            init.set_bubbles(true);
            let event = web_sys::Event::new_with_event_init_dict(kind, &init).unwrap();
            el.dispatch_event(&event).unwrap();
        }
        self.settle().await;
    }

    // -- What a user sees ----------------------------------------------------

    /// Every element of the page `selector` names. The search starts after the
    /// mark of the page, so what an earlier test left in the body is no match.
    pub(super) fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        let own =
            format!("[data-trame-page] ~ :is({selector}), [data-trame-page] ~ * :is({selector})");
        let nodes = document().query_selector_all(&own).unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .filter_map(|n| n.dyn_into().ok())
            .collect()
    }

    /// The one element `selector` names, or a panic naming it.
    pub(super) fn el(&self, selector: &str) -> web_sys::HtmlElement {
        self.all(selector)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no {selector}"))
    }

    /// The trimmed text of each element `selector` names, in order.
    pub(super) fn texts(&self, selector: &str) -> Vec<String> {
        self.all(selector)
            .iter()
            .map(|el| el.text_content().unwrap_or_default().trim().to_owned())
            .collect()
    }

    /// The cell at `row` and `col` as the document serves it, if it holds one.
    pub(super) fn cell(&mut self, row: u32, col: u32) -> Option<DisplayCell> {
        let answer = self.state.handle_command(TrameCommand::ScrollViewport {
            version: Seq::new(u64::from(u32::MAX)),
            row_start: Pos::<Row>::new(0),
            row_end: Pos::<Row>::new(60),
            col_start: Pos::<Col>::new(0),
            col_end: Pos::<Col>::new(30),
        });
        let at = CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
        answer.display.into_iter().find_map(|event| match event {
            TrameEvent::ViewportData { cells, .. } => cells
                .into_iter()
                .find(|cell| CellPos::new(cell.row, cell.col) == at),
            _ => None,
        })
    }

    /// The text the cell at `row` and `col` shows, empty for no cell.
    pub(super) fn text(&mut self, row: u32, col: u32) -> String {
        self.cell(row, col)
            .map(|cell| cell.text)
            .unwrap_or_default()
    }

    /// The texts of the first `rows` cells of column `col`.
    pub(super) fn column(&mut self, col: u32, rows: u32) -> Vec<String> {
        (0..rows).map(|row| self.text(row, col)).collect()
    }

    /// The frozen rows and columns of the sheet.
    pub(super) fn frozen(&self) -> (u32, u32) {
        let pane = self.trame.sheet_setup.get_untracked().map(|s| s.frozen);
        pane.map_or((0, 0), |pane| (pane.rows.get(), pane.cols.get()))
    }

    /// The commands sent since the last call, the reads of the view apart.
    pub(super) fn writes(&mut self) -> Vec<TrameCommand> {
        std::mem::take(&mut self.sent)
            .into_iter()
            .filter(|c| {
                !matches!(
                    c,
                    TrameCommand::ScrollViewport { .. }
                        | TrameCommand::SetActiveCell { .. }
                        | TrameCommand::RequestSelectionStats
                        | TrameCommand::RequestDataRules { .. }
                        | TrameCommand::RequestCellList
                )
            })
            .collect()
    }

    /// Closes the open dialog of the page, and lets its close be heard.
    pub(super) async fn close_dialog(&mut self) {
        let dialog: web_sys::HtmlDialogElement =
            self.all("dialog[open]").remove(0).dyn_into().unwrap();
        dialog.close();
        self.settle().await;
    }

    /// The document the page shows.
    pub(super) fn document_id(&self) -> Id<Document> {
        self.id
    }

    /// The range the name box names.
    pub(super) fn range(&self) -> String {
        self.trame.formula_ref.get_untracked()
    }
}

/// Let `ms` milliseconds of the page pass.
pub(super) async fn wait(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let window = web_sys::window().unwrap();
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The picker of files of the browser, which answers one file until it drops.
/// The page opens its picker with a click on a file input.
pub(super) struct Picker;

impl Picker {
    pub(super) fn answering(bytes: &[u8]) -> Self {
        let open = js_sys::Function::new_with_args(
            "bytes",
            "const real = HTMLInputElement.prototype.click;
             window.ambrePicker = { real, accept: '' };
             HTMLInputElement.prototype.click = function () {
               if (this.type !== 'file') return real.call(this);
               window.ambrePicker.accept = this.accept;
               const data = new DataTransfer();
               data.items.add(new File([bytes], 'picked'));
               this.files = data.files;
               this.dispatchEvent(new Event('change'));
             };",
        );
        let bytes = js_sys::Uint8Array::from(bytes);
        open.call1(&wasm_bindgen::JsValue::NULL, &bytes).unwrap();
        Self
    }

    /// The types the page asked the picker for.
    pub(super) fn accept(&self) -> String {
        let read = js_sys::Function::new_no_args("return window.ambrePicker.accept;");
        let accept = read.call0(&wasm_bindgen::JsValue::NULL).unwrap();
        accept.as_string().unwrap_or_default()
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        let close = js_sys::Function::new_no_args(
            "HTMLInputElement.prototype.click = window.ambrePicker.real;
             delete window.ambrePicker;",
        );
        let _ = close.call0(&wasm_bindgen::JsValue::NULL);
    }
}

/// The middle of the cell at `row` and `col` on the canvas.
pub(super) fn cell(row: u32, col: u32) -> Point<Px<View>> {
    Point::new(col_header(col).x, row_header(row).y)
}

/// The middle of the header of column `col`.
pub(super) fn col_header(col: u32) -> Point<Px<View>> {
    let x = HEADER_WIDTH + COL_WIDTH * (col as f32 + 0.5);
    Point::new(Px::new(x), Px::new(HEADER_HEIGHT / 2.0))
}

/// The middle of the header of row `row`.
pub(super) fn row_header(row: u32) -> Point<Px<View>> {
    let y = HEADER_HEIGHT + ROW_HEIGHT * (row as f32 + 0.5);
    Point::new(Px::new(HEADER_WIDTH / 2.0), Px::new(y))
}

/// The middle of the corner above the row headers.
pub(super) fn corner() -> Point<Px<View>> {
    Point::new(Px::new(HEADER_WIDTH / 2.0), Px::new(HEADER_HEIGHT / 2.0))
}
