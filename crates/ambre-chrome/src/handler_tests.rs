use super::FileAccept;

/// The parts of an `accept` attribute, in order.
fn parts(accept: FileAccept) -> Vec<&'static str> {
    accept.as_attr().split(',').collect()
}

/// `CHROME-298`: the one picker of each application offers every format
/// the application reads, and no other.
#[test]
fn the_one_picker_offers_every_format_its_application_reads() {
    let union = |kinds: &[FileAccept]| -> Vec<&'static str> {
        kinds.iter().flat_map(|k| parts(*k)).collect()
    };
    assert_eq!(
        parts(FileAccept::TextDocument),
        union(&[
            FileAccept::Markdown,
            FileAccept::Word,
            FileAccept::OpenDocumentText,
            FileAccept::Html
        ])
    );
    assert_eq!(
        parts(FileAccept::Spreadsheet),
        union(&[
            FileAccept::Csv,
            FileAccept::Excel,
            FileAccept::OpenDocumentSpreadsheet
        ])
    );
}
