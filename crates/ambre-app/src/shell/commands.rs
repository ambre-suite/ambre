// ambre-app/src/shell/commands.rs
// ============================================================================
// The shell's half of the command path (`ARCH-018`).
//
// A toolbar button, a menu entry, the palette and a chord all resolve to a
// `StaticKey<Commands>`. The booted application's handler says what the id means. This
// module only performs the answer. It wraps a command for the routed document,
// opens an overlay the shell owns, drives the clipboard or opens a picker.
// Nothing here matches on an application's id.
// ============================================================================

use ambre_bus::{DocType, Embed};
use ambre_chrome::{CommandHandler, KeyRoute, ShellAction};
use ambre_core::{Commands, StaticKey};
use ambre_draw::Consumed;
use ambre_murmure::chrome::MurmureHandler;
use ambre_prose::chrome::ProseHandler;
use ambre_toile::chrome::ToileHandler;
use ambre_trame::chrome::TrameHandler;

use super::super::*;
use super::app_root::{exec_clipboard, palette_command, read_clipboard, refused_head};
use crate::chrome_status::{Saves, Shows};
use ambre_chrome::{ToastKind, ToastVoice};

/// The booted application's handler. The set is closed, as `AppView`'s is:
/// naming the applications is the launcher's integration.
#[derive(Clone, Copy)]
#[expect(
    clippy::large_enum_variant,
    reason = "one handler lives per page, and each view copies it: a box is not `Copy`"
)]
pub(crate) enum AppHandler {
    Trame(TrameHandler),
    Toile(ToileHandler),
    Prose(ProseHandler),
    Murmure(MurmureHandler),
}

/// The sink of a Murmure page. Its commands address the user's channels,
/// not the routed document, so they go to the Logic thread unchanged, through
/// the launcher's outbox. A refusal there reaches the user through the relay
/// (`BUS-018`).
pub(crate) fn murmure_send(
    to_logic: crate::outbox::ShellOutbox,
) -> Callback<ambre_murmure::message::LogicCommand> {
    Callback::new(move |command: ambre_murmure::message::LogicCommand| {
        // A Murmure command carries no document command, so it retypes as any.
        to_logic.send(command.map(|never| match never {}));
    })
}

/// A handler as the shell drives it. Each application answers in its own
/// command, and the answer is embedded into the sum the Logic thread takes
/// (`BUS-032`). The shell then never names an application's command.
trait EmbeddedHandler {
    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<AppCommand>>;
    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<AppCommand>;
    fn find(&self) -> Option<ambre_chrome::FindPort>;
    fn on_find(&self, ask: ambre_chrome::FindAsk) -> Option<AppCommand>;
    fn sealed_save(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<AppCommand>;
}

impl<H> EmbeddedHandler for H
where
    H: CommandHandler,
    H::Command: 'static,
    AppCommand: Embed<H::Command>,
{
    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<AppCommand>> {
        CommandHandler::on_command(self, id)
            .into_iter()
            .map(|action| action.map(AppCommand::embed))
            .collect()
    }

    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<AppCommand> {
        CommandHandler::on_key(self, id, target).map(AppCommand::embed)
    }

    fn find(&self) -> Option<ambre_chrome::FindPort> {
        CommandHandler::find(self)
    }

    fn on_find(&self, ask: ambre_chrome::FindAsk) -> Option<AppCommand> {
        CommandHandler::on_find(self, ask).map(AppCommand::embed)
    }

    fn sealed_save(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<AppCommand> {
        CommandHandler::sealed_save(self, passphrase).map(AppCommand::embed)
    }
}

impl AppHandler {
    fn get(&self) -> &dyn EmbeddedHandler {
        match self {
            Self::Trame(h) => h,
            Self::Toile(h) => h,
            Self::Prose(h) => h,
            Self::Murmure(h) => h,
        }
    }

    /// The application the handler serves.
    pub(super) fn kind(&self) -> DocType {
        match self {
            Self::Trame(_) => DocType::Trame,
            Self::Toile(_) => DocType::Toile,
            Self::Prose(_) => DocType::Prose,
            Self::Murmure(_) => DocType::Murmure,
        }
    }

    /// Murmure's handler, when a Murmure page is booted.
    pub(crate) fn murmure(&self) -> Option<MurmureHandler> {
        match self {
            Self::Murmure(h) => Some(*h),
            _ => None,
        }
    }

    /// Trame's handler, when a sheet is booted.
    pub(crate) fn trame(&self) -> Option<TrameHandler> {
        match self {
            Self::Trame(h) => Some(*h),
            _ => None,
        }
    }
}

/// Everything the shell needs to perform what a handler answers. Every field
/// is `Send`, so a callback crossing the router's boundary can hold it.
#[derive(Clone)]
pub(crate) struct CommandPath {
    pub(crate) handler: AppHandler,
    pub(crate) current_doc: RwSignal<Option<Id<Document>>>,
    /// What the page offers its user, by their role (`CHROME-696`).
    pub(crate) access: ambre_chrome::PageAccess,
    /// Whether the user may write the document of the page, which the page of
    /// an open version still reads.
    pub(crate) role: RwSignal<ambre_chrome::Writing>,
    /// The version history of the document of the page.
    pub(crate) versions: RwSignal<crate::version_history_form_state::State>,
    /// The last version the canvas showed.
    pub(crate) left_version: StoredValue<Option<Id<Document>>>,
    /// The page, whose life a callback of a notice takes.
    pub(crate) page: leptos::reactive::owner::WeakOwner,
    /// The documents of the user, whose names a copy reads.
    pub(crate) docs: RwSignal<Vec<crate::landing::DocItem>>,
    pub(crate) to_logic: crate::outbox::ShellOutbox,
    /// The canvas, once it runs. Its formula bar goes before a command.
    pub(crate) canvas: StoredValue<Option<crate::host::DocSwitcher>, LocalStorage>,
    pub(crate) clipboard_paste: ambre_bus::conduit::Sender<ClipboardPaste>,
    pub(crate) toasts: Toasts,
    /// Whether the document waits in the trash, and the words of its card.
    pub(crate) chrome_status: RwSignal<ChromeStatus>,
    pub(crate) trash: RwSignal<crate::trash::Trash>,
    /// The last refusal shown, which the next one replaces.
    pub(crate) refusal: StoredValue<Option<ambre_chrome::RaisedToast>>,
    /// The command palette, a shell overlay.
    pub(crate) palette_open: RwSignal<ambre_chrome::Openness>,
    /// The passphrase prompt of a sealed save, a shell overlay.
    pub(crate) seal_open: RwSignal<ambre_chrome::Openness>,
    /// The weakness the Sync worker named for the last sealed save, which the
    /// prompt shows when it opens again (`DOCFILE-022`).
    pub(crate) seal_refusal: RwSignal<Option<ambre_core::PassphraseWeakness>>,
    /// The options an export asks before it writes, a shell overlay
    /// (`CHROME-303`). `None` while no dialog shows.
    pub(crate) options:
        RwSignal<Option<ambre_chrome::commands::options::OptionsAsk<AppCommand>>, LocalStorage>,
}

/// Spend a press that a held key sends again, for a command that one press
/// runs once. A repeat of the copy would cycle its mode. The event loses its
/// default too: the browser holds a command on some chords.
pub(crate) fn spends(id: StaticKey<Commands>, event: &web_sys::KeyboardEvent) -> Consumed {
    let spent = event.repeat()
        && (ambre_prose::ui::commands::format_step(id).is_some()
            || ambre_prose::ui::commands::heading_level(id).is_some()
            || ambre_prose::ui::commands::case_step(id).is_some());
    if spent {
        event.prevent_default();
    }
    Consumed::yes_if(spent)
}

/// What a reader reads when they try to change the document (`BUS-051`).
pub(super) fn read_only_words() -> &'static str {
    ambre_chrome::commands::tr!("You can read this document, not change it.")
}

impl CommandPath {
    /// Take each role `ev` names. Every view writes through one lane, so the
    /// lane learns the role before any view hears of it (`BUS-050`). The page
    /// then shows or hides its controls (`CHROME-699`).
    pub(crate) fn hear_roles(
        &self,
        ev: &ambre_logic::app::UiEvent,
        named: &mut crate::switchboard::NamedRoles,
    ) {
        for access in crate::switchboard::access(ev) {
            let shown = self.current_doc.get_untracked();
            if !named.stands(access, shown) {
                continue;
            }
            let changed = self.to_logic.set_role(access.document_id, access.role);
            if let Some(writing) = access.writing(shown) {
                self.role.set(writing);
                if self.on_canvas() == shown {
                    self.access.set(writing);
                }
            }
            // A card in place of the document says why nothing is written.
            let card = self.chrome_status.with_untracked(|status| status.shows()) == Shows::Card;
            // The notice of edits that stopped says more than the role.
            let stopped = access.role == ambre_core::Role::Viewer
                && self
                    .chrome_status
                    .with_untracked(|status| status.saves >= Saves::Barred);
            if changed
                && !card
                && !stopped
                && let Some(notice) = access.notice(shown)
            {
                self.toasts.raise_once(notice.kind, notice.text);
            }
        }
    }

    /// Refuse the command `id` where the page cannot run it. `true` when the
    /// command stops here. A page that shows a card in place of its document
    /// says the words of that card (`CHROME-685`). The page of a reader says that they can only
    /// read (`CHROME-700`).
    pub(super) fn refuses(&self, id: StaticKey<Commands>) -> bool {
        self.refuses_gone(id) || self.refuses_read_only(id)
    }

    /// Refuse a command the page of a reader does not offer.
    fn refuses_read_only(&self, id: StaticKey<Commands>) -> bool {
        let refused = !untrack(|| self.access.offers(id));
        if refused {
            self.say_read_only();
        }
        refused
    }

    /// Refuse the command `id` where a card stands for the document. The palette
    /// still opens: it lists the rows of the shell too.
    fn refuses_gone(&self, id: StaticKey<Commands>) -> bool {
        let status = self.chrome_status.get_untracked();
        let Some(document_id) = self.current_doc.get_untracked() else {
            return false;
        };
        let words = match (status.gone, status.refused) {
            (Some(state), _) => self
                .trash
                .with_untracked(|trash| trash.refusal(document_id, state)),
            (None, Some(refusal)) => refused_head(refusal),
            (None, None) => return false,
        };
        if palette_command(self.handler.kind()).is_some_and(|palette| palette.id == id) {
            return false;
        }
        // A key held down repeats: one toast stands for all of them.
        if let Some(last) = self.refusal.get_value() {
            last.dismiss();
        }
        let toast = self
            .toasts
            .raise(ToastKind::Warning, ToastVoice::Announced, words);
        self.refusal.set_value(Some(toast));
        true
    }

    /// Run the command `id` from a toolbar, a menu or the palette.
    pub(crate) fn run(&self, id: StaticKey<Commands>) {
        if self.refuses(id) {
            return;
        }
        for action in self.handler.get().on_command(id) {
            self.perform(action);
        }
    }

    /// Run the chord that resolved to `id`. `false` when the key yields to the
    /// focused field, whose default must then stand.
    pub(crate) fn key(&self, id: StaticKey<Commands>, target: ambre_chrome::KeyTarget) -> bool {
        // A field of the chrome keeps its keys, which change no document.
        if target != ambre_chrome::KeyTarget::TextField && self.refuses(id) {
            return true;
        }
        match self.handler.get().on_key(id, target) {
            KeyRoute::Yield => false,
            KeyRoute::Run(actions) => {
                for action in actions {
                    self.perform(action);
                }
                true
            }
        }
    }

    /// The Sync worker refused the passphrase of a sealed save as weak: the
    /// prompt opens again and says why (`DOCFILE-022`).
    pub(crate) fn refuse_seal(&self, weakness: ambre_core::PassphraseWeakness) {
        self.seal_open.set(ambre_chrome::Openness::Open);
        self.seal_refusal.set(Some(weakness));
    }

    /// The find panel of the page, its asks sent as commands of the
    /// application as they come.
    pub(crate) fn find(&self) -> Option<ambre_chrome::FindPort> {
        let port = self.handler.get().find()?;
        let path = self.clone();
        Effect::new(move |_| {
            for ask in port.take() {
                if let Some(command) = path.handler.get().on_find(ask) {
                    path.send(command);
                }
            }
        });
        Some(port)
    }

    /// End the sealed save with the passphrase the prompt collected.
    pub(crate) fn seal(&self, passphrase: ambre_core::Confidential<ambre_core::Passphrase>) {
        if let Some(command) = self.handler.get().sealed_save(passphrase) {
            self.send(command);
        }
    }

    /// Send `command` to the routed document. On the landing route no document
    /// is open, and nothing could receive it. A full queue holds the command
    /// in the launcher's outbox, and a refusal there reaches the user through
    /// the relay (`BUS-011`, `BUS-018`).
    pub(crate) fn send<C>(&self, command: C)
    where
        AppCommand: Embed<C>,
    {
        self.answer(AppCommand::embed(command));
    }

    /// Send the command the options dialog built: the export, embedded in
    /// the sum the Logic thread takes (`CHROME-453`).
    ///
    /// The grid reads the formula bar once per frame. A commit the bar asked
    /// for just before goes first, or a tab switch would carry it to another
    /// sheet (`trame-cell-editing`).
    pub(crate) fn answer(&self, command: AppCommand) {
        let Some(document_id) = self.on_canvas() else {
            return;
        };
        if let Some(canvas) = self.canvas.get_value() {
            canvas.serve_formula_bar();
        }
        self.to_logic.send(LogicCommand::App {
            document_id,
            command,
        });
    }

    fn perform(&self, action: ShellAction<AppCommand>) {
        match action {
            ShellAction::Send(command) => self.send(command),
            ShellAction::OpenPalette => self.palette_open.set(ambre_chrome::Openness::Open),
            ShellAction::OpenSealedSave => self.seal_open.set(ambre_chrome::Openness::Open),
            ShellAction::Copy(write) => exec_clipboard(write),
            ShellAction::CopyText(text) => {
                if let Some(win) = web_sys::window() {
                    let _ = win.navigator().clipboard().write_text(&text);
                }
            }
            ShellAction::CopyAddress { path, said } => {
                crate::host::copy_address(&path, self.toasts, said);
            }
            ShellAction::Paste(form) => {
                read_clipboard(self.clipboard_paste.clone(), self.toasts, form);
            }
            ShellAction::JoinCall { call, channel } => crate::call::join(call, channel),
            ShellAction::Call(verb) => {
                // The call verbs are Murmure's: no other application declares their commands.
                if let Some(murmure) = self.handler.murmure() {
                    super::call_bar::run(verb, murmure.relay);
                }
            }
            ShellAction::RefreshDocuments => {
                self.to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::ListDocuments,
                });
            }
            ShellAction::AskOptions(ask) => self.options.set(Some(ask)),
            ShellAction::PickFile(pick) => {
                let (accept, unreadable) = (pick.accept, pick.unreadable);
                if let Some(take) = self.file_taker(pick) {
                    open_file_picker(accept, unreadable, self.toasts, take);
                }
            }
        }
    }

    /// What sends the file of a picker to the document. The document is the
    /// one open now, not whichever is open once the file is chosen and read.
    fn file_taker(
        &self,
        pick: ambre_chrome::FilePick<AppCommand>,
    ) -> Option<impl Fn(ambre_core::Payload<ambre_client_core::FileBytes>) + Clone + 'static> {
        let document_id = self.on_canvas()?;
        let tx = self.to_logic.clone();
        let read = Rc::new(pick.read);
        Some(move |data| {
            // A full queue holds the file. Past the outbox's bound it is
            // lost, and the relay tells the user to try again.
            tx.send(LogicCommand::App {
                document_id,
                command: read(data),
            });
        })
    }

    /// Give `file` to the command `id`, as if the picker it opens had chosen
    /// it.
    pub(super) fn give_file(&self, id: StaticKey<Commands>, file: &web_sys::File) {
        for action in self.handler.get().on_command(id) {
            let ShellAction::PickFile(pick) = action else {
                continue;
            };
            let (unreadable, toasts, file) = (pick.unreadable, self.toasts, file.clone());
            let Some(take) = self.file_taker(pick) else {
                continue;
            };
            wasm_bindgen_futures::spawn_local(async move {
                match crate::platform::file_bytes(&file).await {
                    Some(data) => take(data),
                    None => toasts.warning(unreadable),
                }
            });
        }
    }
}
