//! The history of the document: the steps an undo walks back and the steps a
//! redo walks forward. A command that may fail sets its steps aside here.

use super::*;

ambre_core::define_flag! {
    /// Whether the command under way has a step yet.
    pub(super) enum Started {
        /// No commit of the command has landed.
        Not,
        /// The top step of the past is the command's.
        Yes,
    }
}

ambre_core::define_flag! {
    /// Whether the steps a hold keeps still come before the steps under way.
    pub(super) enum Below {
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
pub(super) struct Hold {
    /// The past as it stood when the command started, oldest first.
    pub(super) past: Vec<Step>,
    /// The future as it stood when the command started.
    future: Vec<Step>,
    pub(super) below: Below,
}

/// The history of the document: the steps an undo walks back, and the steps
/// a redo walks forward.
#[derive(Debug, Default)]
pub(super) struct History {
    pub(super) past: Vec<Step>,
    pub(super) future: Vec<Step>,
    pub(super) group: Group,
    /// The steps before the command under way, when that command may fail
    /// midway.
    pub(super) hold: Option<Hold>,
}

impl History {
    /// Take one recorded commit. A new step clears the redo side.
    pub(super) fn record(&mut self, chunk: Chunk, touched: HashSet<ContainerID>) {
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
    pub(super) fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
        self.group = Group::Closed;
        if let Some(hold) = &mut self.hold {
            *hold = Hold::default();
        }
    }

    /// Forget every step, for a commit no step can replay. A hold keeps its
    /// steps: a failure of its command takes that commit back too.
    pub(super) fn lose(&mut self) {
        self.past.clear();
        self.future.clear();
        self.group = Group::Closed;
        if let Some(hold) = &mut self.hold {
            hold.below = Below::Lost;
        }
    }

    /// Whether an undo has a step to take back, a held step included.
    pub(super) fn can_undo(&self) -> Availability {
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
    pub(super) fn hold(&mut self) {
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
    pub(super) fn release(&mut self) {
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
    pub(super) fn restore(&mut self) {
        let hold = self.hold.take().unwrap_or_default();
        self.past = hold.past;
        self.future = hold.future;
        self.group = Group::Closed;
    }

    /// End the step of the last command and open one for the next.
    pub(super) fn seal(&mut self) {
        self.close();
        self.group = Group::Open {
            started: Started::Not,
        };
    }

    /// End the group under way. The step it built keeps no set of touched
    /// containers: only an open step meets a peer's change.
    pub(super) fn close(&mut self) {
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
    pub(super) fn meet_import(&mut self, touched: &HashSet<ContainerID>) {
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
pub(super) enum Reach {
    /// Root maps and root lists alone.
    #[default]
    Roots,
    /// Every container, a tree node's creation hidden under the marker.
    Nested { hide: Option<Hide> },
}

impl Reach {
    /// The marker a tree node's creation hides under, if any.
    pub(super) fn hide(&self) -> Option<&Hide> {
        match self {
            Self::Roots => None,
            Self::Nested { hide } => hide.as_ref(),
        }
    }
}

/// The origins of a local commit no application records: the registry entry
/// (`AUTHOR-009`) and the replay of a step.
pub(super) const UNRECORDED: [CommitOrigin; 2] = [CommitOrigin::Peers, CommitOrigin::Recorded];
