use super::*;

/// The code the element `style_of` writes for `code` reads back as.
fn trip(code: &str) -> Option<String> {
    let (xml, _) = style_of("N1", code);
    let node = super::super::tree(xml.as_bytes()).ok()?;
    code_of(&node)
}

#[test]
fn a_code_of_one_section_survives_the_elements() {
    for code in [
        "0",
        "0.00",
        "#,##0.00",
        "0%",
        "0.00%",
        "0.00E+00",
        "0E+00",
        "# ?/?",
        "# ??/??",
        "yyyy-mm-dd",
        "hh:mm:ss",
        "d-mmm-yy hh:mm",
        "@",
        "0.0\" kg\"",
        "#,##0.00 [$\u{a4}]",
        "[h]:mm:ss",
        "dddd d mmmm yyyy",
        "h:mm AM/PM",
        "mm:ss.0",
    ] {
        assert_eq!(trip(code).as_deref(), Some(code), "{code}");
    }
}

#[test]
fn a_second_section_is_dropped_and_named() {
    let (_, approximation) = style_of("N1", "[Red]0;-0");
    assert_eq!(approximation, Approximation::Approximated);
    let (_, approximation) = style_of("N1", "0;-0");
    assert_eq!(approximation, Approximation::Approximated);
    assert_eq!(trip("0;-0").as_deref(), Some("0"));
}

#[test]
fn libreoffice_styles_read_as_excel_codes() {
    let general = "<number:number-style style:name=\"N0\"><number:number number:min-integer-digits=\"1\"/></number:number-style>";
    let boolean =
        "<number:boolean-style style:name=\"N99\"><number:boolean/></number:boolean-style>";
    let read = |xml: &str| {
        super::super::tree(xml.as_bytes())
            .ok()
            .as_ref()
            .and_then(code_of)
    };
    assert_eq!(read(general).as_deref(), Some("General"));
    assert_eq!(
        read(boolean).as_deref(),
        Some("\"TRUE\";\"TRUE\";\"FALSE\"")
    );
}
