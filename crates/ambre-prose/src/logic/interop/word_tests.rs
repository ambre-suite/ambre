//! The look of a table through a Word or an OpenDocument export, then an
//! import into a fresh document.

use ambre_bus::interop::{InteropAnswer, InteropRequest};
use ambre_core::{BorderLine, BorderPen, BorderPreset, PrintLength, Pt, Rgb};
use loro::TreeID;

use super::TextPackage;
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{document_with_table, pos, the_table};
use crate::message::{
    CellEdge, ExportFormat, ImportFormat, ProseCommand, ProseEvent, ProseImport, ReviewExport,
    TimeZone, WordExport,
};

/// When a test chooses its file: a whole second, as a Word date is.
const IMPORTED_AT: ambre_core::Instant<ambre_core::Authored> =
    ambre_core::Instant::<ambre_core::Authored>::new(1_800_000_000_000);

/// The file `state` writes in the format `export`.
fn exported(
    state: &mut ProseState,
    export: ExportFormat,
) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    state
        .handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(export)))
        .display
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.data),
            _ => None,
        })
        .expect("the export answers with a file")
}

/// The document `state` holds, written as `package` and read into a fresh
/// document.
pub(super) fn round_trip(state: &mut ProseState, package: TextPackage) -> ProseState {
    let options = WordExport {
        review: ReviewExport::Included,
        zone: TimeZone::UTC,
    };
    let (export, import) = match package {
        TextPackage::Word => (ExportFormat::Word(options), ImportFormat::Word),
        TextPackage::OpenDocument => (
            ExportFormat::OpenDocument(options),
            ImportFormat::OpenDocument,
        ),
    };
    let data = exported(state, export);
    let mut again = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    again.handle_converted_in_family(ProseCommand::Interop(InteropRequest::Import(ProseImport {
        format: import,
        data,
        now: IMPORTED_AT,
        zone: TimeZone::UTC,
    })));
    again
}

/// The edges of the cell at `row` and `col` of the table `state` holds.
fn edges(state: &ProseState, row: usize, col: usize) -> crate::message::CellEdges {
    let table = the_table(state);
    let cell = crate::logic::tables::tests::cell_at(state, table, row, col);
    document::cell_edges(&document::blocks(state.document()), &cell)
}

/// A table of two by two cells, each edge in its own line and colour. A
/// red dashed outline holds a thick blue line under the first row.
fn drawn_table() -> ProseState {
    let (mut state, table): (ProseState, TreeID) =
        document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let mut draw = |preset, line, colour| {
        state.handle_command(ProseCommand::DrawTableBorders(
            crate::message::TableBorders {
                table_id: block_id(table),
                start: pos((0, 0)),
                end: pos((1, 1)),
                preset,
                pen: BorderPen {
                    line,
                    colour: Some(Rgb::from_bits(colour)),
                },
            },
        ));
    };
    draw(BorderPreset::Outline, BorderLine::Dashed, 0x00ff_0000);
    draw(
        BorderPreset::InnerHorizontal,
        BorderLine::Thick,
        0x0000_00ff,
    );
    state
}

/// `PROSE-IO-180`: a Word export then import returns each edge of a cell
/// with its width, its line and its colour.
#[test]
fn a_word_round_trip_returns_each_edge_of_a_cell() {
    let mut state = drawn_table();
    let again = round_trip(&mut state, TextPackage::Word);
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(
            edges(&again, row, col),
            edges(&state, row, col),
            "({row}, {col})"
        );
    }
    let thick = edges(&again, 0, 0)
        .bottom
        .expect("the line under the first row");
    assert_eq!(
        thick,
        CellEdge {
            width: PrintLength::<Pt>::new(2.25),
            line: BorderLine::Thick,
            colour: Rgb::from_bits(0x0000_00ff),
        }
    );
}

/// `PROSE-IO-181`: an OpenDocument export then import returns each edge of
/// a cell with its width, its line and its colour.
#[test]
fn an_opendocument_round_trip_returns_each_edge_of_a_cell() {
    let mut state = drawn_table();
    let again = round_trip(&mut state, TextPackage::OpenDocument);
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(
            edges(&again, row, col),
            edges(&state, row, col),
            "({row}, {col})"
        );
    }
    let dashed = edges(&again, 1, 1).right.expect("the outline");
    assert_eq!(
        (dashed.line, dashed.colour),
        (BorderLine::Dashed, Rgb::from_bits(0x00ff_0000))
    );
}

/// A table of three rows of two cells, freshly inserted.
fn plain_table() -> (ProseState, TreeID) {
    document_with_table(ambre_core::PeerId::new(1), 3, 2)
}

/// `PROSE-IO-182`: a Word or OpenDocument export then import returns the
/// header rows of a table.
#[test]
fn a_round_trip_returns_the_header_rows() {
    for package in [TextPackage::Word, TextPackage::OpenDocument] {
        let (mut state, table) = plain_table();
        state.handle_command(ProseCommand::RepeatHeaderRows {
            table_id: block_id(table),
            through: ambre_core::index::Pos::new(1),
        });
        let again = round_trip(&mut state, package);
        let tree = document::blocks(again.document());
        assert_eq!(
            document::header_rows(&tree, &the_table(&again)).get(),
            2,
            "{package:?}"
        );
    }
}

/// `PROSE-IO-183`: a Word or OpenDocument export then import returns the
/// place of a table on the page.
#[test]
fn a_round_trip_returns_the_place_of_a_table() {
    use crate::message::TablePlace;
    for package in [TextPackage::Word, TextPackage::OpenDocument] {
        for place in [TablePlace::Left, TablePlace::Centre, TablePlace::Right] {
            let (mut state, table) = plain_table();
            state.handle_command(ProseCommand::SetTablePlace {
                table_id: block_id(table),
                place,
            });
            let again = round_trip(&mut state, package);
            let tree = document::blocks(again.document());
            assert_eq!(
                document::table_place(&tree, &the_table(&again)),
                place,
                "{package:?}"
            );
        }
    }
}

/// `PROSE-IO-184`: a Word or OpenDocument export writes the height a row
/// keeps at least, as an import reads it. A row of no height leaves none.
#[test]
fn a_round_trip_returns_the_height_a_row_keeps() {
    for package in [TextPackage::Word, TextPackage::OpenDocument] {
        let (mut state, table) = plain_table();
        state.handle_command(ProseCommand::ResizeTableRows {
            table_id: block_id(table),
            first: ambre_core::index::Pos::new(1),
            last: ambre_core::index::Pos::new(1),
            height: PrintLength::<Pt>::new(36.0),
        });
        let again = round_trip(&mut state, package);
        let tree = document::blocks(again.document());
        let grid = crate::logic::tables::Grid::read(&tree, &the_table(&again)).expect("a grid");
        let heights: Vec<Option<f32>> = grid
            .rows
            .iter()
            .map(|row| crate::logic::layout::pass::row_min_height(&tree, row).map(|h| h.get()))
            .collect();
        assert_eq!(heights, vec![None, Some(36.0), None], "{package:?}");
    }
}

/// `PROSE-IO-186`: a Word or OpenDocument export then import returns the
/// fill of a cell. A cell with no fill comes back with none.
#[test]
fn a_round_trip_returns_the_fill_of_a_cell() {
    use crate::message::CellFormat;
    let peach = Rgb::from_bits(0x00ff_cc99);
    for package in [TextPackage::Word, TextPackage::OpenDocument] {
        let (mut state, table) = plain_table();
        state.handle_command(ProseCommand::FormatTableCells {
            table_id: block_id(table),
            start: pos((1, 0)),
            end: pos((1, 1)),
            format: CellFormat::Fill(Some(peach)),
        });
        let again = round_trip(&mut state, package);
        let tree = document::blocks(again.document());
        let table = the_table(&again);
        let fill = |row, col| {
            let cell = crate::logic::tables::tests::cell_at(&again, table, row, col);
            crate::logic::layout::pass::cell_style(&tree, &cell)
                .fill
                .map(|fill| fill.rgb())
        };
        assert_eq!(fill(1, 0), Some(peach), "{package:?}");
        assert_eq!(fill(1, 1), Some(peach), "{package:?}");
        assert_eq!(fill(0, 0), None, "{package:?}");
    }
}

/// `PROSE-IO-191`, `PROSE-FEAT-487`: a file carries the name of its document
/// as its title. A new document with no name is told that title, and one with
/// a name is told nothing.
#[test]
fn the_title_of_a_file_names_a_new_document_with_no_name() {
    let name = |text| ambre_core::Validated::<ambre_core::Name>::parse(text).ok();
    let mut source = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    source.handle_command(ProseCommand::SetDocumentName {
        name: name("Workshop handbook"),
    });
    for (own, told) in [(None, name("Workshop handbook")), (name("Mine"), None)] {
        let file = exported(
            &mut source,
            ExportFormat::Word(WordExport {
                review: ReviewExport::Included,
                zone: TimeZone::UTC,
            }),
        );
        let mut again = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
        again.handle_command(ProseCommand::SetDocumentName { name: own });
        let outcome = again.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Import(ProseImport {
                format: ImportFormat::Word,
                data: file,
                now: IMPORTED_AT,
                zone: TimeZone::UTC,
            }),
        ));
        let title = outcome.display.into_iter().find_map(|event| match event {
            ProseEvent::FileTitled { title } => Some(title),
            _ => None,
        });
        assert_eq!(title, told);
    }
}
