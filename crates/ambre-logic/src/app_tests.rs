use super::*;
use ambre_bus::{Col, Instant, PageLoad, Row};
use ambre_core::id::{Element, Id, Sheet};
use ambre_core::index::Pos;
use ambre_toile::message::{PresencePayload, Viewport as ToileViewport};
use ambre_trame::message::SelectionKind;

/// Whether `T` can be encoded. The inherent constant applies when `T`
/// implements `Serialize`, and the trait's default applies otherwise.
struct Encodable<T>(std::marker::PhantomData<T>);

trait NotEncodable {
    const ENCODES: bool = false;
}

impl<T> NotEncodable for Encodable<T> {}

impl<T: serde::Serialize> Encodable<T> {
    const ENCODES: bool = true;
}

/// `BUS-001`: the two sums the UI to Logic path carries implement no
/// `Serialize`, as the envelopes around them do not
/// (`ambre_bus::host::the_ui_to_logic_path_carries_nothing_an_encoder_takes`).
#[test]
fn the_sums_on_the_ui_to_logic_path_carry_nothing_an_encoder_takes() {
    // Each probe is a constant, so a derive added tomorrow fails the build.
    const {
        assert!(!Encodable::<AppCommand>::ENCODES);
        assert!(!Encodable::<AppEvent>::ENCODES);
        assert!(Encodable::<ambre_bus::SyncCommand>::ENCODES);
    }
}

#[test]
fn a_projection_gives_back_its_own_variant_and_refuses_another() {
    let embedded = <AppCommand as Embed<TrameCommand>>::embed(TrameCommand::Undo);
    assert!(matches!(
        Embed::<TrameCommand>::project(embedded.clone()),
        Ok(TrameCommand::Undo)
    ));
    assert!(matches!(
        Embed::<ToileCommand>::project(embedded),
        Err(AppCommand::Trame(TrameCommand::Undo))
    ));
}

// -- Role gate: AppCommand::is_mutating (`architecture`) ------------------
//
// The classification decides what a viewer may still do, and getting it wrong is silent in
// both directions. A misclassified read-only command costs a viewer its navigation, and a
// misclassified write slips past the client gate. The two ends of each family are pinned
// here rather than trusted to review.

#[test]
fn read_only_and_local_commands_are_not_mutating() {
    let cases: Vec<AppCommand> = vec![
        // Trame: local view state.
        AppCommand::Trame(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::nth(1),
            row_start: Pos::<Row>::new(0),
            row_end: Pos::<Row>::new(4),
            col_start: Pos::<Col>::new(0),
            col_end: Pos::<Col>::new(4),
        }),
        AppCommand::Trame(TrameCommand::SetActiveCell {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            corner_row: Pos::<Row>::new(0),
            corner_col: Pos::<Col>::new(0),
            extra: vec![],
            kind: SelectionKind::Cells,
        }),
        AppCommand::Trame(TrameCommand::ActivateSheet {
            sheet_id: Id::<Sheet>::from_text("s1".to_owned()),
        }),
        // Trame: read-only queries.
        AppCommand::Trame(TrameCommand::RequestSelectionStats),
        AppCommand::Trame(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST)),
        AppCommand::Trame(TrameCommand::CutRange(ambre_bus::CopyTicket::FIRST)),
        AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Csv {
                sheet_id: None,
                delimiter: None,
                range: None,
            },
        )),
        // Toile: local playback and view state.
        AppCommand::Toile(ToileCommand::NextSlide),
        AppCommand::Toile(ToileCommand::ExitPresent),
        AppCommand::Toile(ToileCommand::SetViewport(ToileViewport::default())),
        // Toile: pure reads a viewer must keep (`toile-comments`,
        // `toile-presentation`): both answer with a projection and write nothing.
        AppCommand::Toile(ToileCommand::ReadComments { thread: None }),
        AppCommand::Toile(ToileCommand::ReadDeck),
        // Toile: ephemeral only -- a viewer still shows a cursor (`toile-presence`).
        AppCommand::Toile(ToileCommand::Presence {
            payload: PresencePayload::default(),
            now: Instant::<PageLoad>::new(0.0),
        }),
    ];
    for cmd in cases {
        assert!(
            !cmd.is_mutating(),
            "a viewer must keep this command: {cmd:?}"
        );
    }
}

/// `INTEROP-005`, `INTEROP-006`: in every application an import passes
/// the role gate as a write, and an export as a read.
#[test]
fn an_import_writes_and_an_export_reads_in_every_application() {
    let file = || ambre_core::Payload::<ambre_client_core::FileBytes>::new(b"a,b\n".to_vec());
    let imports = [
        AppCommand::Trame(TrameCommand::import_csv(ambre_trame::message::CsvImport {
            data: file(),
            delimiter: None,
            header: ambre_trame::message::HeaderRow::Absent,
            target_sheet_id: None,
            start_row: Pos::<Row>::new(0),
            start_col: Pos::<Col>::new(0),
        })),
        AppCommand::Toile(ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Svg,
            file(),
            kurbo::Point::ZERO,
        )),
        AppCommand::Prose(ambre_prose::message::ProseCommand::Interop(
            ambre_bus::interop::InteropRequest::Import(ambre_prose::message::ProseImport {
                format: ambre_prose::message::ImportFormat::Markdown,
                data: file(),
                now: ambre_core::Instant::<ambre_core::Authored>::new(0),
                zone: ambre_prose::message::TimeZone::UTC,
            }),
        )),
    ];
    let exports = [
        AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Csv {
                sheet_id: None,
                delimiter: None,
                range: None,
            },
        )),
        AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Ambre,
        )),
        AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Svg)),
        AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Pdf)),
        AppCommand::Prose(ambre_prose::message::ProseCommand::Interop(
            ambre_bus::interop::InteropRequest::Export(
                ambre_prose::message::ExportFormat::Markdown(
                    ambre_prose::message::MarkdownFlavor::Gfm,
                ),
            ),
        )),
    ];
    for cmd in imports {
        assert!(cmd.is_mutating(), "an import writes: {cmd:?}");
    }
    for cmd in exports {
        assert!(!cmd.is_mutating(), "an export reads: {cmd:?}");
    }
}

#[test]
fn writing_commands_are_mutating() {
    let cases: Vec<AppCommand> = vec![
        AppCommand::Trame(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "x".into(),
        }),
        AppCommand::Trame(TrameCommand::InsertRowAbove),
        AppCommand::Trame(TrameCommand::PasteText { text: "x".into() }),
        AppCommand::Trame(TrameCommand::Undo),
        AppCommand::Toile(ToileCommand::DeleteElements { ids: Vec::new() }),
        AppCommand::Toile(ToileCommand::DuplicateElements {
            ids: Vec::new(),
            delta: Default::default(),
        }),
        AppCommand::Toile(ToileCommand::Undo),
        // Reacting writes a per-user CRDT entry (`toile-reactions`): not presence.
        AppCommand::Toile(ToileCommand::ToggleReaction {
            targets: vec![Id::<Element>::mint_from(
                ambre_core::PeerId::new(1),
                ambre_toile::message::IdCounter::new(1),
            )],
            kind: ambre_toile::message::ReactionKind::Emoji(ambre_bus::Emoji::from("up")),
        }),
    ];
    for cmd in cases {
        assert!(cmd.is_mutating(), "this command writes the CRDT: {cmd:?}");
    }
}
