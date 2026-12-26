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
use ambre_canvas::{InputEvent, PointerButton, TextInput};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, User};
use ambre_core::index::Pos;
use ambre_core::{
    DisplayName, Flags, Instant, PageLoad, PeerId, Point, Px, Scale, Validated, View,
};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_prose::ProseState;
use ambre_prose::chrome::ProseSignals;
use ambre_prose::message::{BlockId, BlockInit, DocChar, ProseCommand, ProseEvent};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use super::trame_page::{Listeners, document, read, set_address, slots, wait};
use crate::host::{AppView, FrameHost};

/// The faces the tests of the page lay text out with. The runner serves the
/// root of this crate, so each is fetched as the application fetches it.
const FACES: [&str; 3] = [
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
    pub(super) id: Id<Document>,
    /// The address the test page had before.
    address: String,
    /// Dropped with the page.
    _listeners: Listeners,
    /// The commands the document took, in order, the syncs left out.
    pub(super) sent: Vec<ProseCommand>,
    pub(super) prose: ProseSignals,
    pub(super) zoom: RwSignal<Scale<ambre_core::Doc, View>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        clear_body();
        set_address(&self.address);
    }
}

/// Take what an earlier page left in the body, a panicked test's included. The
/// page mounts after its mark.
fn clear_body() {
    while let Some(mark) = document().query_selector("[data-prose-page]").unwrap() {
        while let Some(after) = mark.next_sibling() {
            after.parent_node().unwrap().remove_child(&after).unwrap();
        }
        mark.remove();
    }
}

/// A bubbling event the page may cancel, as the browser raises one.
fn mouse(kind: &str) -> web_sys::MouseEvent {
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
        let location = web_sys::window().unwrap().location();
        let address = location.pathname().unwrap() + &location.search().unwrap();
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
        let (toasts, relays) = (Rc::clone(&shell.toasts), Rc::clone(&shell.relays));
        let (status, style) = (Rc::clone(&shell.chrome_status), Rc::clone(&shell.style));
        let commands = Rc::clone(&shell.commands);
        let body = document().body().unwrap();
        let mark = document().create_element("i").unwrap();
        mark.set_attribute("data-prose-page", "").unwrap();
        body.append_child(&mark).unwrap();
        super::mount_shell(super::ShellWiring {
            to_logic: outbox.clone(),
            clipboard_paste: paste_tx,
            raf: ambre_canvas::RafControl::new(),
            theme_ctl: theme.clone(),
            account_settings: RwSignal::new(None),
            boot_doc: Some(id),
            booted: ambre_bus::DocType::Prose,
            slots: shell,
            prose_figures: figures,
            prose_zoom: zoom,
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
            sheets: RwSignal::new(Vec::new()),
            trame: super::trame_page::trame_signals(cover),
            toile: super::trame_page::toile_signals(cover),
        });
        read(&status).update(|s| {
            s.hydrating = crate::Hydration::Idle;
            s.connected = ambre_core::LinkState::Connected;
        });
        let canvas = document()
            .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            .expect("the shell mounts the canvas");
        let pipe = TextInput::create(&document(), &canvas.parent_element().unwrap());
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
        crate::platform::install_command_keys(keymap, read(&commands));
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
            id,
            address,
            _listeners: listeners,
            sent: Vec::new(),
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

    /// The layout the Logic thread answers after its commands.
    fn lay(&mut self) {
        let event = self.state.layout_event();
        self.answer(event.into_iter().collect());
    }

    /// One frame of the page, then what the document answers to it.
    fn frame(&mut self) -> bool {
        let now = web_sys::window().unwrap().performance().unwrap().now();
        self.view(|view| {
            view.update();
            view.plan_repaint(Instant::<PageLoad>::new(now), ambre_canvas::HudTick::Idle);
        });
        self.host.borrow_mut().publish_copy();
        self.outbox.flush();
        let mut took = false;
        while let Ok(command) = self.to_logic.try_recv() {
            let LogicCommand::App { command, .. } = command else {
                continue;
            };
            let Ok(command) = Embed::<ProseCommand>::project(command) else {
                panic!("a command of a text document");
            };
            took = true;
            if !matches!(command, ProseCommand::Sync { .. }) {
                self.sent.push(command.clone());
            }
            let outcome = self.state.handle_view_command(command);
            self.answer(outcome.display);
        }
        if took {
            self.lay();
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

    /// Press `key` on `target`. Answers whether the page took the key.
    pub(super) async fn press_key_on(
        &mut self,
        target: &web_sys::HtmlElement,
        key: &str,
        mods: Flags<ModifierKeys>,
    ) -> bool {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
            init.set_code(&format!("Digit{key}"));
        }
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

    /// Press the element `selector` names whose text starts with `label`.
    pub(super) async fn press_labelled(&mut self, selector: &str, label: &str) {
        let found = self
            .all(selector)
            .into_iter()
            .find(|el| text_of(el).starts_with(label));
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

    // -- What a user sees ----------------------------------------------------

    /// Every element of the page `selector` names. What another test left in
    /// the body stands before the mark of this page, and is no part of it.
    pub(super) fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        let mark = document().query_selector("[data-prose-page]").unwrap();
        let mark = mark.expect("the mark of the page");
        let nodes = document().query_selector_all(selector).unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .filter(|node| {
                mark.compare_document_position(node) & web_sys::Node::DOCUMENT_POSITION_FOLLOWING
                    != 0
            })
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
        self.all(selector).iter().map(text_of).collect()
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
