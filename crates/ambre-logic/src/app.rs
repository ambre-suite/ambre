// ambre-logic/src/app.rs
// ============================================================================
// The two closed sums of the content plane: one variant per document type.
//
// Each application declares its own command and event in its crate
// (`BUS-032`). The sums live here, downstream of every application. The
// dispatch over them stays an exhaustive `match` the compiler proves
// (`BUS-002`), and the envelopes of `ambre-bus` carry them as a type parameter.
// `Embed` is how a view's own command enters the sum and its own event leaves
// it, at the launcher.
// ============================================================================

use ambre_bus::interop::{ExportedFile, InteropAnswer, InteropFailure};
use ambre_bus::{Embed, Mutation};
use ambre_murmure::message::Murmure;
use ambre_prose::message::{ProseCommand, ProseEvent};
use ambre_toile::message::{ToileCommand, ToileEvent};
use ambre_trame::message::{TrameCommand, TrameEvent};

/// The UI to Logic envelope as the Logic runtime receives it: the document
/// sum, and Murmure's channel plane.
pub type LogicCommand = ambre_bus::LogicCommand<AppCommand, Murmure>;
/// The Logic to UI envelope as the Logic runtime sends it.
pub type UiEvent = ambre_bus::UiEvent<AppEvent, Murmure>;

/// Application-specific command, UI Thread -> Logic thread.
///
/// Carried inside `LogicCommand::App`. The Logic dispatcher matches the
/// variant, routes it to the document's state, and produces zero or more
/// [`AppEvent`]s.
#[derive(Debug, Clone)]
pub enum AppCommand {
    /// Command for a Trame (spreadsheet) document.
    Trame(TrameCommand),
    /// Command for a Toile (whiteboard) document.
    Toile(ToileCommand),
    /// Command for a Prose (word processor) document.
    Prose(ProseCommand),
}

impl AppCommand {
    /// Whether this command writes nothing and yet sets where a later edit
    /// lands. That is the sheet, the cell, the open filter view, or the lines
    /// on screen. One given before the session identity is given again among
    /// the held edits (`AUTHOR-054`).
    pub(crate) fn places_edits(&self) -> bool {
        matches!(
            self,
            Self::Trame(
                TrameCommand::ActivateSheet { .. }
                    | TrameCommand::SetActiveCell { .. }
                    | TrameCommand::EndCellEdit { .. }
                    | TrameCommand::Shows { .. }
                    | TrameCommand::ActivateFilterView { .. }
                    | TrameCommand::OpenTemporaryView { .. }
                    | TrameCommand::LeaveFilterView { .. }
            )
        )
    }
}

impl Mutation for AppCommand {
    fn is_mutating(&self) -> bool {
        match self {
            Self::Trame(cmd) => cmd.is_mutating(),
            Self::Toile(cmd) => cmd.is_mutating(),
            Self::Prose(cmd) => cmd.is_mutating(),
        }
    }

    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::Trame(cmd) => cmd.traffic(),
            Self::Toile(cmd) => cmd.traffic(),
            Self::Prose(cmd) => cmd.traffic(),
        }
    }
}

/// Application-specific event, Logic thread -> UI Thread.
///
/// Carried inside `UiEvent::Viewport` and `UiEvent::Presence`. The `Command` /
/// `Event` suffix marks the direction at both the envelope and the payload
/// level.
#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Display event for a Trame (spreadsheet) document.
    Trame(TrameEvent),
    /// Display event for a Toile (whiteboard) document.
    Toile(ToileEvent),
    /// Display event for a Prose (word processor) document.
    Prose(ProseEvent),
}

impl AppEvent {
    /// The file a finished export carries, whichever application answered.
    #[must_use]
    pub fn exported_file(&self) -> Option<&ExportedFile> {
        match self {
            Self::Trame(TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }))
            | Self::Toile(ToileEvent::Interop(InteropAnswer::ExportReady { file, .. }))
            | Self::Prose(ProseEvent::Interop(InteropAnswer::ExportReady { file, .. })) => {
                Some(file)
            }
            _ => None,
        }
    }

    /// The failure of a conversion that produced nothing, whichever
    /// application answered.
    #[must_use]
    pub fn interop_failure(&self) -> Option<&InteropFailure> {
        match self {
            Self::Trame(TrameEvent::Interop(InteropAnswer::Failed(failure)))
            | Self::Toile(ToileEvent::Interop(InteropAnswer::Failed(failure)))
            | Self::Prose(ProseEvent::Interop(InteropAnswer::Failed(failure))) => Some(failure),
            _ => None,
        }
    }
}

/// One `Embed` per variant of each sum: the variant wraps the part, and the
/// projection gives back any other variant unchanged.
macro_rules! embed {
    ($sum:ident :: $variant:ident ($part:ty)) => {
        impl Embed<$part> for $sum {
            fn embed(part: $part) -> Self {
                Self::$variant(part)
            }

            fn project(self) -> Result<$part, Self> {
                match self {
                    Self::$variant(part) => Ok(part),
                    other => Err(other),
                }
            }

            fn peek(&self) -> Option<&$part> {
                match self {
                    Self::$variant(part) => Some(part),
                    _ => None,
                }
            }
        }
    };
}

embed!(AppCommand::Trame(TrameCommand));
embed!(AppCommand::Toile(ToileCommand));
embed!(AppCommand::Prose(ProseCommand));
embed!(AppEvent::Trame(TrameEvent));
embed!(AppEvent::Toile(ToileEvent));
embed!(AppEvent::Prose(ProseEvent));

// A sender that carries no document command, such as Murmure's page: nothing
// embeds into the sum from it, and nothing ever projects out to it.
ambre_bus::embed_nothing!(AppCommand, AppEvent);

/// The unit tests of this module.
#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
