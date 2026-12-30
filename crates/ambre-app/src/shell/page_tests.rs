//! The shell around a document as its page mounts it, and what a user does to
//! the elements of the page. The pages of a sheet, of a text document and of a
//! board stand on it.

use std::rc::Rc;

use ambre_bus::DocType;
use ambre_bus::conduit::ChannelSlots;
use ambre_canvas::TextInput;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::id::{Document, Id, Sheet};
use ambre_core::{Bounded, Flags, Scale};
use ambre_trame::message::SheetTab;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::slot::Slot;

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

thread_local! {
    /// The shell of the page that stands, until the next page or its own drop.
    static STANDING: std::cell::RefCell<Option<super::test_mount::Mounted>> =
        const { std::cell::RefCell::new(None) };
}

/// Take what an earlier page left in the body, a panicked test's included. The
/// shell goes first: a shell never unmounted keeps each node it built, and a
/// suite of such pages fills the memory of the browser. Each page mounts after
/// its mark. The comments that hold its place go with it, or it would go on
/// mounting its menus there.
pub(super) fn clear_body() {
    drop(STANDING.take());
    while let Some(mark) = document().query_selector("[data-page]").unwrap() {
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
        panel_edits: RwSignal::new(Vec::new()),
        float_bar: RwSignal::new(None),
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
        find: toile::BoardFind::new(),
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
        object: RwSignal::new(None),
        sheet_setup: RwSignal::new(None),
        formula_text: RwSignal::new(String::new()),
        formula_action: RwSignal::new(None),
        live_edit: RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed),
        sel_stats: RwSignal::new(None),
        ctx_scope: RwSignal::new(Default::default()),
        zoom: RwSignal::new(Scale::ONE),
        look: RwSignal::new(Default::default()),
        active_sheet: RwSignal::new(Id::<Sheet>::from_text(String::new())),
        filter_active: RwSignal::new(Default::default()),
        place: RwSignal::new(Default::default()),
        find: ambre_trame::chrome::find_port(),
        view_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        cover,
        followed: RwSignal::new(None),
    }
}

fn read<T: Clone>(slot: &Slot<T>) -> T {
    slot.borrow().clone().expect("the mount filled the slot")
}

/// The address the test page has now.
pub(super) fn address() -> String {
    let location = web_sys::window().unwrap().location();
    location.pathname().unwrap() + &location.search().unwrap()
}

/// The document a page shows, and the signals its view shares.
pub(super) struct Shown {
    pub(super) id: Id<Document>,
    pub(super) booted: DocType,
    pub(super) sheets: RwSignal<Vec<SheetTab>>,
    pub(super) trame: ambre_trame::ui::TrameSignals,
    pub(super) prose: crate::host::ProseSignals,
    pub(super) toile: ambre_toile::ui::ToileSignals,
    pub(super) figures: RwSignal<Option<ambre_prose::ui::state::StatusFigures>>,
    pub(super) zoom: RwSignal<Scale<ambre_core::Doc, ambre_core::View>>,
}

/// What a mounted shell hands the page around it.
pub(super) struct Mounted(super::ShellSlots, RwSignal<crate::people_form_state::State>);

impl Mounted {
    pub(super) fn commands(&self) -> super::CommandPath {
        read(&self.0.commands)
    }

    /// The documents of the user, which the choosers offer.
    pub(super) fn docs(&self) -> RwSignal<Vec<crate::landing::DocItem>> {
        read(&self.0.docs)
    }

    /// The state of the dialog of the members.
    pub(super) const fn people(&self) -> RwSignal<crate::people_form_state::State> {
        self.1
    }

    pub(super) fn anchor(
        &self,
    ) -> RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>> {
        read(&self.0.anchor)
    }

    /// The view state of a Murmure page, and what feeds it.
    pub(super) fn murmure(
        &self,
        outbox: &crate::outbox::ShellOutbox,
    ) -> (
        ambre_murmure::chrome::MurmureRelay,
        crate::murmure_mirror::MurmureMirror,
    ) {
        let (_, _, relay) = read(&self.0.relays);
        let toasts = read(&self.0.toasts);
        let mirror = crate::murmure_mirror::MurmureMirror::new(relay, outbox.clone(), toasts);
        (relay, mirror)
    }

    pub(super) fn mirror(
        &self,
        prose: crate::host::ProseSignals,
    ) -> crate::chrome_mirror::ChromeMirror {
        let (trame_panels, toile_panels, _) = read(&self.0.relays);
        crate::chrome_mirror::ChromeMirror {
            store: read(&self.0.store),
            toile_store: read(&self.0.toile_store),
            prose_signals: prose,
            style_state: read(&self.0.style),
            toasts: read(&self.0.toasts),
            trame_panels,
            toile_panels,
        }
    }
}

/// Mount the shell of `shown`, connected and loaded.
pub(super) fn mount(
    shown: Shown,
    outbox: &crate::outbox::ShellOutbox,
    paste: ambre_bus::conduit::Sender<crate::host::ClipboardPaste>,
    theme: &ambre_canvas::ThemeControl,
) -> Mounted {
    let slots = super::ShellSlots {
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
    let people = RwSignal::new(crate::people_form_state::State::default());
    let shell = Mounted(slots.clone(), people);
    let body = document().body().unwrap();
    let mark = document().create_element("i").unwrap();
    mark.set_attribute("data-page", "").unwrap();
    body.append_child(&mark).unwrap();
    let wiring = super::ShellWiring {
        to_logic: outbox.clone(),
        clipboard_paste: paste,
        raf: ambre_canvas::RafControl::new(),
        theme_ctl: theme.clone(),
        account_settings: RwSignal::new(None),
        // A Murmure page binds no document.
        boot_doc: (shown.booted != DocType::Murmure).then_some(shown.id),
        booted: shown.booted,
        slots,
        prose_figures: shown.figures,
        prose_zoom: shown.zoom,
        prose_signals: shown.prose,
        tofu_prompt: RwSignal::new(None),
        tofu_confirm: RwSignal::new(None),
        opened_file: RwSignal::new(None),
        keys: crate::account::KeysSignals::new(),
        people,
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
        live_start_toile: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
        following_toile: RwSignal::new(None),
        presenter_peer_toile: RwSignal::new(None),
        perf_snap: RwSignal::new(Default::default()),
        sheets: shown.sheets,
        trame: shown.trame,
        toile: shown.toile,
    };
    let standing = super::test_mount::Mounted::of(|| super::mount_shell(wiring));
    STANDING.set(Some(standing));
    read(&shell.0.chrome_status).update(|s| {
        s.hydrating = crate::Hydration::Idle;
        s.connected = ambre_core::LinkState::Connected;
    });
    shell
}

/// The text pipe of the page, beside its canvas.
pub(super) fn pipe() -> TextInput {
    let canvas = document()
        .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
        .expect("the shell mounts the canvas");
    TextInput::create(&document(), &canvas.parent_element().unwrap())
}

/// Every element of the page `selector` names. The search starts after the
/// mark of the page, so what an earlier test left in the body is no match.
pub(super) fn all(selector: &str) -> Vec<web_sys::HtmlElement> {
    let own = format!("[data-page] ~ :is({selector}), [data-page] ~ * :is({selector})");
    let nodes = document().query_selector_all(&own).unwrap();
    (0..nodes.length())
        .filter_map(|i| nodes.item(i))
        .filter_map(|n| n.dyn_into().ok())
        .collect()
}

/// The one element `selector` names, or a panic naming it.
pub(super) fn el(selector: &str) -> web_sys::HtmlElement {
    all(selector)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no {selector}"))
}

/// The trimmed text of each element `selector` names, in order.
pub(super) fn texts(selector: &str) -> Vec<String> {
    all(selector)
        .iter()
        .map(|el| el.text_content().unwrap_or_default().trim().to_owned())
        .collect()
}

/// The element `selector` names whose text starts with `label`.
pub(super) fn labelled(selector: &str, label: &str) -> web_sys::HtmlElement {
    let found = all(selector).into_iter().find(|el| {
        el.text_content()
            .unwrap_or_default()
            .trim()
            .starts_with(label)
    });
    let Some(el) = found else {
        panic!("no {label:?} among {:?}", texts(selector));
    };
    el
}

/// Press `key` on `target`, as the browser sends it. Answers whether the page
/// took the key.
pub(super) fn send_key(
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
    event.default_prevented()
}

/// Fill the field `selector` names with `text`, as the browser reports it.
pub(super) fn fill(selector: &str, text: &str) {
    let el = el(selector);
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
        Self::named("picked", bytes)
    }

    /// The same, for a page that reads the name of the file.
    pub(super) fn named(name: &str, bytes: &[u8]) -> Self {
        let open = js_sys::Function::new_with_args(
            "bytes, name",
            "const real = HTMLInputElement.prototype.click;
             window.ambrePicker = { real, accept: '' };
             HTMLInputElement.prototype.click = function () {
               if (this.type !== 'file') return real.call(this);
               window.ambrePicker.accept = this.accept;
               const data = new DataTransfer();
               data.items.add(new File([bytes], name));
               this.files = data.files;
               this.dispatchEvent(new Event('change'));
             };",
        );
        let bytes = js_sys::Uint8Array::from(bytes);
        open.call2(&wasm_bindgen::JsValue::NULL, &bytes, &name.into())
            .unwrap();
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

/// A picture of four pixels by four.
pub(super) const SQUARE: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x08, 0x02, 0x00, 0x00, 0x00, 0x26, 0x93, 0x09,
    0x29, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x50, 0x48, 0x58, 0x00,
    0x47, 0x0c, 0xc4, 0x71, 0x00, 0xcc, 0x43, 0x12, 0x01, 0xb0, 0xb4, 0x9c, 0xd7, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A transfer of files, each with its name, its media type and its bytes.
pub(super) fn files(of: &[(&str, &str, &[u8])]) -> web_sys::DataTransfer {
    let data = web_sys::DataTransfer::new().unwrap();
    for (name, media_type, bytes) in of {
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(*bytes));
        let options = web_sys::FilePropertyBag::new();
        options.set_type(media_type);
        let file =
            web_sys::File::new_with_u8_array_sequence_and_options(&parts, name, &options).unwrap();
        data.items().add_with_file(&file).unwrap();
    }
    data
}

/// Raise the clipboard event `kind` on the input of the canvas, as the browser
/// does after the chord. Answers whether the canvas served it.
pub(super) fn raise_clip(kind: &str, data: &web_sys::DataTransfer) -> bool {
    let init = web_sys::ClipboardEventInit::new();
    init.set_clipboard_data(Some(data));
    init.set_bubbles(true);
    init.set_cancelable(true);
    let event = web_sys::ClipboardEvent::new_with_event_init_dict(kind, &init).unwrap();
    el(".ambre-input").dispatch_event(&event).unwrap();
    event.default_prevented()
}

/// Raise the drag event `kind` on the canvas, the pointer `below` its top.
/// Answers whether the page took it.
pub(super) fn drag_at(kind: &str, below: f32, data: &web_sys::DataTransfer) -> bool {
    let canvas = el(".ambre-canvas");
    let rect = canvas.get_bounding_client_rect();
    let init = web_sys::DragEventInit::new();
    init.set_data_transfer(Some(data));
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(rect.left() as i32 + 300);
    init.set_client_y((rect.top() as f32 + below) as i32);
    let ev = web_sys::DragEvent::new_with_event_init_dict(kind, &init).unwrap();
    canvas.dispatch_event(&ev).unwrap();
    ev.default_prevented()
}
