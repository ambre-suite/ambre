//! The form state of the version history of a document
//! (`ambre-spec-versions.md section 5`).
//!
//! It holds the list, the name being typed, the version the canvas shows and
//! the question before a restore. The Logic thread opens each version under an
//! identity of its own, which the canvas then shows in place of the document.
//! The view is `shell::version_history`.

use ambre_bus::{VersionAnswer, VersionFailure, VersionList, VersionRequest};
use ambre_core::id::{self, Document, Id};
use ambre_core::{DocVersion, DocVersionName, Validated};

ambre_core::define_flag! {
    /// Whether the page shows the list.
    pub(crate) enum Listing {
        /// The page shows its context panel.
        Closed,
        /// The list stands in the place of the panel.
        Open,
    }

    /// Which versions the list keeps.
    pub(crate) enum Kept {
        /// Every version.
        All,
        /// The ones a member named.
        Named,
    }
}

/// What the page reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The document as it stands.
    #[default]
    Current,
    /// A version is read, to show it or to copy it. The canvas keeps what it
    /// shows until then: the document, or the version `over`.
    Opening {
        version: Id<id::DocVersion>,
        purpose: Purpose,
        over: Option<Id<Document>>,
    },
    /// The version, under the identity the Logic thread gave it.
    Version(Id<id::DocVersion>, Id<Document>),
}

/// Why a version is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The canvas shows it.
    Show,
    /// A copy takes it, and the canvas keeps the document.
    Copy,
    /// The canvas shows it, and a copy takes it.
    ShowAndCopy,
}

/// The version whose name is being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Naming {
    /// One to save.
    New,
    /// One of the list.
    Of(Id<id::DocVersion>),
}

/// Whether the question before a restore stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Restore {
    #[default]
    Idle,
    /// The question is on the page.
    Asked,
    /// The Logic thread writes.
    Running,
}

/// What the history decides from.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct State {
    open: Listing,
    /// `None` until the Logic thread answers.
    versions: Option<Vec<DocVersion>>,
    /// Whether the list leaves out the versions nobody named.
    named_only: Kept,
    naming: Option<Naming>,
    typed: String,
    stage: Stage,
    restore: Restore,
    trouble: Option<VersionFailure>,
}

/// What happened to the history.
#[derive(Clone, Debug)]
pub(crate) enum Msg {
    /// The Ambre menu or the palette asked for the list.
    Opened,
    /// The list was closed, or a surface that takes its place opened.
    Closed,
    /// The page went to another document, or its document is gone.
    Left,
    /// The Logic thread answered.
    Told(VersionAnswer),
    /// The versions nobody named were hidden, or shown again.
    NamedOnly(Kept),
    /// A name is to be typed.
    NamePressed(Naming),
    Typed(String),
    /// The name was submitted.
    Named,
    NameCancelled,
    /// A version was chosen in the list.
    Picked(Id<id::DocVersion>),
    /// The current version was chosen in the list, or Back was pressed.
    BackPressed,
    /// A copy of the version the canvas shows.
    CopyPressed,
    /// A copy of a version of the list.
    CopyOf(Id<id::DocVersion>),
    /// The restore of the version the canvas shows.
    RestorePressed,
    RestoreConfirmed,
    RestoreCancelled,
    DeletePressed(Id<id::DocVersion>),
    /// Undo was pressed on the notice of a delete.
    DeleteUndone(Id<id::DocVersion>),
    /// Undo was pressed on the notice of a restore.
    RestoreUndone,
}

/// What the history asks of the page, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// A command on the versions of the document of the page.
    Send(VersionRequest),
    /// The canvas goes to this open version.
    ShowVersion(Id<Document>),
    /// The canvas goes back to the document of the page.
    ShowDocument,
    /// A copy of this open version becomes a document.
    Copy(Id<Document>),
    /// A notice.
    Say(Said),
}

/// A notice of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Saved,
    Deleted(Id<id::DocVersion>),
    Restored,
    /// The restore wrote nothing.
    NotRestored,
}

impl State {
    pub(crate) fn open(&self) -> Listing {
        self.open
    }

    /// The versions the list shows, `None` until they come.
    pub(crate) fn listed(&self) -> Option<Vec<DocVersion>> {
        let named = self.named_only == Kept::Named;
        self.versions.as_ref().map(|versions| {
            let shown = versions.iter().filter(|v| !named || v.name.is_some());
            shown.cloned().collect()
        })
    }

    pub(crate) fn named_only(&self) -> Kept {
        self.named_only
    }

    pub(crate) fn naming(&self) -> Option<Naming> {
        self.naming
    }

    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    /// The name typed, once it follows the rule of a name.
    pub(crate) fn name(&self) -> Option<Validated<DocVersionName>> {
        Validated::parse(self.typed.clone()).ok()
    }

    pub(crate) fn stage(&self) -> Stage {
        self.stage
    }

    /// The identity the canvas shows in place of the document.
    pub(crate) fn view(&self) -> Option<Id<Document>> {
        match self.stage {
            Stage::Current => None,
            Stage::Opening { over, .. } => over,
            Stage::Version(_, view) => Some(view),
        }
    }

    /// The version the page stands on: the one the canvas shows, or the one
    /// that takes its place in a moment.
    pub(crate) fn shown(&self) -> Option<DocVersion> {
        self.view()?;
        self.marked()
            .and_then(|version| self.find(version).cloned())
    }

    /// The version the list marks as chosen, `None` for the current one.
    pub(crate) fn marked(&self) -> Option<Id<id::DocVersion>> {
        match self.stage {
            Stage::Current => None,
            Stage::Opening {
                purpose: Purpose::Copy,
                ..
            } => None,
            Stage::Opening { version, .. } | Stage::Version(version, _) => Some(version),
        }
    }

    /// Whether the question before a restore stands.
    pub(crate) fn asks_restore(&self) -> bool {
        self.restore == Restore::Asked
    }

    /// Why the last version chosen did not open.
    pub(crate) fn trouble(&self) -> Option<VersionFailure> {
        self.trouble
    }

    fn find(&self, version: Id<id::DocVersion>) -> Option<&DocVersion> {
        self.versions.iter().flatten().find(|v| v.id == version)
    }

    /// Take `msg`, and answer what it asks.
    pub(crate) fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Opened => {
                if self.open == Listing::Open {
                    return Vec::new();
                }
                self.open = Listing::Open;
                self.versions = None;
                vec![Ask::Send(VersionRequest::Watch(VersionList::Shown))]
            }
            Msg::Closed => {
                if self.open == Listing::Closed {
                    return Vec::new();
                }
                let mut asks = self.leave_version();
                self.open = Listing::Closed;
                self.naming = None;
                self.trouble = None;
                asks.push(Ask::Send(VersionRequest::Watch(VersionList::Hidden)));
                asks
            }
            // The Logic thread drops the versions of a document that closes.
            Msg::Left => {
                *self = Self {
                    named_only: self.named_only,
                    ..Self::default()
                };
                Vec::new()
            }
            Msg::Told(event) => self.told(event),
            Msg::NamedOnly(named_only) => {
                self.named_only = named_only;
                Vec::new()
            }
            Msg::NamePressed(naming) => {
                self.typed = match naming {
                    Naming::New => String::new(),
                    Naming::Of(version) => self
                        .find(version)
                        .and_then(|v| v.name.as_ref())
                        .map(|name| name.as_str().to_owned())
                        .unwrap_or_default(),
                };
                self.naming = Some(naming);
                Vec::new()
            }
            Msg::Typed(text) => {
                self.typed = text;
                Vec::new()
            }
            Msg::Named => self.named(),
            Msg::NameCancelled => {
                self.naming = None;
                Vec::new()
            }
            Msg::Picked(version) => match self.stage {
                Stage::Version(shown, _) if shown == version => Vec::new(),
                _ => self.read(version, Purpose::Show),
            },
            Msg::BackPressed => self.leave_version(),
            Msg::CopyPressed => match self.stage {
                Stage::Version(_, view) => vec![Ask::Copy(view)],
                Stage::Current | Stage::Opening { .. } => Vec::new(),
            },
            Msg::CopyOf(version) => match self.stage {
                Stage::Version(shown, view) if shown == version => vec![Ask::Copy(view)],
                // The Logic thread holds one version at a time, so the copy
                // of another one shows it too.
                Stage::Version(..) => self.read(version, Purpose::ShowAndCopy),
                Stage::Opening { over: Some(_), .. } => self.read(version, Purpose::ShowAndCopy),
                Stage::Current | Stage::Opening { .. } => self.read(version, Purpose::Copy),
            },
            Msg::RestorePressed => {
                if matches!(self.stage, Stage::Version(..)) && self.restore == Restore::Idle {
                    self.restore = Restore::Asked;
                }
                Vec::new()
            }
            Msg::RestoreConfirmed => {
                if self.restore != Restore::Asked {
                    return Vec::new();
                }
                self.restore = Restore::Running;
                vec![Ask::Send(VersionRequest::Restore)]
            }
            Msg::RestoreCancelled => {
                if self.restore == Restore::Asked {
                    self.restore = Restore::Idle;
                }
                Vec::new()
            }
            Msg::DeletePressed(version) => {
                let mut asks = if self.marked() == Some(version) {
                    self.leave_version()
                } else {
                    Vec::new()
                };
                asks.push(Ask::Send(VersionRequest::Delete { version }));
                asks.push(Ask::Say(Said::Deleted(version)));
                asks
            }
            Msg::DeleteUndone(version) => {
                vec![Ask::Send(VersionRequest::PutBack { version })]
            }
            Msg::RestoreUndone => {
                let mut asks = self.leave_version();
                asks.push(Ask::Send(VersionRequest::UndoRestore));
                asks
            }
        }
    }

    /// Send the name typed, when it follows the rule.
    fn named(&mut self) -> Vec<Ask> {
        let (Some(naming), Some(name)) = (self.naming, self.name()) else {
            return Vec::new();
        };
        self.naming = None;
        match naming {
            Naming::New => vec![
                Ask::Send(VersionRequest::Save { name }),
                Ask::Say(Said::Saved),
            ],
            Naming::Of(version) => vec![Ask::Send(VersionRequest::Rename { version, name })],
        }
    }

    /// Ask the Logic thread for `version`. It drops the one the canvas shows,
    /// whose last picture stays until the next one comes.
    fn read(&mut self, version: Id<id::DocVersion>, purpose: Purpose) -> Vec<Ask> {
        self.trouble = None;
        self.restore = Restore::Idle;
        self.stage = Stage::Opening {
            version,
            purpose,
            over: self.view(),
        };
        vec![Ask::Send(VersionRequest::Open { version })]
    }

    /// Go back to the document, from a version or from the wait for one.
    fn leave_version(&mut self) -> Vec<Ask> {
        self.restore = Restore::Idle;
        let shown = self.view();
        if std::mem::take(&mut self.stage) == Stage::Current {
            return Vec::new();
        }
        shown
            .map(|_| Ask::ShowDocument)
            .into_iter()
            .chain([Ask::Send(VersionRequest::Close)])
            .collect()
    }

    fn told(&mut self, event: VersionAnswer) -> Vec<Ask> {
        match event {
            VersionAnswer::Listed(versions) => {
                if self.open == Listing::Open {
                    self.versions = Some(versions);
                }
                Vec::new()
            }
            VersionAnswer::Opened { version, outcome } => {
                let purpose = match self.stage {
                    Stage::Opening {
                        version: waited,
                        purpose,
                        ..
                    } if waited == version => purpose,
                    _ => return Vec::new(),
                };
                match outcome {
                    Ok(view) => self.opened(version, view, purpose),
                    Err(failure) => {
                        self.trouble = Some(failure);
                        self.leave_version()
                    }
                }
            }
            VersionAnswer::Restored(outcome) => {
                if self.restore != Restore::Running {
                    return Vec::new();
                }
                self.restore = Restore::Idle;
                if outcome.is_err() {
                    return vec![Ask::Say(Said::NotRestored)];
                }
                let mut asks = self.leave_version();
                asks.push(Ask::Say(Said::Restored));
                asks
            }
        }
    }

    /// The Logic thread holds `version` under the identity `view`.
    fn opened(
        &mut self,
        version: Id<id::DocVersion>,
        view: Id<Document>,
        purpose: Purpose,
    ) -> Vec<Ask> {
        if purpose == Purpose::Copy {
            self.stage = Stage::Current;
            return vec![Ask::Copy(view), Ask::Send(VersionRequest::Close)];
        }
        self.stage = Stage::Version(version, view);
        let mut asks = vec![Ask::ShowVersion(view), Ask::Send(VersionRequest::Show)];
        if purpose == Purpose::ShowAndCopy {
            asks.push(Ask::Copy(view));
        }
        asks
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "version_history_form_state_tests.rs"]
mod tests;
