use ambre_bus::interop::{InteropAnswer, InteropRequest};
use ambre_convert::{Conversion, FileWork};
use ambre_core::{Count, Elements};
use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;
use crate::message::{ToileExport, ToileImportFormat};

/// A drawing of one rect.
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="4"/></svg>"#;

/// The module the host links for `conversion`, run in place.
fn serve(conversion: &Conversion) -> Result<ambre_convert::Converted, ambre_convert::ConvertError> {
    ambre_convert::Converter::load(conversion.family(), &ambre_core::Payload::new(Vec::new()))
        .and_then(|converter| converter.convert(conversion))
}

/// `ARCH-129`: an SVG import owes its read to the converter thread and
/// writes nothing. The answer lands the drawing.
#[test]
fn an_svg_import_owes_its_read_to_the_converter_thread_and_writes_on_the_answer() {
    let mut st = ToileState::new();
    let out = st.handle_conversion(ToileCommand::import(
        ToileImportFormat::Svg,
        ambre_core::Payload::new(SVG.to_vec()),
        Point::ZERO,
    ));
    assert!(
        out.update.is_none() && out.display.is_empty(),
        "nothing lands yet"
    );
    let requests = st.take_file_requests();
    let [(ticket, conversion)] = &requests[..] else {
        panic!("one read owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::ReadSvg { .. }));
    assert!(st.take_file_requests().is_empty(), "drained once");
    assert_eq!(st.file_work(*ticket), Some(FileWork::Read));
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    let landed = st
        .handle_file_converted(*ticket, serve(conversion))
        .expect("the ticket is the board's");
    assert!(landed.update.is_some(), "the answer writes the board");
    assert!(st.element_count() > Count::<Elements>::ZERO);
    assert_eq!(st.file_work(*ticket), None, "the job left");
    assert!(
        st.handle_file_converted(*ticket, serve(conversion))
            .is_none(),
        "a ticket lands once"
    );
}

/// `ARCH-129`: a Figma or Miro board and a deck each owe their read to
/// the module of their family. The board stays as it was until the
/// answer lands.
#[test]
fn a_board_or_deck_import_owes_its_read_to_the_converter_thread() {
    let cases = [
        (
            ToileImportFormat::Board,
            ambre_core::ConverterFamily::Boards,
        ),
        (ToileImportFormat::Pptx, ambre_core::ConverterFamily::Office),
        (ToileImportFormat::Odp, ambre_core::ConverterFamily::Office),
    ];
    for (format, family) in cases {
        let mut st = ToileState::new();
        let out = st.handle_conversion(ToileCommand::import(
            format.clone(),
            ambre_core::Payload::new(b"{}".to_vec()),
            Point::ZERO,
        ));
        assert!(
            out.update.is_none() && out.display.is_empty(),
            "{format:?}: nothing lands yet"
        );
        let requests = st.take_file_requests();
        let [(ticket, conversion)] = &requests[..] else {
            panic!("{format:?}: one read owed: {}", requests.len());
        };
        assert_eq!(conversion.family(), family, "{format:?}");
        assert!(
            matches!(
                conversion,
                Conversion::ReadBoard { .. }
                    | Conversion::ReadPptx { .. }
                    | Conversion::ReadOdp { .. }
            ),
            "{format:?}"
        );
        assert_eq!(st.file_work(*ticket), Some(FileWork::Read));
        assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    }
}

/// `ARCH-129`: a PowerPoint export walks the board on its command and owes
/// the write. The answer hands the file over, and writes nothing.
#[test]
fn a_pptx_export_owes_its_write_to_the_converter_thread() {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(10.0, 20.0),
        size: Size::new(30.0, 40.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let out = st.handle_conversion(ToileCommand::Interop(InteropRequest::Export(
        ToileExport::Pptx,
    )));
    assert!(out.display.is_empty(), "the write is in flight");
    let requests = st.take_file_requests();
    let [(ticket, conversion)] = &requests[..] else {
        panic!("one write owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::WritePptx { .. }));
    assert_eq!(st.file_work(*ticket), Some(FileWork::Write));
    let landed = st
        .handle_file_converted(*ticket, serve(conversion))
        .expect("the ticket is the board's");
    assert!(landed.update.is_none(), "an export writes nothing");
    assert!(matches!(
        landed.display.as_slice(),
        [ToileEvent::Interop(InteropAnswer::ExportReady { file, .. })]
            if file.data.as_bytes().starts_with(b"PK")
    ));
}
