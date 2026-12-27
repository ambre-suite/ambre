//! The Murmure state of one session, its construction, and the helpers every
//! handler appends its outcome through.
//!
//! No handler sends on a queue (`BUS-010`). Each one appends what it owes the
//! other threads to its outcome, in the order it owes them. The dispatcher
//! fans the outcome out once the handler returns ([`Runtime::take_outcome`]).

use super::{
    Effect, StoreWrite, UiEvent, calls, channels, removals, spaces, threads, unopened, vouching,
};
use crate::ChannelState;
use crate::message::MurmureEvent;
use ambre_bus::{Request, RestCommand, Role, Seq, SyncCommand};
use ambre_core::id::{Call, Channel, Document, Id, Segment, Space, User};
use ambre_crdt::ledger::SeqLedger;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// How many commands a document holds while it waits for its session
/// identity (`ambre-spec-budgets.md` section 6). Past the cap a new command
/// is dropped and logged, so the ones held keep the order they came in.
pub(super) const HELD_EDITS_LIMIT: usize = 256;

/// The Murmure state of one session, held by the Logic thread.
///
/// `D` is the document sum of the Logic runtime. The runtime never builds one
/// of its variants: it names the sum only to build the envelope.
pub struct Runtime<D> {
    /// What the handlers owe the other threads since the last
    /// [`Runtime::take_outcome`]. A `Cell`, so a handler that reads the state
    /// alone still appends to it.
    outcome: Cell<Vec<Effect<D>>>,
    /// The signed-in user, from the relay's `SessionReady`.
    pub(super) my_user_id: Option<Id<User>>,
    /// Open Murmure channels, keyed by `channel_id`. A channel is several
    /// documents, and a remote delta finds its channel by the document it
    /// names (the Murmure engine spec). Removed on a close and on logout.
    pub(super) channels: HashMap<Id<Channel>, crate::ChannelState>,
    /// Channels on their way to open (the Murmure engine spec). `None` while
    /// the relay has not listed the documents yet. Moved to `channels` once
    /// every live document is in, and removed on a failure, a close or
    /// logout.
    pub(super) opening: HashMap<Id<Channel>, Option<crate::OpeningChannel>>,
    /// The relay's number of each delta a channel document took in, so its
    /// snapshot names the last delta it folds in (`SRV-083`). Keyed by
    /// document, dropped with its channel.
    pub(super) channel_ledgers: HashMap<Id<Document>, SeqLedger>,
    /// This user's read cursor on each channel document (the Murmure unread
    /// spec). The relay's activity answer sets it, and this client's own
    /// marks move it. Cleared on logout.
    pub(super) read_cursors: HashMap<Id<Document>, channels::ReadCursor>,
    /// Channels whose view closed: their documents left memory, and Sync
    /// counts them from their summaries alone (`RESID-004`). Removed on a
    /// reopen, a delete, a leave or logout.
    pub(super) closed_channels: HashMap<Id<Channel>, channels::ClosedChannel>,
    /// The channel of each segment and thread the relay's activity answer
    /// listed, so a thread's signal finds its channel (the Murmure threads
    /// spec). Cleared on logout.
    pub(super) document_channels: HashMap<Id<Document>, Id<Channel>>,
    /// The threads this client does not hold, counted from their summaries
    /// as light subscriptions. Removed when the thread opens, or with its
    /// channel.
    pub(super) watched_threads: HashMap<Id<Document>, threads::WatchedThread>,
    /// The signalled threads whose channel the next activity answer names.
    pub(super) unplaced_threads: HashSet<Id<Document>>,
    /// The channels of the user this session may watch unopened (the
    /// Murmure notifications spec). Cleared on logout.
    pub(super) listed_channels: unopened::ListedChannels,
    /// The space each public channel this session created or joined alone
    /// belongs to. A catalogue entry of any other space opens nothing of it
    /// (`MURMURE-879`). Cleared on logout.
    pub(super) homes: HashMap<Id<Channel>, Id<Space>>,
    /// The role this client holds on the `meta` of each open or opening
    /// channel, from the ready of that `meta` (`MURMURE-729`). A channel
    /// whose `meta` it cannot write keeps its listed hint. Dropped with the
    /// channel, and cleared on logout.
    pub(super) meta_roles: HashMap<Id<Document>, Role>,
    /// The open channels whose close the Sync worker was asked for (the
    /// Murmure segments spec). Removed on the answer, and with the channel.
    pub(super) closing_segments: HashSet<Id<Channel>>,
    /// The successor each channel's close names, kept across a failed close
    /// so the next ask registers the one already created. Removed once the
    /// relay answers, and with the channel.
    pub(super) close_successors: HashMap<Id<Channel>, Id<Segment>>,
    /// The edits and deletes a segment's lock refused, owed again as
    /// amendments. They leave at the channel's next tick, which stamps them.
    /// Removed with the channel.
    pub(super) owed_replays: HashMap<Id<Channel>, Vec<crate::Replay>>,
    /// The deltas a segment's lock refused before this client could write to
    /// the successor (`MURMURE-953`). They are moved at the channel's next
    /// tick that can. Removed with the channel.
    pub(super) locked_deltas: HashMap<Id<Channel>, super::segments::Refused>,
    /// The edits and deletes the storage cap refused, written again at the
    /// channel's next send (`MURMURE-868`). Removed with the channel.
    pub(super) capped_replays: HashMap<Id<Channel>, Vec<crate::Replay>>,
    /// Who watches each open channel and who types in it, with this client's
    /// own samples (the Murmure typing and presence spec). Taken on the
    /// first tick, removed with the channel and on logout.
    pub(super) channel_watchers: HashMap<Id<Channel>, crate::Watchers>,
    /// The asks of who is in the calls of each open channel (the Murmure
    /// calls spec).
    pub(super) call_asks: HashMap<Id<Channel>, calls::CallAsks>,
    /// The live calls of each channel this thread holds no state of (`MURMURE-691`), two at
    /// most. The first is the call the listing or a cue named first, the second the latest
    /// call a ring cue names. A cue is sealed by any member, so only the relay's answer of no state removes one
    /// (`MURMURE-910`, audit `W726`). Cleared on logout.
    pub(super) unheld_calls: HashMap<Id<Channel>, Vec<Id<Call>>>,
    /// The commands of a channel not yet open, each held until the channel opens. A decline
    /// of a ring opens its channel (the Murmure calls spec, the ring). Any other command waits
    /// on an open already asked (`MURMURE-838`).
    pub(super) held_for_open: HashMap<Id<Channel>, Vec<crate::message::MurmureCommand>>,
    /// Channels whose open went out before any catalogue listed them, so
    /// their log walked under the rule of a document (`SYNC-230`).
    pub(super) opened_unlisted: HashSet<Id<Channel>>,
    /// Channels whose unlisted open the relay's log refused. Each waits
    /// for a catalogue that lists it, then opens again under its rule. It
    /// fails once no space is left to list it (`SYNC-230`).
    pub(super) awaiting_listing: HashSet<Id<Channel>>,
    /// The asks of a join for the `meta` of a channel still opening, each answered once the
    /// open ends (`CALL-149`).
    pub(super) meta_asks: Vec<(Id<Call>, Id<Channel>)>,
    /// The members of each open or opening channel, as Sync lists them for
    /// its `meta` (`SYNC-150`). The `@` list offers them, and a mention of
    /// anyone else notifies no one (the Murmure mentions spec). Removed with
    /// the channel and on logout.
    pub(super) channel_members: HashMap<Id<Channel>, Vec<ambre_bus::MemberInfo>>,
    /// Open Murmure spaces, keyed by `space_id`: one document each (the
    /// Murmure spaces spec). Removed on a close and on logout.
    pub(super) spaces: HashMap<Id<Space>, spaces::OpenSpace>,
    /// Spaces on their way to open, with the payloads and the member rows
    /// that arrived before their document was ready.
    pub(super) space_opening: HashMap<Id<Space>, spaces::Opening>,
    /// Public channels the relay is creating, until it answers.
    pub(super) creating: HashMap<Id<Channel>, spaces::Creating>,
    /// Self-joins the relay has not answered yet, with their space.
    pub(super) joining: HashMap<Id<Channel>, Id<Space>>,
    /// Channel deletes the relay has not answered yet, with their space.
    pub(super) deleting: HashMap<Id<Channel>, (Id<Space>, ambre_bus::Instant<ambre_bus::Authored>)>,
    /// Channel leaves the relay has not answered yet, with their space.
    pub(super) leaving: HashMap<Id<Channel>, Id<Space>>,
    /// The removals from a channel that wait for it to open, so each leaves
    /// with the documents its sealed `meta` names (`SYNC-320`). Removed once
    /// the open ends, and on logout.
    pub(super) removals: HashMap<Id<Channel>, Vec<removals::Removal>>,
    /// The channels opened for a removal alone, which close again once it
    /// leaves. An open the view asks for takes the channel off.
    pub(super) opened_for_removal: HashSet<Id<Channel>>,
    /// The removals whose census set threads apart, with the threads, until
    /// the owner confirms their erasure (`MURMURE-738`).
    pub(super) unproven: HashMap<Id<Channel>, removals::Unproven>,
    /// The threads the owner confirmed to erase, which the next removals of
    /// the channel carry (`SYNC-333`).
    pub(super) confirmed: HashMap<Id<Channel>, Vec<Id<Document>>>,
    /// Leaves of a space held while its owner role passes on (the Murmure
    /// spaces spec). Each is keyed by the role change this runtime asked
    /// for, and holds the leave the view asked for.
    pub(super) handing_off: HashMap<Seq<Request>, (Seq<Request>, Id<Document>)>,
    /// The erases of a deleted message's files the relay has not answered,
    /// each with the document its file is stored under and its address.
    pub(super) erasing:
        HashMap<Seq<Request>, (Id<Document>, ambre_core::Validated<ambre_core::ContentHash>)>,
    /// The erases that did not reach the relay, asked again on the next
    /// connection (`ambre-spec-murmure-attachments.md`).
    pub(super) erase_owed: Vec<(Id<Document>, ambre_core::Validated<ambre_core::ContentHash>)>,
    /// Direct message requests the relay has not answered yet, keyed by the
    /// channel id each minted, with the channel it would create.
    pub(super) direct: HashMap<Id<Channel>, crate::ChannelState>,
    /// The whole content of a document this client created, sent as its first
    /// update once the Sync worker holds its session.
    pub(super) unsent: HashMap<Id<Document>, ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// The session identity Sync issued for a channel or a space document
    /// that no open channel or space holds yet, adopted once one does
    /// (`AUTHOR-002`).
    pub(super) murmure_identities:
        HashMap<Id<Document>, (ambre_core::PeerId, ambre_core::PeerEntry)>,
    /// The channel and space commands that write a document whose session
    /// identity has not landed, in the order they came (`AUTHOR-026`).
    pub(super) murmure_waiting: HashMap<Id<Document>, Vec<channels::HeldCommand>>,
    /// The roots whose own thread the relay linked before the thread went
    /// up, by that thread. Each root names its thread once the thread's
    /// first update left (the Murmure threads spec).
    pub(super) unnamed_roots: HashMap<Id<Document>, threads::UnnamedRoot>,
    /// The threads of each channel a receipt vouched for (`MURMURE-891`).
    pub(super) vouched: HashSet<(Id<Channel>, Id<Document>)>,
    /// The roots shown with no thread while the Sync worker checks one: the
    /// view each would show, and the receipts asked so far. A `RefCell`, so
    /// the emit that hides a thread records it.
    pub(super) unvouched: vouching::Unvouched,
}

impl<D> Default for Runtime<D> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D> Runtime<D> {
    /// A runtime with nothing open and no user signed in.
    #[must_use]
    pub fn new() -> Self {
        Self {
            outcome: Cell::new(Vec::new()),
            my_user_id: None,
            channels: HashMap::new(),
            opening: HashMap::new(),
            channel_ledgers: HashMap::new(),
            read_cursors: HashMap::new(),
            closed_channels: HashMap::new(),
            document_channels: HashMap::new(),
            watched_threads: HashMap::new(),
            unplaced_threads: HashSet::new(),
            listed_channels: unopened::ListedChannels::default(),
            homes: HashMap::new(),
            meta_roles: HashMap::new(),
            closing_segments: HashSet::new(),
            close_successors: HashMap::new(),
            owed_replays: HashMap::new(),
            locked_deltas: HashMap::new(),
            capped_replays: HashMap::new(),
            channel_watchers: HashMap::new(),
            call_asks: HashMap::new(),
            unheld_calls: HashMap::new(),
            held_for_open: HashMap::new(),
            opened_unlisted: HashSet::new(),
            awaiting_listing: HashSet::new(),
            meta_asks: Vec::new(),
            channel_members: HashMap::new(),
            spaces: HashMap::new(),
            space_opening: HashMap::new(),
            creating: HashMap::new(),
            joining: HashMap::new(),
            deleting: HashMap::new(),
            leaving: HashMap::new(),
            removals: HashMap::new(),
            opened_for_removal: HashSet::new(),
            unproven: HashMap::new(),
            confirmed: HashMap::new(),
            handing_off: HashMap::new(),
            erasing: HashMap::new(),
            erase_owed: Vec::new(),
            direct: HashMap::new(),
            unsent: HashMap::new(),
            murmure_identities: HashMap::new(),
            murmure_waiting: HashMap::new(),
            unnamed_roots: HashMap::new(),
            vouched: HashSet::new(),
            unvouched: std::cell::RefCell::new(HashMap::new()),
        }
    }

    /// What the handlers owe the other threads since the last call, in the
    /// order they owe it. The dispatcher fans it out after each handler.
    pub fn take_outcome(&mut self) -> Vec<Effect<D>> {
        self.settle_meta_asks();
        self.outcome.take()
    }

    /// The relay signed `user_id` in: each open space learns who this
    /// client is, and the erases that waited for a session leave again.
    pub fn session_ready(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
        self.spaces_know_me(user_id);
        self.retry_erases();
    }

    /// The user logs out: every channel, space and request of the session
    /// goes, so no later answer writes against it.
    pub fn logout(&mut self) {
        self.channels.clear();
        self.channel_ledgers.clear();
        self.opening.clear();
        self.meta_roles.clear();
        self.read_cursors.clear();
        self.closed_channels.clear();
        self.document_channels.clear();
        self.watched_threads.clear();
        self.unplaced_threads.clear();
        self.listed_channels = unopened::ListedChannels::default();
        self.homes.clear();
        self.closing_segments.clear();
        self.close_successors.clear();
        self.owed_replays.clear();
        self.locked_deltas.clear();
        self.capped_replays.clear();
        self.channel_watchers.clear();
        self.channel_members.clear();
        self.spaces.clear();
        self.space_opening.clear();
        self.creating.clear();
        self.joining.clear();
        // A request the relay has not answered belongs to this user. No
        // later session asks it again or acts on its answer (the Murmure
        // engine spec).
        self.deleting.clear();
        self.leaving.clear();
        self.removals.clear();
        self.opened_for_removal.clear();
        self.unproven.clear();
        self.confirmed.clear();
        self.erasing.clear();
        self.erase_owed.clear();
        self.call_asks.clear();
        // A join of a call this user asked waits on a `meta` no later
        // session answers (`MURMURE-909`, audit `W451`).
        self.meta_asks.clear();
        self.unheld_calls.clear();
        self.held_for_open.clear();
        self.opened_unlisted.clear();
        self.awaiting_listing.clear();
        self.handing_off.clear();
        self.direct.clear();
        self.unsent.clear();
        self.murmure_identities.clear();
        self.murmure_waiting.clear();
        self.unnamed_roots.clear();
        self.vouched.clear();
        self.unvouched.borrow_mut().clear();
    }

    /// Owe the view `event`. The order of the segments goes before the
    /// messages it places (`MURMURE-958`).
    pub(super) fn emit(&self, event: UiEvent<D>) {
        if let UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Messages { .. } | MurmureEvent::Unreadable { .. },
        } = &event
            && let Some(channel) = self.channels.get(channel_id)
        {
            self.tell_order(channel);
        }
        let event = self.name_first_reply(self.vouch_threads(event));
        self.owe(Effect::Ui(event));
    }

    /// Owe the view the order of the segments of `channel`, when it does not
    /// know it yet (`MURMURE-958`).
    pub(super) fn tell_order(&self, channel: &ChannelState) {
        if let Some(segments) = channel.order_to_tell() {
            self.owe(Effect::Ui(UiEvent::Channel {
                channel_id: channel.channel_id(),
                event: MurmureEvent::SegmentOrder { segments },
            }));
        }
    }

    /// Owe the Sync worker `command`.
    pub(super) fn ask(&self, command: SyncCommand) {
        self.owe(Effect::Sync(command));
    }

    /// Owe the local store `write` of `document_id`.
    pub(super) fn store(&self, document_id: Id<Document>, write: StoreWrite) {
        self.owe(Effect::Store(document_id, write));
    }

    /// Append `effect` to the outcome. The vector moves out and back, so no
    /// borrow of the cell is ever live. Kept out of line, so each handler
    /// that owes an effect pays one call and no copy of the push.
    #[inline(never)]
    pub(super) fn owe(&self, effect: Effect<D>) {
        let mut outcome = self.outcome.take();
        outcome.push(effect);
        self.outcome.set(outcome);
    }

    /// The relay refused to open `channel_id`: a channel still opening ends,
    /// and the view learns why. A channel no longer opening is left alone.
    pub fn opening_failed(&mut self, channel_id: Id<Channel>, failure: &ambre_bus::ApiFailure) {
        if self.opening.remove(&channel_id).is_some() {
            self.end_light_channel(channel_id);
            self.channel_open_failed(channel_id, failure);
        }
    }

    /// The key of `channel_id` was sealed again for its space: the space's
    /// catalogue takes it, and the open channel learns its key rotated.
    pub fn key_resealed(
        &mut self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        key: &ambre_bus::SealedChannelKey,
    ) {
        self.channel_resealed(space_id, channel_id, key);
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.key_rotated();
        }
    }

    /// The relay refused the role change a held leave waited on. Returns the
    /// leave the view asked for, which fails with it, or `None` for a request
    /// that held no leave.
    pub fn hand_off_refused(&mut self, id: Seq<Request>) -> Option<Seq<Request>> {
        self.handing_off.remove(&id).map(|(leave, _)| leave)
    }

    /// Hand an invite on as the dispatcher would: one that announces its
    /// member first waits for it, any other leaves for the relay.
    pub(super) fn forward_invite(&mut self, id: Seq<Request>, cmd: RestCommand) {
        if !self.announce_before_invite(id, &cmd) {
            self.ask(SyncCommand::Rest { id, cmd });
        }
    }
}
