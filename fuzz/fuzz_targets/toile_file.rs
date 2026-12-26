//! Any bytes a user imports onto a board, or a peer sends as a delta, read to
//! a result or to a typed error. The `.ambre` payload is wrapped in a valid
//! container, so the input reaches the schema gate and the CRDT engine. An SVG
//! file is read by the images engine the host links in place, then mapped. A
//! PowerPoint file is read by the office engine, then mapped onto the deck. A
//! picture takes the command of a dropped file, and the images engine answers
//! the decode the board asks for.
#![no_main]

use ambre_client_core::interop::InteropRequest;
use ambre_client_core::{FileBytes, docfile::write_ambre_plaintext};
use ambre_convert::{Conversion, Converted, Converter, JobFailure};
use ambre_core::ConverterFamily;
use ambre_core::id::{Document, Id};
use ambre_core::{DeltaBytes, DocType, MediaType, Payload, SnapshotBytes, Uuid};
use ambre_toile::ToileState;
use ambre_toile::logic::command::ToileRequest;
use ambre_toile::logic::interop::{Limits, import_deck, import_svg};
use ambre_toile::message::{ToileCommand, ToileImport, ToileImportFormat};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let limits = Limits::default();
    let picked = Payload::<FileBytes>::new(data.to_vec());
    let images = Converter::load(ConverterFamily::Images, &Payload::new(Vec::new()));
    if let Ok(converter) = &images
        && let Ok(Converted::Svg(tree)) = converter.convert(&Conversion::ReadSvg {
            data: picked.clone(),
        })
    {
        let _ = import_svg(&tree, &limits);
    }
    if let Ok(converter) = Converter::load(ConverterFamily::Office, &Payload::new(Vec::new()))
        && let Ok(Converted::Deck { deck, thumbs }) = converter.convert(&Conversion::ReadPptx {
            data: picked.clone(),
            bound: limits.max_image,
        })
        && let Ok(read) = ambre_convert::decode_imported_deck(&deck)
    {
        let _ = import_deck(
            &read,
            &thumbs,
            ambre_bus::interop::FileFormat::Pptx,
            &limits,
        );
    }
    let mut board = ToileState::new();
    let dropped =
        board.handle_command(ToileCommand::Interop(InteropRequest::Import(ToileImport {
            format: ToileImportFormat::Image(MediaType::from("image/png")),
            data: picked,
            at: Default::default(),
        })));
    for asked in dropped.requests {
        if let ToileRequest::DecodePicture { id, request } = asked
            && let Ok(converter) = &images
        {
            let read = match converter.convert(&request) {
                Ok(Converted::Pixels(pixels)) => Ok(pixels),
                _ => Err(JobFailure::Refused),
            };
            let _ = board.handle_decoded(id, read);
        }
    }
    let file = write_ambre_plaintext(
        DocType::Toile,
        Id::<Document>::from_uuid(Uuid::from_bytes([7; 16])),
        &Payload::<SnapshotBytes>::new(data.to_vec()),
    );
    let _ = ToileState::new().import_ambre_plaintext(&file);
    let _ = ToileState::new().apply_remote(&Payload::<DeltaBytes>::new(data.to_vec()));
});
