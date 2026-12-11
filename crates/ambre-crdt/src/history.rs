//! One undo history for every application: each local commit records its own
//! inverse (`ambre-spec-undo.md section 3`).
//!
//! Loro's undo manager answers an undo by a checkout. A checkout rebuilds the
//! state of every map the item wrote. The undo of one cell write on a sheet of
//! 10k formulas so costs about 250 million instructions. The manager also
//! restores a value over a peer's later write (`UNDO-007`).
//!
//! So every edit records its own inverse, and no undo manager runs. A
//! subscription keeps a mirror of every container. Each local commit reads
//! what it overwrites from that mirror, before the mirror takes the commit:
//!
//! * a map key keeps its value on each side; a nested container a commit
//!   deletes is kept by value, and created again by value;
//! * a list element keeps its place and its neighbour, named by its value;
//! * a text keeps the characters each edit put in or took out, placed by Loro
//!   cursors;
//! * a tree node keeps its parent and its sibling; a node a commit created is
//!   hidden on an undo, never deleted.

mod ident;
mod list;
mod map_write;
mod record;
mod rich;
mod shot;
mod text;
mod tree;

use ambre_core::hash::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use ambre_core::crdt::{CommitOrigin, FoundationRoot};
use ambre_core::index::{Axis, Len};
use ambre_core::{Availability, HistoryStep};
use loro::event::{ContainerDiff, Diff, DiffEvent};
use loro::{
    Container, ContainerID, ContainerTrait, ContainerType, EventTriggerKind, IdSpan,
    InternalString, LoroDoc, LoroMap, LoroValue, Subscription, TreeID,
};

use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ident::{Commit, Idents};
use list::{ListWrite, plain, seq_list, take_list};
use map_write::MapWrite;
use record::{Mirror, Mirrored, Recorder};
use rich::Rich;
use shot::{Held, Parent, Shot, attach};
use text::{Direction, Shifts, TextWrite};
use tree::{Forest, Kept, TreeWrite};

/// The index space of a list: one slot per element.
#[derive(Debug, PartialEq, Eq)]
enum Slot {}

impl Axis for Slot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Slot");
}

/// The index space of a text: one place per Unicode scalar.
#[derive(Debug, PartialEq, Eq)]
enum Chars {}

impl Axis for Chars {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Chars");
}

/// The index space of the history: one place per step.
#[derive(Debug, PartialEq, Eq)]
pub enum Steps {}

impl Axis for Steps {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Steps");
}

/// The marker an undo of a tree node's creation writes into the node's map,
/// so the node hides and keeps its identity. A redo takes the marker off.
/// The application names the key and computes the value when the undo runs.
#[derive(Clone)]
pub struct Hide {
    /// The key of the node map the marker sits under.
    pub key: InternalString,
    /// The value the marker takes, read from the document when the undo runs.
    pub value: fn(&LoroDoc) -> LoroValue,
    /// The container that holds the node's content outside its map, when the
    /// application keeps one. The commit that creates the node creates that
    /// content too. An undo hides it with the node, and the step keeps no
    /// write of that commit into it.
    pub body: fn(TreeID) -> Option<ContainerID>,
}

impl std::fmt::Debug for Hide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hide")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// The new identity of each container a replay created again by value, and
/// of each character a replay put back (`UNDO-024`).
#[derive(Debug, Default, Clone)]
struct Renames {
    to: HashMap<ContainerID, ContainerID>,
    chars: Idents,
}

impl Renames {
    /// The identity `id` stands under now. A container created again twice
    /// follows the chain to its last identity.
    fn resolve(&self, id: &ContainerID) -> ContainerID {
        let mut now = id;
        // Each replay adds one link, so the chain is as long as the
        // history and holds no loop. The bound guards the walk all the same.
        for _ in 0..=self.to.len() {
            match self.to.get(now) {
                Some(next) => now = next,
                None => break,
            }
        }
        now.clone()
    }

    /// Note that the container `old` stands under `new` from now on. The link
    /// starts where the chain of `old` ends, so a step that names any
    /// identity the container ever had still reaches `new`.
    fn note(&mut self, old: &ContainerID, new: ContainerID) {
        let now = self.resolve(old);
        if now != new {
            self.to.insert(now, new);
        }
    }
}

ambre_core::define_flag! {
    /// Whether a commit wrote only what a step can replay.
    enum Replayable {
        /// Every write is one a step replays.
        Whole,
        /// A write the history cannot replay. It deleted a tree node, put a
        /// container in a list an earlier commit created, or created a node
        /// with no marker to hide it. Or it changed a container of a kind the
        /// history does not replay.
        Lost,
    }
}

ambre_core::define_flag! {
    /// Whether a list insert puts a new element in or moves one.
    enum Motion {
        /// A new element.
        Fresh,
        /// An element the same diff takes out elsewhere.
        Move,
    }
}

/// What one commit wrote, read against the mirror.
#[derive(Debug, Default, Clone)]
struct Chunk {
    maps: Vec<MapWrite>,
    lists: Vec<ListWrite>,
    texts: Vec<TextWrite>,
    trees: Vec<TreeWrite>,
    /// The containers the commit created, while the commit is read. A write
    /// into one rides its creation by value, so no step keeps it.
    born: HashSet<ContainerID>,
}

impl Chunk {
    /// Drop each write into a container the commit created, then the set of
    /// those containers. The creation carries what they hold: an undo takes
    /// it out whole, or hides it. A Prose import so keeps one tree write per commit. It
    /// kept a map write and a text write per paragraph before
    /// (`Prose document, held after an import` row of `ambre-spec-budgets.md`).
    /// The pass runs once the whole commit is read: the order of the
    /// container changes in an event is no part of the rule.
    fn settle(&mut self) {
        let born = std::mem::take(&mut self.born);
        self.maps.retain(|write| !born.contains(&write.map));
        self.lists.retain(|write| !born.contains(&write.list));
        self.texts.retain(|write| !born.contains(&write.text));
        self.maps.shrink_to_fit();
        self.lists.shrink_to_fit();
        self.texts.shrink_to_fit();
        for tree in &mut self.trees {
            tree.shrink_to_fit();
        }
        self.trees.shrink_to_fit();
    }

    /// Whether the commit wrote nothing a step replays.
    fn is_empty(&self) -> bool {
        self.maps.is_empty()
            && self.lists.is_empty()
            && self.texts.is_empty()
            && self.trees.is_empty()
    }
}

/// One step of the history: the commits of one command, oldest first.
#[derive(Debug, Default)]
struct Step {
    chunks: Vec<Chunk>,
    touched: HashSet<ContainerID>,
}

/// Whether the commits that come take part in the step of the command under
/// way.
#[derive(Debug, Default)]
enum Group {
    /// Each commit is a step of its own: no command runs, or a peer's change
    /// met what the command wrote.
    #[default]
    Closed,
    /// The commits of the command under way join one step.
    Open { started: Started },
}

ambre_core::define_flag! {
    /// Whether the command under way has a step yet.
    enum Started {
        /// No commit of the command has landed.
        Not,
        /// The top step of the past is the command's.
        Yes,
    }
}

ambre_core::define_flag! {
    /// Whether the steps a hold keeps still come before the steps under way.
    enum Below {
        /// No commit since the hold ended the history.
        Kept,
        /// A commit the history cannot replay landed since the hold: a
        /// command that completes drops the kept steps with the rest.
        Lost,
    }
}

/// The steps a command that may fail midway sets aside while it runs. Its
/// failure gives them back once its writes are taken back (`UNDO-021`).
#[derive(Debug, Default)]
struct Hold {
    /// The past as it stood when the command started, oldest first.
    past: Vec<Step>,
    /// The future as it stood when the command started.
    future: Vec<Step>,
    below: Below,
}

/// The history of the document: the steps an undo walks back, and the steps
/// a redo walks forward.
#[derive(Debug, Default)]
struct History {
    past: Vec<Step>,
    future: Vec<Step>,
    group: Group,
    /// The steps before the command under way, when that command may fail
    /// midway.
    hold: Option<Hold>,
}

impl History {
    /// Take one recorded commit. A new step clears the redo side.
    fn record(&mut self, chunk: Chunk, touched: HashSet<ContainerID>) {
        if chunk.is_empty() {
            return;
        }
        let joins = matches!(
            self.group,
            Group::Open {
                started: Started::Yes
            }
        );
        match self.past.last_mut().filter(|_| joins) {
            Some(step) => {
                step.chunks.push(chunk);
                step.touched.extend(touched);
            }
            None => self.past.push(Step {
                chunks: vec![chunk],
                touched,
            }),
        }
        if let Group::Open { started } = &mut self.group {
            *started = Started::Yes;
        }
        self.future.clear();
    }

    /// Forget every step, for a new identity: the steps a hold keeps go too.
    fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
        self.group = Group::Closed;
        if let Some(hold) = &mut self.hold {
            *hold = Hold::default();
        }
    }

    /// Forget every step, for a commit no step can replay. A hold keeps its
    /// steps: a failure of its command takes that commit back too.
    fn lose(&mut self) {
        self.past.clear();
        self.future.clear();
        self.group = Group::Closed;
        if let Some(hold) = &mut self.hold {
            hold.below = Below::Lost;
        }
    }

    /// Whether an undo has a step to take back, a held step included.
    fn can_undo(&self) -> Availability {
        Availability::from_bool(
            !self.past.is_empty()
                || self
                    .hold
                    .as_ref()
                    .is_some_and(|hold| hold.below == Below::Kept && !hold.past.is_empty()),
        )
    }

    /// Open the step of a command that may fail midway, and set the steps
    /// before it aside.
    fn hold(&mut self) {
        self.release();
        self.hold = Some(Hold {
            past: std::mem::take(&mut self.past),
            future: std::mem::take(&mut self.future),
            below: Below::Kept,
        });
        self.seal();
    }

    /// The held command completed: its steps go on top of the held ones.
    /// The held future survives only a command that recorded no step.
    fn release(&mut self) {
        let Some(hold) = self.hold.take() else {
            return;
        };
        if hold.below == Below::Kept {
            let mut past = hold.past;
            if self.past.is_empty() {
                self.future = hold.future;
            }
            past.append(&mut self.past);
            self.past = past;
        }
        self.close();
    }

    /// The held command failed, and its writes were taken back: the history
    /// stands as it did before the command.
    fn restore(&mut self) {
        let hold = self.hold.take().unwrap_or_default();
        self.past = hold.past;
        self.future = hold.future;
        self.group = Group::Closed;
    }

    /// End the step of the last command and open one for the next.
    fn seal(&mut self) {
        self.close();
        self.group = Group::Open {
            started: Started::Not,
        };
    }

    /// End the group under way. The step it built keeps no set of touched
    /// containers: only an open step meets a peer's change.
    fn close(&mut self) {
        if matches!(
            self.group,
            Group::Open {
                started: Started::Yes
            }
        ) && let Some(step) = self.past.last_mut()
        {
            step.touched = HashSet::default();
        }
        self.group = Group::Closed;
    }

    /// A peer's change that meets what the open step wrote ends it. Each later
    /// commit is then a step of its own, as the undo manager ends its group.
    fn meet_import(&mut self, touched: &HashSet<ContainerID>) {
        let met = matches!(
            self.group,
            Group::Open {
                started: Started::Yes
            }
        ) && self
            .past
            .last()
            .is_some_and(|step| !step.touched.is_disjoint(touched));
        if met {
            self.close();
        }
    }
}

/// Which containers a history records.
#[derive(Debug, Default)]
enum Reach {
    /// Root maps and root lists alone.
    #[default]
    Roots,
    /// Every container, a tree node's creation hidden under the marker.
    Nested { hide: Option<Hide> },
}

impl Reach {
    /// The marker a tree node's creation hides under, if any.
    fn hide(&self) -> Option<&Hide> {
        match self {
            Self::Roots => None,
            Self::Nested { hide } => hide.as_ref(),
        }
    }
}

/// The origins of a local commit no application records: the registry entry
/// (`AUTHOR-009`) and the replay of a step.
const UNRECORDED: [CommitOrigin; 2] = [CommitOrigin::Peers, CommitOrigin::Recorded];

/// The one undo history of a document: each local commit records its own
/// inverse, read against a mirror of every container (`ambre-spec-undo.md section 3`).
///
/// It records maps, lists and texts at any depth, and the creations and moves
/// of a tree. A commit it cannot replay clears it: a tree node deleted, a
/// container put into a list an earlier commit created, or a counter.
pub struct UndoHistory {
    recorder: Arc<Mutex<Recorder>>,
    /// Keeps the recorder subscribed for the life of the history.
    _watch: Subscription,
    /// Keeps the span of each local commit noted for the life of the history.
    _commits: Subscription,
}

impl Drop for UndoHistory {
    /// Let go of the recorder's handle on the document while the subscription
    /// still stands, and outside the lock. The last handle commits what is
    /// pending as it drops. Dropped inside the unsubscription, that commit
    /// would wait on the lock Loro holds to unsubscribe.
    fn drop(&mut self) {
        let reader = self.held().reader.take();
        drop(reader);
    }
}

impl std::fmt::Debug for UndoHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UndoHistory").finish_non_exhaustive()
    }
}

impl UndoHistory {
    /// Record every local commit of `doc` from now on, its mirror read from
    /// what `doc` holds now. A commit whose origin starts with one of
    /// `skipped`, or with an origin no application records, is no step.
    ///
    /// The history reaches root maps and root lists alone: a commit that
    /// writes a nested container, a container value or a text clears it.
    #[must_use]
    pub fn watch(doc: &LoroDoc, skipped: &[CommitOrigin]) -> Self {
        Self::start(doc, skipped, Reach::Roots)
    }

    /// [`watch`](Self::watch), reaching every container: nested maps and
    /// lists, texts and trees. An undo of a tree node's creation hides the node
    /// under `hide`; with no marker, a commit that creates a node clears the
    /// history.
    #[must_use]
    pub fn watch_nested(doc: &LoroDoc, skipped: &[CommitOrigin], hide: Option<Hide>) -> Self {
        Self::start(doc, skipped, Reach::Nested { hide })
    }

    fn start(doc: &LoroDoc, skipped: &[CommitOrigin], reach: Reach) -> Self {
        let commit: Arc<Mutex<Option<IdSpan>>> = Arc::default();
        // A lock of its own: a replay commits while the recorder is locked.
        let noted = Arc::clone(&commit);
        let commits = doc.subscribe_pre_commit(Box::new(move |payload| {
            let meta = &payload.change_meta;
            let span = i32::try_from(meta.len)
                .ok()
                .and_then(|len| meta.id.counter.checked_add(len))
                .map(|end| IdSpan::new(meta.id.peer, meta.id.counter, end));
            *noted.lock().unwrap_or_else(PoisonError::into_inner) = span;
            true
        }));
        let recorder = Arc::new(Mutex::new(Recorder {
            mirror: Mirror::read(doc),
            history: History::default(),
            renames: Renames::default(),
            reach,
            reader: Some(doc.clone()),
            commit,
        }));
        let into = Arc::clone(&recorder);
        let skipped: Vec<CommitOrigin> = UNRECORDED.iter().chain(skipped).copied().collect();
        let watch = doc.subscribe_root(Arc::new(move |event: DiffEvent<'_>| {
            let mut held = into.lock().unwrap_or_else(PoisonError::into_inner);
            held.take(&event, &skipped);
        }));
        Self {
            recorder,
            _watch: watch,
            _commits: commits,
        }
    }

    /// The recorder, locked.
    fn held(&self) -> std::sync::MutexGuard<'_, Recorder> {
        self.recorder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether an undo has a step to take back.
    #[must_use]
    pub fn can_undo(&self) -> Availability {
        self.held().history.can_undo()
    }

    /// Whether a redo has a step to do again.
    #[must_use]
    pub fn can_redo(&self) -> Availability {
        Availability::from_bool(!self.held().history.future.is_empty())
    }

    /// Whether `step` has a step to take, back or forward.
    #[must_use]
    pub fn can(&self, step: HistoryStep) -> Availability {
        match step {
            HistoryStep::Undo => self.can_undo(),
            HistoryStep::Redo => self.can_redo(),
        }
    }

    /// How many steps an undo can take back, for the tests that count them.
    #[must_use]
    pub fn depth(&self) -> Len<Steps> {
        let held = self.held();
        let history = &held.history;
        let kept = history
            .hold
            .as_ref()
            .filter(|hold| hold.below == Below::Kept)
            .map_or(0, |hold| hold.past.len());
        Len::of(history.past.len() + kept)
    }

    /// End the step of the last command and open one for the command that
    /// starts: every commit it makes joins one step.
    pub fn seal(&self) {
        self.held().history.seal();
    }

    /// End the step under way: each later commit is a step of its own until
    /// the next [`seal`](Self::seal).
    pub fn close(&self) {
        self.held().history.close();
    }

    /// Forget every step, for a new identity: a step names this peer's work.
    /// The steps a [`hold`](Self::hold) keeps go too.
    pub fn clear(&self) {
        self.held().history.clear();
    }

    /// Open the step of a command that may fail midway, as
    /// [`seal`](Self::seal) does, and set the steps before it aside
    /// (`UNDO-021`). A commit the history cannot replay then forgets the
    /// steps of the command alone. The command ends with
    /// [`release`](Self::release) or [`restore`](Self::restore).
    pub fn hold(&self) {
        self.held().history.hold();
    }

    /// End the held command that completed, and close its step. Its steps
    /// go on top of the held ones. A commit the history could not replay
    /// since the hold forgets the held steps: no undo walks past it.
    pub fn release(&self) {
        self.held().history.release();
    }

    /// End the held command that failed, once the caller took back every
    /// write it made. The history then stands as it did at the hold, both
    /// sides, and keeps no step of the command. With no hold, it forgets
    /// every step.
    pub fn restore(&self) {
        self.held().history.restore();
    }

    /// Take back the step of the command under way, and forget it: neither
    /// side keeps it, so no redo writes it again. The step under way then
    /// ends. Nothing is committed: the caller commits under
    /// [`CommitOrigin::Recorded`], as for [`write`](Self::write).
    ///
    /// A command that failed midway calls it, so its partial writes leave the
    /// document as the command found it. [`Replayed::Nothing`] when the
    /// command holds no step: it recorded none yet, or a commit the history
    /// cannot replay cleared it. `doc` is then untouched, and no earlier step
    /// is taken back.
    pub fn withdraw(&self, doc: &LoroDoc) -> Replayed {
        let (taken, renames) = {
            let mut held = self.held();
            let started = matches!(
                held.history.group,
                Group::Open {
                    started: Started::Yes
                }
            );
            held.history.group = Group::Closed;
            let taken = if started {
                held.history.past.pop()
            } else {
                None
            };
            (taken, held.renames.clone())
        };
        let Some(mut taken) = taken else {
            return Replayed::Nothing;
        };
        // The cursors are read unlocked, as `write` reads them.
        taken.read(doc, &renames);
        let mut held = self.held();
        let held = &mut *held;
        taken.write(
            doc,
            HistoryStep::Undo,
            &held.mirror,
            &mut held.renames,
            held.reach.hide(),
        );
        Replayed::Step
    }

    /// Write one step of the history into `doc`, back or forward, and move
    /// it to the other side. Nothing is committed: the caller commits under
    /// [`CommitOrigin::Recorded`], so the replay records no step.
    /// [`Replayed::Nothing`] when that side is empty, and `doc` is untouched.
    pub fn write(&self, doc: &LoroDoc, step: HistoryStep) -> Replayed {
        let (taken, renames) = {
            let mut held = self.held();
            let taken = match step {
                HistoryStep::Undo => held.history.past.pop(),
                HistoryStep::Redo => held.history.future.pop(),
            };
            (taken, held.renames.clone())
        };
        let Some(mut taken) = taken else {
            return Replayed::Nothing;
        };
        // Every cursor is read before anything is written. The recorder stays
        // unlocked meanwhile. A cursor on a gone character makes Loro commit
        // what is pending, and that commit reaches the subscription.
        taken.read(doc, &renames);
        let mut held = self.held();
        let held = &mut *held;
        taken.write(
            doc,
            step,
            &held.mirror,
            &mut held.renames,
            held.reach.hide(),
        );
        match step {
            HistoryStep::Undo => held.history.future.push(taken),
            HistoryStep::Redo => held.history.past.push(taken),
        }
        Replayed::Step
    }
}

ambre_core::define_flag! {
    /// Whether [`UndoHistory::write`] had a step to write.
    pub enum Replayed {
        /// That side of the history was empty.
        Nothing,
        /// A step was written and moved to the other side.
        Step,
    }
}

impl Step {
    /// Read every cursor of the step's text edits, before anything is written.
    fn read(&mut self, doc: &LoroDoc, renames: &Renames) {
        for chunk in &mut self.chunks {
            for text in &mut chunk.texts {
                text.read(doc, renames);
            }
        }
    }

    /// Write the step into `doc`: `Undo` takes each commit back, the last
    /// first, and `Redo` makes each again, the first first. `mirror` holds
    /// the lists as they stand before the replay.
    fn write(
        &mut self,
        doc: &LoroDoc,
        step: HistoryStep,
        mirror: &Mirror,
        renames: &mut Renames,
        hide: Option<&Hide>,
    ) {
        let undo = match step {
            HistoryStep::Undo => Direction::Back,
            HistoryStep::Redo => Direction::Forward,
        };
        let chunks: Vec<&mut Chunk> = match undo {
            Direction::Back => self.chunks.iter_mut().rev().collect(),
            Direction::Forward => self.chunks.iter_mut().collect(),
        };
        // Each list is read once for the whole step, then followed as the
        // step writes it. Each text follows the places the step moved.
        let mut read: HashMap<ContainerID, Vec<LoroValue>> = HashMap::default();
        let mut shifts: HashMap<ContainerID, Shifts> = HashMap::default();
        let mut roots: HashMap<ContainerID, Option<LoroMap>> = HashMap::default();
        for chunk in chunks {
            let Chunk {
                maps,
                lists,
                texts,
                trees,
                born: _,
            } = chunk;
            let write_lists = |read: &mut HashMap<ContainerID, Vec<LoroValue>>,
                               renames: &Renames| {
                let writes: Vec<&ListWrite> = match undo {
                    Direction::Back => lists.iter().rev().collect(),
                    Direction::Forward => lists.iter().collect(),
                };
                for write in writes {
                    let id = renames.resolve(&write.list);
                    let Some(list) = seq_list(doc, &id) else {
                        continue;
                    };
                    let cur = read.entry(id.clone()).or_insert_with(|| {
                        match mirror.containers.get(&id) {
                            Some(Mirrored::List(items)) => items.clone(),
                            _ => list.values(),
                        }
                    });
                    write.write(&list, cur, step);
                }
            };
            let texts = texts.iter_mut();
            match undo {
                Direction::Back => {
                    for text in texts.rev() {
                        text.write(doc, undo, renames, &mut shifts);
                    }
                    write_lists(&mut read, renames);
                    for write in maps.iter_mut() {
                        write.write(doc, undo, renames, &mut roots);
                    }
                    for tree in trees.iter_mut().rev() {
                        tree.write(doc, undo, hide);
                    }
                }
                Direction::Forward => {
                    for tree in trees.iter_mut() {
                        tree.write(doc, undo, hide);
                    }
                    for write in maps.iter_mut() {
                        write.write(doc, undo, renames, &mut roots);
                    }
                    write_lists(&mut read, renames);
                    for text in texts {
                        text.write(doc, undo, renames, &mut shifts);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod format_tests;

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod ident_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
