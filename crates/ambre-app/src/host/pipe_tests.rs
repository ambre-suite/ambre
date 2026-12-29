use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

/// A host that answers as the test sets it and records every call.
struct Recorder {
    /// Each input event, as a short tag and its text.
    inputs: Vec<String>,
    /// Each copy asked for: `true` for a cut.
    copies: Vec<ClipboardWrite>,
    pastes: Vec<(ambre_bus::ClipboardBlob, PasteSource)>,
    /// What a copy answers. `None` answers `Nothing`.
    outcome: Option<ambre_bus::CopyOutcome>,
    /// Whether the view consumes every key.
    consume: bool,
    token: ambre_bus::ClipToken,
    answer: CopyAnswer,
    intake: PasteIntake,
    held: HeldPastes,
    refusals: Vec<PasteRefusal>,
    /// The names of the files of each paste.
    files: Vec<Vec<String>>,
    /// Resolves the promise [`Rig::next_paste`] answered, at the next paste
    /// or refusal.
    on_paste: Option<js_sys::Function>,
}

impl PipeHost for Recorder {
    fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        self.inputs.push(match ev {
            InputEvent::Key { key, .. } => format!("key {key:?}"),
            InputEvent::KeyUp { key } => format!("up {key:?}"),
            InputEvent::Text { text } => format!("text {text}"),
            InputEvent::CompositionUpdate { text } => format!("preview {text}"),
            InputEvent::CompositionEnd { text } => format!("commit {text}"),
            _ => "other".to_owned(),
        });
        Consumed::yes_if(self.consume)
    }

    fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        self.copies.push(write);
        self.outcome
            .clone()
            .unwrap_or(ambre_bus::CopyOutcome::Nothing)
    }

    fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, source: PasteSource) {
        self.pastes.push((blob, source));
        if let Some(resolve) = self.on_paste.take() {
            let _ = resolve.call0(&JsValue::NULL);
        }
    }

    fn clip_token(&self) -> &ambre_bus::ClipToken {
        &self.token
    }

    fn renew_clip_token(&mut self, token: ambre_bus::ClipToken) {
        self.token = token;
    }

    fn copy_answer(&self) -> CopyAnswer {
        self.answer
    }

    fn paste_intake(&self) -> PasteIntake {
        self.intake
    }

    fn held_pastes(&mut self) -> &mut HeldPastes {
        &mut self.held
    }

    fn refuse_paste(&mut self, refusal: PasteRefusal) {
        self.refusals.push(refusal);
        if let Some(resolve) = self.on_paste.take() {
            let _ = resolve.call0(&JsValue::NULL);
        }
    }

    fn paste_files(&mut self, files: Vec<web_sys::File>) {
        self.files
            .push(files.iter().map(web_sys::File::name).collect());
    }
}

/// One pipe under a positioned cell of the page, wired to a recorder.
struct Rig {
    document: web_sys::Document,
    cell: web_sys::HtmlElement,
    pipe: TextInput,
    host: Rc<RefCell<Recorder>>,
}

// The listeners of the pipe stay on the document, as a boot wires them
// once. A rig that ends disarms its recorder, so a later test's key keeps
// its default.
impl Drop for Rig {
    fn drop(&mut self) {
        self.host.borrow_mut().consume = false;
        self.cell.remove();
    }
}

impl Rig {
    fn new() -> Self {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let cell: web_sys::HtmlElement = document
            .create_element("div")
            .expect("a cell")
            .dyn_into()
            .expect("an element");
        let _ = cell.set_attribute(
            "style",
            "position: relative; width: 400px; height: 300px; margin: 7px;",
        );
        document
            .body()
            .expect("a body")
            .append_child(&cell)
            .expect("attached");
        let pipe = TextInput::create(&document, &cell);
        let host = Rc::new(RefCell::new(Recorder {
            inputs: Vec::new(),
            copies: Vec::new(),
            pastes: Vec::new(),
            outcome: None,
            consume: false,
            token: ambre_bus::ClipToken::new("ambre-test-token".to_owned()).unwrap(),
            answer: CopyAnswer::Kept,
            intake: PasteIntake::Richest,
            held: HeldPastes::default(),
            refusals: Vec::new(),
            files: Vec::new(),
            on_paste: None,
        }));
        wire_pipe(&document, &pipe, &host);
        Self {
            document,
            cell,
            pipe,
            host,
        }
    }

    fn ta(&self) -> &web_sys::HtmlTextAreaElement {
        self.pipe.element()
    }

    /// Type `text` the way the browser does: the buffer fills, then
    /// `input` fires.
    fn type_text(&self, text: &str) {
        self.ta().set_value(text);
        let ev = web_sys::InputEvent::new("input").expect("an input event");
        self.ta().dispatch_event(&ev).expect("dispatched");
    }

    fn compose(&self, kind: &str, data: &str) {
        let init = web_sys::CompositionEventInit::new();
        init.set_data(data);
        let ev = web_sys::CompositionEvent::new_with_event_init_dict(kind, &init)
            .expect("a composition event");
        self.ta().dispatch_event(&ev).expect("dispatched");
    }

    /// Raise a keydown on `target`, bubbling as the browser's does. Answers
    /// whether the default survived.
    fn key_on(&self, target: &web_sys::EventTarget, key: &str) -> bool {
        self.key_with(target, key, |_| {})
    }

    /// As [`Self::key_on`], with what `set` puts on the event.
    fn key_with(
        &self,
        target: &web_sys::EventTarget,
        key: &str,
        set: impl FnOnce(&web_sys::KeyboardEventInit),
    ) -> bool {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        set(&init);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key event");
        target.dispatch_event(&ev).expect("dispatched")
    }

    /// Press the chord of a plain paste, whose `paste` event follows.
    fn plain_chord(&self) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("V");
        init.set_ctrl_key(true);
        init.set_shift_key(true);
        init.set_bubbles(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key event");
        self.ta().dispatch_event(&ev).expect("dispatched");
    }

    /// Raise a clipboard event on the pipe carrying `data`. Answers the
    /// event, to read its default and its transfer back.
    fn clip(&self, kind: &str, data: &web_sys::DataTransfer) -> web_sys::ClipboardEvent {
        let init = web_sys::ClipboardEventInit::new();
        init.set_clipboard_data(Some(data));
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev = web_sys::ClipboardEvent::new_with_event_init_dict(kind, &init)
            .expect("a clipboard event");
        // Firefox takes no transfer in the constructor of the event.
        let held = js_sys::Object::new();
        js_sys::Reflect::set(&held, &"value".into(), data).expect("set");
        js_sys::Object::define_property(&ev, &"clipboardData".into(), &held);
        self.ta().dispatch_event(&ev).expect("dispatched");
        ev
    }

    /// A future that ends when the host records its next paste or refusal. A paste
    /// read back through the asynchronous clipboard lands after tasks the
    /// browser schedules, so no fixed delay bounds it.
    fn next_paste(&self) -> wasm_bindgen_futures::JsFuture {
        let mut resolve = None;
        let promise = js_sys::Promise::new(&mut |res, _| resolve = Some(res));
        self.host.borrow_mut().on_paste = resolve;
        wasm_bindgen_futures::JsFuture::from(promise)
    }

    fn inputs(&self) -> Vec<String> {
        self.host.borrow().inputs.clone()
    }
}

fn transfer(entries: &[(&str, &str)]) -> web_sys::DataTransfer {
    let data = web_sys::DataTransfer::new().expect("a transfer");
    for (kind, value) in entries {
        data.set_data(kind, value).expect("set");
    }
    data
}

/// `CANVAS-009`: the canvas is not the end of the accessibility tree. The
/// pipe beside it is a focusable box in the tab order, and a polite live
/// region beside it carries what a view announces.
#[wasm_bindgen_test]
fn the_canvas_content_has_a_presence_in_the_page() {
    let rig = Rig::new();
    let ta = rig.ta();
    assert_eq!(ta.get_attribute("tabindex").as_deref(), Some("0"));
    assert_eq!(ta.get_attribute("aria-hidden"), None, "reachable");
    ta.focus().expect("focusable");
    let active = rig.document.active_element().expect("a focus");
    assert!(active.is_same_node(Some(ta)), "the pipe takes the focus");

    let live = rig
        .cell
        .query_selector("[aria-live]")
        .ok()
        .flatten()
        .expect("a live region beside the canvas");
    assert_eq!(live.get_attribute("aria-live").as_deref(), Some("polite"));
    assert_eq!(live.get_attribute("role").as_deref(), Some("status"));
    rig.pipe.announce("B2, 42");
    assert_eq!(live.text_content().as_deref(), Some("B2, 42"));
}

/// `CHROME-061` and `CHROME-017`: a typed run reaches the view whole, in one
/// call, and the pipe is empty after it. A second run is not the first one
/// again.
#[wasm_bindgen_test]
fn a_typed_run_reaches_the_view_whole_and_the_pipe_empties() {
    let rig = Rig::new();
    rig.type_text("é");
    assert_eq!(rig.ta().value(), "");
    rig.type_text("日本");
    assert_eq!(rig.ta().value(), "");
    assert_eq!(rig.inputs(), vec!["text é", "text 日本"]);
}

/// `CHROME-018`, `CHROME-063`, `CHROME-019` and `CHROME-064`: while a
/// composition runs the buffer is never read. The preview comes from the
/// update events, the end commits the final run and empties the pipe, and
/// typing reads the buffer again afterwards.
#[wasm_bindgen_test]
fn a_composition_drives_the_preview_and_ends_in_one_commit() {
    let rig = Rig::new();
    rig.compose("compositionstart", "");
    rig.type_text("n");
    rig.compose("compositionupdate", "に");
    rig.type_text("に");
    rig.compose("compositionupdate", "日本");
    rig.compose("compositionend", "日本");
    assert_eq!(rig.ta().value(), "", "the end empties the pipe");
    rig.type_text("a");
    assert_eq!(
        rig.inputs(),
        vec!["preview に", "preview 日本", "commit 日本", "text a"]
    );
}

/// `CHROME-020`: a key aimed at a field of the page never reaches the view,
/// and the same key aimed at the pipe does.
#[wasm_bindgen_test]
fn a_key_aimed_at_another_editable_element_never_reaches_the_view() {
    let rig = Rig::new();
    for tag in ["input", "textarea", "select"] {
        let field = rig.document.create_element(tag).expect("a field");
        rig.cell.append_child(&field).expect("attached");
        rig.key_on(&field, "Enter");
    }
    let editable = rig.document.create_element("div").expect("a host");
    let _ = editable.set_attribute("contenteditable", "true");
    rig.cell.append_child(&editable).expect("attached");
    rig.key_on(&editable, "Enter");
    assert!(rig.inputs().is_empty(), "{:?}", rig.inputs());
    rig.key_on(rig.ta(), "Enter");
    assert_eq!(rig.inputs(), vec!["key Enter"]);
}

/// `CHROME-062`, the host half: a key the view leaves keeps its default,
/// which is what lets its character reach the buffer. Only a consumed key
/// loses it.
#[wasm_bindgen_test]
fn only_a_consumed_key_loses_its_default() {
    let rig = Rig::new();
    assert!(
        rig.key_on(rig.ta(), "a"),
        "an unconsumed key keeps its default"
    );
    rig.host.borrow_mut().consume = true;
    assert!(
        !rig.key_on(rig.ta(), "ArrowDown"),
        "a consumed key loses it"
    );
}

/// `CHROME-711`: the Enter that accepts a word of an input method reaches no
/// view, so it sends no message. Safari raises it after the composition.
#[wasm_bindgen_test]
fn a_key_an_input_method_took_never_reaches_the_view() {
    let rig = Rig::new();
    rig.host.borrow_mut().consume = true;
    assert!(rig.key_with(rig.ta(), "Enter", |init| init.set_key_code(229)));
    assert!(rig.key_with(rig.ta(), "ArrowDown", |init| init.set_is_composing(true)));
    assert!(rig.inputs().is_empty());
    assert!(!rig.key_on(rig.ta(), "Enter"));
    assert_eq!(rig.inputs(), ["key Enter"]);
}

/// `CHROME-021`: the copy, the cut and the paste the browser raises are
/// each serviced, with no chord decoded by the host.
#[wasm_bindgen_test]
fn the_three_clipboard_events_reach_the_host() {
    let rig = Rig::new();
    rig.clip("copy", &transfer(&[]));
    rig.clip("cut", &transfer(&[]));
    rig.clip("paste", &transfer(&[("text/plain", "x")]));
    let host = rig.host.borrow();
    assert_eq!(host.copies, vec![ClipboardWrite::Copy, ClipboardWrite::Cut]);
    assert_eq!(host.pastes.len(), 1);
    assert_eq!(host.pastes[0].0.text, "x");
    assert!(rig.inputs().is_empty(), "no chord was decoded");
}

/// `UI-THREAD-008`: a deferred copy writes the token and nothing else, and
/// prevents the default. Each such copy draws a new token of 128 bits
/// (audit `W413`). A text copy writes its mirror; a copy with nothing
/// selected leaves the browser alone.
#[wasm_bindgen_test]
fn a_deferred_copy_writes_the_token_alone_and_prevents_the_default() {
    let rig = Rig::new();
    rig.host.borrow_mut().outcome = Some(ambre_bus::CopyOutcome::Deferred);
    let data = transfer(&[]);
    let ev = rig.clip("copy", &data);
    assert!(ev.default_prevented());
    assert_eq!(data.get_data("text/plain").ok().as_deref(), Some(""));
    let written = |data: &web_sys::DataTransfer| {
        data.get_data(ClipboardFormat::AmbreToken.mime())
            .ok()
            .unwrap_or_default()
    };
    let first = written(&data);
    assert_eq!(first, rig.host.borrow().token.as_str(), "the host keeps it");
    assert_ne!(first, "ambre-test-token", "each copy draws its own token");
    assert_eq!(
        first.len(),
        "ambre-".len() + 32,
        "128 bits of a secure draw"
    );
    let again = transfer(&[]);
    rig.clip("copy", &again);
    assert_ne!(
        written(&again),
        first,
        "a token read once never matches again"
    );

    rig.host.borrow_mut().outcome = Some(ambre_bus::CopyOutcome::Text("a\tb".to_owned()));
    let data = transfer(&[]);
    assert!(rig.clip("copy", &data).default_prevented());
    assert_eq!(data.get_data("text/plain").ok().as_deref(), Some("a\tb"));

    rig.host.borrow_mut().outcome = None;
    assert!(!rig.clip("copy", &transfer(&[])).default_prevented());
}

/// A formatted copy made in a text writes its three halves on
/// the event, and the paste of that event hands them back whole.
#[wasm_bindgen_test]
fn a_formatted_copy_writes_its_halves_on_the_event() {
    let rig = Rig::new();
    let blob = ambre_bus::ClipboardBlob {
        text: "bold".to_owned(),
        html: Some("<p><b>bold</b></p>".to_owned()),
        ambre: Some(ambre_core::Payload::new(vec![1, 2, 250])),
        form: ambre_core::PasteForm::Rich,
    };
    rig.host.borrow_mut().outcome = Some(ambre_bus::CopyOutcome::Rich(Box::new(blob.clone())));
    let data = transfer(&[]);
    assert!(rig.clip("copy", &data).default_prevented());
    assert!(rig.clip("paste", &data).default_prevented());
    let host = rig.host.borrow();
    let (pasted, source) = host.pastes.last().expect("one paste");
    assert_eq!(pasted, &blob);
    assert_eq!(*source, PasteSource::Foreign);
}

/// `UI-THREAD-024` and `UI-THREAD-025`: a paste event and a Paste-button
/// read of the same clipboard end in one call, with the same answer to
/// rung 2. Neither names an application: the host trait has no such
/// parameter.
#[wasm_bindgen_test]
fn a_paste_event_and_the_paste_button_end_in_one_call() {
    let rig = Rig::new();
    let ev = rig.clip(
        "paste",
        &transfer(&[
            ("text/plain", "x"),
            (ClipboardFormat::AmbreToken.mime(), "ambre-test-token"),
        ]),
    );
    assert!(ev.default_prevented(), "the native insert is prevented");
    let blob = ambre_bus::ClipboardBlob {
        text: "x".to_owned(),
        ..ambre_bus::ClipboardBlob::default()
    };
    button_paste(
        &mut *rig.host.borrow_mut(),
        ClipboardPaste {
            blob: blob.clone(),
            token: ambre_bus::ClipToken::new("ambre-test-token".to_owned()),
        },
    );
    button_paste(
        &mut *rig.host.borrow_mut(),
        ClipboardPaste {
            blob: blob.clone(),
            token: ambre_bus::ClipToken::new("another-tab".to_owned()),
        },
    );
    let host = rig.host.borrow();
    assert_eq!(
        host.pastes,
        vec![
            (blob.clone(), PasteSource::Own),
            (blob.clone(), PasteSource::Own),
            (blob, PasteSource::Foreign)
        ]
    );
}

/// Replaces the page's `navigator.clipboard.read` until it drops. Headless
/// Chrome leaves a real read pending on its permission prompt.
struct FakeRead {
    clipboard: web_sys::Clipboard,
    _read: Closure<dyn FnMut() -> js_sys::Promise>,
}

impl FakeRead {
    fn answering(answer: js_sys::Promise) -> Self {
        let clipboard = crate::platform::async_clipboard().expect("the clipboard API");
        let read = Closure::<dyn FnMut() -> js_sys::Promise>::new(move || answer.clone());
        js_sys::Reflect::set(&clipboard, &"read".into(), read.as_ref()).expect("read replaced");
        Self {
            clipboard,
            _read: read,
        }
    }

    /// A read that never answers.
    fn silent() -> Self {
        Self::answering(js_sys::Promise::new(&mut |_, _| {}))
    }
}

impl Drop for FakeRead {
    fn drop(&mut self) {
        let _ = js_sys::Reflect::delete_property(&self.clipboard, &"read".into());
    }
}

/// The HTML a copy under `token` leaves on the clipboard.
fn marked(html: &str, token: &str) -> String {
    let token = ambre_bus::ClipToken::new(token.to_owned()).expect("a token");
    ambre_bus::ClipboardBlob::mark_html(html, &token)
}

/// `UI-THREAD-083`: the event itself tells this tab's own copy, by the token
/// in its HTML. So its paste lands before any later input. A copy with no HTML
/// of its own carries the token too.
#[wasm_bindgen_test]
fn a_paste_of_this_tabs_copy_lands_inside_the_event() {
    let rig = Rig::new();
    let _read = FakeRead::silent();
    for (text, html) in [("x", "<p>x</p>"), ("", "")] {
        let html = marked(html, "ambre-test-token");
        let ev = rig.clip(
            "paste",
            &transfer(&[("text/plain", text), ("text/html", &html)]),
        );
        assert!(ev.default_prevented());
        let pasted = rig.host.borrow_mut().pastes.pop();
        assert_eq!(pasted.map(|(_, source)| source), Some(PasteSource::Own));
    }
}

/// `UI-THREAD-054`: the copy of another Ambre tab keeps its private bytes
/// where the event cannot see them, so its paste reads the clipboard back.
/// A copy of another program answers at once.
#[wasm_bindgen_test]
async fn a_paste_of_another_tabs_copy_reads_the_clipboard_back() {
    let rig = Rig::new();
    let bytes = ambre_core::Payload::<ambre_core::ClipboardBytes>::new(vec![1, 2, 3]);
    let blob = ambre_bus::ClipboardBlob {
        text: "x".to_owned(),
        ambre: Some(bytes.clone()),
        ..ambre_bus::ClipboardBlob::default()
    };
    let other = ambre_bus::ClipToken::new("another-tab".to_owned()).expect("a token");
    let super::Published { item, .. } =
        publish_item(&blob, &other, clipboard_item).expect("an item");
    let items: JsValue = js_sys::Array::of1(&item).into();
    let _read = FakeRead::answering(js_sys::Promise::resolve(&items));

    let pasted = rig.next_paste();
    let html = marked("", "another-tab");
    let ev = rig.clip(
        "paste",
        &transfer(&[("text/plain", "x"), ("text/html", &html)]),
    );
    assert!(ev.default_prevented());
    assert!(rig.host.borrow().pastes.is_empty(), "the read decides");
    let _ = pasted.await;
    {
        let host = rig.host.borrow();
        assert_eq!(host.pastes.len(), 1, "the read answers");
        assert_eq!(host.pastes[0].0.ambre, Some(bytes));
        assert_eq!(host.pastes[0].1, PasteSource::Foreign);
    }

    rig.clip("paste", &transfer(&[("text/plain", "y")]));
    let host = rig.host.borrow();
    assert_eq!(host.pastes.len(), 2, "the event answers at once");
    assert_eq!(host.pastes[1], (blob_of("y"), PasteSource::Foreign));
}

/// `UI-THREAD-083`: an input that comes during the read lands the paste first,
/// from what the event carried. The late answer adds nothing.
#[wasm_bindgen_test]
async fn a_held_paste_lands_once_whichever_comes_first() {
    let rig = Rig::new();
    let mut answer = None;
    let promise = js_sys::Promise::new(&mut |resolve, _| answer = Some(resolve));
    let _read = FakeRead::answering(promise);
    let html = marked("", "another-tab");
    rig.clip(
        "paste",
        &transfer(&[("text/plain", "x"), ("text/html", &html)]),
    );
    super::super::paste::settle_pastes(&mut *rig.host.borrow_mut());
    assert_eq!(rig.host.borrow().pastes.len(), 1, "the input landed it");
    assert_eq!(rig.host.borrow().pastes[0].0.text, "x");

    let resolve = answer.expect("a pending read");
    let _ = resolve.call1(&JsValue::NULL, &js_sys::Array::new());
    for _ in 0..8 {
        let turn = js_sys::Promise::resolve(&JsValue::NULL);
        let _ = wasm_bindgen_futures::JsFuture::from(turn).await;
    }
    assert_eq!(rig.host.borrow().pastes.len(), 1, "the answer adds nothing");
}

/// `UI-THREAD-085`: a refused read inserts what the event carried. With
/// nothing there, as after a copy of a drawing, the user is told.
#[wasm_bindgen_test]
async fn a_refused_read_pastes_what_the_event_carried_or_says_so() {
    let rig = Rig::new();
    let _read = FakeRead::answering(js_sys::Promise::reject(&"NotAllowedError".into()));
    let html = marked("", "another-tab");
    for text in ["x", ""] {
        let ended = rig.next_paste();
        rig.clip(
            "paste",
            &transfer(&[("text/plain", text), ("text/html", &html)]),
        );
        let _ = ended.await;
    }
    let host = rig.host.borrow();
    assert_eq!(host.pastes.len(), 1);
    assert_eq!(host.pastes[0].0.text, "x");
    assert_eq!(host.refusals, vec![PasteRefusal::Unreadable]);
}

/// `UI-THREAD-084`: until the Logic thread answers a copy, the view keeps the
/// one before it. A paste then inserts nothing, and says so.
#[wasm_bindgen_test]
fn a_paste_before_the_copy_is_answered_is_refused_aloud() {
    let rig = Rig::new();
    rig.host.borrow_mut().answer = CopyAnswer::Awaited;
    let own = transfer(&[(ClipboardFormat::AmbreToken.mime(), "ambre-test-token")]);
    assert!(rig.clip("paste", &own).default_prevented());
    rig.plain_chord();
    assert!(rig.clip("paste", &own).default_prevented());
    assert!(rig.host.borrow().pastes.is_empty());
    assert_eq!(
        rig.host.borrow().refusals,
        vec![PasteRefusal::CopyUnanswered; 2],
        "the plain paste says so too"
    );

    rig.clip("paste", &transfer(&[("text/plain", "y")]));
    assert_eq!(rig.host.borrow().pastes.len(), 1, "another copy is served");
}

/// `UI-THREAD-083`: an open editor takes the text alone, which the event
/// carries, so its paste never waits for a read.
#[wasm_bindgen_test]
fn a_paste_into_an_open_editor_never_waits_for_a_read() {
    let rig = Rig::new();
    let _read = FakeRead::silent();
    rig.host.borrow_mut().intake = PasteIntake::TextAlone;
    let html = marked("", "another-tab");
    rig.clip(
        "paste",
        &transfer(&[("text/plain", "x"), ("text/html", &html)]),
    );
    assert_eq!(rig.host.borrow().pastes.len(), 1);
}

/// A transfer of `entries` and of one file per name of `files`.
fn with_files(entries: &[(&str, &str)], files: &[&str]) -> web_sys::DataTransfer {
    let data = transfer(entries);
    for name in files {
        let parts = js_sys::Array::of1(&"abc".into());
        let file = web_sys::File::new_with_str_sequence(&parts, name).expect("a file");
        data.items().add_with_file(&file).expect("added");
    }
    data
}

/// `UI-THREAD-092`: the files of a paste reach the composer that attaches
/// them. A text of the user beside them wins, and the names a file manager
/// writes beside its files are no such text. A plain paste keeps the text
/// alone, and an editor that attaches nothing ignores the files.
#[wasm_bindgen_test]
fn the_files_of_a_paste_reach_a_composer_that_attaches_them() {
    let rig = Rig::new();
    rig.host.borrow_mut().intake = PasteIntake::TextOrFiles;
    let html = ("text/html", "<img src=\"https://a/b.png\">");
    type Case<'a> = (&'a [(&'a str, &'a str)], &'a [&'a str]);
    let lone: [Case<'_>; 4] = [
        (&[], &["image.png"]),
        (&[html], &["image.png"]),
        (&[], &["a.png", "b.pdf"]),
        (
            &[("text/plain", "/home/me/a.png\nfile:///home/me/b%20c.pdf\n")],
            &["a.png", "b c.pdf"],
        ),
    ];
    for (entries, files) in lone {
        let ev = rig.clip("paste", &with_files(entries, files));
        assert!(ev.default_prevented(), "{files:?}");
        assert_eq!(rig.host.borrow_mut().files.pop().expect("files"), files);
        assert!(rig.host.borrow().pastes.is_empty(), "and no text");
    }

    rig.clip(
        "paste",
        &with_files(&[("text/plain", "a cell")], &["image.png"]),
    );
    let pasted = rig.host.borrow_mut().pastes.pop();
    assert_eq!(pasted, Some((blob_of("a cell"), PasteSource::Foreign)));
    rig.plain_chord();
    rig.clip("paste", &with_files(&[], &["image.png"]));
    rig.host.borrow_mut().intake = PasteIntake::TextAlone;
    rig.clip("paste", &with_files(&[], &["image.png"]));
    assert!(rig.host.borrow().files.is_empty());
}

/// A transfer of `entries` and of one PNG file of three bytes.
fn with_picture(entries: &[(&str, &str)]) -> web_sys::DataTransfer {
    let data = transfer(entries);
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from([4u8, 5, 6].as_slice()));
    let options = web_sys::FilePropertyBag::new();
    options.set_type("image/png");
    let file =
        web_sys::File::new_with_buffer_source_sequence_and_options(&parts, "a.png", &options)
            .expect("a file");
    data.items().add_with_file(&file).expect("added");
    data
}

/// `UI-THREAD-090`: a picture with no text beside it pastes as a page that
/// holds it. The address the browser wrote is left, and so is the name a file
/// manager did. Beside a text, or into an open editor, it is not read. A view
/// that holds no picture takes the name.
#[wasm_bindgen_test]
async fn a_picture_alone_on_the_clipboard_pastes_as_a_page() {
    let rig = Rig::new();
    for entries in [
        vec![],
        vec![("text/html", "<img src=\"https://a/b.png\">")],
        vec![("text/plain", "a.png")],
        vec![("text/plain", "/home/me/a.png\n")],
    ] {
        let ended = rig.next_paste();
        let ev = rig.clip("paste", &with_picture(&entries));
        assert!(ev.default_prevented());
        let _ = ended.await;
        let (blob, source) = rig.host.borrow_mut().pastes.pop().expect("a paste");
        assert_eq!(source, PasteSource::Foreign);
        assert_eq!(blob.text, "");
        assert_eq!(
            blob.html.as_deref(),
            Some("<img src=\"data:;base64,BAUG\">")
        );
    }

    rig.clip("paste", &with_picture(&[("text/plain", "a cell")]));
    let pasted = rig.host.borrow_mut().pastes.pop();
    assert_eq!(pasted, Some((blob_of("a cell"), PasteSource::Foreign)));
    rig.host.borrow_mut().intake = PasteIntake::NoPicture;
    rig.clip("paste", &with_picture(&[("text/plain", "a.png")]));
    let pasted = rig.host.borrow_mut().pastes.pop();
    assert_eq!(pasted, Some((blob_of("a.png"), PasteSource::Foreign)));
    rig.host.borrow_mut().intake = PasteIntake::TextAlone;
    let ev = rig.clip("paste", &with_picture(&[]));
    assert!(!ev.default_prevented());
    assert!(rig.host.borrow().pastes.is_empty());
}

fn blob_of(text: &str) -> ambre_bus::ClipboardBlob {
    ambre_bus::ClipboardBlob {
        text: text.to_owned(),
        ..ambre_bus::ClipboardBlob::default()
    }
}

/// `UI-THREAD-047`: a paste writes nothing. The host asks for no copy, and
/// the transfer the paste read holds what it held before.
#[wasm_bindgen_test]
fn a_paste_writes_nothing_to_the_clipboard() {
    let rig = Rig::new();
    let entries = [
        ("text/plain", "x"),
        (ClipboardFormat::Ambre.mime(), "AQID"),
        (ClipboardFormat::AmbreToken.mime(), "ambre-test-token"),
    ];
    let data = transfer(&entries);
    rig.clip("paste", &data);
    rig.clip("paste", &data);
    let host = rig.host.borrow();
    assert!(host.copies.is_empty());
    for (kind, value) in entries {
        assert_eq!(data.get_data(kind).ok().as_deref(), Some(value), "{kind}");
    }
    assert_eq!(host.pastes.len(), 2);
    assert_eq!(
        host.pastes[0], host.pastes[1],
        "the second paste is the first"
    );
}

/// The shell's rules for the pipe, as the page loads them.
fn load_pipe_rules(document: &web_sys::Document) {
    let css = include_str!("../../styles.css");
    let start = css.find(".ambre-input {").expect("the pipe rule");
    let end = css[start..]
        .find("/* Content a11y")
        .map_or(css.len(), |end| start + end);
    let style = document.create_element("style").expect("a style");
    style.set_text_content(Some(&css[start..end]));
    document
        .head()
        .expect("a head")
        .append_child(&style)
        .expect("attached");
}

/// `CHROME-007` and `CHROME-016`: the pipe lands on the point it is given,
/// one line tall, moved by a transform. No offset is written, so the page
/// never reflows under it.
#[wasm_bindgen_test]
fn the_pipe_moves_by_a_transform_to_the_point_it_is_given() {
    let rig = Rig::new();
    load_pipe_rules(&rig.document);
    rig.pipe.set_caret(
        ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(40.0),
            ambre_core::Px::<ambre_core::View>::new(25.0),
        ),
        ambre_core::Px::<ambre_core::View>::new(18.0),
    );
    let style = rig.ta().style();
    assert_eq!(
        style.get_property_value("transform").ok().as_deref(),
        Some("translate(40px, 25px)")
    );
    for offset in ["top", "left", "margin-top", "margin-left"] {
        assert_eq!(style.get_property_value(offset).ok().as_deref(), Some(""));
    }
    let cell = rig.cell.get_bounding_client_rect();
    let at = rig.ta().get_bounding_client_rect();
    assert_eq!(at.left() - cell.left(), 40.0);
    assert_eq!(at.top() - cell.top(), 25.0);
    assert_eq!(at.height(), 18.0);
}

/// `CHROME-059`: under the shell's rules the pipe shows no text, no caret,
/// no background and no selection highlight.
#[wasm_bindgen_test]
fn the_pipe_displays_nothing() {
    let rig = Rig::new();
    load_pipe_rules(&rig.document);
    let window = web_sys::window().expect("a window");
    let clear = Some("rgba(0, 0, 0, 0)");
    let shown = window
        .get_computed_style(rig.ta())
        .ok()
        .flatten()
        .expect("a computed style");
    for property in ["color", "caret-color", "background-color"] {
        assert_eq!(
            shown.get_property_value(property).ok().as_deref(),
            clear,
            "{property}"
        );
    }
    let selection = window
        .get_computed_style_with_pseudo_elt(rig.ta(), "::selection")
        .ok()
        .flatten()
        .expect("the selection style");
    for property in ["color", "background-color"] {
        assert_eq!(
            selection.get_property_value(property).ok().as_deref(),
            clear,
            "::selection {property}"
        );
    }
}
