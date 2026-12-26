// ambre-toile/src/chrome/handler.rs
// ============================================================================
// Toile's command handler (`ARCH-018`): what each Toile `StaticKey<Commands>` means.
//
// The shell resolves a trigger to an id and asks here. The panels and dialogs
// Toile owns open from here, through their signals. Every other id goes to the
// canvas view, which resolves it against its own selection (`toile-menus`).
//
// A file reaches the board the same way from the picker and from a drop. Its
// bytes are read off the main thread, then published for the view to import
// (`toile-import-export`). The board decides what it reads, so the shell holds
// no format list.
// ============================================================================

use crate::message::ToileCommand;
use ambre_chrome::{CommandHandler, FileAccept, KeyRoute, Openness, ShellAction, Toasts};
use ambre_commands::ClipboardWrite;
use ambre_core::{Commands, PasteForm, StaticKey};
use ambre_draw::Point;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

use super::find::BoardFind;
use crate::ui::Tool;
use crate::ui::interop::{DroppedFile, IMPORT_ACCEPT, accepts};
use crate::ui::menu;
use crate::ui::menu_bar::{NEW_SLIDE, PRESENT, PRESENT_FROM, PRESENT_VIEW};
use crate::ui::palette::tool_for_command;

use super::{
    EMBED_DOC, EMBED_WEB, FIND, IMPORT_FILE, INSERT_PICTURE, LINK_SET, PALETTE, SAVE_SEALED_FILE,
};
use crate::ui::menu_bar::{ZOOM_FIT, ZOOM_TO_SELECTION};

/// The open state and the typed text of Toile's three choosers: a web embed,
/// a document embed and a link (`TOILE-087`, `TOILE-086`, `toile-links`).
#[derive(Clone, Copy)]
pub struct ToileDialogs {
    /// The web embed dialog is open.
    pub embed_web_open: RwSignal<Openness>,
    /// The address typed into the web embed dialog.
    pub embed_web_text: RwSignal<String>,
    /// Why the typed address was refused, read beside the field.
    pub embed_web_error: RwSignal<Option<crate::message::AddressError>>,
    /// The document embed dialog is open.
    pub embed_doc_open: RwSignal<Openness>,
    /// The link chooser is open.
    pub link_open: RwSignal<Openness>,
    /// The address typed into the link chooser.
    pub link_text: RwSignal<String>,
    /// Why the typed link address was refused.
    pub link_error: RwSignal<Option<crate::message::AddressError>>,
}

impl ToileDialogs {
    /// Every chooser closed and empty.
    pub fn new() -> Self {
        Self {
            embed_web_open: RwSignal::new(Openness::Closed),
            embed_web_text: RwSignal::new(String::new()),
            embed_web_error: RwSignal::new(None),
            embed_doc_open: RwSignal::new(Openness::Closed),
            link_open: RwSignal::new(Openness::Closed),
            link_text: RwSignal::new(String::new()),
            link_error: RwSignal::new(None),
        }
    }
}

impl Default for ToileDialogs {
    fn default() -> Self {
        Self::new()
    }
}

/// The signals Toile's commands act through. Each is `Copy`, so the handler
/// is too.
#[derive(Clone, Copy)]
pub struct ToileHandler {
    /// The find panel.
    pub find: BoardFind,
    /// The tool a chord arms.
    pub tool: RwSignal<Tool>,
    /// The id the canvas view resolves against its selection, next frame.
    pub menu_cmd: RwSignal<Option<StaticKey<Commands>>>,
    /// A file read for the board, which the view imports next frame.
    pub dropped: RwSignal<Option<DroppedFile>>,
    /// Where a refused file is explained.
    pub toasts: Toasts,
    /// The three choosers.
    pub dialogs: ToileDialogs,
    /// The scope of the selection the view publishes. The PNG export reads
    /// whether it is one lone frame (`TOILE-IO-201`).
    pub scope: RwSignal<crate::ui::menu::CtxScope>,
}

impl CommandHandler for ToileHandler {
    type Command = ToileCommand;

    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<ToileCommand>> {
        let dialogs = self.dialogs;
        // The view runs no tool: it reads the one the bar, a key and a row of
        // the palette arm alike (`TOILE-UI-543`).
        if let Some(tool) = tool_for_command(id) {
            self.tool.set(tool);
            return Vec::new();
        }
        match id {
            // The browser holds the clipboard, so an entry takes the path of
            // its key (`TOILE-UI-544`).
            menu::COPY => return vec![ShellAction::Copy(ClipboardWrite::Copy)],
            menu::CUT => return vec![ShellAction::Copy(ClipboardWrite::Cut)],
            menu::PASTE => return vec![ShellAction::Paste(PasteForm::Rich)],
            PALETTE => return vec![ShellAction::OpenPalette],
            SAVE_SEALED_FILE => return vec![ShellAction::OpenSealedSave],
            FIND => self.find.port.open(ambre_chrome::FindMode::Find, None),
            // The file dialog is the board's (`TOILE-IO-020`): the board learns
            // of the file only once its bytes are read.
            IMPORT_FILE => open_picker(Picker::Import, self.dropped, self.toasts),
            // The picture lands as an import does, in the middle of the
            // viewport (`CHROME-290`).
            INSERT_PICTURE => open_picker(Picker::Picture, self.dropped, self.toasts),
            EMBED_WEB => {
                dialogs.embed_web_text.set(String::new());
                dialogs.embed_web_error.set(None);
                dialogs.embed_web_open.set(Openness::Open);
            }
            EMBED_DOC => {
                // A document shared since the landing screen fetched is one the
                // user expects to find here.
                dialogs.embed_doc_open.set(Openness::Open);
                return vec![ShellAction::RefreshDocuments];
            }
            LINK_SET => {
                // The dialog opens on the address the element has.
                let held = self.scope.with_untracked(|s| match &s.marks.link {
                    Some(crate::message::LinkTarget::Url(url)) => url.as_str().to_owned(),
                    _ => String::new(),
                });
                dialogs.link_text.set(held);
                dialogs.link_error.set(None);
                dialogs.link_open.set(Openness::Open);
                // Both lists are read again. A frame may have been added since
                // the panel last read the deck, and a document shared since the
                // landing screen fetched.
                return vec![
                    ShellAction::Send(ToileCommand::ReadDeck),
                    ShellAction::RefreshDocuments,
                ];
            }
            // The rows ask their options first (`CHROME-303`).
            crate::ui::menu_bar::EXPORT_PDF => {
                return vec![ShellAction::AskOptions(crate::ui::menu_bar::pdf_options())];
            }
            crate::ui::menu_bar::EXPORT_PNG => {
                // The view resolves the frame against its selection, as the
                // frame's own entry does (`TOILE-IO-200`). With no lone frame
                // selected, the dialog offers the board alone (`TOILE-IO-201`).
                let menu_cmd = self.menu_cmd;
                let frame = self.scope.with_untracked(|s| s.frame.is_some()).then(|| {
                    Box::new(move || {
                        menu_cmd.set(Some(crate::ui::menu::EXPORT_FRAME_PNG));
                        None
                    }) as Box<dyn Fn() -> Option<ToileCommand>>
                });
                return vec![ShellAction::AskOptions(crate::ui::menu_bar::png_options(
                    frame,
                ))];
            }
            _ => self.menu_cmd.set(Some(id)),
        }
        Vec::new()
    }

    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<ToileCommand> {
        if let Some(tool) = tool_for_command(id) {
            // A bare tool key typed into a text field is a character.
            if target == ambre_chrome::KeyTarget::TextField {
                return KeyRoute::Yield;
            }
            self.tool.set(tool);
            return KeyRoute::Run(Vec::new());
        }
        match id {
            PALETTE => return KeyRoute::Run(vec![ShellAction::OpenPalette]),
            // The chord of Import... opens its picker, as the entry does
            // (`CHROME-304`).
            IMPORT_FILE => return KeyRoute::Run(self.on_command(id)),
            // `Shift+1` typed into a text field is a character. Elsewhere the
            // chord takes the path of the zoom row (`CHROME-387`).
            // `Shift+2` of the zoom to the selection likewise (`CHROME-279`).
            ZOOM_FIT | ZOOM_TO_SELECTION if target == ambre_chrome::KeyTarget::TextField => {
                return KeyRoute::Yield;
            }
            ZOOM_FIT | ZOOM_TO_SELECTION => return KeyRoute::Run(self.on_command(id)),
            // F5 starts the presentation, as the entry of the Ambre menu does,
            // and keeps the browser from reloading the page (`TOILE-UI-437`).
            PRESENT | PRESENT_FROM | PRESENT_VIEW => return KeyRoute::Run(self.on_command(id)),
            // Taken in a text field too, as a slide is added from the title of
            // another. Firefox mutes the tab on a Ctrl+M the page leaves it.
            NEW_SLIDE => return KeyRoute::Run(self.on_command(id)),
            FIND => self.find.port.open(ambre_chrome::FindMode::Find, None),
            // `ToileView::handle_key` decodes every other chord on the canvas.
            _ => {}
        }
        KeyRoute::Run(Vec::new())
    }

    fn find(&self) -> Option<ambre_chrome::FindPort> {
        Some(self.find.port)
    }

    fn on_find(&self, ask: ambre_chrome::FindAsk) -> Option<ToileCommand> {
        self.find.command(ask)
    }

    fn sealed_save(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<ToileCommand> {
        // The passphrase goes into the command and nowhere else (`ARCH-004`).
        Some(ToileCommand::export(
            crate::message::ToileExport::AmbreSealed { passphrase },
        ))
    }
}

/// Bring a file dropped on the canvas onto the board, at the point it landed
/// (`TOILE-IO-020`, `TOILE-IO-023`).
///
/// The drop point stays in CSS pixels, the logical space the canvas view works
/// in, as the pointer path does. The launcher listens on the canvas and reads
/// the point, since the canvas pointer is read there alone (`UI-THREAD-001`).
pub fn import_dropped_file(
    file: web_sys::File,
    at: Point,
    dropped: RwSignal<Option<DroppedFile>>,
    toasts: Toasts,
) {
    read_file_into(file, Some(at), dropped, toasts);
}

/// The two file pickers of the board: every format it imports, or the
/// pictures alone that the creation bar asks for (`CHROME-290`).
#[derive(Clone, Copy)]
enum Picker {
    Import,
    Picture,
}

impl Picker {
    /// The `accept` attribute of the picker, for the call into the DOM. The
    /// picture filter is the one Prose offers, so the two pickers agree.
    const fn accept(self) -> &'static str {
        match self {
            Self::Import => IMPORT_ACCEPT,
            Self::Picture => FileAccept::Picture.as_attr(),
        }
    }
}

/// Open a transient `<input type="file">` for a board import (`TOILE-IO-020`).
/// The picker offers what `picker` names, each one a type the board reads. A
/// file picked this way has no drop point, so the view lands it in the middle
/// of the viewport.
fn open_picker(picker: Picker, dropped: RwSignal<Option<DroppedFile>>, toasts: Toasts) {
    let Some(input) = document()
        .create_element("input")
        .ok()
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    input.set_type("file");
    let _ = input.set_attribute("accept", picker.accept());
    let chooser = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        if let Some(file) = chooser.files().and_then(|fs| fs.get(0)) {
            read_file_into(file, None, dropped, toasts);
        }
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    onchange.forget();
    input.click();
}

/// Read `file` into memory and publish it for the board, or tell the user why
/// not (`TOILE-IO-022`). The check refuses a type no converter reads before it
/// touches the bytes, so a dropped video never costs a copy of itself.
fn read_file_into(
    file: web_sys::File,
    at: Option<Point>,
    dropped: RwSignal<Option<DroppedFile>>,
    toasts: Toasts,
) {
    // The browser leaves the type empty for a format it does not know. Fall
    // back to the extension, all an `.svg` drop carries on some platforms.
    let mut mime = ambre_core::MediaType::new(file.type_());
    if mime.as_str().is_empty() && file.name().to_ascii_lowercase().ends_with(".svg") {
        mime = ambre_core::MediaType::from("image/svg+xml");
    }
    if !accepts(&mime) {
        toasts.warning(ambre_commands::trf!(
            "Ambre cannot bring a {} file onto a board",
            label(&mime)
        ));
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
            Ok(buf) => {
                let bytes = ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    js_sys::Uint8Array::new(&buf).to_vec(),
                );
                dropped.set(Some(DroppedFile { bytes, mime, at }));
            }
            Err(_) => toasts.warning(ambre_commands::tr!("Could not read the file")),
        }
    });
}

/// A media type as a user reads it: the subtype alone (`png`). Failing that, a
/// word for a file whose type the browser could not name.
fn label(mime: &ambre_core::MediaType) -> String {
    match mime.as_str().rsplit('/').next() {
        Some(sub) if !sub.is_empty() => sub.to_owned(),
        _ => "file of that kind".to_owned(),
    }
}
