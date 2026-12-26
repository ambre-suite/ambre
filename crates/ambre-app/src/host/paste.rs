//! The pastes whose clipboard read is under way, and what a paste that
//! cannot be served tells the user (`ambre-spec-clipboard.md`).
//!
//! A `paste` event answers at once in every case but one: the clipboard holds
//! the copy of another Ambre tab. The private bytes of that copy sit under a
//! `web ` type, which the asynchronous read alone surfaces. The view inserts
//! at its own caret, so the caret must stand still until the read answers. An
//! input that moves it lands the held paste first, from the formats the event
//! carried (`UI-THREAD-083`).

use std::rc::Rc;

use ambre_bus::{ClipToken, ClipboardBlob, PasteSource};
use ambre_canvas::InputEvent;

use super::ClipboardPaste;
use super::pipe::{PipeHost, button_paste};

/// What the launcher hands the host for the pastes.
pub struct PasteWiring {
    /// The reads of the Paste button, already decoded by the shell.
    pub(crate) from_button: ambre_bus::conduit::Receiver<ClipboardPaste>,
    /// Where a paste that inserted nothing says why.
    pub(crate) notices: ambre_canvas::NoticePublisher,
    /// Where the files of a paste go, with the region that holds the text
    /// pipe. The page reads them there as it reads a drop.
    pub(crate) files: FileSink,
}

/// What takes the files of a paste.
pub(crate) type FileSink = Rc<dyn Fn(ambre_murmure::Region, Vec<web_sys::File>)>;

/// The files `data` pastes. A text of its own beside them leaves none: a sheet
/// puts a picture of the range beside its cells (`UI-THREAD-092`).
pub(super) fn pasted_files(data: &web_sys::DataTransfer, text: &str) -> Vec<web_sys::File> {
    let files = crate::platform::files_of(data.files());
    if names_alone(&files, text) {
        files
    } else {
        Vec::new()
    }
}

/// Whether `text` holds no text of the user: it is blank, or a file manager
/// wrote the names of `files` in it.
fn names_alone(files: &[web_sys::File], text: &str) -> bool {
    let names_a_file = |line: &str| {
        line.starts_with("file:")
            || files.iter().any(|file| {
                line.strip_suffix(file.name().as_str())
                    .is_some_and(|folder| {
                        matches!(folder.as_bytes().last(), None | Some(b'/' | b'\\'))
                    })
            })
    };
    text.lines()
        .map(str::trim)
        .all(|line| line.is_empty() || names_a_file(line))
}

/// Why a paste inserted nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PasteRefusal {
    /// The Logic thread still builds the copy this tab asked for
    /// (`UI-THREAD-084`).
    CopyUnanswered,
    /// The browser refused the read, and the event carried nothing to insert
    /// in its place (`UI-THREAD-085`).
    Unreadable,
}

impl PasteRefusal {
    /// Raise the toast that says so.
    pub(super) fn publish(self, notices: &ambre_canvas::NoticePublisher) {
        notices.publish(match self {
            Self::CopyUnanswered => ambre_chrome::commands::tr!(
                "The copy is not ready yet. Wait a moment and paste again, or copy again."
            ),
            Self::Unreadable => ambre_chrome::commands::tr!(
                "The browser gave no access to the clipboard, so nothing was pasted."
            ),
        });
    }
}

/// The formats each `paste` event carried, while the read that replaces them
/// is under way. The read names its paste by the shared pointer.
#[derive(Default)]
pub(crate) struct HeldPastes(Vec<Rc<ClipboardBlob>>);

impl HeldPastes {
    /// Hold a paste until its read answers.
    pub(super) fn hold(&mut self, event: Rc<ClipboardBlob>) {
        self.0.push(event);
    }

    /// Take one paste back, or `None` when an input landed it already.
    fn take(&mut self, event: &Rc<ClipboardBlob>) -> Option<Rc<ClipboardBlob>> {
        let at = self.0.iter().position(|held| Rc::ptr_eq(held, event))?;
        Some(self.0.remove(at))
    }

    /// Take every paste the event alone can serve. The copy of a drawing has
    /// no text, so its paste waits for the read.
    fn take_served(&mut self) -> Vec<Rc<ClipboardBlob>> {
        let (served, waiting) = std::mem::take(&mut self.0)
            .into_iter()
            .partition(|event| !event.text.is_empty());
        self.0 = waiting;
        served
    }
}

/// Land each held paste before the view hears `ev`, when `ev` may move the
/// place a paste inserts at (`UI-THREAD-083`). A key release and a pointer
/// that only travels move none.
pub(super) fn settle_before<H: PipeHost + ?Sized>(host: &mut H, ev: &InputEvent) {
    match ev {
        InputEvent::Key { .. }
        | InputEvent::PointerDown { .. }
        | InputEvent::DoubleClick { .. }
        | InputEvent::Text { .. }
        | InputEvent::CompositionUpdate { .. }
        | InputEvent::CompositionEnd { .. } => settle_pastes(host),
        InputEvent::KeyUp { .. }
        | InputEvent::PointerMove { .. }
        | InputEvent::PointerUp { .. }
        | InputEvent::Wheel { .. } => {}
    }
}

/// Land each held paste from the formats its event carried, before the caret
/// moves (`UI-THREAD-083`).
pub(super) fn settle_pastes<H: PipeHost + ?Sized>(host: &mut H) {
    for event in host.held_pastes().take_served() {
        host.paste_clipboard(Rc::unwrap_or_clone(event), PasteSource::Foreign);
    }
}

/// Give up every held paste, as the view is about to show another document.
/// One the event cannot serve is refused aloud (`UI-THREAD-085`).
pub(super) fn abandon_pastes<H: PipeHost + ?Sized>(host: &mut H) {
    settle_pastes(host);
    if !std::mem::take(&mut host.held_pastes().0).is_empty() {
        host.refuse_paste(PasteRefusal::Unreadable);
    }
}

/// Land a held paste once its read answered. A refused read falls back on what
/// the event carried, and says so when that is nothing (`UI-THREAD-085`).
pub(super) fn land_paste<H: PipeHost + ?Sized>(
    host: &mut H,
    event: Rc<ClipboardBlob>,
    read: Option<(ClipboardBlob, Option<ClipToken>)>,
) {
    // An input landed this paste already.
    if host.held_pastes().take(&event).is_none() {
        return;
    }
    match read {
        Some((blob, token)) => button_paste(host, ClipboardPaste { blob, token }),
        None if event.text.is_empty() => host.refuse_paste(PasteRefusal::Unreadable),
        None => host.paste_clipboard(Rc::unwrap_or_clone(event), PasteSource::Foreign),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "paste_tests.rs"]
mod tests;
