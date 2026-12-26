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

/// `TOILE-IO-225`: each extension the picker offers leads to a type the board
/// reads, when the browser gives none. A type the browser gives wins.
#[test]
fn an_extension_the_picker_offers_names_its_type() {
    let untyped = || ambre_core::MediaType::from("");
    for extension in IMPORT_ACCEPT.split(',').filter(|e| e.starts_with('.')) {
        for name in [
            format!("a{extension}"),
            format!("a.b{}", extension.to_uppercase()),
        ] {
            assert!(accepts(&media_type(untyped(), &name)), "{name}");
        }
    }
    for name in ["a.mp3", "svg", ""] {
        assert!(!accepts(&media_type(untyped(), name)), "{name}");
    }
    let given = ambre_core::MediaType::from("text/plain");
    assert_eq!(media_type(given.clone(), "a.svg"), given);
}
