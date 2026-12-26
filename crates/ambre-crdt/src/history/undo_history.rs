//! The one undo history of a document, and what an undo or a redo wrote.

use super::*;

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
    /// The history reaches root maps, root lists and the plain keys of a
    /// nested map alone. A commit that writes another nested container, a
    /// container value or a text clears it.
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
    pub(super) fn held(&self) -> std::sync::MutexGuard<'_, Recorder> {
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
