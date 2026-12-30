/// `SETTINGS-054`: a notice of the shell shows in the interface language
/// of the page: a sync warning reads French.
#[test]
fn a_sync_warning_reads_the_interface_language() {
    use ambre_bus::sync_warning::SyncWarningCode;
    use ambre_chrome::commands::{Locale, show_locale};
    show_locale(Locale::Fr);
    let french = super::sync_warning_notice(SyncWarningCode::DecryptFailed).text;
    show_locale(Locale::En);
    let english = super::sync_warning_notice(SyncWarningCode::DecryptFailed).text;
    assert!(french.starts_with("Une modification distante"), "{french}");
    assert!(english.starts_with("A remote change"), "{english}");
}

use super::{
    AccountForm, BusyNotice, Destination, Effect, Load, Notice, Page, PerfCadence, Roster, Shown,
    Switchboard, Target, ViewFanOut, destination, pin_read,
};

/// The bound as the backlog's length reads it.
const VIEW_BACKLOG_LIMIT: usize = super::VIEW_BACKLOG_LIMIT.get() as usize;
use crate::chrome_status::Refused;
use crate::keys_gate::KeysFace;
use crate::tofu::{KeyContact, Next, Purpose, TofuPrompt};
use crate::{ChromeStatus, Hydration};
use ambre_bus::conduit;
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{AuthFailure, TrashState};
use ambre_bus::{Authored, DirectMember, Instant, RecipientKeys};
use ambre_bus::{Confidential, DocType, Plaintext, RestCommand, RestEvent, Role};
use ambre_canvas::{PerfPublisher, PerfSnapshot};
use ambre_chrome::{ToastKind, ToastVoice};
use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{
    Count, Credential, DisplayName, Email, ExchangePublicKey, FixedBytes, KeyFingerprints,
    LinkState, Ms, OidcState, Opaque, PageLoad, ProviderUrls, RecoveryWords, RecoveryWordsRefusal,
    TimeSpan, Validated,
};
use ambre_logic::app::{LogicCommand, UiEvent};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// An event a child's stream carries. Its `connected` flag tells two
/// events apart, so the order they arrive in can be read back.
fn status(document_id: Id<Document>, connected: LinkState) -> UiEvent {
    UiEvent::ConnectionStatus {
        document_id,
        connected,
    }
}

fn connected(ev: UiEvent) -> LinkState {
    match ev {
        UiEvent::ConnectionStatus { connected, .. } => connected,
        _ => panic!("a foreign event reached the child"),
    }
}

/// A queue of `N` slots, so a test fills it with a few events.
fn queue<const N: u32>() -> (conduit::Sender<UiEvent>, conduit::Receiver<UiEvent>) {
    conduit::local::<UiEvent>(ambre_core::Bounded::<conduit::ChannelSlots>::of::<N>())
}

/// A fan-out whose main view is gone, for the tests that read the children.
fn children() -> ViewFanOut {
    ViewFanOut::new(queue::<1>().0)
}

/// The document each event a view queue holds names, oldest first. A test
/// mints one document per event, so the list reads the order back.
fn drain(rx: &conduit::Receiver<UiEvent>) -> Vec<Id<Document>> {
    let mut seen = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        match ev {
            UiEvent::ConnectionStatus { document_id, .. } => seen.push(document_id),
            _ => panic!("a foreign event reached the main view"),
        }
    }
    seen
}

/// Counts the error events while `f` runs.
fn errors_during(f: impl FnOnce()) -> usize {
    let errors = Arc::new(AtomicUsize::new(0));
    let subscriber = tracing_subscriber::layer::SubscriberExt::with(
        tracing_subscriber::registry(),
        Errors(Arc::clone(&errors)),
    );
    tracing::subscriber::with_default(subscriber, f);
    errors.load(Ordering::Relaxed)
}

/// Counts the error events emitted while it is the default subscriber.
struct Errors(Arc<AtomicUsize>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Errors {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if *event.metadata().level() == tracing::Level::ERROR {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The Toile embeds spec, section 5: what a full queue refuses waits, and is re-offered in
/// order and ahead of the fresh stream. A later event never overtakes it.
#[test]
fn a_refused_event_waits_and_arrives_in_order() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (tx, rx) = queue::<1>();
    fan_out.register(doc, tx);

    for link in [
        LinkState::Connected,
        LinkState::Disconnected,
        LinkState::Connected,
    ] {
        assert!(fan_out.divert(status(doc, link)).is_none());
    }
    assert_eq!(
        fan_out.waiting(Target::Child(doc)),
        2,
        "a refused event was dropped"
    );

    let mut seen = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        seen.push(connected(ev));
        assert!(fan_out.flush().is_empty(), "nothing was lost");
    }
    assert_eq!(
        seen,
        [
            LinkState::Connected,
            LinkState::Disconnected,
            LinkState::Connected
        ]
    );
    assert!(fan_out.idle(), "a drained backlog lingers");
}

/// The Toile embeds spec, section 5: a backlog past its bound drops its oldest event, and
/// says so. Nothing is dropped in silence.
#[test]
fn an_overflowing_backlog_says_what_it_dropped() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (tx, _rx) = queue::<1>();
    fan_out.register(doc, tx);
    let errors = errors_during(|| {
        // One taken by the queue, the bound waiting, and two past it.
        for _ in 0..VIEW_BACKLOG_LIMIT + 3 {
            assert!(fan_out.divert(status(doc, LinkState::Connected)).is_none());
        }
    });
    assert_eq!(fan_out.waiting(Target::Child(doc)), VIEW_BACKLOG_LIMIT);
    assert_eq!(errors, 2, "an event was dropped in silence");
}

/// `BUS-038`: what the main view's full queue refuses waits, and a later
/// event never overtakes it.
#[test]
fn a_refused_main_view_event_waits_and_arrives_in_order() {
    let (tx, rx) = queue::<1>();
    let fan_out = ViewFanOut::new(tx);
    let sent: Vec<Id<Document>> = (0..3).map(|_| Id::<Document>::mint()).collect();

    for &doc in &sent {
        fan_out.deliver(status(doc, LinkState::Connected));
    }
    assert_eq!(
        fan_out.waiting(Target::Main),
        2,
        "a refused event was dropped"
    );

    let mut seen = drain(&rx);
    while !fan_out.idle() {
        assert!(fan_out.flush().is_empty(), "nothing was lost");
        seen.extend(drain(&rx));
    }
    assert_eq!(seen, sent);
}

/// `BUS-039`: past its bound the main view's backlog drops its oldest
/// event, and says so once per event. Nothing is dropped in silence.
#[test]
fn an_overflowing_main_view_backlog_says_what_it_dropped() {
    let (tx, rx) = queue::<1>();
    let fan_out = ViewFanOut::new(tx);
    let sent: Vec<Id<Document>> = (0..VIEW_BACKLOG_LIMIT + 3)
        .map(|_| Id::<Document>::mint())
        .collect();

    // One taken by the queue, the bound waiting, and two past it.
    let errors = errors_during(|| {
        for &doc in &sent {
            fan_out.deliver(status(doc, LinkState::Connected));
        }
    });
    assert_eq!(errors, 2, "an event was dropped in silence");

    let mut seen = drain(&rx);
    while !fan_out.idle() {
        let _resent = fan_out.flush();
        seen.extend(drain(&rx));
    }
    // The queue kept the first; the backlog lost the two oldest it held.
    let mut kept = vec![sent[0]];
    kept.extend_from_slice(&sent[3..]);
    assert_eq!(seen, kept);
}

/// `BUS-038`: the next frame's flush hands the main view what waited,
/// before an event that frame delivers.
#[test]
fn the_main_view_backlog_drains_on_the_next_frame() {
    let (tx, rx) = queue::<3>();
    let fan_out = ViewFanOut::new(tx);
    let first: Vec<Id<Document>> = (0..5).map(|_| Id::<Document>::mint()).collect();

    // Frame 1: a burst of five on a queue of three, then the view reads.
    for &doc in &first {
        fan_out.deliver(status(doc, LinkState::Connected));
    }
    assert_eq!(drain(&rx), first[..3]);

    // Frame 2: the flush runs before the fresh stream, as `lib.rs` orders it.
    assert!(fan_out.flush().is_empty(), "nothing was lost");
    assert!(fan_out.idle(), "a drained backlog lingers");
    let fresh = Id::<Document>::mint();
    fan_out.deliver(status(fresh, LinkState::Connected));
    assert_eq!(drain(&rx), [first[3], first[4], fresh]);
}

/// `BUS-040`: each view waits on its own backlog. A full main view leaves a
/// child its events, and a full child leaves the main view its own.
#[test]
fn a_full_view_holds_back_no_other_view() {
    let (main_tx, main_rx) = queue::<1>();
    let fan_out = ViewFanOut::new(main_tx);
    let child = Id::<Document>::mint();
    let (child_tx, child_rx) = queue::<1>();
    fan_out.register(child, child_tx);

    // Fill the main view, and leave one event waiting for it.
    let top: Vec<Id<Document>> = (0..2).map(|_| Id::<Document>::mint()).collect();
    for &doc in &top {
        fan_out.deliver(status(doc, LinkState::Connected));
    }
    assert!(
        fan_out
            .divert(status(child, LinkState::Connected))
            .is_none()
    );
    assert_eq!(
        child_rx.try_recv().map(connected),
        Ok(LinkState::Connected),
        "the main view's backlog held the child back"
    );

    // Fill the child, and leave one event waiting for it.
    for link in [LinkState::Connected, LinkState::Disconnected] {
        assert!(fan_out.divert(status(child, link)).is_none());
    }
    assert_eq!(drain(&main_rx), top[..1]);
    assert!(fan_out.flush().is_empty(), "nothing was lost");
    assert_eq!(
        drain(&main_rx),
        top[1..],
        "the child's backlog held the main view back"
    );
    assert_eq!(
        fan_out.waiting(Target::Child(child)),
        1,
        "the child's refused event was dropped"
    );
}

/// The Toile embeds spec, section 3: a nested document's event stays with its children, even
/// once its last view is gone. The route outlives the view, so the event is
/// absorbed instead of falling through to the board's own stream.
#[test]
fn a_childs_event_never_reaches_the_board() {
    let fan_out = children();
    let child = Id::<Document>::mint();
    let board = Id::<Document>::mint();
    let (tx, rx) = queue::<4>();
    fan_out.register(child, tx);
    assert!(
        fan_out
            .divert(status(board, LinkState::Connected))
            .is_some(),
        "the board's own event was diverted"
    );
    assert!(
        fan_out
            .divert(status(child, LinkState::Connected))
            .is_none()
    );
    assert_eq!(rx.try_recv().map(connected), Ok(LinkState::Connected));

    // The embed leaves the frame: its view, and with it the receiver, drop.
    drop(rx);
    assert!(
        fan_out
            .divert(status(child, LinkState::Connected))
            .is_none()
    );
    assert!(
        fan_out.routes.borrow()[&child].is_empty(),
        "the dead view kept its slot"
    );
    assert!(
        fan_out
            .divert(status(child, LinkState::Disconnected))
            .is_none(),
        "an event of a document with no view fell through to the board"
    );
}

/// The Toile embeds spec, section 3: two embeds of one document are two views, and both see
/// each event of that document.
#[test]
fn two_views_of_one_document_each_take_its_event() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (first, first_rx) = queue::<4>();
    let (second, second_rx) = queue::<4>();
    fan_out.register(doc, first);
    fan_out.register(doc, second);

    assert!(fan_out.divert(status(doc, LinkState::Connected)).is_none());

    assert_eq!(first_rx.try_recv().map(connected), Ok(LinkState::Connected));
    assert_eq!(
        second_rx.try_recv().map(connected),
        Ok(LinkState::Connected),
        "the second registration evicted the first"
    );
}

/// `BUS-044`: the two embeds of one document are two views with a backlog
/// each. The view that took an event the first time is not offered it
/// again when the other one reads.
#[test]
fn two_views_of_one_document_never_take_an_event_twice() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (wide, wide_rx) = queue::<4>();
    let (narrow, narrow_rx) = queue::<1>();
    fan_out.register(doc, wide);
    fan_out.register(doc, narrow);

    for link in [LinkState::Connected, LinkState::Disconnected] {
        assert!(fan_out.divert(status(doc, link)).is_none());
    }
    assert_eq!(fan_out.waiting(Target::Child(doc)), 1);

    let mut narrow_seen = Vec::new();
    while let Ok(ev) = narrow_rx.try_recv() {
        narrow_seen.push(connected(ev));
        assert!(fan_out.flush().is_empty(), "nothing was lost");
    }
    let wide_seen: Vec<LinkState> = std::iter::from_fn(|| wide_rx.try_recv().ok())
        .map(connected)
        .collect();
    let both = [LinkState::Connected, LinkState::Disconnected];
    assert_eq!(wide_seen, both, "the wide view took an event twice");
    assert_eq!(narrow_seen, both);
}

/// `BUS-041`: a main view that lost an event has its document resent once
/// it reads again, and once only. A view that still lags asks nothing yet.
#[test]
fn a_main_view_that_lost_an_event_has_its_document_resent_once_it_reads() {
    let (tx, rx) = queue::<1>();
    let fan_out = ViewFanOut::new(tx);
    let doc = Id::<Document>::mint();
    let errors = errors_during(|| {
        for _ in 0..VIEW_BACKLOG_LIMIT + 2 {
            fan_out.deliver(status(doc, LinkState::Connected));
        }
    });
    assert_eq!(errors, 1, "one event past the bound");
    assert!(
        fan_out.flush().is_empty(),
        "a view that reads nothing was resent its document"
    );

    let mut resent = Vec::new();
    while rx.try_recv().is_ok() {
        resent.extend(fan_out.flush());
    }
    assert!(fan_out.idle());
    assert_eq!(resent, [doc]);
    assert!(fan_out.flush().is_empty(), "the document was resent twice");
}

/// `BUS-041`: an embedded view that lost an event has its document resent
/// once it reads again.
#[test]
fn an_embedded_view_that_lost_an_event_has_its_document_resent_once_it_reads() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (tx, rx) = queue::<1>();
    fan_out.register(doc, tx);
    let errors = errors_during(|| {
        for _ in 0..VIEW_BACKLOG_LIMIT + 2 {
            assert!(fan_out.divert(status(doc, LinkState::Connected)).is_none());
        }
    });
    assert_eq!(errors, 1, "one event past the bound");

    let mut resent = Vec::new();
    while rx.try_recv().is_ok() {
        resent.extend(fan_out.flush());
    }
    assert_eq!(resent, [doc]);
}

/// `BUS-041`: a view gone before it read again asks for nothing.
#[test]
fn a_view_gone_after_a_loss_asks_for_nothing() {
    let fan_out = children();
    let doc = Id::<Document>::mint();
    let (tx, rx) = queue::<1>();
    fan_out.register(doc, tx);
    errors_during(|| {
        for _ in 0..VIEW_BACKLOG_LIMIT + 2 {
            assert!(fan_out.divert(status(doc, LinkState::Connected)).is_none());
        }
    });
    drop(rx);
    assert!(fan_out.flush().is_empty());
    assert!(fan_out.idle(), "a gone view kept its backlog");
}

/// `CHROME-104`: a failed open of the active document lowers its loading
/// screen and raises a notice. A document already left keeps both down.
#[test]
fn a_failed_open_ends_the_loading_screen() {
    let active = Id::<Document>::mint();
    let loading = ChromeStatus {
        hydrating: Hydration::Hydrating,
        connected: LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    };

    let mut left = loading;
    assert_eq!(left.open_failed(Some(active), Id::<Document>::mint()), None);
    assert_eq!(
        left.hydrating,
        Hydration::Hydrating,
        "another document's failure lowered the screen"
    );

    let mut failed = loading;
    assert!(failed.open_failed(Some(active), active).is_some());
    assert_eq!(
        failed.hydrating,
        Hydration::Idle,
        "the loading screen stayed up"
    );
}

/// A roster with one member, who may be waiting for an invitation.
struct Members {
    name: Option<Validated<DisplayName>>,
    invite: Cell<Option<(Id<User>, Id<Channel>)>>,
}

impl Roster for Members {
    fn member_name(&self, _: Id<User>) -> Option<Validated<DisplayName>> {
        self.name.clone()
    }

    fn take_invite(&self, user: Id<User>) -> Option<Id<Channel>> {
        match self.invite.get() {
            Some((invitee, channel)) if invitee == user => {
                self.invite.set(None);
                Some(channel)
            }
            _ => None,
        }
    }
}

/// A roster that knows nobody.
fn nobody() -> Members {
    Members {
        name: None,
        invite: Cell::new(None),
    }
}

fn name(text: &str) -> Validated<DisplayName> {
    Validated::<DisplayName>::parse(text).expect("a display name")
}

fn key(byte: u8) -> FixedBytes<ExchangePublicKey> {
    FixedBytes::from_array([byte; 32])
}

/// The pair of keys of `byte`: the exchange key [`key`], and a signing key
/// that differs from it.
fn keys(byte: u8) -> RecipientKeys {
    RecipientKeys {
        exchange: key(byte),
        signing: FixedBytes::from_array([byte ^ 0x80; 32]),
    }
}

fn rest(evt: RestEvent) -> UiEvent {
    UiEvent::Rest { id: None, evt }
}

/// The shell on `current`, its header still loading and online.
fn on(current: Option<Id<Document>>) -> Shown {
    Shown {
        current,
        keys: None,
        account_form: AccountForm::Hidden,
        status: ChromeStatus {
            hydrating: Hydration::Hydrating,
            connected: LinkState::Connected,
            held: crate::CapHold::Clear,
            gone: None,
            refused: None,
            saves: crate::chrome_status::Saves::Kept,
        },
    }
}

fn member_key(user_id: Id<User>, byte: u8) -> UiEvent {
    rest(RestEvent::MemberKey {
        user_id,
        keys: keys(byte),
        fingerprint: Opaque::<KeyFingerprints>::new("ABCD EFGH"),
    })
}

/// The one prompt the switchboard asks to classify, or a failure naming what
/// it answered instead.
fn classified(effects: Vec<Effect<'_>>) -> TofuPrompt {
    match <[Effect<'_>; 1]>::try_from(effects) {
        Ok([Effect::Classify(prompt)]) => prompt,
        _ => panic!("the key was not handed to the classification alone"),
    }
}

/// The notice of `effect`, as its severity and its words.
fn notice<'a>(effect: &'a Effect<'_>) -> Option<(Tone, &'a str)> {
    match effect {
        Effect::Notice(notice) | Effect::OpenFailed { notice, .. } => {
            Some((tone(notice.kind), notice.text.as_str()))
        }
        _ => None,
    }
}

/// The severity of a notice, in a form a failed assertion prints.
#[derive(Debug, PartialEq, Eq)]
enum Tone {
    Info,
    Success,
    Warning,
    Error,
}

fn tone(kind: ToastKind) -> Tone {
    match kind {
        ToastKind::Info => Tone::Info,
        ToastKind::Success => Tone::Success,
        ToastKind::Warning => Tone::Warning,
        ToastKind::Error => Tone::Error,
    }
}

/// Whether `effect` asks the list of the user's documents.
fn asks_documents(effect: &Effect<'_>) -> bool {
    matches!(
        effect,
        Effect::Send(LogicCommand::Rest {
            cmd: RestCommand::ListDocuments,
            ..
        })
    )
}

/// The document whose member list `effect` asks, if it asks one.
fn asks_members(effect: &Effect<'_>) -> Option<Id<Document>> {
    match effect {
        Effect::Send(LogicCommand::Rest {
            cmd: RestCommand::ListDocumentMembers { document_id },
            ..
        }) => Some(*document_id),
        _ => None,
    }
}

/// The Murmure members spec: a key fetched for a member the user invites
/// into the shown channel goes to that channel. The invitation answers that
/// one key, so the next key of the member opens a direct message.
#[test]
fn a_murmure_member_key_goes_to_the_invitation_then_to_a_direct_message() {
    let user = Id::<User>::mint();
    let channel = Id::<Channel>::mint();
    let roster = Members {
        name: Some(name("Bob")),
        invite: Cell::new(Some((user, channel))),
    };
    let mut switchboard = Switchboard::new(Page::Murmure);

    let ev = member_key(user, 3);
    let prompt = classified(switchboard.service(&ev, on(None), &roster));
    assert_eq!(
        prompt.purpose,
        Purpose::Channel {
            channel_id: channel
        }
    );
    assert_eq!(prompt.user_id, user);
    assert_eq!(prompt.display_name, Some(name("Bob")));
    assert_eq!(prompt.keys, keys(3));
    assert_eq!(prompt.fingerprint.as_str(), "ABCD EFGH");
    assert_eq!(prompt.contact, KeyContact::New);

    let ev = member_key(user, 3);
    let again = classified(switchboard.service(&ev, on(None), &roster));
    assert!(
        matches!(again.purpose, Purpose::Direct { .. }),
        "one invitation answered two keys"
    );
}

/// The Murmure members spec: a key with no invitation waiting opens a
/// direct message of its own, under a fresh channel each time.
#[test]
fn a_murmure_member_key_with_no_invitation_opens_a_direct_message() {
    let user = Id::<User>::mint();
    let mut switchboard = Switchboard::new(Page::Murmure);

    let first = member_key(user, 1);
    let second = member_key(user, 1);
    let first = classified(switchboard.service(&first, on(None), &nobody()));
    let second = classified(switchboard.service(&second, on(None), &nobody()));

    match (first.purpose, second.purpose) {
        (Purpose::Direct { channel_id: a }, Purpose::Direct { channel_id: b }) => {
            assert_ne!(a, b, "two requests shared one channel");
        }
        _ => panic!("a key with no invitation did not open a direct message"),
    }
    assert_eq!(first.display_name, None, "a stranger got a name");
}

/// An invitee's key is classified for its document. With no pin it is a
/// first contact, and with another pin it is a change. Both ask the user.
#[test]
fn an_invitee_key_asks_for_a_first_contact_and_for_a_change() {
    let document_id = Id::<Document>::mint();
    let user_id = Id::<User>::mint();
    let ev = rest(RestEvent::InviteeKey {
        document_id,
        user_id,
        display_name: name("Ada"),
        email: Email::from("ada@test.local"),
        email_proof: ambre_core::EmailProof::Asserted,
        keys: keys(7),
        fingerprint: Opaque::<KeyFingerprints>::new("WXYZ"),
    });
    let prompt = classified(Switchboard::new(Page::Document).service(&ev, on(None), &nobody()));
    assert_eq!(
        prompt.purpose,
        Purpose::Invite {
            document_id,
            email: Email::from("ada@test.local"),
            email_proof: ambre_core::EmailProof::Asserted,
        }
    );
    // `CHROME-138`: the relay's flag reaches the prompt, which names the
    // address unproven before any key is wrapped.
    assert!(prompt.unproven());
    assert_eq!(prompt.display_name, Some(name("Ada")));

    match pin_read(prompt.clone(), None, Role::Editor, AT) {
        Next::Ask(asked) => assert_eq!(asked.contact, KeyContact::New),
        Next::Proceed(sent) => panic!("a key with no pin left with no prompt: {sent:?}"),
    }
    match pin_read(prompt, Some(keys(8)), Role::Editor, AT) {
        Next::Ask(asked) => assert_eq!(asked.contact, KeyContact::Changed),
        Next::Proceed(sent) => panic!("a changed key left with no prompt: {sent:?}"),
    }
}

/// The instant the clock of these tests reads when a request leaves.
const AT: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

/// The pinned key of an invitee sends the invitation with no prompt. It
/// grants the role asked, carries the key the user saw, and leaves at the
/// instant the wiring read (`CHROME-047`, `CHROME-051`).
#[test]
fn a_pinned_invitee_key_invites_at_the_instant_read() {
    let document_id = Id::<Document>::mint();
    let user_id = Id::<User>::mint();
    let ev = rest(RestEvent::InviteeKey {
        document_id,
        user_id,
        display_name: name("Ada"),
        email: Email::from("ada@test.local"),
        email_proof: ambre_core::EmailProof::Asserted,
        keys: keys(7),
        fingerprint: Opaque::<KeyFingerprints>::new("WXYZ"),
    });
    let prompt = classified(Switchboard::new(Page::Document).service(&ev, on(None), &nobody()));
    let Next::Proceed(LogicCommand::Rest {
        cmd:
            RestCommand::InviteToDocument {
                document_id: sent_to,
                invitee,
                role,
                expect_exchange_pub_key,
                now,
                ..
            },
        ..
    }) = pin_read(prompt, Some(keys(7)), Role::Viewer, AT)
    else {
        panic!("a pinned key did not invite");
    };
    assert_eq!(sent_to, document_id);
    assert_eq!(invitee, user_id);
    assert_eq!(role, Role::Viewer);
    assert_eq!(expect_exchange_pub_key, key(7));
    assert_eq!(now, AT, "the invitation is dated by another clock");
}

/// `CHROME-141`, audit `P44`: the relay serves the pinned exchange key of
/// a recipient beside a signing key of its own. The invitation, the
/// invite into a channel and the direct message each ask as for a changed
/// key, and send nothing. The pinned pair alone goes out unasked.
#[test]
fn a_pinned_exchange_key_beside_another_signing_key_asks_as_a_change() {
    let user_id = Id::<User>::mint();
    let channel = Id::<Channel>::mint();
    let swapped = RecipientKeys {
        signing: FixedBytes::from_array([0xEE; 32]),
        ..keys(7)
    };
    let invitee = rest(RestEvent::InviteeKey {
        document_id: Id::<Document>::mint(),
        user_id,
        display_name: name("Ada"),
        email: Email::from("ada@test.local"),
        email_proof: ambre_core::EmailProof::Verified,
        keys: swapped,
        fingerprint: Opaque::<KeyFingerprints>::new("WXYZ"),
    });
    let member = rest(RestEvent::MemberKey {
        user_id,
        keys: swapped,
        fingerprint: Opaque::<KeyFingerprints>::new("WXYZ"),
    });
    let roster = Members {
        name: Some(name("Ada")),
        invite: Cell::new(Some((user_id, channel))),
    };
    let mut murmure = Switchboard::new(Page::Murmure);
    let prompts = [
        classified(Switchboard::new(Page::Document).service(&invitee, on(None), &nobody())),
        classified(murmure.service(&member, on(None), &roster)),
        classified(murmure.service(&member, on(None), &roster)),
    ];
    assert!(matches!(prompts[1].purpose, Purpose::Channel { .. }));
    assert!(matches!(prompts[2].purpose, Purpose::Direct { .. }));
    for prompt in prompts {
        let purpose = prompt.purpose.clone();
        match pin_read(prompt.clone(), Some(keys(7)), Role::Editor, AT) {
            Next::Ask(asked) => assert_eq!(asked.contact, KeyContact::Changed, "{purpose:?}"),
            Next::Proceed(sent) => panic!("a swapped signing key left: {sent:?}"),
        }
        assert!(
            matches!(
                pin_read(prompt, Some(swapped), Role::Editor, AT),
                Next::Proceed(_)
            ),
            "the pinned pair asked again for {purpose:?}"
        );
    }
}

/// The pinned key of a Murmure member opens the direct message of the two
/// at the instant read. A later clock dates the same request later, so the
/// instant comes from the wiring and from no clock of its own.
#[test]
fn a_pinned_member_key_opens_the_direct_message_at_the_instant_read() {
    let user_id = Id::<User>::mint();
    let prompt = classified(Switchboard::new(Page::Murmure).service(
        &member_key(user_id, 5),
        on(None),
        &nobody(),
    ));
    let later = AT.plus(TimeSpan::<Ms>::new(60_000));
    for at in [AT, later] {
        let Next::Proceed(LogicCommand::OpenDirectMessage { draft, now }) =
            pin_read(prompt.clone(), Some(keys(5)), Role::Editor, at)
        else {
            panic!("a pinned member key did not open the direct message");
        };
        assert_eq!(now, at);
        assert_eq!(
            draft.members,
            vec![DirectMember {
                user_id,
                exchange_pub_key: key(5),
            }]
        );
    }
}

/// The perf read-out shows one snapshot per period at most, on the page
/// clock the wiring reads. The first one waits a period from the page
/// load, and a frame inside the period shows nothing.
#[test]
fn the_perf_read_out_shows_one_snapshot_per_period() {
    let perf = PerfPublisher::new();
    let mut cadence = PerfCadence::default();
    let at = |ms: f64| Instant::<PageLoad>::new(ms);
    let shown = |snapshot: Option<PerfSnapshot>| snapshot.map(|s| s.cells_drawn);

    perf.publish(drawn(1));
    assert_eq!(
        shown(cadence.step(at(16.0), &perf)),
        None,
        "shown before a period"
    );
    assert_eq!(shown(cadence.step(at(500.0), &perf)), Some(Count::new(1)));
    perf.publish(drawn(2));
    assert_eq!(
        shown(cadence.step(at(999.0), &perf)),
        None,
        "shown twice in a period"
    );
    assert_eq!(shown(cadence.step(at(1_000.0), &perf)), Some(Count::new(2)));
    // A frame late by a whole period shows once, and the period restarts there.
    assert_eq!(shown(cadence.step(at(2_700.0), &perf)), Some(Count::new(2)));
    assert_eq!(shown(cadence.step(at(3_100.0), &perf)), None);
    assert_eq!(shown(cadence.step(at(3_200.0), &perf)), Some(Count::new(2)));
}

/// A snapshot that counts `cells` drawn cells, so two read apart.
fn drawn(cells: u32) -> PerfSnapshot {
    PerfSnapshot {
        cells_drawn: Count::new(cells),
        ..PerfSnapshot::default()
    }
}

/// The passphrase the Sync worker drew reaches the form alone, and
/// redacted in any log line (`CHROME-594`).
#[test]
fn an_offered_passphrase_reaches_the_form_alone() {
    let mut switchboard = Switchboard::new(Page::Document);
    let offered = rest(RestEvent::PassphraseOffered(Confidential::<
        ambre_core::Passphrase,
    >::new(
        "abandon art".to_owned()
    )));
    match switchboard
        .service(&offered, on(None), &nobody())
        .as_slice()
    {
        [Effect::Offer(offer)] => {
            assert_eq!(format!("{offer:?}"), "Passphrase(Secret([REDACTED]))");
        }
        _ => panic!("the offer did not reach the form alone"),
    }
}

/// The words of the account just created reach the keys face alone, and
/// a refusal of the Sync worker reaches the form (`CHROME-099`,
/// `CHROME-130`). A form over the gate reads it too (`CHROME-134`).
#[test]
fn the_words_and_a_refusal_reach_the_keys_face() {
    let mut switchboard = Switchboard::new(Page::Document);
    let created = rest(RestEvent::AccountCreated {
        recovery_words: Confidential::<RecoveryWords>::new("abandon art".to_owned()),
    });
    let effects = switchboard.service(&created, on(None), &nobody());
    match effects.as_slice() {
        // The words reach the face redacted in any log line.
        [Effect::ShowWords(words)] => {
            assert_eq!(format!("{words:?}"), "RecoveryWords(Secret([REDACTED]))");
        }
        _ => panic!("the words did not reach the keys face alone"),
    }

    let cause = AuthFailure::BadRecoveryWords(RecoveryWordsRefusal::BadChecksum);
    let refused = UiEvent::AuthError { cause };
    let form = Shown {
        account_form: AccountForm::Shown,
        ..on(None)
    };
    let effects = switchboard.service(&refused, form, &nobody());
    assert!(matches!(effects.as_slice(), [Effect::Refused(shown)] if *shown == cause));

    // `CHROME-134`: the recovery form opened from the unlock face covers
    // the gate, and reads the refusal in its place.
    let over_the_gate = Shown {
        keys: Some(KeysFace::Unlock),
        account_form: AccountForm::Shown,
        ..on(None)
    };
    let effects = switchboard.service(&refused, over_the_gate, &nobody());
    assert!(matches!(effects.as_slice(), [Effect::Refused(shown)] if *shown == cause));

    let recovered = rest(RestEvent::AccountRecovered);
    let effects = switchboard.service(&recovered, on(None), &nobody());
    assert!(matches!(effects.as_slice(), [Effect::CloseKeys]));
}

/// `CHROME-146`: the reclaim the Sync worker tells reaches the launcher
/// alone. It raises no toast and asks nothing of the relay.
#[test]
fn a_reclaimed_address_reaches_the_launcher() {
    let mut switchboard = Switchboard::new(Page::Document);
    let reclaimed = rest(RestEvent::AddressReclaimed);
    let effects = switchboard.service(&reclaimed, on(None), &nobody());
    assert!(
        matches!(effects.as_slice(), [Effect::AddressReclaimed]),
        "the reclaim did not reach the launcher alone"
    );
}

/// `CHROME-528`: the link of the session reaches the home as the worker
/// reported it, on a document page and a Murmure page alike. It changes
/// no header status: the routed document's own link does that.
#[test]
fn the_link_of_the_session_reaches_the_home() {
    for page in [Page::Document, Page::Murmure] {
        let mut switchboard = Switchboard::new(page);
        for link in [LinkState::Disconnected, LinkState::Connected] {
            let reported = UiEvent::RelayLink { connected: link };
            let effects = switchboard.service(&reported, on(None), &nobody());
            assert!(
                matches!(effects.as_slice(), [Effect::RelayLink(shown)] if *shown == link),
                "the link did not reach the home alone"
            );
        }
    }
}

/// A Murmure page asks its channels once signed in, after the document
/// list. A second session event shows the user again and asks nothing.
#[test]
fn a_murmure_page_boots_once_signed_in() {
    let user_id = Id::<User>::mint();
    let ev = rest(RestEvent::SessionReady {
        user_id,
        display_name: name("Eve"),
        email: Email::from("eve@test.local"),
    });
    let mut switchboard = Switchboard::new(Page::Murmure);

    let first = switchboard.service(&ev, on(None), &nobody());
    assert_eq!(first.len(), 4);
    match first.first() {
        Some(Effect::SignedIn {
            user_id: shown,
            display_name,
        }) => {
            assert_eq!(*shown, user_id);
            assert_eq!(display_name.as_str(), "Eve");
        }
        _ => panic!("the session did not show its user first"),
    }
    assert!(first.get(1).is_some_and(asks_documents));
    assert!(matches!(first.get(2), Some(Effect::BootMurmure)));
    assert!(matches!(
        first.get(3),
        Some(Effect::Send(LogicCommand::Rest {
            cmd: RestCommand::PushKey,
            ..
        }))
    ));

    let again = switchboard.service(&ev, on(None), &nobody());
    assert!(
        matches!(again.as_slice(), [Effect::SignedIn { .. }]),
        "a second session event asked again"
    );

    let document_page = Switchboard::new(Page::Document).service(&ev, on(None), &nobody());
    assert!(
        !document_page
            .iter()
            .any(|effect| matches!(effect, Effect::BootMurmure)),
        "a document page booted Murmure"
    );
}

/// The collaborators of the routed document reach the header, and the
/// member list that names them is read again. Those of another document
/// reach nothing (`CHROME-264`).
#[test]
fn the_collaborators_of_the_routed_document_reach_the_header() {
    let routed = Id::<Document>::mint();
    let other = Id::<Document>::mint();
    let bruno = Id::<User>::mint();
    let mut switchboard = Switchboard::new(Page::Document);
    let peers = |document_id| UiEvent::Peers {
        document_id,
        peers: vec![bruno],
    };
    let ev = peers(routed);
    let effects = switchboard.service(&ev, on(Some(routed)), &nobody());
    assert!(matches!(
        effects.first(),
        Some(Effect::ShowPeers { document_id, users }) if *document_id == routed && *users == [bruno]
    ));
    assert!(matches!(
        effects.get(1),
        Some(Effect::Send(LogicCommand::Rest {
            cmd: RestCommand::ListDocumentMembers { document_id },
            ..
        })) if *document_id == routed
    ));
    let ev = peers(other);
    assert!(
        switchboard
            .service(&ev, on(Some(routed)), &nobody())
            .is_empty()
    );
}

/// The header follows the routed document alone. A link or a ready event
/// of another document changes nothing. A failed open of the routed one
/// lowers the loading screen and says so.
#[test]
fn the_header_follows_the_routed_document_alone() {
    let routed = Id::<Document>::mint();
    let other = Id::<Document>::mint();
    let mut switchboard = Switchboard::new(Page::Document);
    let status = |effects: Vec<Effect<'_>>| match effects.first() {
        Some(Effect::Status(status)) => Some(*status),
        _ => None,
    };

    let offline = |document_id| UiEvent::ConnectionStatus {
        document_id,
        connected: LinkState::Disconnected,
    };
    let ready = |document_id| UiEvent::DocumentReady {
        document_id,
        role: Role::Editor,
    };
    let failed = |document_id| UiEvent::DocumentOpenFailed {
        document_id,
        cause: ambre_bus::OpenFailure::Transient,
    };

    let ev = offline(routed);
    assert_eq!(
        status(switchboard.service(&ev, on(Some(routed)), &nobody())),
        Some(ChromeStatus {
            hydrating: Hydration::Hydrating,
            connected: LinkState::Disconnected,
            held: crate::CapHold::Clear,
            gone: None,
            refused: None,
            saves: crate::chrome_status::Saves::Kept,
        })
    );
    let ev = ready(routed);
    assert_eq!(
        status(switchboard.service(&ev, on(Some(routed)), &nobody())),
        Some(ChromeStatus {
            // The view shows the content next (`CHROME-673`).
            hydrating: Hydration::Settling,
            connected: LinkState::Connected,
            held: crate::CapHold::Clear,
            gone: None,
            refused: None,
            saves: crate::chrome_status::Saves::Kept,
        })
    );
    // A ready event of a page already shown raises no screen again.
    let mut shown = on(Some(routed));
    shown.status.hydrating = Hydration::Idle;
    assert_eq!(
        status(switchboard.service(&ev, shown, &nobody())).map(|s| s.hydrating),
        Some(Hydration::Idle)
    );
    for ev in [offline(other), ready(other), failed(other)] {
        assert!(
            switchboard
                .service(&ev, on(Some(routed)), &nobody())
                .is_empty(),
            "another document moved the header"
        );
    }

    let ev = failed(routed);
    let effects = switchboard.service(&ev, on(Some(routed)), &nobody());
    assert_eq!(effects.len(), 2);
    assert!(effects.first().is_some_and(|e| matches!(
        e,
        Effect::Status(ChromeStatus {
            hydrating: Hydration::Idle,
            ..
        })
    )));
    assert_eq!(
        effects.get(1).and_then(notice),
        Some((Tone::Warning, "The document could not open."))
    );
    assert!(matches!(
        effects.get(1),
        Some(Effect::OpenFailed { document_id, .. }) if *document_id == routed
    ));
}

/// `CHROME-363`: the open of the routed document walked its log. The
/// document list is read again, so the header shows the name that walk
/// admits. The ready event of another document reads nothing.
#[test]
fn the_document_list_is_read_again_once_the_routed_document_is_ready() {
    let routed = Id::<Document>::mint();
    let mut switchboard = Switchboard::new(Page::Document);
    let ready = |document_id| UiEvent::DocumentReady {
        document_id,
        role: Role::Editor,
    };
    let (mine, other) = (ready(routed), ready(Id::<Document>::mint()));
    let effects = switchboard.service(&mine, on(Some(routed)), &nobody());
    assert!(effects.iter().any(asks_documents), "the list is read again");
    let effects = switchboard.service(&other, on(Some(routed)), &nobody());
    assert!(!effects.iter().any(asks_documents));
}

/// `CHROME-257`: a Murmure page routes no document, so its header
/// follows the link of each document it opened. A guard on the routed
/// document read `Offline` there for the whole session.
#[test]
fn a_murmure_header_follows_the_link_of_any_opened_document() {
    let channel = Id::<Document>::mint();
    let space = Id::<Document>::mint();
    let mut switchboard = Switchboard::new(Page::Murmure);
    let link = |document_id, connected| UiEvent::ConnectionStatus {
        document_id,
        connected,
    };
    let mut shown = on(None);
    shown.status = ChromeStatus::default();
    for (ev, connected) in [
        (link(space, LinkState::Connected), LinkState::Connected),
        (
            link(channel, LinkState::Disconnected),
            LinkState::Disconnected,
        ),
        (link(channel, LinkState::Connected), LinkState::Connected),
    ] {
        assert_eq!(
            switchboard
                .service(&ev, shown, &nobody())
                .first()
                .map(|e| match e {
                    Effect::Status(status) => Some(*status),
                    _ => None,
                }),
            Some(Some(ChromeStatus {
                hydrating: Hydration::Idle,
                connected,
                held: crate::CapHold::Clear,
                gone: None,
                refused: None,
                saves: crate::chrome_status::Saves::Kept,
            }))
        );
    }
}

/// `CHROME-127`: a failed open whose key no member signed raises a
/// security fault, an error in its own words. A key not yet received
/// keeps the plain warning, so the two never read alike.
#[test]
fn a_key_no_member_signed_is_shown_as_a_security_fault() {
    let routed = Id::<Document>::mint();
    let opened = |cause| {
        let mut switchboard = Switchboard::new(Page::Document);
        let ev = UiEvent::DocumentOpenFailed {
            document_id: routed,
            cause,
        };
        let effects = switchboard.service(&ev, on(Some(routed)), &nobody());
        effects
            .get(1)
            .and_then(notice)
            .map(|(tone, text)| (tone, text.to_owned()))
    };
    assert!(matches!(
        opened(ambre_bus::OpenFailure::KeyUnsigned),
        Some((Tone::Error, text)) if text.starts_with("Security fault:")
    ));
    assert_eq!(
        opened(ambre_bus::OpenFailure::KeyNotReceived),
        Some((Tone::Warning, "The document could not open.".to_owned()))
    );
}

/// `CHROME-763`: no device of the user holds a pin for a document. Its page
/// shows the card that asks for its link, and no notice. The card goes once the
/// document opens. The failure of another document changes nothing.
#[test]
fn a_document_with_no_pin_asks_for_its_invite_link() {
    let routed = Id::<Document>::mint();
    let failed = |document_id| UiEvent::DocumentOpenFailed {
        document_id,
        cause: ambre_bus::OpenFailure::NeedsLink,
    };
    let mut switchboard = Switchboard::new(Page::Document);
    let mut shown = on(Some(routed));
    shown.status.hydrating = Hydration::Hydrating;
    let other = failed(Id::<Document>::mint());
    assert!(switchboard.service(&other, shown, &nobody()).is_empty());
    let ours = failed(routed);
    let effects = switchboard.service(&ours, shown, &nobody());
    let [Effect::Status(status)] = effects.as_slice() else {
        panic!("one card, and no notice");
    };
    assert_eq!(status.refused, Some(Refused::NeedsLink));
    assert_eq!(status.hydrating, Hydration::Idle, "the page loads for ever");
    assert_eq!(status.shows(), crate::chrome_status::Shows::Card);

    shown.status = *status;
    let ready = UiEvent::DocumentReady {
        document_id: routed,
        role: Role::Editor,
    };
    let effects = switchboard.service(&ready, shown, &nobody());
    let Some(Effect::Status(status)) = effects.first() else {
        panic!("a status");
    };
    assert_eq!(status.shows(), crate::chrome_status::Shows::Document);
}

/// A document the user left drops its card, and a view still
/// on it goes home. A view on another document stays.
#[test]
fn a_left_document_drops_its_card_and_sends_its_view_home() {
    let left = Id::<Document>::mint();
    let ev = rest(RestEvent::DocumentLeft { document_id: left });
    let mut switchboard = Switchboard::new(Page::Document);

    let on_it = switchboard.service(&ev, on(Some(left)), &nobody());
    assert!(matches!(
        on_it.as_slice(),
        [Effect::DropDocument(id), relist, Effect::GoHome]
            if *id == left && asks_documents(relist)
    ));
    let elsewhere = switchboard.service(&ev, on(Some(Id::<Document>::mint())), &nobody());
    assert!(matches!(
        elsewhere.as_slice(),
        [Effect::DropDocument(_), relist] if asks_documents(relist)
    ));
}

/// `SYNC-406`: once a member is revoked, a listing asked before that answers
/// too late to bring them back. The listing asked then stands, and one of
/// another document is not held against it.
#[test]
fn a_late_listing_brings_no_revoked_member_back() {
    let mut switchboard = Switchboard::new(Page::Document);
    let (document_id, other) = (Id::<Document>::mint(), Id::<Document>::mint());
    let before = ambre_bus::next_request();
    let revoked = rest(RestEvent::RevocationComplete { document_id });
    let asked = switchboard
        .service(&revoked, on(Some(document_id)), &nobody())
        .iter()
        .find_map(|effect| match effect {
            Effect::Send(LogicCommand::Rest { id, .. }) => Some(*id),
            _ => None,
        })
        .expect("the members are read again");
    for (document_id, id, shows) in [
        (document_id, before, false),
        (document_id, asked, true),
        (document_id, before, false),
        (other, before, true),
    ] {
        let listed = UiEvent::Rest {
            id: Some(id),
            evt: RestEvent::DocumentMembers {
                document_id,
                members: Vec::new(),
            },
        };
        let effects = switchboard.service(&listed, on(Some(document_id)), &nobody());
        assert_eq!(!effects.is_empty(), shows, "{id:?}");
    }
}

/// `BUS-047`, `BUS-048`: a stored create opens its document, and a lost
/// one forgets the create and shows the failure.
#[test]
fn a_stored_create_opens_its_document_and_a_lost_one_shows_the_failure() {
    let mut switchboard = Switchboard::new(Page::Document);
    let created = Id::<Document>::mint();
    let stored = UiEvent::Created {
        document_id: created,
        doc_type: ambre_bus::DocType::Prose,
    };
    assert!(matches!(
        switchboard.service(&stored, on(None), &nobody()).as_slice(),
        [Effect::OpenCreated { doc_type: ambre_bus::DocType::Prose, document_id }]
            if *document_id == created
    ));
    let lost = UiEvent::CreateFailed {
        doc_type: ambre_bus::DocType::Prose,
    };
    let effects = switchboard.service(&lost, on(None), &nobody());
    assert!(matches!(effects.first(), Some(Effect::ForgetCreate)));
    assert!(matches!(
        effects.get(1),
        Some(Effect::Notice(Notice {
            kind: ToastKind::Error,
            ..
        }))
    ));
}

/// Holds `SYNC-208` at the switchboard: a landed invite hands the share
/// dialog of its document the link pinned to the inviter's own key. No
/// effect writes the clipboard, since the write waits for a click
/// (`SYNC-245`).
#[test]
fn a_landed_invite_shows_the_link_pinned_to_its_inviter() {
    let pin = FixedBytes::<ambre_core::InviterPin>::from_array([3; 32]);
    let doc = Id::<Document>::mint();
    let mut switchboard = Switchboard::new(Page::Document);
    let ev = rest(RestEvent::InviteSent {
        document_id: doc,
        user_id: Id::<User>::mint(),
        display_name: name("Bob"),
        inviter: pin,
    });
    let effects = switchboard.service(&ev, on(None), &nobody());
    assert!(matches!(
        effects.first(),
        Some(Effect::ShowInviteLink { document_id, inviter })
            if *document_id == doc && *inviter == pin
    ));
}

/// A Murmure page shows the invite link too, with the pin the invitee's
/// page reads off it. No effect writes the clipboard (`SYNC-245`).
#[test]
fn a_landed_invite_on_a_murmure_page_shows_its_link() {
    let pin = FixedBytes::<ambre_core::InviterPin>::from_array([3; 32]);
    let mut switchboard = Switchboard::new(Page::Murmure);
    let ev = rest(RestEvent::InviteSent {
        document_id: Id::<Document>::mint(),
        user_id: Id::<User>::mint(),
        display_name: name("Bob"),
        inviter: pin,
    });
    let effects = switchboard.service(&ev, on(None), &nobody());
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ShowInviteLink { inviter, .. } if *inviter == pin))
    );
    assert_eq!(
        effects.iter().find_map(notice),
        Some((
            Tone::Success,
            "Invited Bob. Send them the invite link the toolbar shows."
        ))
    );
}

/// Each change of membership confirms what it can, then asks the member
/// list of its document again.
#[test]
fn a_membership_change_asks_its_member_list_again() {
    let doc = Id::<Document>::mint();
    let mut switchboard = Switchboard::new(Page::Document);
    let cases = [
        (
            rest(RestEvent::InviteSent {
                document_id: doc,
                user_id: Id::<User>::mint(),
                display_name: name("Bob"),
                inviter: FixedBytes::from_array([3; 32]),
            }),
            Some((
                Tone::Success,
                "Invited Bob. Send them the invite link the share dialog shows.",
            )),
        ),
        (
            rest(RestEvent::RevocationComplete { document_id: doc }),
            Some((Tone::Success, "Member revoked")),
        ),
        (
            rest(RestEvent::MemberRoleUpdated {
                document_id: doc,
                user_id: Id::<User>::mint(),
                role: Role::Viewer,
            }),
            None,
        ),
    ];
    for (ev, said) in cases {
        let effects = switchboard.service(&ev, on(None), &nobody());
        assert_eq!(effects.iter().find_map(notice), said);
        assert_eq!(
            effects.last().and_then(asks_members),
            Some(doc),
            "a membership change left its list stale"
        );
    }
}

/// `CHROME-482`, `CHROME-483`: a change of the open document the cap
/// refused sets its sync state to Not saved and hands the shell its toast.
/// A change of another document raises the toast alone. A listing with
/// room under the cap clears the state, as Sync then sends again.
#[test]
fn a_change_the_cap_refused_holds_the_sync_state_until_room() {
    let mut switchboard = Switchboard::new(Page::Document);
    let doc = Id::<Document>::mint();
    let other = Id::<Document>::mint();
    let refused = |document_id| UiEvent::SyncWarning {
        document_id,
        code: SyncWarningCode::StorageFull,
    };
    let held = ChromeStatus {
        held: crate::CapHold::Mine,
        ..on(Some(doc)).status
    };
    assert!(matches!(
        switchboard.service(&refused(doc), on(Some(doc)), &nobody()).as_slice(),
        [Effect::Status(status), Effect::CapRefused(id)] if *status == held && *id == doc
    ));
    assert!(matches!(
        switchboard.service(&refused(other), on(Some(doc)), &nobody()).as_slice(),
        [Effect::CapRefused(id)] if *id == other
    ));
    let room = rest(RestEvent::DocumentList {
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::<ambre_core::Octets>::new(1000),
                stored: ambre_core::Count::<ambre_core::Octets>::new(10),
            }),
            retention: None,
        },
    });
    let shown = Shown {
        status: held,
        ..on(Some(doc))
    };
    assert!(matches!(
        switchboard.service(&room, shown, &nobody()).as_slice(),
        [Effect::ShowDocuments(..), Effect::Status(status)]
            if status.held == crate::CapHold::Clear
    ));
}

/// `CHROME-757`: the page shows the state of its edits that asks the most of
/// the user, its own document or one shown inside it. A document that opens
/// again starts afresh, and so does another page.
#[test]
fn the_page_shows_the_worst_state_of_the_edits_of_its_documents() {
    use crate::chrome_status::Saves;
    use ambre_bus::Sending;
    let mut switchboard = Switchboard::new(Page::Document);
    let (doc, child, next) = (
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
    );
    let mut told = |document_id, sending, role, on_page| {
        let event = UiEvent::Sending {
            document_id,
            sending,
            role,
        };
        match switchboard
            .service(&event, on(Some(on_page)), &nobody())
            .as_slice()
        {
            [Effect::Status(status)] => status.saves,
            _ => panic!("the status alone changes"),
        }
    };
    let editor = Role::Editor;
    assert_eq!(told(doc, Sending::Retries, editor, doc), Saves::Retries);
    assert_eq!(told(child, Sending::Stopped, editor, doc), Saves::Stopped);
    assert_eq!(
        told(child, Sending::Stopped, Role::Viewer, doc),
        Saves::Barred
    );
    assert_eq!(told(child, Sending::Flows, editor, doc), Saves::Retries);
    assert_eq!(told(doc, Sending::Flows, editor, doc), Saves::Kept);
    assert_eq!(told(doc, Sending::Stopped, editor, doc), Saves::Stopped);
    assert_eq!(told(next, Sending::Flows, editor, next), Saves::Kept);
    told(next, Sending::Stopped, editor, next);
    let ready = UiEvent::DocumentReady {
        document_id: next,
        role: editor,
    };
    assert!(
        switchboard
            .service(&ready, on(Some(next)), &nobody())
            .iter()
            .any(|effect| matches!(effect, Effect::Status(s) if s.saves == Saves::Kept))
    );
}

/// `CHROME-757`: a channel has no page of its own, so Murmure says it in a
/// notice, and says nothing once the edits leave again.
#[test]
fn a_channel_whose_edits_stop_says_so_in_a_notice() {
    use ambre_bus::Sending;
    let mut switchboard = Switchboard::new(Page::Murmure);
    let mut said = |sending| {
        let event = UiEvent::Sending {
            document_id: Id::<Document>::mint(),
            sending,
            role: Role::Editor,
        };
        switchboard
            .service(&event, on(None), &nobody())
            .iter()
            .filter_map(|effect| notice(effect).map(|(_, words)| words.to_owned()))
            .collect::<Vec<_>>()
    };
    assert!(said(Sending::Stopped)[0].contains("Reload the page"));
    assert!(said(Sending::Retries)[0].contains("Ambre sends them"));
    assert!(said(Sending::Flows).is_empty());
}

/// `CHROME-587`: a failed listing reaches the home, never a toast. Any other
/// failure stays a toast.
#[test]
fn a_failed_listing_reaches_the_home_never_a_toast() {
    let mut switchboard = Switchboard::new(Page::Document);
    let failed = UiEvent::ApiError {
        id: None,
        request: ambre_bus::ApiRequest::ListDocuments,
        failure: ambre_core::ApiFailure::NoAnswer,
    };
    assert!(matches!(
        switchboard.service(&failed, on(None), &nobody()).as_slice(),
        [Effect::ListFailed(ambre_core::ApiFailure::NoAnswer)]
    ));
    let other = UiEvent::ApiError {
        id: None,
        request: ambre_bus::ApiRequest::Rest,
        failure: ambre_core::ApiFailure::NoAnswer,
    };
    assert!(matches!(
        switchboard.service(&other, on(None), &nobody()).as_slice(),
        [Effect::Notice(_)]
    ));
}

/// A failed upload of Murmure raises no notice here. Its view
/// names the file in one toast of its own.
#[test]
fn a_failed_upload_of_a_message_file_raises_no_second_notice() {
    let failed = UiEvent::ApiError {
        id: None,
        request: ambre_bus::ApiRequest::UploadMedia,
        failure: ambre_core::ApiFailure::NoAnswer,
    };
    let effects = |page| {
        Switchboard::new(page)
            .service(&failed, on(None), &nobody())
            .len()
    };
    assert_eq!(effects(Page::Murmure), 0);
    assert_eq!(effects(Page::Document), 1, "a page picture still says it");
}

/// `CHROME-593`: once a list arrived, a failed listing keeps it and a toast
/// names the failure.
#[test]
fn a_failed_refresh_keeps_the_list_and_names_its_failure() {
    let mut switchboard = Switchboard::new(Page::Document);
    let listed = rest(RestEvent::DocumentList {
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits::default(),
    });
    let _ = switchboard.service(&listed, on(None), &nobody());
    let failed = UiEvent::ApiError {
        id: None,
        request: ambre_bus::ApiRequest::ListDocuments,
        failure: ambre_core::ApiFailure::NoAnswer,
    };
    let words = ambre_chrome::commands::failure::api(&ambre_core::ApiFailure::NoAnswer);
    assert!(matches!(
        switchboard.service(&failed, on(None), &nobody()).as_slice(),
        [Effect::Notice(Notice { kind: ToastKind::Warning, text, .. })]
            if text.starts_with("Your documents did not refresh") && text.contains(words.as_str())
    ));
}

/// The landing reads the lists the switchboard hands it, and a sharing, a rename
/// or a deletion asks the document list again.
#[test]
fn the_landing_takes_each_list_and_a_change_asks_it_again() {
    let mut switchboard = Switchboard::new(Page::Document);

    let ev = rest(RestEvent::DocumentList {
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits::default(),
    });
    assert!(matches!(
        switchboard.service(&ev, on(None), &nobody()).as_slice(),
        [Effect::ShowDocuments(documents, limits)]
            if documents.is_empty() && *limits == ambre_bus::InstanceLimits::default()
    ));
    let ev = rest(RestEvent::DocumentMembers {
        document_id: Id::<Document>::mint(),
        members: Vec::new(),
    });
    assert!(matches!(
        switchboard.service(&ev, on(None), &nobody()).as_slice(),
        [Effect::ShowMembers(members)] if members.is_empty()
    ));

    let shared = UiEvent::DocumentShared {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Trame,
    };
    let effects = switchboard.service(&shared, on(None), &nobody());
    assert_eq!(
        effects.first().and_then(notice),
        Some((Tone::Info, "A document was shared with you"))
    );
    assert!(effects.last().is_some_and(asks_documents));

    let renamed = rest(RestEvent::DocumentDeleted {
        document_id: Id::<Document>::mint(),
    });
    assert!(
        switchboard
            .service(&renamed, on(None), &nobody())
            .first()
            .is_some_and(asks_documents)
    );
}

/// `CHROME-655`: the page of a removed member says so at once, and the list is
/// read again. A document the page does not show leaves the list alone.
#[test]
fn a_member_removed_from_the_open_document_is_told() {
    let mut switchboard = Switchboard::new(Page::Document);
    let routed = Id::<Document>::mint();
    let removed = |document_id| UiEvent::MemberRevoked {
        document_id,
        revoked_user_id: Id::<User>::mint(),
    };
    let ev = removed(routed);
    let effects = switchboard.service(&ev, on(Some(routed)), &nobody());
    assert_eq!(
        effects.first().and_then(notice),
        Some((
            Tone::Error,
            "You no longer have access to this document. It takes no more changes."
        ))
    );
    assert!(effects.last().is_some_and(asks_documents));

    let ev = removed(Id::<Document>::mint());
    let effects = switchboard.service(&ev, on(Some(routed)), &nobody());
    assert_eq!(effects.len(), 1);
    assert!(effects.first().is_some_and(asks_documents));
}

/// The session's exits and the warnings each reach the wiring as their
/// own decision, and a provider's address keeps its state.
#[test]
fn the_session_exits_and_the_warnings_each_reach_the_wiring() {
    let mut switchboard = Switchboard::new(Page::Document);

    // The user signed out here, or ended this session on another device
    // (`SYNC-384`).
    for (ended, why) in [
        (RestEvent::LoggedOut, crate::keys_gate::Exit::SignedOut),
        (
            RestEvent::SessionEnded,
            crate::keys_gate::Exit::EndedElsewhere,
        ),
        // Here or on another device (`SYNC-388`).
        (
            RestEvent::AccountDeleted,
            crate::keys_gate::Exit::AccountDeleted,
        ),
    ] {
        assert!(matches!(
            switchboard
                .service(&rest(ended), on(None), &nobody())
                .as_slice(),
            [Effect::LeaveSession(exit)] if *exit == why
        ));
    }

    let ev = rest(RestEvent::ProviderAddress {
        url: Opaque::<ProviderUrls>::new("https://id.test.local/auth"),
        state: Credential::<OidcState>::new("state".to_owned()),
    });
    let RestEvent::ProviderAddress { state: sent, .. } = (match &ev {
        UiEvent::Rest { evt, .. } => evt,
        _ => panic!("the event is a service answer"),
    }) else {
        panic!("the event is a provider address");
    };
    match switchboard.service(&ev, on(None), &nobody()).as_slice() {
        [Effect::FollowProvider { url, state }] => {
            assert_eq!(url.as_str(), "https://id.test.local/auth");
            assert!(std::ptr::eq(*state, sent), "the state was copied");
        }
        _ => panic!("the provider's address was not followed"),
    }

    let warned = UiEvent::SyncWarning {
        document_id: Id::<Document>::mint(),
        code: SyncWarningCode::DecryptFailed,
    };
    assert_eq!(
        switchboard
            .service(&warned, on(None), &nobody())
            .first()
            .and_then(notice),
        Some((
            Tone::Warning,
            "A remote change could not be read and was skipped."
        ))
    );
    let refused = rest(RestEvent::DocFileOpenFailed);
    assert_eq!(
        switchboard
            .service(&refused, on(None), &nobody())
            .first()
            .and_then(notice)
            .map(|(kind, _)| kind),
        Some(Tone::Error)
    );
    assert!(
        switchboard
            .service(&UiEvent::UpdateRequired, on(None), &nobody())
            .first()
            .is_some_and(|effect| notice(effect).is_some())
    );
}

/// The settings of the account reach the page as one effect. The name of
/// the settings document calls for nothing.
#[test]
fn the_settings_of_the_account_reach_the_page_as_one_effect() {
    let mut switchboard = Switchboard::new(Page::Document);
    let settings = ambre_client_core::UserSettings {
        theme: ambre_client_core::ThemeChoice::Light,
        ..Default::default()
    };
    let changed = UiEvent::SettingsChanged {
        settings: Box::new(settings.clone()),
    };
    let effects = switchboard.service(&changed, on(None), &nobody());
    assert!(matches!(
        effects.as_slice(),
        [Effect::ApplySettings(applied)] if **applied == settings
    ));
    let named = rest(RestEvent::SettingsDocumentFound {
        document_id: Id::<Document>::mint(),
    });
    assert!(switchboard.service(&named, on(None), &nobody()).is_empty());
}

/// A sealed file that came back open goes to the open path,
/// and its bytes never reach the view. Every other event goes on to it.
#[test]
fn an_opened_file_goes_to_the_open_path_and_not_to_the_view() {
    let opened = rest(RestEvent::DocFileOpened {
        plaintext: Confidential::<Plaintext>::new(b"AMBRE".to_vec()),
    });
    match destination(opened) {
        Destination::OpenFile(container) => assert_eq!(container.as_bytes(), b"AMBRE"),
        Destination::View(_) => panic!("an opened file reached the view"),
    }

    let routed = Id::<Document>::mint();
    let content = UiEvent::DocumentReady {
        document_id: routed,
        role: Role::Editor,
    };
    match destination(content) {
        Destination::View(UiEvent::DocumentReady { document_id, .. }) => {
            assert_eq!(document_id, routed);
        }
        _ => panic!("an event of the view did not reach it"),
    }
}

/// A document that falls behind says so once, and says once that it
/// caught up. A frame that restates the same level raises nothing.
#[test]
fn the_busy_notice_reads_the_edge_alone() {
    let mut busy = BusyNotice::default();
    let said = |notice: Option<Notice>| notice.map(|n| (tone(n.kind), n.text));

    assert_eq!(
        said(busy.step(Load::Current)),
        None,
        "a calm start raised a notice"
    );
    assert_eq!(
        said(busy.step(Load::Behind)),
        Some((
            Tone::Warning,
            "The document is catching up. Your edit is queued.".to_owned()
        ))
    );
    assert_eq!(
        said(busy.step(Load::Behind)),
        None,
        "one episode raised two notices"
    );
    assert_eq!(
        said(busy.step(Load::Current)),
        Some((Tone::Info, "The document is up to date.".to_owned()))
    );
    assert_eq!(said(busy.step(Load::Current)), None);
}

/// The face each event shows, or none.
fn asked(effects: &[Effect<'_>]) -> Vec<KeysFace> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::AskKeys(face) => Some(*face),
            _ => None,
        })
        .collect()
}

/// `CHROME-097`, `CHROME-098`: a provider sign-in shows the face its keys
/// call for. A later setup owed, from an unlock or a refused request,
/// shows the setup and no error.
#[test]
fn a_provider_account_is_asked_to_unlock_or_to_set_up() {
    let mut switchboard = Switchboard::new(Page::Document);
    let signed_in = |keys_stored| {
        rest(RestEvent::ProviderSignedIn {
            user_id: Id::<User>::mint(),
            display_name: name("Ada"),
            email: Email::from("ada@test.local"),
            keys_stored,
        })
    };
    for (keys, face) in [
        (ambre_bus::KeySetup::Stored, KeysFace::Unlock),
        (ambre_bus::KeySetup::Absent, KeysFace::SetUp),
    ] {
        let ev = signed_in(keys);
        let effects = switchboard.service(&ev, on(None), &nobody());
        assert_eq!(asked(&effects), [face]);
        assert_eq!(effects.len(), 2, "a sign-in lists nothing before the keys");
    }
    let effects = switchboard.service(&UiEvent::SetupRequired, on(None), &nobody());
    assert_eq!(asked(&effects), [KeysFace::SetUp]);
    assert!(
        effects.iter().all(|e| notice(e).is_none()),
        "an error showed"
    );
}

/// `CHROME-144`: a provider sign-in hands the gate the name and the
/// address the provider gave, before the face, so the setup asks for
/// neither again.
#[test]
fn a_provider_sign_in_names_its_account_on_the_gate() {
    let ev = rest(RestEvent::ProviderSignedIn {
        user_id: Id::<User>::mint(),
        display_name: name("Ada"),
        email: Email::from("ada@test.local"),
        keys_stored: ambre_bus::KeySetup::Absent,
    });
    let effects = Switchboard::new(Page::Document).service(&ev, on(None), &nobody());
    match effects.as_slice() {
        [
            Effect::Identify {
                display_name,
                email,
            },
            Effect::AskKeys(KeysFace::SetUp),
        ] => {
            assert_eq!(display_name.as_str(), "Ada");
            assert_eq!(**email, Email::from("ada@test.local"));
        }
        _ => panic!("the gate was not handed the provider identity"),
    }
}

/// `CHROME-145`, `CHROME-143`: a passphrase change the worker answered
/// closes its form and says so. A refusal of the change reads on the
/// form, in the words of the refusal, a stale re-seal included.
#[test]
fn a_passphrase_change_closes_its_form_or_reads_its_refusal() {
    let mut switchboard = Switchboard::new(Page::Document);
    let changed = rest(RestEvent::PassphraseChanged);
    let effects = switchboard.service(&changed, on(None), &nobody());
    assert!(matches!(effects.first(), Some(Effect::CloseKeys)));
    assert!(matches!(
        effects.get(1).and_then(notice),
        Some((Tone::Success, _))
    ));
    let form = Shown {
        account_form: AccountForm::Shown,
        ..on(None)
    };
    for cause in [
        AuthFailure::BadPassphrase,
        AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::Sequence),
        AuthFailure::StaleReseal,
    ] {
        let ev = UiEvent::AuthError { cause };
        let effects = switchboard.service(&ev, form, &nobody());
        assert!(
            matches!(effects.first(), Some(Effect::Refused(shown)) if *shown == cause),
            "{cause:?}"
        );
    }
}

/// `DOCFILE-022`: a seal the worker refused as weak reopens its prompt
/// with the weakness, and raises no toast of its own.
#[test]
fn a_weak_seal_passphrase_reopens_its_prompt() {
    let weakness = ambre_core::PassphraseWeakness::CommonPassword;
    let ev = rest(RestEvent::DocFileSealRefused { weakness });
    let effects = Switchboard::new(Page::Document).service(&ev, on(None), &nobody());
    assert!(matches!(
        effects.as_slice(),
        [Effect::RefuseSeal(named)] if *named == weakness
    ));
}

/// `SETTINGS-050`: a refused settings document raises one error toast,
/// announced, that names the refusal and what to do, in the language of
/// the page.
#[test]
fn a_refused_settings_document_raises_an_error_toast_in_the_page_language() {
    use ambre_chrome::commands::Locale;
    let mut switchboard = Switchboard::new(Page::Document);
    let refused = UiEvent::SyncWarning {
        document_id: Id::<Document>::mint(),
        code: SyncWarningCode::SettingsRefused,
    };
    for (locale, opens, asks) in [
        (Locale::En, "Security warning", "tell your administrator"),
        (
            Locale::Fr,
            "Alerte de s\u{e9}curit\u{e9}",
            "pr\u{e9}venez votre administrateur",
        ),
    ] {
        ambre_chrome::set_language(locale);
        let effects = switchboard.service(&refused, on(None), &nobody());
        let [Effect::Notice(toast)] = effects.as_slice() else {
            panic!("one toast in {locale:?}");
        };
        assert_eq!(tone(toast.kind), Tone::Error);
        assert_eq!(toast.voice, ToastVoice::Announced);
        assert!(toast.text.starts_with(opens), "{}", toast.text);
        assert!(toast.text.contains(asks), "{}", toast.text);
    }
    ambre_chrome::set_language(Locale::En);
}

/// `CHROME-131`: a refused passphrase reads on the gate that asked for it,
/// in the words of the refusal. With no gate shown, a toast says it.
#[test]
fn a_refused_passphrase_reads_on_the_gate_that_asked() {
    let mut switchboard = Switchboard::new(Page::Document);
    let cause = AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::TooShort);
    let ev = UiEvent::AuthError { cause };
    let gated = Shown {
        keys: Some(KeysFace::SetUp),
        ..on(None)
    };
    assert!(matches!(
        switchboard.service(&ev, gated, &nobody()).first(),
        Some(Effect::RefuseKeys(refused)) if *refused == cause
    ));
    let words = ambre_chrome::commands::failure::auth(&cause);
    let shown = switchboard.service(&ev, on(None), &nobody());
    let toasts: Vec<_> = shown.iter().filter_map(notice).collect();
    assert_eq!(
        toasts,
        [(Tone::Error, words.as_str())],
        "one toast with no gate shown"
    );
    // A sign-in on its way in was refused (`CHROME-560`).
    assert!(matches!(shown.last(), Some(Effect::SignInRefused(refused)) if *refused == cause));
}

/// `CHROME-560` to `CHROME-562`: why the boot opened no session reaches
/// the sign-in panel. No kept session shows the plain panel, a refused
/// one ended, and a relay out of reach keeps it.
#[test]
fn the_boot_says_why_it_opened_no_session() {
    use crate::keys_gate::Arrival;
    let mut switchboard = Switchboard::new(Page::Document);
    for (evt, arrived) in [
        (RestEvent::NoKeptSession, Arrival::SignedOut),
        (RestEvent::KeptSessionEnded, Arrival::Ended),
        (RestEvent::KeptSessionUnreachable, Arrival::Unreachable),
    ] {
        let ev = rest(evt);
        assert!(
            matches!(
                switchboard.service(&ev, on(None), &nobody()).as_slice(),
                [Effect::Arrive(shown)] if *shown == arrived
            ),
            "{arrived:?}"
        );
    }
    // A refused return did not finish; any other refused sign-in names its
    // failure (`CHROME-589`); a relay out of reach keeps its face.
    let cause = AuthFailure::Api(ambre_core::ApiFailure::NoAnswer);
    assert_eq!(Arrival::Returning.refused(cause), Arrival::Unfinished);
    for before in [
        Arrival::Waiting,
        Arrival::SignedOut,
        Arrival::Unfinished,
        Arrival::Ended,
        Arrival::Failed(AuthFailure::NoDevSignIn),
    ] {
        assert_eq!(before.refused(cause), Arrival::Failed(cause), "{before:?}");
    }
    assert_eq!(Arrival::Unreachable.refused(cause), Arrival::Unreachable);
}

/// `CHROME-678`: the boot after an end from another device says so. A plain
/// sign-out shows the plain panel, and a boot with a cause of its own keeps
/// that cause.
#[test]
fn the_boot_after_an_end_from_another_device_says_so() {
    use crate::keys_gate::{Arrival, Exit};
    for (arrived, exit, shown) in [
        (
            Arrival::SignedOut,
            Some(Exit::EndedElsewhere),
            Arrival::EndedElsewhere,
        ),
        // `CHROME-683`: and so does the boot after the account went.
        (
            Arrival::SignedOut,
            Some(Exit::AccountDeleted),
            Arrival::AccountDeleted,
        ),
        (
            Arrival::SignedOut,
            Some(Exit::SignedOut),
            Arrival::SignedOut,
        ),
        (Arrival::SignedOut, None, Arrival::SignedOut),
        (
            Arrival::Unreachable,
            Some(Exit::EndedElsewhere),
            Arrival::Unreachable,
        ),
    ] {
        assert_eq!(arrived.after(exit), shown, "{arrived:?} {exit:?}");
    }
    for exit in [Exit::SignedOut, Exit::EndedElsewhere, Exit::AccountDeleted] {
        assert_eq!(Exit::of(exit.word()), Some(exit));
    }
}

/// `CHROME-136`: a refused passphrase raises an error toast in the words
/// of the refusal, beside the face that reads it. The toast is visual
/// alone, so the alert line of the face is the one announcement. A
/// refusal of another field reads on its face alone.
#[test]
fn a_refused_passphrase_raises_a_toast_no_screen_reader_announces() {
    let mut switchboard = Switchboard::new(Page::Document);
    let gated = Shown {
        keys: Some(KeysFace::Unlock),
        ..on(None)
    };
    let form = Shown {
        account_form: AccountForm::Shown,
        ..on(None)
    };
    let weak = AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::TooShort);
    for (cause, shown, toasted) in [
        (AuthFailure::BadPassphrase, gated, true),
        (weak, gated, true),
        (weak, form, true),
        (
            AuthFailure::BadRecoveryWords(ambre_core::RecoveryWordsRefusal::BadChecksum),
            form,
            false,
        ),
        (AuthFailure::ForeignRecoveryWords, form, false),
    ] {
        let ev = UiEvent::AuthError { cause };
        let effects = switchboard.service(&ev, shown, &nobody());
        assert!(
            matches!(
                effects.first(),
                Some(Effect::RefuseKeys(refused) | Effect::Refused(refused)) if *refused == cause
            ),
            "{cause:?}: the face does not read it"
        );
        let words = ambre_chrome::commands::failure::auth(&cause);
        let toasts: Vec<_> = effects.iter().filter_map(notice).collect();
        let expected = if toasted {
            vec![(Tone::Error, words.as_str())]
        } else {
            Vec::new()
        };
        assert_eq!(toasts, expected, "{cause:?}");
        let voices: Vec<_> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Notice(notice) => Some(notice.voice),
                _ => None,
            })
            .collect();
        assert!(
            voices.iter().all(|voice| *voice == ToastVoice::Visual),
            "{cause:?}: a screen reader reads the refusal twice"
        );
    }
}

/// `PUSH-021`: a relay with push off names no key, and the page asks the
/// browser for no subscription. A relay that names one has the browser
/// subscribe under it.
#[test]
fn the_page_subscribes_under_a_key_and_not_without_one() {
    let mut switchboard = Switchboard::new(Page::Murmure);
    let off = rest(RestEvent::PushKey { key: None });
    assert!(switchboard.service(&off, on(None), &nobody()).is_empty());
    let on_key = rest(RestEvent::PushKey {
        key: Some(ambre_core::Opaque::new("BKey")),
    });
    let effects = switchboard.service(&on_key, on(None), &nobody());
    assert!(
        matches!(effects.as_slice(), [Effect::SubscribePush(key)] if key.as_str() == "BKey"),
        "the page did not subscribe"
    );
}

/// `PUSH-031`: a level the relay did not store raises an error, and a stored one
/// raises none.
#[test]
fn a_level_the_relay_did_not_store_is_told_to_the_user() {
    let mut switchboard = Switchboard::new(Page::Murmure);
    let answer = |outcome| {
        let channel_id = Id::mint();
        rest(RestEvent::PushLevelSet {
            channel_id,
            outcome,
        })
    };
    let stored = answer(ambre_bus::PushOutcome::Stored);
    assert!(switchboard.service(&stored, on(None), &nobody()).is_empty());
    let refused = answer(ambre_bus::PushOutcome::Refused);
    let refused = switchboard.service(&refused, on(None), &nobody());
    assert!(
        matches!(refused.as_slice(), [Effect::Notice(notice)] if notice.kind == ToastKind::Error),
        "the user was not told"
    );
}

/// `CHROME-662`: the page of a document in the trash says so and waits for a
/// restore, which loads it again. An erasure ends it, by the word of the relay
/// or by the removal that comes with it, and raises no notice of a removal.
/// Another document changes nothing.
#[test]
fn the_page_follows_its_document_into_the_trash_and_out() {
    let mut switchboard = Switchboard::new(Page::Document);
    let doc = Id::<Document>::mint();
    let status = |effects: &[Effect<'_>]| {
        effects.iter().find_map(|e| match e {
            Effect::Status(status) => Some((status.hydrating, status.gone)),
            _ => None,
        })
    };
    let said = |document_id, state| UiEvent::DocumentTrash { document_id, state };
    let mut shown = on(Some(doc));
    shown.status.hydrating = Hydration::Idle;
    for (state, expected) in [
        (
            TrashState::InTrash,
            (Hydration::Idle, Some(TrashState::InTrash)),
        ),
        (TrashState::Restored, (Hydration::Hydrating, None)),
        (
            TrashState::Erased,
            (Hydration::Idle, Some(TrashState::Erased)),
        ),
    ] {
        let ev = said(doc, state);
        assert_eq!(
            status(&switchboard.service(&ev, shown, &nobody())),
            Some(expected)
        );
        let ev = said(Id::<Document>::mint(), state);
        assert!(switchboard.service(&ev, shown, &nobody()).is_empty());
    }

    shown.status.gone = Some(TrashState::InTrash);
    let removed = UiEvent::MemberRevoked {
        document_id: doc,
        revoked_user_id: Id::<User>::mint(),
    };
    let effects = switchboard.service(&removed, shown, &nobody());
    assert_eq!(
        status(&effects),
        Some((Hydration::Idle, Some(TrashState::Erased)))
    );
    assert!(effects.iter().all(|e| notice(e).is_none()));
}

/// `CHROME-756`: the page of a document this build does not read says so, and
/// raises no notice that leaves. The refusal of another document changes
/// nothing, and a restore from the trash reads the document again.
#[test]
fn the_page_of_a_document_this_build_does_not_read_says_so() {
    use ambre_core::SchemaRefusal;
    let mut switchboard = Switchboard::new(Page::Document);
    let doc = Id::<Document>::mint();
    let mut shown = on(Some(doc));
    shown.status.hydrating = Hydration::Hydrating;
    let refused = |document_id| UiEvent::DocumentRefused {
        document_id,
        refusal: SchemaRefusal::Newer,
    };
    let ours = refused(doc);
    let effects = switchboard.service(&ours, shown, &nobody());
    let [Effect::Status(status)] = effects.as_slice() else {
        panic!("one card, and no notice");
    };
    assert_eq!(status.refused, Some(Refused::Schema(SchemaRefusal::Newer)));
    assert_eq!(status.hydrating, Hydration::Idle, "the page loads for ever");
    assert_eq!(status.shows(), crate::chrome_status::Shows::Card);
    let other = refused(Id::<Document>::mint());
    assert!(switchboard.service(&other, shown, &nobody()).is_empty());

    shown.status = *status;
    for (state, expected) in [
        (
            TrashState::InTrash,
            Some(Refused::Schema(SchemaRefusal::Newer)),
        ),
        (TrashState::Restored, None),
    ] {
        let ev = UiEvent::DocumentTrash {
            document_id: doc,
            state,
        };
        let effects = switchboard.service(&ev, shown, &nobody());
        let [Effect::Status(status)] = effects.as_slice() else {
            panic!("{state:?}");
        };
        assert_eq!(status.refused, expected, "{state:?}");
    }
}

/// `CHROME-769`: the document opens again from the copy of the device, so the
/// card leaves and the page loads. Another document changes nothing.
#[test]
fn a_document_that_opens_again_takes_its_card_away() {
    let mut switchboard = Switchboard::new(Page::Document);
    let doc = Id::<Document>::mint();
    let mut shown = on(Some(doc));
    shown.status.hydrating = Hydration::Idle;
    shown.status.refused = Some(Refused::Schema(ambre_core::SchemaRefusal::Unreadable));
    let other = UiEvent::DocumentReopens {
        document_id: Id::<Document>::mint(),
    };
    assert!(switchboard.service(&other, shown, &nobody()).is_empty());
    let ours = UiEvent::DocumentReopens { document_id: doc };
    let effects = switchboard.service(&ours, shown, &nobody());
    let [Effect::Status(status)] = effects.as_slice() else {
        panic!("one change of the page, and no notice");
    };
    assert_eq!(status.refused, None);
    assert_eq!(status.hydrating, Hydration::Hydrating);
}

/// `CHROME-104`, `CHROME-486`: an open that meets a document the relay does
/// not hold fails as any other open, so the page names its expiry.
#[test]
fn an_open_of_an_erased_document_is_a_failed_open() {
    let mut switchboard = Switchboard::new(Page::Document);
    let doc = Id::<Document>::mint();
    let mut shown = on(Some(doc));
    shown.status.hydrating = Hydration::Hydrating;
    let ev = UiEvent::DocumentTrash {
        document_id: doc,
        state: TrashState::Erased,
    };
    let effects = switchboard.service(&ev, shown, &nobody());
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::Status(ChromeStatus {
                hydrating: Hydration::Idle,
                gone: None,
                refused: None,
                saves: crate::chrome_status::Saves::Kept,
                ..
            }),
            Effect::OpenFailed { document_id, .. }
        ] if *document_id == doc
    ));
}

/// `BUS-051`: a role that changes in the document in view is told, once per
/// change. A role that comes with the open is not, nor one of a document the
/// user does not see.
#[test]
fn a_role_that_changes_under_the_user_is_told() {
    let [shown, other] = [1, 2].map(|n| Id::<Document>::from_bytes([n; 16]));
    let told = |event: UiEvent| {
        super::access(&event)
            .into_iter()
            .find_map(|access| access.notice(Some(shown)))
            .map(|notice| notice.text)
    };
    let changed = |document_id, role| UiEvent::DocumentRole { document_id, role };
    let (lost, back) = (
        told(changed(shown, Role::Viewer)),
        told(changed(shown, Role::Editor)),
    );
    assert!(lost.is_some_and(|words| words.contains("may not be saved")));
    assert!(back.is_some_and(|words| words.contains("again")));
    assert_eq!(told(changed(other, Role::Viewer)), None);
    assert_eq!(
        told(UiEvent::DocumentReady {
            document_id: shown,
            role: Role::Viewer,
        }),
        None
    );
}

/// `BUS-052`: a reader is known before the open answers, from the list of
/// their documents. A later list never undoes what the open said of the
/// document in view, and a document lost takes no write.
#[test]
fn a_reader_is_known_before_the_open_answers() {
    let [shown, other] = [1, 2].map(|n| Id::<Document>::from_bytes([n; 16]));
    let listed = |document_id, role| super::Access {
        document_id,
        role,
        came: super::Came::Listed,
    };
    let mut named = super::NamedRoles::default();
    assert!(named.stands(listed(shown, Role::Viewer), Some(shown)));
    let ready = UiEvent::DocumentReady {
        document_id: shown,
        role: Role::Editor,
    };
    for access in super::access(&ready) {
        assert!(named.stands(access, Some(shown)));
    }
    assert!(!named.stands(listed(shown, Role::Viewer), Some(shown)));
    assert!(named.stands(listed(other, Role::Viewer), Some(shown)));

    for lost in [
        UiEvent::DocumentTrash {
            document_id: shown,
            state: TrashState::Erased,
        },
        UiEvent::MemberRevoked {
            document_id: shown,
            revoked_user_id: Id::from_bytes([9; 16]),
        },
    ] {
        let told = super::access(&lost);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].role, Role::Viewer);
        assert!(
            told[0].notice(Some(shown)).is_none(),
            "the page has its own words"
        );
    }
}

/// `CHROME-699`: the page follows the last role of the document in view. The
/// role of another document, or a document lost, says nothing of it.
#[test]
fn the_page_follows_the_role_of_the_document_in_view() {
    let [shown, other] = [1, 2].map(|n| Id::<Document>::from_bytes([n; 16]));
    let access = |role, came| super::Access {
        document_id: shown,
        role,
        came,
    };
    let during = super::Came::DuringSession;
    for (role, writing) in [
        (Role::Viewer, ambre_chrome::Writing::ReadOnly),
        (Role::Editor, ambre_chrome::Writing::Allowed),
        (Role::Owner, ambre_chrome::Writing::Allowed),
    ] {
        assert_eq!(access(role, during).writing(Some(shown)), Some(writing));
        assert_eq!(access(role, during).writing(Some(other)), None);
    }
    let lost = access(Role::Viewer, super::Came::WithLoss);
    assert_eq!(lost.writing(Some(shown)), None);
}

/// `CHROME-766`: an invite into a space, a channel or a direct message names
/// Murmure, never a document.
#[test]
fn an_invite_into_murmure_is_no_shared_document() {
    let shared = UiEvent::DocumentShared {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Murmure,
    };
    let effects = Switchboard::new(Page::Murmure).service(&shared, on(None), &nobody());
    assert_eq!(
        effects.first().and_then(notice),
        Some((Tone::Info, "You have a new invitation in Murmure"))
    );
}
