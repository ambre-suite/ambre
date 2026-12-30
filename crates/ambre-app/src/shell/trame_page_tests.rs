//! A sheet as its page mounts it, for the tests of what a user reaches.
//!
//! The page holds the real shell, the real grid view and its input pipe, and
//! a Trame document behind them. A test presses a button, a menu entry or a
//! key, and reads what the document holds. Two parts of the product stay out.
//! The view paints on a recording surface, with no GPU. [`Page::settle`] hands
//! each command to the document in place, with no thread.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::conduit::{self, Receiver};
use ambre_bus::{Col, Embed, Row};
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Document, Id, User};
use ambre_core::index::Pos;
use ambre_core::{DisplayName, Flags, Instant, PageLoad, Point, Px, Seq, Validated, View};
use ambre_logic::app::{AppEvent, LogicCommand, UiEvent};
use ambre_trame::chrome as trame_chrome;
use ambre_trame::message::{DisplayCell, SheetTab, TrameCommand, TrameEvent};
use ambre_trame::{CellPos, TrameState};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::page::{
    Listeners, Shown, all, clear_body, document, el, fill, labelled, mount, pipe, raise_clip,
    send_key, set_address, slots, texts, trame_signals, wait,
};
use crate::host::{AppView, FrameHost};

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
    /// What the page asked of the versions of its document, in order. A test
    /// answers with [`Page::tell_version`].
    pub(super) versions: Vec<ambre_bus::VersionRequest>,
    /// The documents the page asked a copy of, in order.
    pub(super) copied: Vec<Id<Document>>,
    /// The documents the canvas read, each once in a row.
    pub(super) read: Vec<Id<Document>>,
    /// How many commands left the page for another reader than the document
    /// or the relay.
    pub(super) others: usize,
    /// How many commands asked the document to change and changed nothing.
    pub(super) idle: usize,
    /// What the last frame drew on the canvas.
    drawn: String,
    pub(super) trame: ambre_trame::ui::TrameSignals,
    /// The state of the dialog of the members.
    pub(super) people: RwSignal<crate::people_form_state::State>,
    /// The list of the sheets, as the shell holds it.
    pub(super) sheets: RwSignal<Vec<SheetTab>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        clear_body();
        set_address(&self.address);
    }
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
            let _ = state.enter_text(
                Pos::<Row>::new(*row),
                Pos::<Col>::new(*col),
                (*text).to_owned(),
            );
        }
        let id = Id::<Document>::mint();
        let address = super::page::address();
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
        let shell = mount(
            Shown {
                id,
                booted: ambre_bus::DocType::Trame,
                sheets,
                trame,
                prose,
                toile: super::page::toile_signals(cover),
                figures: RwSignal::new(None),
                zoom: RwSignal::new(ambre_core::Scale::ONE),
            },
            &outbox,
            paste_tx,
            &theme,
        );
        let pipe = pipe();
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
        let commands = shell.commands();
        commands.canvas.set_value(Some(crate::host::doc_switcher(
            Rc::clone(&host),
            pipe.clone(),
        )));
        let mut keymap = Keymap::new();
        trame_chrome::bind_keys(&mut keymap);
        crate::platform::install_command_keys(keymap, commands.clone());
        let mut page = Self {
            state,
            host,
            outbox,
            to_logic,
            to_view,
            mirror: shell.mirror(prose),
            anchor: crate::anchor::AnchorMirror::new(anchor_pub, shell.anchor()),
            commands,
            filter_open,
            list_open,
            fonts: ambre_draw::FontContext::new(),
            cache: ambre_canvas::TextCache::new(),
            id,
            address,
            _listeners: listeners,
            sent: Vec::new(),
            asked: Vec::new(),
            versions: Vec::new(),
            copied: Vec::new(),
            read: Vec::new(),
            others: 0,
            idle: 0,
            drawn: String::new(),
            trame,
            people: shell.people(),
            sheets,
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

    /// Another member writes with `write`, on a copy of the document as it
    /// stands, and the page receives it.
    pub(super) fn member(&mut self, write: impl FnOnce(&mut TrameState)) {
        let mut peer = TrameState::with_peer(ambre_core::PeerId::new(77));
        peer.import_snapshot(&self.state.export_snapshot()).unwrap();
        write(&mut peer);
        let events = self.state.apply_remote_snapshot(&peer.export_snapshot());
        self.answer(events);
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
            host.serve_button_pastes();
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
            // The caret of an open cell blinks with the clock.
            self.drawn = if view.is_editing() {
                String::from("a cell under edit")
            } else {
                format!("{:?}", surface.ops())
            };
        }
        self.host.borrow_mut().publish_copy();
        self.outbox.flush();
        // The relay raises the notice of a reader who writes (`CHROME-700`).
        if self.outbox.take_read_only_attempt() {
            self.others += 1;
        }
        let mut took = false;
        while let Ok(command) = self.to_logic.try_recv() {
            let command = match command {
                LogicCommand::App {
                    document_id,
                    command,
                } => {
                    if self.read.last() != Some(&document_id) {
                        self.read.push(document_id);
                    }
                    // An open version answers nothing here.
                    if document_id != self.id {
                        took = true;
                        continue;
                    }
                    command
                }
                LogicCommand::Rest { cmd, .. } => {
                    self.asked.push(cmd);
                    continue;
                }
                LogicCommand::Versions { command, .. } => {
                    self.versions.push(command);
                    continue;
                }
                LogicCommand::Duplicate { document_id, .. } => {
                    self.copied.push(document_id);
                    continue;
                }
                _ => {
                    self.others += 1;
                    continue;
                }
            };
            let Ok(command) = Embed::<TrameCommand>::project(command) else {
                panic!("a command of a sheet");
            };
            took = true;
            self.sent.push(command.clone());
            let writes = command.is_mutating();
            let outcome = self.state.handle_command(command);
            self.idle += usize::from(writes && outcome.update.is_none());
            self.answer(outcome.display);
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

    /// Load the letters of the page: without a font, a caret has no line to
    /// move on.
    pub(super) async fn load_letters(&mut self) {
        let path = ambre_core::StaticKey::new("/fonts/NotoSans-Regular.ttf");
        let bytes = ambre_canvas::host::fetch_bytes(path).await.unwrap();
        self.fonts =
            ambre_canvas::fonts::font_context_from_bytes(vec![ambre_core::Payload::new(bytes)]);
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
        let took = raise_clip(kind, data);
        self.settle().await;
        took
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

    /// Answer the page about the versions of its document, as the relay of the
    /// launcher does.
    pub(super) async fn tell_version(&mut self, event: ambre_bus::VersionAnswer) {
        self.commands
            .tell_versions(crate::version_history_form_state::Msg::Told(event));
        self.settle().await;
    }

    /// Tell the page that another device moved its document to the trash, as
    /// the switchboard does.
    pub(super) async fn move_to_trash(&mut self) {
        self.commands
            .chrome_status
            .update(|status| status.gone = Some(ambre_bus::TrashState::InTrash));
        self.settle().await;
    }

    /// Tell the page that this build does not read its document, as the
    /// switchboard does, then the role that falls with it.
    pub(super) async fn refuse_document(&mut self, refusal: ambre_core::SchemaRefusal) {
        self.commands
            .chrome_status
            .update(|status| status.refused = Some(crate::chrome_status::Refused::Schema(refusal)));
        self.give_role(ambre_bus::Role::Viewer).await;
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
        labelled(selector, label).click();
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
        let taken = send_key(target, key, mods);
        self.settle().await;
        taken
    }

    /// Type `text` in the field `selector` names, as the browser reports it.
    pub(super) async fn type_in(&mut self, selector: &str, text: &str) {
        fill(selector, text);
        self.settle().await;
    }

    // -- What a user sees ----------------------------------------------------

    /// Every element of the page `selector` names. The search starts after the
    /// mark of the page, so what an earlier test left in the body is no match.
    pub(super) fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        all(selector)
    }

    /// The one element `selector` names, or a panic naming it.
    pub(super) fn el(&self, selector: &str) -> web_sys::HtmlElement {
        el(selector)
    }

    /// The trimmed text of each element `selector` names, in order.
    pub(super) fn texts(&self, selector: &str) -> Vec<String> {
        texts(selector)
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
            .filter(|command| !follows(command))
            .collect()
    }

    /// What the canvas shows, as the last frame drew it.
    pub(super) fn drawn(&self) -> &str {
        &self.drawn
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

/// Whether `command` is one the view sends to draw the page or to follow the
/// selection, and no user asked for.
pub(super) fn follows(command: &TrameCommand) -> bool {
    matches!(
        command,
        TrameCommand::ScrollViewport { .. }
            | TrameCommand::SetActiveCell { .. }
            | TrameCommand::RequestSelectionStats
            | TrameCommand::RequestDataRules { .. }
            | TrameCommand::RequestCellList
            | TrameCommand::TryPattern { .. }
    )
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
