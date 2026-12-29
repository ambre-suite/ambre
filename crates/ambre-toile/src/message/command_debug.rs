//! The debug form of a command: its variant and the shape of its fields, with
//! no word of the user (`ZK-006`).

use std::fmt;

use super::ToileCommand;

// A text a user typed prints its length alone, and every other field its own
// `Debug`. A log of a command carries none of the board's text.
impl fmt::Debug for ToileCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        macro_rules! fields {
            ($name:literal $(, $field:ident)*) => {
                f.debug_struct($name)$(.field(stringify!($field), $field))*.finish()
            };
        }
        macro_rules! tuple {
            ($name:literal, $value:expr) => {
                f.debug_tuple($name).field($value).finish()
            };
        }
        match self {
            Self::CreateElement {
                kind,
                at,
                size,
                content,
                fill,
                correlate,
            } => fields!("CreateElement", kind, at, size, content, fill, correlate),
            Self::MoveElements { ids, delta } => fields!("MoveElements", ids, delta),
            Self::AlignElements { ids, op } => fields!("AlignElements", ids, op),
            Self::ResizeElement { id, new } => fields!("ResizeElement", id, new),
            Self::PlaceElement { id, field } => fields!("PlaceElement", id, field),
            Self::RotateElement { id, radians } => fields!("RotateElement", id, radians),
            Self::RequestMedia { hashes, resolution } => {
                fields!("RequestMedia", hashes, resolution)
            }
            Self::RestyleElements { ids, edits } => fields!("RestyleElements", ids, edits),
            Self::DeleteElements { ids } => fields!("DeleteElements", ids),
            Self::CutElements { ids } => fields!("CutElements", ids),
            Self::SetText { id, base, text } => fields!("SetText", id, base, text),
            Self::FormatText { ids, edit } => fields!("FormatText", ids, edit),
            Self::SwitchText { ids, edit } => fields!("SwitchText", ids, edit),
            Self::LockElements { ids, lock } => fields!("LockElements", ids, lock),
            Self::ReorderAll { nodes, to } => fields!("ReorderAll", nodes, to),
            Self::GroupElements { ids } => fields!("GroupElements", ids),
            Self::UngroupElements { groups } => fields!("UngroupElements", groups),
            Self::SetFrameChildren { frame, add, remove } => {
                fields!("SetFrameChildren", frame, add, remove)
            }
            Self::RemoveFromFrames { ids } => fields!("RemoveFromFrames", ids),
            Self::RenameFrame { frame, name } => f
                .debug_struct("RenameFrame")
                .field("frame", frame)
                .field("name", &ambre_core::RedactedChars::of(name))
                .finish(),
            Self::SetSlideOrder { order } => fields!("SetSlideOrder", order),
            Self::AddSlide { near, at, format } => fields!("AddSlide", near, at, format),
            Self::DrawShape {
                shape,
                area,
                correlate,
            } => fields!("DrawShape", shape, area, correlate),
            Self::DrawFrame { area, correlate } => fields!("DrawFrame", area, correlate),
            Self::SetDocumentLocale { locale } => fields!("SetDocumentLocale", locale),
            Self::SeedDocumentLocale { locale } => fields!("SeedDocumentLocale", locale),
            Self::SeedNewDocument => f.write_str("SeedNewDocument"),
            Self::EditBoard(edit) => tuple!("EditBoard", edit),
            Self::NextSlide => f.write_str("NextSlide"),
            Self::PrevSlide => f.write_str("PrevSlide"),
            Self::GotoSlide(slide) => tuple!("GotoSlide", slide),
            Self::EnterPresent => fields!("EnterPresent"),
            Self::EnterPresentAt(frame) => tuple!("EnterPresentAt", frame),
            Self::ExitPresent => f.write_str("ExitPresent"),
            Self::SetPresentBroadcast(broadcast) => tuple!("SetPresentBroadcast", broadcast),
            Self::SetLiveStart(broadcast) => tuple!("SetLiveStart", broadcast),
            Self::FollowPresenter(user) => tuple!("FollowPresenter", user),
            Self::EditNotes { frame, base, delta } => f
                .debug_struct("EditNotes")
                .field("frame", frame)
                .field("base", &ambre_core::RedactedChars::of(base))
                .field("delta", delta)
                .finish(),
            Self::EditChart { id, write } => fields!("EditChart", id, write),
            Self::EditLayout { frame, edit } => fields!("EditLayout", frame, edit),
            Self::StepInLayout { id, step } => fields!("StepInLayout", id, step),
            Self::ToggleReaction { targets, kind } => fields!("ToggleReaction", targets, kind),
            Self::CreateComment { anchor, body, ts } => f
                .debug_struct("CreateComment")
                .field("anchor", anchor)
                .field("body", &ambre_core::RedactedChars::of(body))
                .field("ts", ts)
                .finish(),
            Self::ReplyComment { thread, body, ts } => f
                .debug_struct("ReplyComment")
                .field("thread", thread)
                .field("body", &ambre_core::RedactedChars::of(body))
                .field("ts", ts)
                .finish(),
            Self::EditComment {
                thread,
                message,
                delta,
                ts,
            } => fields!("EditComment", thread, message, delta, ts),
            Self::ResolveThread { thread, state } => fields!("ResolveThread", thread, state),
            Self::ReadComments { thread } => fields!("ReadComments", thread),
            Self::ReadDeck => f.write_str("ReadDeck"),
            Self::WatchNotes(id) => tuple!("WatchNotes", id),
            Self::PictureSlides {
                frames,
                size,
                theme,
            } => fields!("PictureSlides", frames, size, theme),
            Self::BooleanOp { op, ids, correlate } => fields!("BooleanOp", op, ids, correlate),
            Self::Undo => f.write_str("Undo"),
            Self::Redo => f.write_str("Redo"),
            Self::CreateConnector {
                from,
                from_anch,
                to,
                to_anch,
                path_type,
                arrows,
            } => fields!(
                "CreateConnector",
                from,
                from_anch,
                to,
                to_anch,
                path_type,
                arrows
            ),
            Self::RetargetConnector {
                id,
                endpoint,
                to,
                anch,
            } => fields!("RetargetConnector", id, endpoint, to, anch),
            Self::DeleteNodes { nodes } => fields!("DeleteNodes", nodes),
            Self::SetLink { id, link } => fields!("SetLink", id, link),
            Self::RestyleConnectors { ids, edits } => fields!("RestyleConnectors", ids, edits),
            Self::EditWires { ids, edit } => fields!("EditWires", ids, edit),
            Self::SetConnectorLabel { id, base, text } => f
                .debug_struct("SetConnectorLabel")
                .field("id", id)
                .field("base", &ambre_core::RedactedChars::of(base))
                .field("text", &ambre_core::RedactedChars::of(text))
                .finish(),
            Self::CommitStroke { points, style } => fields!("CommitStroke", points, style),
            Self::CopyElements { ids, ticket } => fields!("CopyElements", ids, ticket),
            Self::ReadPastedText { token, html } => f
                .debug_struct("ReadPastedText")
                .field("token", token)
                .field("html", &ambre_core::RedactedChars::of(html))
                .finish(),
            Self::PasteForeign {
                content,
                at,
                correlate,
            } => fields!("PasteForeign", content, at, correlate),
            Self::SplitNote { id } => fields!("SplitNote", id),
            Self::PasteElements { payload, at } => fields!("PasteElements", payload, at),
            Self::DuplicateElements { ids, delta } => fields!("DuplicateElements", ids, delta),
            Self::Find {
                query,
                from,
                direction,
            } => fields!("Find", query, from, direction),
            Self::RequestSelectionStats { ids, kind } => {
                fields!("RequestSelectionStats", ids, kind)
            }
            Self::RequestSelectionData { ids } => fields!("RequestSelectionData", ids),
            Self::RequestBoardIds => f.write_str("RequestBoardIds"),
            Self::Interop(command) => tuple!("Interop", command),
            Self::SetViewport(viewport) => tuple!("SetViewport", viewport),
            Self::Presence { payload, now } => fields!("Presence", payload, now),
        }
    }
}
