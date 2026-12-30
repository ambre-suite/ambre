// ambre-app/src/switchboard.rs
// ============================================================================
// The decisions of the switchboard (`ARCH-072`). The switchboard closure in
// `lib.rs` reads the queues, hands each event to this module, and applies
// what this module answers. This module names no DOM, no `web_sys` and no
// signal. So it compiles on the host, and the native tier runs its tests. It
// reads no clock either: the wiring passes each instant, so a test sets it.
//
// The view fan-out holds the senders of the main view and of the embedded
// views. Those are `ambre_bus::conduit` queues, which run on the host as
// well. The decision to defer an event depends on what the queue takes, so
// the fan-out keeps the senders rather than answering a list of sends.
//
// layout-exception: the driver holds `ARCH-072` over this one file by its
// path. A split would carry decisions out of the reach of its ban.
// ============================================================================

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

use ambre_bus::TrashState;
use ambre_bus::conduit::{Sender, TrySendError};
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{
    AuthFailure, DocumentSummary, MemberInfo, RecipientKeys, Request, RestCommand, RestEvent, Role,
};
use ambre_canvas::{PerfPublisher, PerfSnapshot};
use ambre_chrome::{ToastKind, ToastVoice};
use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{
    Authored, Confidential, Credential, DisplayName, Email, FixedBytes, FracMs, Instant,
    InviterPin, OidcState, Opaque, PageLoad, Passphrase, PassphraseWeakness, Payload,
    PlaintextContainer, ProviderUrls, RecoveryWords, Seq, TimeSpan, Validated,
};
use ambre_logic::app::{LogicCommand, UiEvent};

use crate::chrome_status::{Refused, Saves};
use crate::keys_gate::KeysFace;
use crate::tofu::{self, TofuPrompt};
use crate::{ChromeStatus, Hydration};

/// How many events may wait for one view target before the oldest are dropped.
///
/// Each view is pumped once per frame, so a backlog only forms on a burst
/// larger than the queue itself. Past this the client is saturated for good and
/// no amount of memory fixes it. The real answer is the busy signal `BUS-016`
/// prescribes, which lands with its own Story. Until then the bound is what
/// keeps a stalled view from growing without limit, and it says so out loud.
pub(crate) const VIEW_BACKLOG_LIMIT: ambre_core::Bounded<ambre_bus::conduit::ChannelSlots> =
    crate::CHANNEL_CAPACITY;

/// The views a deferred event waits for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Target {
    /// The view of the routed document, on the top-level queue.
    Main,
    /// Every live view of one nested document.
    Child(Id<Document>),
}

/// What one view queue did with an event it was offered.
enum Offer {
    /// The queue took it.
    Taken,
    /// The queue was full, and hands it back.
    Full(UiEvent),
    /// The view is gone, and so is its queue.
    Gone,
}

/// Whether a view still reads its queue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reader {
    /// The view is there, whether or not it read lately.
    Live,
    /// The view dropped its receiver.
    Gone,
}

/// One view's queue, what it could not take yet, and the documents whose
/// events it lost.
///
/// Each view keeps a backlog of its own (`BUS-044`). A backlog shared by two
/// views of one document offers a waiting event to both again. The view that
/// took it the first time would then apply it twice.
struct ViewQueue {
    tx: Sender<UiEvent>,
    /// What the queue refused, oldest first (`BUS-038`).
    backlog: VecDeque<UiEvent>,
    /// The documents an event dropped past the bound belonged to, since the
    /// backlog last drained (`BUS-041`).
    lost: Vec<Id<Document>>,
}

impl ViewQueue {
    fn new(tx: Sender<UiEvent>) -> Self {
        Self {
            tx,
            backlog: VecDeque::new(),
            lost: Vec::new(),
        }
    }

    fn offer(&self, ev: UiEvent) -> Offer {
        match self.tx.try_send(ev) {
            Ok(()) => Offer::Taken,
            Err(TrySendError::Full(ev)) => Offer::Full(ev),
            Err(TrySendError::Disconnected(_)) => Offer::Gone,
        }
    }

    /// Hand `ev` to the view, behind what waits already (`BUS-038`). Reports
    /// whether the view is still there.
    fn send(&mut self, target: Target, ev: UiEvent) -> Reader {
        if !self.backlog.is_empty() {
            self.defer(target, ev);
            return Reader::Live;
        }
        match self.offer(ev) {
            Offer::Taken => Reader::Live,
            Offer::Full(ev) => {
                self.defer(target, ev);
                Reader::Live
            }
            Offer::Gone => Reader::Gone,
        }
    }

    /// Re-offer what waits, oldest first, stopping at the first event the queue
    /// still refuses so the order is kept (`BUS-038`). Reports whether the view
    /// is still there.
    fn flush(&mut self) -> Reader {
        while let Some(ev) = self.backlog.pop_front() {
            match self.offer(ev) {
                Offer::Taken => {}
                Offer::Full(ev) => {
                    self.backlog.push_front(ev);
                    return Reader::Live;
                }
                Offer::Gone => return Reader::Gone,
            }
        }
        Reader::Live
    }

    /// The documents this view lost an event of, once its backlog is empty
    /// again (`BUS-041`). The view reads its queue by then, so the state Logic
    /// answers with reaches it.
    fn caught_up(&mut self) -> Vec<Id<Document>> {
        if self.backlog.is_empty() {
            std::mem::take(&mut self.lost)
        } else {
            Vec::new()
        }
    }

    /// Queue `ev`, oldest first, and say so when the bound forces a drop
    /// (`BUS-039`). The document of the dropped event is kept, so the view can
    /// ask for its whole state once it reads again (`BUS-041`).
    fn defer(&mut self, target: Target, ev: UiEvent) {
        self.backlog.push_back(ev);
        if self.backlog.len() <= usize::try_from(VIEW_BACKLOG_LIMIT.get()).unwrap_or(usize::MAX) {
            return;
        }
        let dropped = self.backlog.pop_front();
        let document = match target {
            Target::Main => dropped.and_then(|ev| ev.routed_document_id()),
            Target::Child(id) => Some(id),
        };
        if let Some(id) = document
            && !self.lost.contains(&id)
        {
            self.lost.push(id);
        }
        match target {
            Target::Main => {
                tracing::error!("main view: backlog full, an event was dropped");
            }
            Target::Child(id) => {
                tracing::error!("embedded document {id}: backlog full, an event was dropped");
            }
        }
    }
}

/// The view fan-out: the one writer on every view queue. It holds the main
/// view's queue, every live view of a nested document, and what each view
/// could not take yet (`BUS-038`, `BUS-039`).
///
/// The child factory registers a view, and the switchboard routes the events.
/// The two share one fan-out behind an `Rc`, on the page's main thread alone.
pub(crate) struct ViewFanOut {
    /// The queue of the routed document's view.
    main: RefCell<ViewQueue>,
    /// The queues of every live child view, by document. A list rather than a
    /// slot -- two embeds of one document are two views (the Toile embeds spec).
    routes: RefCell<HashMap<Id<Document>, Vec<ViewQueue>>>,
}

impl ViewFanOut {
    /// The fan-out over the main view's queue, with no child yet.
    pub(crate) fn new(main: Sender<UiEvent>) -> Self {
        Self {
            main: RefCell::new(ViewQueue::new(main)),
            routes: RefCell::default(),
        }
    }

    /// Add the queue of one more view of `id`.
    pub(crate) fn register(&self, id: Id<Document>, tx: Sender<UiEvent>) {
        self.routes
            .borrow_mut()
            .entry(id)
            .or_default()
            .push(ViewQueue::new(tx));
    }

    /// Fan a nested child's event out to its own view queues, or give the
    /// event back when no child holds a route for its document.
    ///
    /// A child's events must not drive the parent's formula bar, zoom chip or
    /// status band. Only a document that is a live child is diverted. The
    /// top-level document's events, and untagged service events, come back
    /// unchanged.
    pub(crate) fn divert(&self, ev: UiEvent) -> Option<UiEvent> {
        let Some(id) = ev.routed_document_id() else {
            return Some(ev);
        };
        let mut routes = self.routes.borrow_mut();
        let Some(views) = routes.get_mut(&id) else {
            return Some(ev);
        };
        // A gone view gives its slot back. The entry stays even with no view
        // left in it, and that emptiness is what holds the Toile embeds spec,
        // section 3. A child view is dropped the frame its embed leaves the
        // culled set, while its session stays open for the whole close
        // debounce. An event arriving in that window used to find no route and
        // fall through to the board's own stream and chrome mirrors. A Toile
        // nested in a Toile emits exactly the event the parent board would then
        // apply to itself. An empty entry absorbs it instead, and the next view
        // of that document pushes its queue back into the same slot.
        //
        // What is left is a few dozen bytes per document embedded at least once
        // in this session, which nothing reclaims. Bounded by the boards a user
        // opens, and the trade the other way is a delta applied to the wrong
        // document.
        views.retain_mut(|view| view.send(Target::Child(id), ev.clone()) == Reader::Live);
        None
    }

    /// Hand a top-level event to the main view, deferring it behind what its
    /// queue refused before (`BUS-038`, `BUS-039`).
    ///
    /// The old path dropped it: `let _ = view_tx.try_send(ev)` threw away
    /// whatever a full queue refused, with no trace. A burst larger than the
    /// queue left the view behind its own document.
    pub(crate) fn deliver(&self, ev: UiEvent) {
        let mut main = self.main.borrow_mut();
        if main.send(Target::Main, ev) == Reader::Gone {
            // No main view reads any more: nothing waits for it.
            main.backlog.clear();
        }
    }

    /// Re-offer every deferred event, oldest first, and answer the documents
    /// whose views lost an event and read again (`BUS-041`). The switchboard
    /// asks the Logic thread for the whole state of each.
    ///
    /// Each view stops at the first event its queue still refuses, so the
    /// order is kept (`BUS-038`).
    #[must_use = "a view that lost an event stays behind until its document is resent"]
    pub(crate) fn flush(&self) -> Vec<Id<Document>> {
        let mut lost = Vec::new();
        {
            let mut main = self.main.borrow_mut();
            if main.flush() == Reader::Live {
                lost.extend(main.caught_up());
            } else {
                main.backlog.clear();
                main.lost.clear();
            }
        }
        for views in self.routes.borrow_mut().values_mut() {
            views.retain_mut(|view| view.flush() == Reader::Live);
            for view in views.iter_mut() {
                lost.extend(view.caught_up());
            }
        }
        // Two views of one document lost it: one resend serves both.
        let mut resend: Vec<Id<Document>> = Vec::with_capacity(lost.len());
        for id in lost {
            if !resend.contains(&id) {
                resend.push(id);
            }
        }
        resend
    }

    /// How many events wait for `target`, summed over its views.
    #[cfg(test)]
    fn waiting(&self, target: Target) -> usize {
        match target {
            Target::Main => self.main.borrow().backlog.len(),
            Target::Child(id) => self
                .routes
                .borrow()
                .get(&id)
                .map_or(0, |views| views.iter().map(|v| v.backlog.len()).sum()),
        }
    }

    /// Whether no view waits on anything.
    #[cfg(test)]
    fn idle(&self) -> bool {
        self.main.borrow().backlog.is_empty()
            && self
                .routes
                .borrow()
                .values()
                .flatten()
                .all(|view| view.backlog.is_empty())
    }
}

/// What a page boots, as far as the switchboard reads it: a Murmure page asks its
/// channels and their activity once signed in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Page {
    /// A document application, or the launcher's home.
    Document,
    /// The Murmure page.
    Murmure,
}

/// Whether the switchboard asked the document list of this page yet, and
/// whether a list arrived.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Listing {
    #[default]
    Unasked,
    Asked,
    /// A list reached the home: a later failure leaves it (`CHROME-593`).
    Arrived,
}

/// What the switchboard reads of the shell beside the event: the routed document,
/// and the header status as the shell holds it now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    /// The currently routed document, or `None` on the launcher's home.
    pub(crate) current: Option<Id<Document>>,
    /// The header status before the event.
    pub(crate) status: ChromeStatus,
    /// The face the keys gate shows, or `None` while it shows none.
    pub(crate) keys: Option<KeysFace>,
    /// Whether the account face shows its setup or its recovery form.
    pub(crate) account_form: AccountForm,
}

ambre_core::define_flag! {
    /// Whether the account face shows a form that reads a refusal: its setup
    /// or its recovery form.
    pub(crate) enum AccountForm {
        /// No form: the face is closed, or shows no setup and no recovery.
        Hidden,
        /// The setup or the recovery form.
        Shown,
    }
}

/// What the switchboard needs of the Murmure members, to file a fetched key under
/// what it is for.
pub(crate) trait Roster {
    /// The display name of a member this page knows, for the prompt.
    fn member_name(&self, user: Id<User>) -> Option<Validated<DisplayName>>;
    /// The channel `user` is being invited into, taken so that it answers one
    /// fetched key alone. `None` when no invitation waits for that member.
    fn take_invite(&self, user: Id<User>) -> Option<Id<Channel>>;
}

/// A notice the switchboard raises, with its severity.
pub(crate) struct Notice {
    /// The severity, which picks the toast's accent.
    pub(crate) kind: ToastKind,
    /// The words the user reads.
    pub(crate) text: String,
    /// Whether a screen reader announces the toast.
    pub(crate) voice: ToastVoice,
}

/// The error of a create that failed, which a person reads (`BUS-048`).
pub(crate) fn create_failure() -> Notice {
    Notice::new(
        ToastKind::Error,
        ambre_chrome::commands::tr!(
            "The new document could not be saved on this device, so it did not open."
        ),
    )
}

impl Notice {
    fn new(kind: ToastKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            voice: ToastVoice::Announced,
        }
    }

    /// A result the page shows already, said to a screen reader alone
    /// (`CHROME-765`).
    fn spoken(text: impl Into<String>) -> Self {
        Self {
            voice: ToastVoice::Spoken,
            ..Self::new(ToastKind::Success, text)
        }
    }

    /// A notice whose words a live line of the page already announces, so
    /// the toast stays visual alone (`CHROME-136`).
    fn visual(kind: ToastKind, text: impl Into<String>) -> Self {
        Self {
            voice: ToastVoice::Visual,
            ..Self::new(kind, text)
        }
    }
}

/// One decision of the switchboard on a service event. The wiring applies each one
/// in the order the switchboard answers them.
pub(crate) enum Effect<'e> {
    /// Raise a toast.
    Notice(Notice),
    /// The open of the routed document failed for a cause other than a
    /// key no member signed. The shell raises `notice`, or, under a
    /// retention, the card that names the expiry (`CHROME-486`).
    OpenFailed {
        document_id: Id<Document>,
        notice: Notice,
    },
    /// The relay refused a change of the document on the storage cap: the
    /// shell raises the toast that names whose space is full (`CHROME-483`).
    CapRefused(Id<Document>),
    /// Apply the settings of the account: move the theme, and write the boot
    /// hint of the device (`SETTINGS-012`, `SETTINGS-029`).
    ApplySettings(&'e ambre_client_core::UserSettings),
    /// Send a command to the Logic thread through the launcher's outbox.
    Send(LogicCommand),
    /// Send the commands a Murmure page boots with.
    BootMurmure,
    /// The session is ready: show the user and file the session on the
    /// launcher's stores.
    SignedIn {
        user_id: Id<User>,
        display_name: &'e Validated<DisplayName>,
    },
    /// The worker ended the session: once the drafts are written, the page
    /// boots home afresh (`CHROME-108`).
    LeaveSession(crate::keys_gate::Exit),
    /// Subscribe the browser to the push of a closed tab under the relay's
    /// key, once the user allowed notifications (`PUSH-003`).
    SubscribePush(&'e ambre_core::Opaque<ambre_core::PushKeys>),
    /// Send the browser to the provider's address (`CHROME-095`).
    FollowProvider {
        url: &'e Opaque<ProviderUrls>,
        state: &'e Credential<OidcState>,
    },
    /// Replace the landing's document list.
    ShowDocuments(&'e [DocumentSummary], ambre_bus::InstanceLimits),
    /// The listing failed: a home with no list yet shows the failure and
    /// Retry in place of the placeholder rows (`CHROME-587`).
    ListFailed(ambre_core::ApiFailure),
    /// Drop one card from the landing's document list.
    DropDocument(Id<Document>),
    /// Leave the document the view is on for the launcher's home.
    GoHome,
    /// Open the document the launcher asked for: the local store holds its
    /// first state (`BUS-047`).
    OpenCreated {
        doc_type: ambre_bus::DocType,
        document_id: Id<Document>,
    },
    /// The document the launcher asked for was not stored: the launcher
    /// waits for it no more and opens nothing (`BUS-048`).
    ForgetCreate,
    /// Replace the share dialog's member list.
    ShowMembers(&'e [MemberInfo]),
    /// Show the share dialog of `document_id` the invite link pinned to this
    /// inviter, with a copy button (`SYNC-208`, `SYNC-245`). The copy waits
    /// for the user's click: a browser refuses a clipboard write outside a
    /// gesture.
    ShowInviteLink {
        document_id: Id<Document>,
        inviter: FixedBytes<InviterPin>,
    },
    /// Compare a fetched key with the pinned one (`CHROME-050`).
    Classify(TofuPrompt),
    /// Replace the header status.
    Status(ChromeStatus),
    /// Show the link of the session on the home, which opens no document
    /// (`CHROME-528`).
    RelayLink(ambre_core::LinkState),
    /// Show the collaborators of `document_id` in the header (`CHROME-264`).
    ShowPeers {
        document_id: Id<Document>,
        users: &'e [Id<User>],
    },
    /// Show the keys gate on this face: the account's keys are still to open
    /// or to set up (`CHROME-097`, `CHROME-098`).
    AskKeys(KeysFace),
    /// Show on the keys gate who the provider signed in, so the setup asks
    /// nothing the provider already gave (`CHROME-144`).
    Identify {
        display_name: &'e Validated<DisplayName>,
        email: &'e Email,
    },
    /// Say on the sign-in panel what the boot came to (`CHROME-561`,
    /// `CHROME-562`).
    Arrive(crate::keys_gate::Arrival),
    /// A sign-in with no face shown was refused: a provider return did not
    /// finish (`CHROME-560`), and any other sign-in names its failure
    /// (`CHROME-589`).
    SignInRefused(AuthFailure),
    /// Say on the keys gate why the worker refused its passphrase
    /// (`CHROME-131`).
    RefuseKeys(AuthFailure),
    /// Show the recovery words of the account just created, once
    /// (`CHROME-099`).
    ShowWords(&'e Confidential<RecoveryWords>),
    /// The Sync worker refused the setup or the recovery form shown: the
    /// form says why (`CHROME-130`).
    Refused(AuthFailure),
    /// The recovery is done: close the keys face.
    CloseKeys,
    /// The Sync worker drew a passphrase: the form shown writes it into its
    /// fields (`CHROME-594`).
    Offer(&'e Confidential<Passphrase>),
    /// A provider sign-in reclaimed the address of the account: the launcher
    /// names the reclaim (`CHROME-146`).
    AddressReclaimed,
    /// The Sync worker refused the passphrase of a sealed save as weak: the
    /// prompt opens again and says why (`DOCFILE-022`).
    RefuseSeal(PassphraseWeakness),
}

/// The switchboard's own state across frames: the page it runs on, and whether it
/// asked the document list yet.
pub(crate) struct Switchboard {
    page: Page,
    listing: Listing,
    /// The last listing of members the dialog follows, and its document. An
    /// earlier one that answers after it would bring a member back
    /// (`SYNC-406`).
    members: Option<(Id<Document>, Seq<Request>)>,
    /// The documents of the page whose edits do not leave: the routed one,
    /// and those shown inside it (`CHROME-757`).
    unsaved: HashMap<Id<Document>, Saves>,
    /// The routed document those belong to.
    routed: Option<Id<Document>>,
}

impl Switchboard {
    /// The switchboard of a page that boots `page`.
    pub(crate) fn new(page: Page) -> Self {
        Self {
            page,
            listing: Listing::Unasked,
            members: None,
            unsaved: HashMap::new(),
            routed: None,
        }
    }

    /// Whether the header's sync state mirrors the link of `document_id`
    /// (`CHROME-257`).
    ///
    /// A document page mirrors its routed document. A Murmure page routes no
    /// document, so it mirrors every one it opened: one socket carries them
    /// all. A guard on the routed document kept that header offline for good.
    fn mirrors_link_of(&self, shown: Shown, document_id: Id<Document>) -> bool {
        match self.page {
            Page::Document => shown.current == Some(document_id),
            Page::Murmure => true,
        }
    }

    /// What a service event calls for, in the order the wiring applies it.
    ///
    /// A content event calls for nothing here: it goes on to the view. The
    /// answer borrows from `ev`, so the wiring applies it before the event
    /// moves on.
    pub(crate) fn service<'e>(
        &mut self,
        ev: &'e UiEvent,
        shown: Shown,
        roster: &dyn Roster,
    ) -> Vec<Effect<'e>> {
        let mut effects = Vec::new();
        if self.routed != shown.current {
            self.routed = shown.current;
            self.unsaved.clear();
        }
        match ev {
            // Whether the edits leave is a state of the page, not a moment.
            UiEvent::Sending {
                document_id,
                sending,
                role,
            } => match (Saves::of(*sending, *role), self.page) {
                (Saves::Kept, Page::Murmure) => {}
                (_, Page::Murmure) => effects.push(Effect::Notice(channel_unsaved(*sending))),
                (saves, Page::Document) => {
                    self.unsaved.insert(*document_id, saves);
                    effects.push(Effect::Status(ChromeStatus {
                        saves: self.saves(),
                        ..shown.status
                    }));
                }
            },
            // Non-fatal sync warnings surface as a transient warning toast.
            // They never reach the fatal path. The session keeps running and
            // the CRDT reconverges: a dropped/quarantined update is re-fetched
            // via RequestMissing once its parent snapshot lands.
            // A change the cap refused keeps the sync state of its open
            // document at Not saved (`CHROME-482`). One toast names whose
            // space is full (`CHROME-483`).
            UiEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::StorageFull,
            } => {
                if shown.current == Some(*document_id) {
                    effects.push(Effect::Status(ChromeStatus {
                        held: crate::CapHold::Mine,
                        ..shown.status
                    }));
                }
                effects.push(Effect::CapRefused(*document_id));
            }
            UiEvent::SyncWarning { code, .. } => {
                effects.push(Effect::Notice(sync_warning_notice(*code)));
            }
            // The relay moved to a newer wire version: syncing stays off
            // until the page reloads onto the new client (`SYNC-137`).
            UiEvent::UpdateRequired => effects.push(Effect::Notice(Notice::new(
                ToastKind::Warning,
                ambre_chrome::commands::tr!(
                    "A new version of Ambre is available. Reload the page to keep syncing."
                ),
            ))),
            UiEvent::Rest { id, evt } => self.rest((*id, evt), shown, roster, &mut effects),
            UiEvent::SettingsChanged { settings } => effects.push(Effect::ApplySettings(settings)),
            UiEvent::Created {
                document_id,
                doc_type,
            } => effects.push(Effect::OpenCreated {
                doc_type: *doc_type,
                document_id: *document_id,
            }),
            UiEvent::CreateFailed { .. } => {
                effects.push(Effect::ForgetCreate);
                effects.push(Effect::Notice(create_failure()));
            }
            // An unlock, a request or the socket met a key setup still owed:
            // the setup, never an error (`CHROME-098`, `SYNC-134`).
            UiEvent::SetupRequired => effects.push(Effect::AskKeys(KeysFace::SetUp)),
            // A refusal reads where it was asked: on the setup or recovery
            // form of the account face, or else on the gate. The form covers
            // the gate, so a recovery opened from the unlock face reads its
            // refusal on the form (`CHROME-134`). With neither shown, nothing
            // else reads it, so a toast does, in the same words. A refused
            // passphrase raises that toast beside the face too, visual alone.
            // The alert line of the face is its one announcement, so a screen
            // reader does not read the refusal twice (`CHROME-136`).
            UiEvent::AuthError { cause } => {
                let face = match (shown.keys, shown.account_form) {
                    (_, AccountForm::Shown) => Some(Effect::Refused(*cause)),
                    (Some(_), AccountForm::Hidden) => Some(Effect::RefuseKeys(*cause)),
                    (None, AccountForm::Hidden) => None,
                };
                let passphrase =
                    cause.passphrase_verdict() == ambre_bus::PassphraseVerdict::Refused;
                let toast = match (&face, passphrase) {
                    (None, _) => Some(Notice::new(
                        ToastKind::Error,
                        ambre_chrome::commands::failure::auth(cause),
                    )),
                    (Some(_), true) => Some(Notice::visual(
                        ToastKind::Error,
                        ambre_chrome::commands::failure::auth(cause),
                    )),
                    (Some(_), false) => None,
                };
                // With no face shown, a sign-in on its way in was refused: a
                // provider return did not finish (`CHROME-560`).
                let unfaced = face.is_none();
                effects.extend(face);
                effects.extend(toast.map(Effect::Notice));
                if unfaced {
                    effects.push(Effect::SignInRefused(*cause));
                }
            }
            // Chrome status indicator (`-chrome.md` 2.G): mirror the link
            // into the header label (`CHROME-257`). A document page ignores a
            // non-active document (a stale push during a fast doc switch).
            UiEvent::ConnectionStatus {
                document_id,
                connected,
            } if self.mirrors_link_of(shown, *document_id) => {
                effects.push(Effect::Status(ChromeStatus {
                    connected: *connected,
                    ..shown.status
                }));
            }
            // The home reads the link of the session, since it opens no
            // document (`CHROME-528`, `SYNC-337`).
            UiEvent::RelayLink { connected } => effects.push(Effect::RelayLink(*connected)),
            // The collaborators of the document on screen (`CHROME-264`). A
            // newcomer is named from the member list, so the list is read
            // again whenever a collaborator shows.
            UiEvent::Peers { document_id, peers } if shown.current == Some(*document_id) => {
                effects.push(Effect::ShowPeers {
                    document_id: *document_id,
                    users: peers,
                });
                if !peers.is_empty() {
                    effects.push(self.list_members(*document_id));
                }
            }
            // Initial hydration finished: the loading overlay may leave. Guarded
            // on the active document so a late ready for a doc we already left
            // does not clear the new doc's overlay. The open walked the log,
            // so the list is read again: the header then shows the name that
            // walk admits (`CHROME-363`).
            UiEvent::DocumentReady { document_id, .. } if shown.current == Some(*document_id) => {
                self.unsaved.remove(document_id);
                effects.push(Effect::Status(ChromeStatus {
                    saves: self.saves(),
                    hydrating: match shown.status.hydrating {
                        // The view shows what landed, and the route poll
                        // then lowers the screen (`CHROME-673`).
                        Hydration::Hydrating => Hydration::Settling,
                        shown => shown,
                    },
                    refused: shown.status.refused.and_then(Refused::once_open),
                    ..shown.status
                }));
                effects.push(Effect::Send(list_documents()));
            }
            // The open met a document the relay does not hold: a failed open
            // as any other (`CHROME-104`, `CHROME-486`).
            UiEvent::DocumentTrash {
                document_id,
                state: TrashState::Erased,
            } if shown.current == Some(*document_id)
                && shown.status.hydrating == Hydration::Hydrating =>
            {
                let mut status = shown.status;
                if let Some(notice) = status.open_failed(shown.current, *document_id) {
                    effects.push(Effect::Status(status));
                    effects.push(Effect::OpenFailed {
                        document_id: *document_id,
                        notice: Notice::new(ToastKind::Warning, notice),
                    });
                }
            }
            // This build shows nothing of the document, so its page says so in
            // place of the content, until it opens again (`CHROME-756`).
            UiEvent::DocumentRefused {
                document_id,
                refusal,
            } if shown.current == Some(*document_id) => {
                effects.push(Effect::Status(ChromeStatus {
                    // Nothing of it will ever be shown.
                    hydrating: Hydration::Idle,
                    refused: Some(Refused::Schema(*refusal)),
                    ..shown.status
                }));
            }
            // The copy of the device shows it after all, so the card gives way
            // to the loading screen (`CHROME-769`).
            UiEvent::DocumentReopens { document_id } if shown.current == Some(*document_id) => {
                effects.push(Effect::Status(ChromeStatus {
                    hydrating: Hydration::Hydrating,
                    refused: None,
                    ..shown.status
                }));
            }
            // The page of a document in the trash says so in place of the
            // content, until a restore opens it again (`CHROME-662`).
            UiEvent::DocumentTrash { document_id, state }
                if shown.current == Some(*document_id) =>
            {
                let restored = *state == TrashState::Restored;
                effects.push(Effect::Status(ChromeStatus {
                    hydrating: if restored {
                        Hydration::Hydrating
                    } else {
                        Hydration::Idle
                    },
                    gone: (!restored).then_some(*state),
                    refused: shown.status.refused.filter(|_| !restored),
                    ..shown.status
                }));
            }
            // No device of the user followed the link, and it is the one thing
            // that opens the document. A notice would leave, over an empty
            // page that takes letters, so a card says it (`CHROME-763`).
            UiEvent::DocumentOpenFailed {
                document_id,
                cause: ambre_bus::OpenFailure::NeedsLink,
            } => {
                if shown.current == Some(*document_id) {
                    effects.push(Effect::Status(ChromeStatus {
                        hydrating: Hydration::Idle,
                        refused: Some(Refused::NeedsLink),
                        ..shown.status
                    }));
                }
            }
            // The open failed: lower the loading overlay and say why the
            // canvas stays empty (`CHROME-104`).
            UiEvent::DocumentOpenFailed { document_id, cause } => {
                let mut status = shown.status;
                if let Some(notice) = status.open_failed(shown.current, *document_id) {
                    effects.push(Effect::Status(status));
                    // A key no member signed is the relay's fault, so the
                    // notice names a security fault, never a wait (`CHROME-127`).
                    effects.push(match cause {
                        ambre_bus::OpenFailure::KeyUnsigned => Effect::Notice(Notice::new(
                            ToastKind::Error,
                            ambre_chrome::commands::tr!(
                                "Security fault: the relay served a key no member of this \
                             document signed. The document stays closed."
                            ),
                        )),
                        // Under a retention the shell may name an expiry
                        // in place of this notice (`CHROME-486`, `CHROME-487`).
                        ambre_bus::OpenFailure::KeyNotReceived
                        | ambre_bus::OpenFailure::Transient
                        | ambre_bus::OpenFailure::Refused { .. }
                        | ambre_bus::OpenFailure::NeedsLink
                        | ambre_bus::OpenFailure::RootOutsideSpace => Effect::OpenFailed {
                            document_id: *document_id,
                            notice: Notice::new(ToastKind::Warning, notice),
                        },
                    });
                }
            }
            // The relay tells a removed member alone. The open document takes
            // no more edits, so the page says so at once (`CHROME-655`).
            // A document already in the trash was erased instead.
            UiEvent::MemberRevoked { document_id, .. } => {
                if shown.current == Some(*document_id) && shown.status.gone.is_some() {
                    effects.push(Effect::Status(ChromeStatus {
                        gone: Some(TrashState::Erased),
                        ..shown.status
                    }));
                } else if shown.current == Some(*document_id) {
                    effects.push(Effect::Notice(Notice::new(
                        ToastKind::Error,
                        ambre_chrome::commands::tr!(
                            "You no longer have access to this document. It takes no more changes."
                        ),
                    )));
                }
                effects.push(Effect::Send(list_documents()));
            }
            // A document was shared with us: refresh the landing list so it
            // appears without a manual reload, and notify the user.
            // The word of the relay names no space, channel or direct message
            // apart, so one line serves the three (`CHROME-766`).
            UiEvent::DocumentShared { doc_type, .. } => {
                effects.push(Effect::Notice(Notice::new(
                    ToastKind::Info,
                    if *doc_type == ambre_bus::DocType::Murmure {
                        ambre_chrome::commands::tr!("You have a new invitation in Murmure")
                    } else {
                        ambre_chrome::commands::tr!("A document was shared with you")
                    },
                )));
                effects.push(Effect::Send(list_documents()));
            }
            // Relayed service failures (for example unknown invitee) surface as a
            // warning toast so the share action gives feedback.
            // A failed first listing is the home's to show, where the list
            // waits (`CHROME-587`). Once a list arrived, the list stays and a
            // toast names the failure (`CHROME-593`).
            UiEvent::ApiError {
                request: ambre_bus::ApiRequest::ListDocuments,
                failure,
                ..
            } => effects.push(if self.listing == Listing::Arrived {
                Effect::Notice(Notice::new(
                    ToastKind::Warning,
                    ambre_chrome::commands::trf!(
                        "Your documents did not refresh: {}.",
                        ambre_chrome::commands::failure::api(failure)
                    ),
                ))
            } else {
                Effect::ListFailed(*failure)
            }),
            // The region that asked the upload names the file and the cause
            // itself (the Murmure attachments spec).
            UiEvent::ApiError {
                request: ambre_bus::ApiRequest::UploadMedia,
                ..
            } if self.page == Page::Murmure => {}
            // The member list of a channel says in its place that it did not
            // load. The share dialog says nothing, so its own
            // listing falls through to the notice.
            UiEvent::ApiError {
                id: Some(id),
                request: ambre_bus::ApiRequest::ListDocumentMembers,
                ..
            } if self.page == Page::Murmure
                && self.members.is_none_or(|(_, followed)| followed != *id) => {}
            UiEvent::ApiError { failure, .. } => effects.push(Effect::Notice(Notice::new(
                ToastKind::Warning,
                ambre_chrome::commands::failure::api(failure),
            ))),
            // A revocation left members whose key does not read: they lost
            // the document, and the user who revoked reads who (`SYNC-043`).
            UiEvent::KeyNotShared { members, .. } => {
                let names: Vec<&str> = members.iter().map(Validated::as_str).collect();
                effects.push(Effect::Notice(Notice::new(
                    ToastKind::Warning,
                    ambre_chrome::commands::trf!(
                        "The new key could not be shared with {}: their key is unreadable",
                        names.join(", ")
                    ),
                )));
            }
            _ => {}
        }
        effects
    }

    /// What a service answer of the Sync worker calls for.
    fn rest<'e>(
        &mut self,
        (id, evt): (Option<Seq<Request>>, &'e RestEvent),
        shown: Shown,
        roster: &dyn Roster,
        effects: &mut Vec<Effect<'e>>,
    ) {
        match evt {
            // Session bootstrap (dev `?user=` or OIDC): show the user, and
            // request the document list once for the landing overlay.
            RestEvent::SessionReady {
                user_id,
                display_name,
                ..
            } => {
                effects.push(Effect::SignedIn {
                    user_id: *user_id,
                    display_name,
                });
                if self.listing == Listing::Unasked {
                    self.listing = Listing::Asked;
                    effects.push(Effect::Send(list_documents()));
                    // A Murmure page lists its channels and their activity.
                    if self.page == Page::Murmure {
                        effects.push(Effect::BootMurmure);
                    }
                    // The key of the relay, under which the browser subscribes
                    // this device to the push of a closed tab (`PUSH-003`).
                    effects.push(Effect::Send(LogicCommand::Rest {
                        id: ambre_bus::next_request(),
                        cmd: RestCommand::PushKey,
                    }));
                }
            }
            // The worker ended the session and asked the relay to revoke
            // it (`CHROME-107`). The relays deleted the drafts
            // (`ambre-spec-murmure-composer.md`). Once that write has landed, the page boots
            // home afresh and holds nothing of the session (`CHROME-108`).
            // A session the user ended on another device leaves the same way
            // (`SYNC-384`).
            RestEvent::LoggedOut => {
                effects.push(Effect::LeaveSession(crate::keys_gate::Exit::SignedOut));
            }
            RestEvent::AccountDeleted => {
                effects.push(Effect::LeaveSession(crate::keys_gate::Exit::AccountDeleted));
            }
            RestEvent::SessionEnded => {
                effects.push(Effect::LeaveSession(crate::keys_gate::Exit::EndedElsewhere));
            }
            // A relay with push off names no key, and the page asks the
            // browser for no subscription (`PUSH-021`).
            RestEvent::PushKey { key: Some(key) } => effects.push(Effect::SubscribePush(key)),
            RestEvent::PushKey { key: None } => {}
            // The setting holds, and the relay still wakes by the level it kept
            // (`PUSH-031`).
            RestEvent::PushLevelSet {
                outcome: ambre_bus::PushOutcome::Refused,
                ..
            } => effects.push(Effect::Notice(Notice::new(
                ToastKind::Error,
                ambre_chrome::commands::tr!(
                    "The server did not take the new notification level. With every page closed, this channel may still notify you as before."
                ),
            ))),
            // The device keeps no session that opens: the sign-in panel shows
            // (`SRV-323`). A session the relay refused ended on this device
            // (`CHROME-561`); a relay out of reach keeps it (`CHROME-562`).
            RestEvent::NoKeptSession => {
                effects.push(Effect::Arrive(crate::keys_gate::Arrival::SignedOut));
            }
            RestEvent::KeptSessionEnded => {
                effects.push(Effect::Arrive(crate::keys_gate::Arrival::Ended));
            }
            RestEvent::KeptSessionUnreachable => {
                effects.push(Effect::Arrive(crate::keys_gate::Arrival::Unreachable));
            }
            // The Logic thread opens the settings document; no view awaits
            // its name (`SETTINGS-007`).
            RestEvent::SettingsDocumentFound { .. } => {}
            // The provider's address: send the browser there (`CHROME-095`).
            RestEvent::ProviderAddress { url, state } => {
                effects.push(Effect::FollowProvider { url, state });
            }
            // Signed in with the provider: the Sync worker holds the tokens,
            // and the keys are still to open or to set up (`CHROME-096`).
            // The gate names the account the provider vouched for, so a
            // person who signed in with the wrong one sees it (`CHROME-144`).
            RestEvent::ProviderSignedIn {
                display_name,
                email,
                keys_stored,
                ..
            } => {
                effects.push(Effect::Identify {
                    display_name,
                    email,
                });
                effects.push(Effect::AskKeys(KeysFace::after_sign_in(*keys_stored)));
            }
            // The words are shown once, and kept nowhere else (`CHROME-099`).
            RestEvent::AccountCreated { recovery_words } => {
                effects.push(Effect::ShowWords(recovery_words));
            }
            // The form closes; the session of the recovered keys follows
            // and replaces the gate (`SYNC-293`, `CHROME-133`).
            RestEvent::AccountRecovered => effects.push(Effect::CloseKeys),
            RestEvent::PassphraseOffered(passphrase) => effects.push(Effect::Offer(passphrase)),
            // The relay's account answer names a reclaim of the address
            // (`SRV-321`). The launcher says so for the whole session
            // (`CHROME-146`).
            RestEvent::AddressReclaimed => effects.push(Effect::AddressReclaimed),
            // The change form closes and says the new passphrase holds.
            RestEvent::PassphraseChanged => {
                effects.push(Effect::CloseKeys);
                effects.push(Effect::Notice(Notice::new(
                    ToastKind::Success,
                    ambre_chrome::commands::tr!(
                        "Passphrase changed. Unlock with the new one from now on."
                    ),
                )));
            }
            // A seal refused as weak reopens its prompt, which says why
            // (`DOCFILE-022`).
            RestEvent::DocFileSealRefused { weakness } => {
                effects.push(Effect::RefuseSeal(*weakness));
            }
            RestEvent::DocumentList { documents, limits } => {
                self.listing = Listing::Arrived;
                effects.push(Effect::ShowDocuments(documents, *limits));
                // A listing with room under the cap sends the held changes
                // again, so the sync state leaves Not saved (`SYNC-339`).
                if shown.status.held == crate::CapHold::Mine
                    && limits.cap.is_some_and(|space| !space.is_full())
                {
                    effects.push(Effect::Status(ChromeStatus {
                        held: crate::CapHold::Clear,
                        ..shown.status
                    }));
                }
            }
            // A document was renamed or deleted (possibly from the launcher):
            // re-list so the card reflects the new name / disappears. Delete is
            // also removed optimistically by the card; re-listing reconciles.
            RestEvent::DocumentRenamed { .. } | RestEvent::DocumentDeleted { .. } => {
                effects.push(Effect::Send(list_documents()));
            }
            // The user left a document (`SYNC-141`), and the worker has
            // closed it. A view still on it goes back to the launcher, and
            // the list drops its card.
            RestEvent::DocumentLeft { document_id } => {
                effects.push(Effect::DropDocument(*document_id));
                // A listing read before the departure would bring the card
                // back, so a later one takes its place (`SYNC-405`).
                effects.push(Effect::Send(list_documents()));
                if shown.current == Some(*document_id) {
                    effects.push(Effect::GoHome);
                }
            }
            // One message for two causes, and that is the contract rather
            // than laziness. The tag cannot tell a wrong passphrase from a
            // modified file, and a message that named one would be a guess
            // the user trusts (`DOCFILE-016`).
            RestEvent::DocFileOpenFailed => effects.push(Effect::Notice(Notice::new(
                ToastKind::Error,
                ambre_chrome::commands::tr!(
                    "That file did not open. The passphrase may be wrong, \
                 or the file may be damaged."
                ),
            ))),
            // Share dialog: the current member list landed -> render it.
            RestEvent::DocumentMembers {
                document_id,
                members,
            } => {
                if self.follows_members(*document_id, id) {
                    effects.push(Effect::ShowMembers(members));
                }
            }
            // An invite succeeded: confirm and refresh the member list.
            // The invite link pins the inviter, so the invitee's first open
            // checks the log against it (`SYNC-208`).
            RestEvent::InviteSent {
                document_id,
                display_name,
                inviter,
                ..
            } => {
                // A Murmure page binds no document by address: its link is
                // the page itself, whose pin roots every Murmure open of the
                // invitee's session (`SYNC-236`). Its toolbar shows it.
                effects.push(Effect::ShowInviteLink {
                    document_id: *document_id,
                    inviter: *inviter,
                });
                let shown_in = match self.page {
                    Page::Document => ambre_chrome::commands::tr!("the share dialog"),
                    Page::Murmure => {
                        ambre_chrome::commands::tr!("the toolbar")
                    }
                };
                let notice = ambre_chrome::commands::trf!(
                    "Invited {name}. Send them the invite link {shown_in} shows.",
                    name = display_name.as_str(),
                    shown_in = shown_in,
                );
                effects.push(Effect::Notice(Notice::new(ToastKind::Success, notice)));
                effects.push(self.list_members(*document_id));
            }
            // TOFU phase 1 answer: classify the fetched key against the
            // pinned one. Trusted (same key) -> dispatch phase 2 straight away;
            // New (no pin) or Changed (divergence) -> raise the modal prompt.
            RestEvent::InviteeKey {
                document_id,
                user_id,
                display_name,
                email,
                email_proof,
                keys,
                fingerprint,
            } => effects.push(Effect::Classify(TofuPrompt {
                purpose: tofu::Purpose::Invite {
                    document_id: *document_id,
                    email: email.clone(),
                    email_proof: *email_proof,
                },
                user_id: *user_id,
                display_name: Some(display_name.clone()),
                keys: *keys,
                fingerprint: fingerprint.clone(),
                contact: tofu::KeyContact::New,
            })),
            // A member chosen in the Murmure palette, or for an invite into
            // the shown channel. Their key passes the same check before a
            // direct message or the invite wraps a key for them.
            RestEvent::MemberKey {
                user_id,
                keys,
                fingerprint,
            } => {
                let display_name = roster.member_name(*user_id);
                let purpose = match roster.take_invite(*user_id) {
                    Some(channel_id) => tofu::Purpose::Channel { channel_id },
                    None => tofu::Purpose::Direct {
                        channel_id: Id::<Channel>::mint(),
                    },
                };
                effects.push(Effect::Classify(TofuPrompt {
                    purpose,
                    user_id: *user_id,
                    display_name,
                    keys: *keys,
                    fingerprint: fingerprint.clone(),
                    contact: tofu::KeyContact::New,
                }));
            }
            // Revocation done (key rotation complete): confirm and refresh.
            RestEvent::RevocationComplete { document_id } => {
                effects.push(Effect::Notice(Notice::spoken(ambre_chrome::commands::tr!(
                    "Member revoked"
                ))));
                effects.push(self.list_members(*document_id));
            }
            // A role change took effect: refresh the member list.
            RestEvent::MemberRoleUpdated { document_id, .. } => {
                effects.push(self.list_members(*document_id));
            }
            _ => {}
        }
    }

    /// The state of the edits of the page: the one of its documents that asks
    /// the most of the user.
    fn saves(&self) -> Saves {
        self.unsaved.values().copied().max().unwrap_or_default()
    }

    /// The request for the member list of `document_id`, which the dialog then
    /// follows.
    fn list_members(&mut self, document_id: Id<Document>) -> Effect<'static> {
        let id = ambre_bus::next_request();
        self.members = Some((document_id, id));
        Effect::Send(LogicCommand::Rest {
            id,
            cmd: RestCommand::ListDocumentMembers { document_id },
        })
    }

    /// Whether the listing `id` of the members of `document_id` stands: no
    /// later one was followed for that document (`SYNC-406`).
    fn follows_members(&mut self, document_id: Id<Document>, id: Option<Seq<Request>>) -> bool {
        let Some(id) = id else { return true };
        let overtaken = self
            .members
            .is_some_and(|(document, last)| document == document_id && id < last);
        if !overtaken {
            self.members = Some((document_id, id));
        }
        !overtaken
    }
}

/// The request for the user's document list.
pub(crate) fn list_documents() -> LogicCommand {
    LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: RestCommand::ListDocuments,
    }
}

/// What a Murmure page says once as the edits of a channel stop leaving.
fn channel_unsaved(sending: ambre_bus::Sending) -> Notice {
    let words = if sending == ambre_bus::Sending::Stopped {
        ambre_chrome::commands::tr!(
            "The server refused a change of yours. Reload the page before you write again."
        )
    } else {
        ambre_chrome::commands::tr!(
            "Your last changes are kept on this device. Ambre sends them as soon as the server takes them."
        )
    };
    Notice::new(ToastKind::Warning, words)
}

/// The words of a refused settings document, in each interface language
/// (`SETTINGS-050`). They name what happened and what the user does.
const SETTINGS_REFUSED: ambre_chrome::commands::TitleWords = ambre_chrome::commands::words!(
    "Security warning: the server offered settings that are not yours, and Ambre \
         kept yours. If this happens again, tell your administrator."
);

/// Map a `SyncWarningCode` (the closed `ambre-bus` contract) to a user-facing
/// notice. All are non-fatal, and all but an unreadable document correct
/// themselves, so the wording reassures rather than alarms. Exhaustive by
/// design: a new variant is a compile error here until it gets a message.
///
/// A refused settings document is the exception: a sign of attack, so an
/// error toast in the language of the page (`SETTINGS-050`).
fn sync_warning_notice(code: SyncWarningCode) -> Notice {
    let text = match code {
        SyncWarningCode::SettingsRefused => {
            let words = SETTINGS_REFUSED.pick(&ambre_chrome::language());
            return Notice::new(ToastKind::Error, words.into_string());
        }
        SyncWarningCode::StorageFull => ambre_chrome::commands::tr!(
            "Storage full: your change stays on this device until space is freed."
        ),
        SyncWarningCode::QuarantineOverflow => {
            ambre_chrome::commands::tr!(
                "Syncing is catching up - some changes are taking longer to arrive."
            )
        }
        SyncWarningCode::DecryptFailed => {
            ambre_chrome::commands::tr!("A remote change could not be read and was skipped.")
        }
        SyncWarningCode::SignatureRefused => {
            ambre_chrome::commands::tr!(
                "A remote change carried no valid signature and was skipped."
            )
        }
        SyncWarningCode::KeyNotHeld => {
            ambre_chrome::commands::tr!(
                "A remote change uses a key this device does not hold yet and was skipped."
            )
        }
        SyncWarningCode::WriterRefused => {
            ambre_chrome::commands::tr!(
                "A remote change came from someone who may not edit this document and was skipped."
            )
        }
        SyncWarningCode::DocumentUnreadable => {
            ambre_chrome::commands::tr!(
                "Some changes of this document are missing here. Reload the page. If this message comes back, update Ambre on every device."
            )
        }
        SyncWarningCode::LocalStoreFull => {
            ambre_chrome::commands::tr!(
                "This device is out of storage. Editing is paused until your changes are saved."
            )
        }
        SyncWarningCode::UpdateRefused => {
            ambre_chrome::commands::tr!("A change could not be sent: its document is not open.")
        }
        SyncWarningCode::MessageNotSent => {
            ambre_chrome::commands::tr!(
                "A message or a change of yours was not sent: its channel closed too soon. Open the channel and send it again."
            )
        }
        SyncWarningCode::WriterBehindLog => {
            "A member is still writing as if a removal had not happened. A person \
             removed from this document may read those changes."
        }
        SyncWarningCode::LogEntryWithheld => {
            ambre_chrome::commands::tr!(
                "The server may be hiding a change of members from this device. Your new \
             changes stay on this device until the member list shows that change."
            )
        }
    };
    Notice::new(ToastKind::Warning, text)
}

/// Where an event goes once the switchboard has read it.
pub(crate) enum Destination {
    /// The canvas view's stream: content, and everything else.
    View(UiEvent),
    /// A sealed file that came back open (`DOCFILE-014`). What it holds is a
    /// whole plaintext container, so the ordinary open path takes it from
    /// here, and the view reads nothing of it.
    OpenFile(Payload<PlaintextContainer>),
}

/// Where `ev` goes. The event is taken by value, so the bytes of an opened
/// file move into the container with no copy.
pub(crate) fn destination(ev: UiEvent) -> Destination {
    match ev {
        UiEvent::Rest {
            evt: RestEvent::DocFileOpened { plaintext },
            ..
        } => Destination::OpenFile(Payload::<PlaintextContainer>::new(
            plaintext.into_plaintext(),
        )),
        ev => Destination::View(ev),
    }
}

/// The role an event names for the user on a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Access {
    pub(crate) document_id: Id<Document>,
    pub(crate) role: Role,
    came: Came,
}

/// When a role came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// With the list of the documents, so before the open (`BUS-052`).
    Listed,
    /// With the open: nothing the user did depends on it.
    AtOpen,
    /// While the document was open.
    DuringSession,
    /// The document went to the trash, or the user was removed from it. The
    /// page says so in words of its own.
    WithLoss,
}

/// The roles `ev` names.
pub(crate) fn access(ev: &UiEvent) -> Vec<Access> {
    let (document_id, role, came) = match ev {
        UiEvent::Rest {
            evt: RestEvent::DocumentList { documents, .. },
            ..
        } => {
            return documents
                .iter()
                .map(|document| Access {
                    document_id: document.document_id,
                    role: document.role,
                    came: Came::Listed,
                })
                .collect();
        }
        UiEvent::DocumentReady { document_id, role } => (*document_id, *role, Came::AtOpen),
        UiEvent::DocumentRole { document_id, role } => (*document_id, *role, Came::DuringSession),
        // A restore opens the document again, and the open names the role.
        UiEvent::DocumentTrash { document_id, state } if *state != TrashState::Restored => {
            (*document_id, Role::Viewer, Came::WithLoss)
        }
        // The Sync worker says it of this user alone.
        UiEvent::MemberRevoked { document_id, .. } => (*document_id, Role::Viewer, Came::WithLoss),
        _ => return Vec::new(),
    };
    vec![Access {
        document_id,
        role,
        came,
    }]
}

/// The documents whose open named a role. A list may be older than that.
#[derive(Default)]
pub(crate) struct NamedRoles(std::collections::HashSet<Id<Document>>);

impl NamedRoles {
    /// Whether `access` is the last word on the role of its document.
    pub(crate) fn stands(&mut self, access: Access, current: Option<Id<Document>>) -> bool {
        if access.came != Came::Listed {
            self.0.insert(access.document_id);
            return true;
        }
        current != Some(access.document_id) || !self.0.contains(&access.document_id)
    }
}

impl Access {
    /// Whether the user can write the document in view. `None` for another
    /// document, and for one they lost, whose page shows a card of its own.
    pub(crate) fn writing(self, current: Option<Id<Document>>) -> Option<ambre_chrome::Writing> {
        (self.came != Came::WithLoss && current == Some(self.document_id)).then(|| {
            <ambre_chrome::Writing as ambre_core::Flag>::from_bool(self.role.can_write_document())
        })
    }

    /// What the user of the document in view reads when their right to write
    /// changes under them (`BUS-051`).
    pub(crate) fn notice(self, current: Option<Id<Document>>) -> Option<Notice> {
        if self.came != Came::DuringSession || current != Some(self.document_id) {
            return None;
        }
        Some(if self.role.can_write_document() {
            Notice::new(
                ToastKind::Info,
                ambre_chrome::commands::tr!("You can change this document again."),
            )
        } else {
            Notice::new(
                ToastKind::Warning,
                ambre_chrome::commands::tr!(
                    "You can now only read this document. Check your last changes: some may not be saved."
                ),
            )
        })
    }
}

/// Whether the document holds the user's input back: the view's queue, or
/// the launcher's outbox.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Load {
    /// Every command left.
    #[default]
    Current,
    /// A command waits for room on the queue.
    Behind,
}

/// The busy notice: one when the document falls behind, one when it catches
/// up. The view restates its level every frame, so this reads the edge, and
/// the user meets one notice per episode rather than one per frame.
#[derive(Default)]
pub(crate) struct BusyNotice {
    last: Load,
}

impl BusyNotice {
    /// The notice the load of this frame calls for, if it changed.
    pub(crate) fn step(&mut self, load: Load) -> Option<Notice> {
        if load == self.last {
            return None;
        }
        self.last = load;
        Some(match load {
            Load::Behind => Notice::new(
                ToastKind::Warning,
                ambre_chrome::commands::tr!("The document is catching up. Your edit is queued."),
            ),
            Load::Current => Notice::new(
                ToastKind::Info,
                ambre_chrome::commands::tr!("The document is up to date."),
            ),
        })
    }
}

/// What a fetched key leads to once the wiring has read its pin
/// (`CHROME-050`, `CHROME-051`). A trusted key sends its request at once,
/// dated `now`. A new or a changed key asks the user first.
///
/// The wiring reads the pin off the thread and the clock after that read, so
/// the request carries the instant it leaves. `role` is the one an
/// invitation grants.
pub(crate) fn pin_read(
    prompt: TofuPrompt,
    pinned: Option<RecipientKeys>,
    role: Role,
    now: Instant<Authored>,
) -> tofu::Next {
    tofu::classify(prompt, pinned, role, now)
}

/// The shortest span between two perf read-outs of the status bar. The view
/// publishes a snapshot every frame, and a text read-out for a developer
/// needs no more than two a second. The HUD of the frame keeps the same
/// period (`ambre-spec-frame.md`).
pub(crate) const PERF_PERIOD: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(500.0);

/// The cadence of the perf read-out: one snapshot per [`PERF_PERIOD`] at
/// most, on the page clock.
#[derive(Default)]
pub(crate) struct PerfCadence {
    last: Instant<PageLoad>,
}

impl PerfCadence {
    /// The snapshot to show at `now`, or `None` while the last one is fresh.
    ///
    /// The cadence starts at the page load, so the first snapshot shows one
    /// period after it.
    pub(crate) fn step(
        &mut self,
        now: Instant<PageLoad>,
        perf: &PerfPublisher,
    ) -> Option<PerfSnapshot> {
        if now - self.last < PERF_PERIOD {
            return None;
        }
        self.last = now;
        Some(perf.read())
    }
}

/// The switchboard's roster on a Murmure page is the Murmure chrome's own.
#[cfg(target_arch = "wasm32")]
impl Roster for ambre_murmure::chrome::MurmureRelay {
    fn member_name(&self, user: Id<User>) -> Option<Validated<DisplayName>> {
        ambre_murmure::chrome::MurmureRelay::member_name(self, user)
    }

    fn take_invite(&self, user: Id<User>) -> Option<Id<Channel>> {
        ambre_murmure::chrome::MurmureRelay::take_invite(self, user)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "switchboard_tests.rs"]
mod tests;
