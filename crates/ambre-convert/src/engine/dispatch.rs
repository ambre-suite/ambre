//! The one entry of the engine: a conversion decoded, run by the family
//! that carries it, and its answer encoded.

#[cfg(feature = "tables")]
use ambre_client_core::FileBytes;
use ambre_core::FileRefusal;
#[cfg(not(feature = "tables"))]
use ambre_core::Payload;
#[cfg(feature = "tables")]
use ambre_core::{Count, Payload};

#[cfg(feature = "boards")]
use super::board;
#[cfg(feature = "markup")]
use super::html;
#[cfg(any(feature = "images", feature = "office"))]
use super::picture;
#[cfg(feature = "pdf")]
use super::png;
#[cfg(feature = "markup")]
use super::prose;
#[cfg(any(feature = "office", feature = "pdf", feature = "images"))]
use super::refusal;
#[cfg(any(feature = "spell_en", feature = "spell_fr"))]
use super::spell;
#[cfg(feature = "images")]
use super::svg;
#[cfg(feature = "versions")]
use super::version;
#[cfg(feature = "images")]
use super::webp;
#[cfg(any(
    feature = "tables",
    feature = "pdf",
    feature = "markup",
    feature = "images",
    feature = "office",
    feature = "boards",
    feature = "spell_en",
    feature = "spell_fr",
    feature = "versions"
))]
use crate::Converted;
use crate::{Answer, Conversion, EncodedAnswer, EncodedRequest};
#[cfg(feature = "tables")]
use crate::{CsvCut, CsvDelimiter, CsvRecords, CsvRoom, FirstRecord};

/// Run the conversion `request` encodes, and encode its answer.
///
/// Never fails. A request that does not decode answers a refusal. An answer
/// postcard cannot write leaves the bytes empty, which the loader reads as
/// malformed.
pub fn run(request: &Payload<EncodedRequest>) -> Payload<EncodedAnswer> {
    let answer: Answer = match postcard::from_bytes::<Conversion>(request.as_bytes()) {
        Ok(conversion) => convert(conversion),
        Err(_) => Err(FileRefusal::Request),
    };
    Payload::new(postcard::to_allocvec(&answer).unwrap_or_default())
}

/// Run one decoded conversion.
///
/// # Errors
///
/// The converter's refusal, as its kind. A reader cannot read its file,
/// a writer cannot assemble its file, or this build lacks the family.
pub fn convert(conversion: Conversion) -> Answer {
    match conversion {
        #[cfg(feature = "tables")]
        Conversion::ReadCsv {
            data,
            delimiter,
            room,
        } => Ok(read_csv(&data, delimiter, room)),
        #[cfg(feature = "tables")]
        Conversion::WriteCsv { records, delimiter } => write_csv(&records, delimiter),
        #[cfg(feature = "pdf")]
        Conversion::WritePdf { document } => ambre_pdf::write_document(&document)
            .map(Converted::File)
            .map_err(|e| refusal::pdf(&e)),
        #[cfg(feature = "pdf")]
        Conversion::WritePng { document, size } => png::write(&document, size).map(Converted::File),
        #[cfg(feature = "markup")]
        Conversion::ReadMarkdown { text } => ambre_prose_form::encode(&prose::md_read::read(&text))
            .map(Converted::Form)
            .map_err(|_| FileRefusal::Unwritable),
        #[cfg(feature = "markup")]
        Conversion::WriteMarkdown { form } => {
            let ir: ambre_prose_form::ProseIr =
                ambre_prose_form::decode(&form).map_err(|_| FileRefusal::Request)?;
            let (text, report) = prose::md_write::write(&ir);
            let report = ambre_prose_form::encode(&report).map_err(|_| FileRefusal::Unwritable)?;
            Ok(Converted::Written {
                file: Payload::new(text.into_bytes()),
                report,
            })
        }
        #[cfg(feature = "markup")]
        Conversion::ReadHtml { html } => Ok(Converted::Pasted(prose::html_read::read(
            &html::read(&html),
        ))),
        #[cfg(feature = "markup")]
        Conversion::ReadHtmlBody { html } => Ok(Converted::Body(prose::body_read::read(
            prose::html_read::read(&html::read(&html)),
        ))),
        // The same walk as a paste, so an import and a paste of one page read
        // the same blocks. A file nested past the bound is refused, where a
        // paste reads as nothing.
        #[cfg(feature = "markup")]
        Conversion::ReadHtmlDocument { html } => {
            let tree = html::read_bounded(&html).ok_or(FileRefusal::PastBound)?;
            let read = prose::html_doc::read(prose::html_read::read_document(&tree));
            ambre_prose_form::encode(&read)
                .map(Converted::Form)
                .map_err(|_| FileRefusal::Unwritable)
        }
        #[cfg(feature = "markup")]
        Conversion::WriteHtml { form } => {
            let ir: ambre_prose_form::ProseIr =
                ambre_prose_form::decode(&form).map_err(|_| FileRefusal::Request)?;
            let (text, report) = prose::html_write::write(&ir);
            let report = ambre_prose_form::encode(&report).map_err(|_| FileRefusal::Unwritable)?;
            Ok(Converted::Written {
                file: Payload::new(text.into_bytes()),
                report,
            })
        }
        #[cfg(feature = "images")]
        Conversion::ReadSvg { data } => svg::read(&data).map(Converted::Svg),
        #[cfg(feature = "boards")]
        Conversion::ReadBoard { data } => board::read(&data).and_then(|tree| {
            crate::boards::encode_board(&tree)
                .map(Converted::Board)
                .map_err(|_| FileRefusal::Unwritable)
        }),
        #[cfg(feature = "images")]
        Conversion::DecodeWebp { data } => webp::decode(&data).map(Converted::Pixels),
        #[cfg(feature = "images")]
        Conversion::DecodeJpeg(request) => picture::jpeg::decode(&request)
            .map(Converted::Pixels)
            .map_err(refusal::jpeg),
        #[cfg(feature = "images")]
        Conversion::DecodePng(request) => picture::png::decode_png(&request)
            .map(Converted::Pixels)
            .map_err(refusal::raster),
        #[cfg(feature = "images")]
        Conversion::DecodeGif(request) => picture::raster::decode_gif(&request)
            .map(Converted::Frames)
            .map_err(refusal::raster),
        // The Word and the OpenDocument readers answer one model and one
        // report, and both reach Prose through the one Word mapping.
        #[cfg(feature = "office")]
        Conversion::ReadDocx { data, zone } => {
            let decoded = ambre_docx::read(data.as_bytes()).map_err(refusal::docx)?;
            read_text(&decoded.document, &decoded.report, &zone)
        }
        #[cfg(feature = "office")]
        Conversion::ReadOdt { data, zone } => {
            let decoded = ambre_odt::read(data.as_bytes()).map_err(refusal::odt)?;
            read_text(&decoded.document, &decoded.report, &zone)
        }
        #[cfg(feature = "office")]
        Conversion::WriteDocx { form, zone } => write_text(&form, &zone, |document| {
            ambre_docx::write(document)
                .map(|file| (file.into_role(), ambre_docx::WordReport::default()))
                .map_err(refusal::docx)
        }),
        // A letter in the margin leaves as a dropped one, and the codec's
        // report names it.
        #[cfg(feature = "office")]
        Conversion::WriteOdt { form, zone } => write_text(&form, &zone, |document| {
            ambre_odt::write_reported(document)
                .map(|encoded| (encoded.file, encoded.report))
                .map_err(refusal::odt)
        }),
        #[cfg(feature = "office")]
        Conversion::ReadXlsx { data } => read_workbook(ambre_xlsx::read(&data)),
        #[cfg(feature = "office")]
        Conversion::WriteXlsx { workbook } => write_workbook(&workbook, ambre_xlsx::write),
        // The OpenDocument reader answers the model and the report the xlsx
        // reader answers, and both reach Trame through one map.
        #[cfg(feature = "office")]
        Conversion::ReadOds { data } => read_workbook(ambre_xlsx::read_ods(&data)),
        #[cfg(feature = "office")]
        Conversion::WriteOds { workbook } => write_workbook(&workbook, ambre_xlsx::write_ods),
        #[cfg(feature = "office")]
        Conversion::ReadPptx { data, bound } => read_deck(
            ambre_pptx::read(data.as_bytes()).map_err(|e| refusal::pptx(&e))?,
            bound,
        ),
        // The OpenDocument reader answers the deck and the report the
        // PowerPoint reader answers, and both reach Toile through one map.
        #[cfg(feature = "office")]
        Conversion::ReadOdp { data, bound } => read_deck(
            ambre_pptx::read_odp(data.as_bytes()).map_err(|e| refusal::pptx(&e))?,
            bound,
        ),
        #[cfg(feature = "office")]
        Conversion::WritePptx { deck } => {
            let deck = crate::decode_deck(&deck).map_err(|_| FileRefusal::Request)?;
            ambre_pptx::write(&deck)
                .map(Converted::File)
                .map_err(|e| refusal::pptx(&e))
        }
        #[cfg(any(feature = "spell_en", feature = "spell_fr"))]
        Conversion::CheckSpelling(check) => spell::check(&check).map(Converted::Misspelled),
        #[cfg(any(feature = "spell_en", feature = "spell_fr"))]
        Conversion::SuggestSpelling(suggest) => {
            spell::suggest(&suggest).map(Converted::Suggestions)
        }
        #[cfg(feature = "versions")]
        Conversion::ReadVersion { snapshot, frontier } => {
            version::read(&snapshot, &frontier).map(Converted::Version)
        }
        #[cfg(not(all(
            feature = "tables",
            feature = "pdf",
            feature = "markup",
            feature = "images",
            feature = "office",
            feature = "boards",
            feature = "spell_en",
            feature = "spell_fr",
            feature = "versions"
        )))]
        _ => Err(FileRefusal::NotCarried),
    }
}

#[cfg(feature = "office")]
/// The bytes of the deck a presentation reader answered, and the thumbnail of
/// each picture it holds, each decoded within `bound`. The Main instance links
/// no picture decoder, so they decode here (`ARCH-078`). `None` stands for a
/// picture the decoder refused. A picture on several slides decodes once.
pub(super) fn read_deck(
    read: ambre_pptx::model::ImportedDeck,
    bound: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
) -> Answer {
    use ambre_pptx::model::{Item, PictureFormat};
    let turn = crate::jpeg::JpegTurn::Stored;
    let mut spent = ambre_core::Count::ZERO;
    let mut decoded = std::collections::BTreeMap::new();
    let mut thumbs = Vec::new();
    for item in read.deck.slides.iter().flat_map(|slide| &slide.items) {
        let Item::Picture(picture) = item else {
            continue;
        };
        if let Some(thumb) = decoded.get(picture.bytes.as_bytes()) {
            thumbs.push(Option::clone(thumb));
            continue;
        }
        let data: Payload<ambre_client_core::FileBytes> = picture.bytes.clone().into_role();
        let stored = match picture.format {
            PictureFormat::Png => crate::raster::png_size(&data),
            PictureFormat::Jpeg => crate::jpeg::stored_size(&data),
        };
        let thumb = match stored {
            None => None,
            Some(stored) if !crate::images::may_decode(&mut spent, stored) => {
                return Err(FileRefusal::PastBound);
            }
            Some(stored) => {
                let size = crate::images::thumb_size(stored);
                match picture.format {
                    PictureFormat::Png => picture::png::decode_png(&crate::raster::PngDecode {
                        data,
                        bound,
                        size,
                        turn,
                    })
                    .ok(),
                    PictureFormat::Jpeg => picture::jpeg::decode(&crate::jpeg::JpegDecode {
                        data,
                        bound,
                        size,
                        turn,
                    })
                    .ok(),
                }
            }
        };
        decoded.insert(picture.bytes.as_bytes(), thumb.clone());
        thumbs.push(thumb);
    }
    let deck = postcard::to_allocvec(&read)
        .map(Payload::new)
        .map_err(|_| FileRefusal::Unwritable)?;
    Ok(Converted::Deck { deck, thumbs })
}

#[cfg(feature = "office")]
/// Trame's form of the workbook a spreadsheet reader answered, and its
/// report.
fn read_workbook(read: Result<ambre_xlsx::Imported, ambre_xlsx::XlsxError>) -> Answer {
    let mut read = read.map_err(|e| refusal::xlsx(&e))?;
    let book = ambre_xlsx::book::book_of(&read.workbook, &mut read.report);
    crate::encode_workbook(&(book, read.report))
        .map(Converted::Workbook)
        .map_err(|_| FileRefusal::Unwritable)
}

#[cfg(feature = "office")]
/// The file `write` makes of the workbook `workbook` holds, and the report of
/// the map and the writer together.
fn write_workbook(
    workbook: &Payload<crate::WorkbookBytes>,
    write: fn(&ambre_xlsx::Workbook) -> Result<ambre_xlsx::Exported, ambre_xlsx::XlsxError>,
) -> Answer {
    let book: ambre_xlsx::book::Book =
        crate::decode_workbook(workbook).map_err(|_| FileRefusal::Request)?;
    let mut report = ambre_xlsx::Report::default();
    let model = ambre_xlsx::book::workbook_of(&book, &mut report);
    let written = write(&model).map_err(|e| refusal::xlsx(&e))?;
    for entry in written.report.entries() {
        report.record_count(entry.construct, entry.outcome, entry.count);
    }
    let report = crate::encode_workbook(&report).map_err(|_| FileRefusal::Unwritable)?;
    Ok(Converted::WrittenWorkbook {
        file: written.bytes,
        report,
    })
}

/// The form a text document's model maps onto, and the report of the
/// reader and of the mapping, as postcard bytes.
#[cfg(feature = "office")]
fn read_text(
    document: &ambre_docx::WordDocument,
    report: &ambre_docx::WordReport,
    zone: &ambre_prose_form::TimeZone,
) -> Answer {
    let zone = ambre_prose_form::zone::Zone::resolve(zone).map_err(|_| FileRefusal::UnknownZone)?;
    let read = ambre_prose_form::word_read::read_document(document, report, &zone);
    ambre_prose_form::encode(&read)
        .map(Converted::Form)
        .map_err(|_| FileRefusal::Unwritable)
}

/// The file `encode` writes from the model the form maps onto, and the
/// report of the mapping.
#[cfg(feature = "office")]
fn write_text(
    form: &Payload<ambre_prose_form::FormBytes>,
    zone: &ambre_prose_form::TimeZone,
    encode: impl FnOnce(
        &ambre_docx::WordDocument,
    ) -> Result<
        (
            Payload<ambre_client_core::FileBytes>,
            ambre_docx::WordReport,
        ),
        FileRefusal,
    >,
) -> Answer {
    let zone = ambre_prose_form::zone::Zone::resolve(zone).map_err(|_| FileRefusal::UnknownZone)?;
    let ir: ambre_prose_form::ProseIr =
        ambre_prose_form::decode(form).map_err(|_| FileRefusal::Request)?;
    let (document, mut report) = ambre_prose_form::word_write::write(&ir, &zone);
    let (file, written) = encode(&document)?;
    report.absorb(&written);
    let report = ambre_prose_form::encode(&report).map_err(|_| FileRefusal::Unwritable)?;
    Ok(Converted::Written { file, report })
}

#[cfg(feature = "tables")]
/// The records of a CSV file that fit `room`. Records may hold different
/// field counts, as real exports do. An unreadable record is counted and
/// skipped.
///
/// One record buffer serves every record, and the kept fields land in one
/// flat text. So the read allocates nothing per record, and a record past
/// the room costs its parse alone.
fn read_csv(data: &Payload<FileBytes>, delimiter: CsvDelimiter, room: CsvRoom) -> Converted {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter.byte())
        // The room drops a header itself, so every record reads alike.
        .has_headers(false)
        .flexible(true)
        .from_reader(data.as_bytes());
    let mut record = csv::StringRecord::new();
    let mut records = CsvRecords::default();
    let mut first = room.first;
    let mut unreadable = 0usize;
    let mut cut_records = 0usize;
    let mut cut_fields = 0usize;
    let room_fields = room.fields.to_usize();
    loop {
        let before = reader.position().byte();
        match reader.read_record(&mut record) {
            Ok(false) => break,
            Ok(true) => {}
            Err(_) => {
                unreadable += 1;
                // A reader over a slice always moves past a bad record. One
                // that did not would answer the same error for ever.
                if reader.position().byte() == before {
                    break;
                }
                continue;
            }
        }
        if first == FirstRecord::Dropped {
            first = FirstRecord::Kept;
            continue;
        }
        if records.len() >= room.records {
            cut_records += 1;
            continue;
        }
        let kept = record.len().min(room_fields);
        cut_fields += record.len() - kept;
        if records.push(record.iter().take(kept)).is_err() {
            cut_records += 1;
        }
    }
    Converted::Records {
        records,
        unreadable: Count::of(unreadable),
        cut: CsvCut {
            records: Count::of(cut_records),
            fields: Count::of(cut_fields),
        },
    }
}

#[cfg(feature = "tables")]
/// The bytes of `records` written as CSV, quoted where a field needs it.
fn write_csv(records: &[Vec<String>], delimiter: CsvDelimiter) -> Answer {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter.byte())
        .flexible(true)
        .from_writer(Vec::new());
    for record in records {
        writer
            .write_record(record)
            .map_err(|_| FileRefusal::Unwritable)?;
    }
    writer
        .into_inner()
        .map(|bytes| Converted::File(Payload::new(bytes)))
        .map_err(|_| FileRefusal::Unwritable)
}
