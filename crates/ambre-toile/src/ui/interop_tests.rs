use super::*;

#[test]
fn every_format_a_converter_reads_is_accepted() {
    for mime in [
        "image/svg+xml",
        "image/png",
        "image/jpeg",
        "image/webp",
        "image/gif",
        "application/json",
        PPTX_TYPE,
        ODP_TYPE,
    ] {
        assert!(accepts(&mime.into()), "{mime}");
    }
}

#[test]
fn a_format_no_converter_reads_is_refused() {
    for mime in ["application/pdf", "text/csv", "", "text/plain"] {
        assert!(!accepts(&mime.into()), "{mime}");
    }
}

/// The picker's filter and the drop gate must agree. A type the picker offers
/// and the gate then refuses is a file the user chose and the board dropped.
#[test]
fn the_picker_offers_only_what_the_gate_accepts() {
    for entry in IMPORT_ACCEPT.split(',') {
        if !entry.starts_with('.') {
            assert!(accepts(&entry.into()), "{entry} is offered but refused");
        }
    }
}
