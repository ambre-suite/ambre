// ambre-app/src/host/pipe.rs
// ============================================================================
// The listeners on the transparent text pipe: keys, the buffer, the input
// method and the three clipboard events (`ambre-spec-text-input.md`,
// `ambre-spec-clipboard.md`). They reach the host through `PipeHost` alone, so
// a wasm test wires them to a recording host and raises real DOM events.
// ============================================================================

use super::paste::{HeldPastes, PasteRefusal, land_paste};
use super::*;
use ambre_bus::PasteIntake;
use ambre_chrome::commands::ModifierFold;
use ambre_core::Flag as _;

/// Whether the Logic thread answered the last copy the host asked for. Until
/// it does, the view keeps the copy before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CopyAnswer {
    /// The view keeps the last copy, or no copy was asked for.
    #[default]
    Kept,
    /// The payload of the last copy is under way.
    Awaited,
}

/// What the pipe's listeners ask of the host. `FrameHost` is the one
/// production implementation. Nothing here names an application: every call
/// addresses the active view (`UI-THREAD-025`).
pub(crate) trait PipeHost {
    /// Forward an input event to the active view. `Consumed::Yes` when the
    /// view took it, so the listener prevents the browser default.
    fn handle_input(&mut self, ev: &InputEvent) -> Consumed;
    /// Ask the active view for the outcome of a `copy`, or of a `cut`.
    fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome;
    /// Hand a decoded paste to the active view (`UI-THREAD-024`).
    fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, source: PasteSource);
    /// The ownership token of the last copy (`UI-THREAD-007`).
    fn clip_token(&self) -> &ambre_bus::ClipToken;
    /// Take `token` as the ownership token of the copy under way.
    fn renew_clip_token(&mut self, token: ambre_bus::ClipToken);
    /// Whether the Logic thread answered the last copy (`UI-THREAD-084`).
    fn copy_answer(&self) -> CopyAnswer;
    /// What the active view inserts of a paste now.
    fn paste_intake(&self) -> PasteIntake;
    /// The pastes whose clipboard read is under way (`UI-THREAD-083`).
    fn held_pastes(&mut self) -> &mut HeldPastes;
    /// Tell the user why a paste inserted nothing.
    fn refuse_paste(&mut self, refusal: PasteRefusal);
    /// Hand the files of a paste to the active view (`UI-THREAD-092`).
    fn paste_files(&mut self, files: Vec<web_sys::File>);
}

impl PipeHost for FrameHost {
    fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        FrameHost::handle_input(self, ev)
    }

    fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        FrameHost::clipboard_write(self, write)
    }

    fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, source: PasteSource) {
        FrameHost::paste_clipboard(self, blob, source);
    }

    fn clip_token(&self) -> &ambre_bus::ClipToken {
        FrameHost::clip_token(self)
    }

    fn renew_clip_token(&mut self, token: ambre_bus::ClipToken) {
        FrameHost::renew_clip_token(self, token);
    }

    fn copy_answer(&self) -> CopyAnswer {
        FrameHost::copy_answer(self)
    }

    fn paste_intake(&self) -> PasteIntake {
        FrameHost::paste_intake(self)
    }

    fn held_pastes(&mut self) -> &mut HeldPastes {
        FrameHost::held_pastes(self)
    }

    fn refuse_paste(&mut self, refusal: PasteRefusal) {
        FrameHost::refuse_paste(self, refusal);
    }

    fn paste_files(&mut self, files: Vec<web_sys::File>) {
        FrameHost::paste_files(self, files);
    }
}

/// Serve a Paste-button read the shell decoded. The token decides rung 2 as on
/// the `paste` event, and the blob reaches the view by the same call
/// (`UI-THREAD-024`).
pub(crate) fn button_paste<H: PipeHost + ?Sized>(host: &mut H, paste: ClipboardPaste) {
    let source = if paste.token.as_ref() == Some(host.clip_token()) {
        PasteSource::Own
    } else {
        PasteSource::Foreign
    };
    host.paste_clipboard(paste.blob, source);
}

/// Write each half `blob` holds into the data of a copy event.
fn write_blob(data: &web_sys::DataTransfer, blob: &ambre_bus::ClipboardBlob) {
    let _ = data.set_data(ClipboardFormat::PlainText.mime(), &blob.text);
    if let Some(html) = &blob.html {
        let _ = data.set_data(ClipboardFormat::Html.mime(), html);
    }
    if let Some(ambre) = &blob.ambre {
        let _ = data.set_data(ClipboardFormat::Ambre.mime(), &base64_encode(ambre));
    }
}

/// Wire every listener the pipe needs. Keys are heard on `document`, so a
/// navigation key reaches the view while the pipe holds focus. The buffer, the
/// input method and the clipboard are heard on the pipe itself.
#[expect(
    clippy::expect_used,
    reason = "the boot wires the page it was served with, which has no fallback page"
)]
pub(crate) fn wire_pipe<H: PipeHost + 'static>(
    document: &web_sys::Document,
    text_input: &TextInput,
    host: &Rc<RefCell<H>>,
) {
    // The plain-paste chord rides the browser's own `paste` event, which says
    // nothing of the chord that raised it. The keydown notes it, and the
    // `paste` listener that follows reads and clears it (`PROSE-UI-227`).
    let plain_paste = Rc::new(std::cell::Cell::new(false));

    // -- Keyboard input -> view. ----------------------------------------------
    {
        let host_c = Rc::clone(host);
        let plain_c = Rc::clone(&plain_paste);
        // The canvas text pipe: the one editable element whose keydowns the grid
        // owns. Navigation/edit keys ride the document listener even while it is
        // focused, since text itself arrives via the textarea `input` event.
        let pipe = text_input.element().clone();
        let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |event: web_sys::KeyboardEvent| {
                // Ignore keys aimed at any OTHER editable DOM element -- the HTML
                // formula bar input and the dialog fields. Those handle their own
                // keyboard; forwarding them to the grid would double-process the
                // event. A formula-bar Enter would commit the cell, then the grid
                // would commit again and navigate off it (`CHROME-020`).
                if event.target().is_some_and(|t| is_other_editable(&t, &pipe)) {
                    return;
                }
                plain_c.set(
                    event.shift_key()
                        && (event.ctrl_key() || event.meta_key())
                        && ambre_chrome::typed_key(&event).eq_ignore_ascii_case("v"),
                );
                // A key the chord set does not model reaches no view, and
                // keeps its default (`UI-THREAD-028`).
                let Some(key) =
                    ambre_chrome::commands::Key::from_dom(&ambre_chrome::typed_key(&event))
                else {
                    return;
                };
                let consumed = host_c.borrow_mut().handle_input(&InputEvent::Key {
                    key,
                    mods: ambre_chrome::commands::ModifierKeys::NONE
                        .ctrl_if(ambre_chrome::commands::KeyState::from_bool(
                            event.ctrl_key(),
                        ))
                        .alt_if(ambre_chrome::commands::KeyState::from_bool(event.alt_key()))
                        .shift_if(ambre_chrome::commands::KeyState::from_bool(
                            event.shift_key(),
                        ))
                        .meta_if(ambre_chrome::commands::KeyState::from_bool(
                            event.meta_key(),
                        )),
                });
                // A key left unconsumed keeps its default, so its character
                // reaches the buffer (`CHROME-062`).
                if consumed.is_yes() {
                    event.prevent_default();
                }
            },
        );
        document
            .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())
            .expect("add keydown listener");
        cb.forget();
    }

    // -- Key releases -> view. ------------------------------------------------
    // A view that arms a mode on a held key needs the release to disarm it: the
    // board's space-drag is the one today (`TOILE-UI-256`). The release is never
    // consumed, so it reaches whatever else listens.
    {
        let host_c = Rc::clone(host);
        let pipe = text_input.element().clone();
        let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |event: web_sys::KeyboardEvent| {
                if event.target().is_some_and(|t| is_other_editable(&t, &pipe)) {
                    return;
                }
                #[expect(
                    clippy::disallowed_methods,
                    reason = "a release disarms a held key, whoever took it since"
                )]
                let name = event.key();
                if let Some(key) = ambre_chrome::commands::Key::from_dom(&name) {
                    let _ = host_c.borrow_mut().handle_input(&InputEvent::KeyUp { key });
                }
            },
        );
        document
            .add_event_listener_with_callback("keyup", cb.as_ref().unchecked_ref())
            .expect("add keyup listener");
        cb.forget();
    }

    // -- Textarea pipe: committed text + IME composition -> view. -------------
    // `input` fires for latin typing / paste / autocomplete; outside a
    // composition we read the buffer, forward it as `Text`, and clear it so the
    // textarea never accumulates. During a composition the buffer is half-formed,
    // so we skip it and let the composition events drive the preview instead.
    {
        let host_c = Rc::clone(host);
        let composing = text_input.composing();
        let ta = text_input.element().clone();
        let ta_read = ta.clone();
        let cb = Closure::<dyn FnMut(web_sys::InputEvent)>::new(move |_event| {
            if composing.get() == ambre_canvas::Composition::Composing {
                return;
            }
            let value = ta_read.value();
            // The buffer already took the text, so no default is left to
            // prevent, here or in the two composition listeners below.
            if !value.is_empty() {
                let _ = host_c
                    .borrow_mut()
                    .handle_input(&InputEvent::Text { text: value });
                ta_read.set_value("");
            }
        });
        ta.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
            .expect("add input listener");
        cb.forget();
    }

    // -- Clipboard: copy / cut / paste on the focused textarea pipe. -----------
    // The browser maps Ctrl+C / Ctrl+Insert -> `copy`, Ctrl+X / Shift+Del ->
    // `cut`, Ctrl+V / Shift+Insert -> `paste`, so we never decode those chords
    // ourselves: we just service the three clipboard events. `copy`/`cut` write
    // the in-cell text selection or the grid range synchronously into
    // `clipboardData`; `paste` reads it back. A grid range carries two
    // representations: tab-separated text (`text/plain`, for cross-app paste) and
    // a base64 postcard `ClipboardPayload` under a private type
    // (`ambre-spec-clipboard.md`), so a round-trip preserves styles and reindexes
    // formulas.
    {
        let ta = text_input.element().clone();
        for write in [ClipboardWrite::Copy, ClipboardWrite::Cut] {
            let host_e = Rc::clone(host);
            let cb = Closure::<dyn FnMut(web_sys::ClipboardEvent)>::new(
                move |event: web_sys::ClipboardEvent| {
                    let outcome = host_e.borrow_mut().clipboard_write(write);
                    match outcome {
                        // Nothing selected: let the browser default proceed.
                        ambre_bus::CopyOutcome::Nothing => {}
                        // Synchronous in-cell / inline text selection: write it
                        // straight into the event's clipboardData, as before.
                        ambre_bus::CopyOutcome::Text(text) => {
                            if let Some(data) = event.clipboard_data() {
                                let _ = data.set_data(ClipboardFormat::PlainText.mime(), &text);
                                event.prevent_default();
                            }
                        }
                        // An inline selection with its formatting. Everything is
                        // here, so the event carries it whole.
                        ambre_bus::CopyOutcome::Rich(blob) => {
                            if let Some(data) = event.clipboard_data() {
                                write_blob(&data, &blob);
                                event.prevent_default();
                            }
                        }
                        // Authoritative copy: the full payload is built on the Logic
                        // thread and mirrored to the OS clipboard a frame later
                        // (`poll_clipboard` -> `async_write_clipboard`). Until
                        // that write lands, the ownership token written here is
                        // all the clipboard holds (`UI-THREAD-007`). Prevent the
                        // default so the browser does not clobber the clipboard
                        // with the empty textarea (`UI-THREAD-008`).
                        ambre_bus::CopyOutcome::Deferred => {
                            // A page the user pasted into read the last
                            // token, so this copy draws a new one.
                            let token = draw_clip_token();
                            host_e.borrow_mut().renew_clip_token(token.clone());
                            if let Some(data) = event.clipboard_data() {
                                let _ = data
                                    .set_data(ClipboardFormat::AmbreToken.mime(), token.as_str());
                            }
                            event.prevent_default();
                        }
                    }
                },
            );
            ta.add_event_listener_with_callback(
                match write {
                    ClipboardWrite::Copy => "copy",
                    ClipboardWrite::Cut => "cut",
                },
                cb.as_ref().unchecked_ref(),
            )
            .expect("add clipboard listener");
            cb.forget();
        }
    }
    {
        let ta = text_input.element().clone();
        let host_c = Rc::clone(host);
        let plain_c = Rc::clone(&plain_paste);
        let cb = Closure::<dyn FnMut(web_sys::ClipboardEvent)>::new(
            move |event: web_sys::ClipboardEvent| {
                let plain = plain_c.replace(false);
                let Some(data) = event.clipboard_data() else {
                    return;
                };
                // Decode the shared transport blob. That is the opaque Ambre
                // bytes under the private type: app-specific, an internal
                // round-trip. It also carries the `text/plain` mirror, for
                // cross-app use or a browser that dropped the custom type. The
                // view decides which to honor.
                let ambre = data
                    .get_data(ClipboardFormat::Ambre.mime())
                    .ok()
                    .filter(|s| !s.is_empty() && !plain)
                    .and_then(|b64| base64_decode(&b64));
                let text = data
                    .get_data(ClipboardFormat::PlainText.mime())
                    .unwrap_or_default();
                // The formatting another editor wrote, for a view that reads it.
                let html = data
                    .get_data(ClipboardFormat::Html.mime())
                    .ok()
                    .filter(|s| !s.is_empty() && !plain)
                    .map(|html| picture::with_local_pictures(html, &data));
                // Same-tab ownership: the synchronous token is here while no
                // asynchronous write replaced it, and in the HTML after one
                // did (`UI-THREAD-057`). A match means paste our own in-memory
                // copy at full fidelity.
                let marked = html
                    .as_deref()
                    .and_then(ambre_bus::ClipboardBlob::html_token);
                let token_here = data
                    .get_data(ClipboardFormat::AmbreToken.mime())
                    .ok()
                    .and_then(ambre_bus::ClipToken::new);
                let (in_event, in_html) = {
                    let host = host_c.borrow();
                    let token = Some(host.clip_token());
                    (token_here.as_ref() == token, marked.as_ref() == token)
                };
                // The view still keeps the copy before this one, so a paste
                // now would insert the wrong content, or nothing
                // (`UI-THREAD-084`).
                if in_event && host_c.borrow().copy_answer() == CopyAnswer::Awaited {
                    event.prevent_default();
                    host_c
                        .borrow_mut()
                        .refuse_paste(PasteRefusal::CopyUnanswered);
                    return;
                }
                let own_copy = !plain && (in_event || in_html);
                let intake = host_c.borrow().paste_intake();
                // A message composer attaches the files, on the path of a
                // drop. A text beside them wins (`UI-THREAD-092`).
                if intake == PasteIntake::TextOrFiles && !plain {
                    let files = super::paste::pasted_files(&data, &text);
                    if !files.is_empty() {
                        event.prevent_default();
                        host_c.borrow_mut().paste_files(files);
                        return;
                    }
                }
                // The mark of another token is the copy of another Ambre tab.
                // Its private bytes sit under a `web ` type the event cannot
                // see, so the asynchronous API reads them back
                // (`UI-THREAD-054`). The host holds the paste meanwhile, and
                // lands it before the caret moves (`UI-THREAD-083`).
                if marked.is_some()
                    && !own_copy
                    && matches!(intake, PasteIntake::Richest | PasteIntake::NoPicture)
                    && let Some(clipboard) = crate::platform::async_clipboard()
                {
                    event.prevent_default();
                    let carried = Rc::new(ambre_bus::ClipboardBlob {
                        text,
                        html,
                        ambre,
                        form: ambre_core::PasteForm::Rich,
                    });
                    host_c.borrow_mut().held_pastes().hold(Rc::clone(&carried));
                    let read = clipboard.read();
                    let host_a = Rc::clone(&host_c);
                    wasm_bindgen_futures::spawn_local(async move {
                        let read = crate::platform::read_clipboard_blob(read).await;
                        land_paste(&mut *host_a.borrow_mut(), carried, read);
                    });
                    return;
                }
                // A picture with no text beside it but its own name
                // pastes as a page that holds it (`UI-THREAD-090`). Its read
                // is asynchronous, so the paste is held as the one above.
                if ambre.is_none()
                    && !plain
                    && !own_copy
                    && intake == PasteIntake::Richest
                    && let Some(file) = picture::file_of(super::paste::pasted_files(&data, &text))
                {
                    event.prevent_default();
                    let carried = Rc::new(ambre_bus::ClipboardBlob::default());
                    host_c.borrow_mut().held_pastes().hold(Rc::clone(&carried));
                    let host_a = Rc::clone(&host_c);
                    wasm_bindgen_futures::spawn_local(async move {
                        let read = picture::page_of(&file).await.map(|html| {
                            let page = ambre_bus::ClipboardBlob {
                                html: Some(html),
                                ..ambre_bus::ClipboardBlob::default()
                            };
                            (page, None)
                        });
                        land_paste(&mut *host_a.borrow_mut(), carried, read);
                    });
                    return;
                }
                if ambre.is_none() && html.is_none() && text.is_empty() && !own_copy {
                    return;
                }
                // Prevent the native insert (which would also fire `input` and
                // double-paste); route through the host's paste path.
                event.prevent_default();
                host_c.borrow_mut().paste_clipboard(
                    ambre_bus::ClipboardBlob {
                        text,
                        html,
                        ambre,
                        form: if plain {
                            ambre_core::PasteForm::Plain
                        } else {
                            ambre_core::PasteForm::Rich
                        },
                    },
                    if own_copy {
                        PasteSource::Own
                    } else {
                        PasteSource::Foreign
                    },
                );
            },
        );
        ta.add_event_listener_with_callback("paste", cb.as_ref().unchecked_ref())
            .expect("add paste listener");
        cb.forget();
    }

    // compositionstart: enter the composing window (gate the `input` listener).
    {
        let composing = text_input.composing();
        let cb = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(move |_event| {
            composing.set(ambre_canvas::Composition::Composing);
        });
        text_input
            .element()
            .add_event_listener_with_callback("compositionstart", cb.as_ref().unchecked_ref())
            .expect("add compositionstart listener");
        cb.forget();
    }

    // compositionupdate: forward the running preview; canvas renders it styled.
    {
        let host_c = Rc::clone(host);
        let cb = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
            move |event: web_sys::CompositionEvent| {
                let text = event.data().unwrap_or_default();
                let _ = host_c
                    .borrow_mut()
                    .handle_input(&InputEvent::CompositionUpdate { text });
            },
        );
        text_input
            .element()
            .add_event_listener_with_callback("compositionupdate", cb.as_ref().unchecked_ref())
            .expect("add compositionupdate listener");
        cb.forget();
    }

    // compositionend: commit the final text, leave the composing window, clear.
    {
        let host_c = Rc::clone(host);
        let composing = text_input.composing();
        let ta = text_input.element().clone();
        let cb = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(
            move |event: web_sys::CompositionEvent| {
                composing.set(ambre_canvas::Composition::Idle);
                let text = event.data().unwrap_or_default();
                let _ = host_c
                    .borrow_mut()
                    .handle_input(&InputEvent::CompositionEnd { text });
                ta.set_value("");
            },
        );
        text_input
            .element()
            .add_event_listener_with_callback("compositionend", cb.as_ref().unchecked_ref())
            .expect("add compositionend listener");
        cb.forget();
    }
}

// -- Tests (wasm tier) -------------------------------------------------------
// Real DOM events on a real pipe, under headless Chrome. The host is a recorder,
// so each test reads what the listeners asked of it and what they did to the
// event. No GPU, no view, no Logic thread.
/// The unit tests of this module.
#[cfg(test)]
#[path = "pipe_tests.rs"]
mod tests;

/// A clipboard token of 128 bits from `crypto.getRandomValues`
/// (`UI-THREAD-007`, audit `W413`). A tab with no `crypto` draws no secret:
/// it falls back to the bits of `Math.random`, so a paste still finds its
/// own copy.
pub(super) fn draw_clip_token() -> ambre_bus::ClipToken {
    let mut bits = [0_u8; 16];
    let drawn = web_sys::window()
        .and_then(|window| window.crypto().ok())
        .is_some_and(|crypto| crypto.get_random_values_with_u8_array(&mut bits).is_ok());
    if !drawn {
        for byte in &mut bits {
            *byte = (js_sys::Math::random() * 256.0) as u8;
        }
    }
    ambre_bus::ClipToken::draw(bits)
}
