use super::*;

fn read_bytes(bytes: &[u8]) -> Result<(ProseIr, ConversionReport), InteropError> {
    read(
        &Payload::<FileBytes>::new(bytes.to_vec()),
        &crate::logic::conversion::host_converter(),
    )
}

/// `PROSE-IO-010`: bytes that are not text fail typed, and nothing is
/// read.
#[test]
fn bytes_that_are_not_text_fail_typed() {
    assert!(matches!(
        read_bytes(&[0xff, 0xfe, 0x00]),
        Err(InteropError::ParseFailed(_))
    ));
}

/// `PROSE-IO-102`: a file one byte past the bound fails as `TooLarge`
/// before the module reads it, and a file at the bound is read.
#[test]
fn a_file_past_the_memory_bound_fails_typed() {
    let bound = MAX_SIZE.saturating_len().to_usize();
    let past = read_bytes(&vec![b'a'; bound + 1]);
    assert!(
        matches!(past, Err(InteropError::TooLarge(size)) if size > MAX_SIZE),
        "{past:?}"
    );
    assert!(read_bytes(&vec![b'a'; bound]).is_ok());
}

/// A text crosses into the module and back as the form, and the form
/// back out as the same text.
#[test]
fn a_text_reads_and_writes_back_through_the_module() {
    let (ir, report) = read_bytes(b"# Title\n\nSome **bold**.\n").expect("reads");
    assert!(report.entries().is_empty(), "{report:?}");
    let (file, _) = write(
        &ir,
        MarkdownFlavor::Gfm,
        &crate::logic::conversion::host_converter(),
    )
    .expect("writes");
    assert_eq!(file.as_bytes(), b"# Title\n\nSome **bold**.\n");
}
