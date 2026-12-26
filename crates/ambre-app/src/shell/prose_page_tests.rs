//! A text document as its page mounts it, for the tests of what a user
//! reaches.
//!
//! The page holds the real shell, the real page view and its input pipe, and
//! a Prose document behind them. A test presses a button, a menu entry or a
//! key, and reads what the document holds. Two parts of the product stay out.
//! The view paints nothing, for it has no GPU. [`Page::settle`] hands each
//! command to the document in place, with no thread.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::conduit::{self, Receiver};
use ambre_bus::{DocType, Embed};
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, User};
use ambre_core::{DisplayName, Flags, Instant, PageLoad, Point, Px, Scale, Validated, View};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_prose::ProseState;
use ambre_prose::message::{ProseCommand, ProseEvent};
use leptos::prelude::*;

use super::page::{
    Shown, all, clear_body, document, el, fill, labelled, mount, pipe, send_key, set_address,
    slots, texts, trame_signals,
};
use crate::host::{AppView, FrameHost};

/// The one face the page shapes with. The runner serves the root of this
/// crate, and a font embedded in a binary is refused (`CANVAS-018`).
const FACE: &str = "/fonts/NotoSans-Regular.ttf";

/// A text document and everything around it.
pub(super) struct Page {
    pub(super) state: ProseState,
    host: Rc<RefCell<FrameHost>>,
    outbox: crate::outbox::ShellOutbox,
    to_logic: Receiver<LogicCommand>,
    to_view: conduit::Sender<UiEvent>,
    mirror: crate::chrome_mirror::ChromeMirror,
    commands: super::CommandPath,
    prose: crate::host::ProseSignals,
    id: Id<Document>,
    address: String,
}

impl Drop for Page {
    fn drop(&mut self) {
        clear_body();
        set_address(&self.address);
    }
}

impl Page {
    /// The page of a document that holds `text`, one paragraph for each line,
    /// signed in and open. The caret stands at the end.
    pub(super) async fn with(text: &str) -> Self {
        clear_body();
        let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
        state.set_user_id(Id::<User>::mint());
        state.set_display_name(Validated::<DisplayName>::parse("Ada").unwrap());
        let bytes = ambre_canvas::host::fetch_bytes(ambre_core::StaticKey::new(FACE))
            .await
            .unwrap();
        let face = ambre_core::Payload::<ambre_core::FontBytes>::new(bytes);
        state.load_faces(&[ambre_draw::FontFace::new(face)]);
        let id = Id::<Document>::mint();
        state.set_document_id(id);
        let address = super::page::address();
        set_address(&format!("/prose/{id}"));

        let (ui_tx, to_logic) = conduit::local::<LogicCommand>(slots());
        let outbox = crate::outbox::ShellOutbox::new(ui_tx);
        let (to_view, view_rx) = conduit::local::<UiEvent>(slots());
        let (paste_tx, paste_rx) = conduit::local(slots());
        let theme = ambre_canvas::ThemeControl::default();
        let cover = RwSignal::new(Default::default());
        let prose = crate::host::ProseSignals::new();
        let shell = mount(
            Shown {
                id,
                booted: DocType::Prose,
                sheets: RwSignal::new(Vec::new()),
                trame: trame_signals(cover),
                prose,
                cover,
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
                figures: RwSignal::new(None),
                zoom: RwSignal::new(Scale::ONE),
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
        let commands = shell.commands();
        let mut keymap = Keymap::new();
        ambre_prose::ui::commands::bind_keys(&mut keymap);
        crate::platform::install_command_keys(keymap, commands.clone());
        let mut page = Self {
            state,
            host,
            outbox,
            to_logic,
            to_view,
            mirror: shell.mirror(prose),
            commands,
            prose,
            id,
            address,
        };
        page.lay_out();
        page.settle().await;
        page.press_point(Point::new(Px::new(600.0), Px::new(200.0)))
            .await;
        for (line, at) in text.split('\n').zip(0..) {
            if at > 0 {
                page.press_key("Enter", ModifierKeys::NONE).await;
            }
            page.write(line).await;
        }
        page
    }

    /// Hand the events of the document to the chrome and to the view, as the
    /// relay of the launcher does.
    fn answer(&mut self, events: Vec<ProseEvent>) {
        for event in events {
            let event = UiEvent::Viewport {
                document_id: self.id,
                event: AppEvent::embed(event),
            };
            self.mirror.mirror(&event);
            assert!(self.to_view.try_send(event).is_ok(), "the view hears it");
        }
    }

    /// Hand the view the layout that changed, as the Logic thread does after a
    /// command.
    fn lay_out(&mut self) {
        if let Some(layout) = self.state.layout_event() {
            self.answer(vec![layout]);
        }
    }

    /// One frame of the page, then what the document answers to it.
    fn frame(&mut self) -> bool {
        {
            let mut host = self.host.borrow_mut();
            let AppView::Prose(view) = host.view_mut() else {
                panic!("the page of a text document")
            };
            view.update();
            view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
        }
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
            let outcome = self.state.handle_view_command(command);
            self.answer(outcome.display);
            self.lay_out();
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

    // -- What a user does ----------------------------------------------------

    /// Press the primary button at `at`, a point of the canvas.
    pub(super) async fn press_point(&mut self, at: Point<Px<View>>) {
        let (button, mods) = (PointerButton::Primary, ModifierKeys::NONE);
        for event in [
            InputEvent::PointerDown { at, button, mods },
            InputEvent::PointerUp { at, button, mods },
        ] {
            let _ = self.host.borrow_mut().handle_input(&event);
        }
        self.settle().await;
    }

    /// Write `text` at the caret.
    pub(super) async fn write(&mut self, text: &str) {
        let _ = self.host.borrow_mut().handle_input(&InputEvent::Text {
            text: text.to_owned(),
        });
        self.settle().await;
    }

    /// Press `key` on the page, as the browser sends it.
    pub(super) async fn press_key(&mut self, key: &str, mods: Flags<ModifierKeys>) {
        let _ = send_key(&el(".ambre-input"), key, mods);
        self.settle().await;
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

    /// Press the element `selector` names.
    pub(super) async fn press_on(&mut self, selector: &str) {
        el(selector).click();
        self.settle().await;
    }

    /// Press the element `selector` names whose text starts with `label`.
    pub(super) async fn press_labelled(&mut self, selector: &str, label: &str) {
        labelled(selector, label).click();
        self.settle().await;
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

    /// The text of the document, one line for each paragraph.
    pub(super) fn text(&self) -> String {
        let blocks = self.state.root_blocks();
        let lines = blocks.iter().filter_map(|block| self.state.text_of(block));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The selected text of one paragraph.
    pub(super) fn selected(&self) -> Option<String> {
        self.prose.selected_text.get_untracked()
    }
}
