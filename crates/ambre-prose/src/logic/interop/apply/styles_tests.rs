use super::*;
use crate::logic::document::sheet::NamedStyle;
use crate::logic::interop::apply::export_styles::run_format_of;

fn word(id: &str, kind: WordStyleKind) -> WordStyle {
    WordStyle {
        id: id.to_owned(),
        name: format!("{id} name"),
        kind,
        ..WordStyle::default()
    }
}

fn styles(named: Vec<WordStyle>) -> IrStyles {
    IrStyles {
        named,
        ..IrStyles::default()
    }
}

/// `PROSE-IO-136`: a Word style takes the place of the built-in its id
/// names, and of no other.
#[test]
fn a_word_id_names_the_built_in_it_takes_the_place_of() {
    assert_eq!(built_in_of("Normal"), Some(BuiltInStyle::Body));
    assert_eq!(
        built_in_of("Heading2"),
        Some(BuiltInStyle::Heading(HeadingLevel::H2))
    );
    assert_eq!(built_in_of("Heading7"), None);
    assert_eq!(built_in_of("SourceCode"), Some(BuiltInStyle::Code));
    assert_eq!(built_in_of("Quote"), Some(BuiltInStyle::Quote));
    assert_eq!(built_in_of("Fancy"), None);
}

/// `PROSE-IO-136`: the run format of a style crosses the store and comes
/// back as it left.
#[test]
fn a_run_format_crosses_the_store_whole() {
    let format = RunFormat {
        bold: Some(ambre_core::Weight::Bold),
        italic: Some(ambre_core::Slant::Italic),
        position: VerticalPosition::Superscript,
        size: ambre_core::FontSize::new(14.0),
        color: Some(ambre_core::Rgb::from_bits(0x00_80_40)),
        font: Some("Georgia".to_owned()),
        ..RunFormat::default()
    };
    assert_eq!(run_format_of(&marks_of(&format)), format);
}

/// `PROSE-IO-136`: the paragraph format of a style crosses the store and
/// comes back as it left.
#[test]
fn a_paragraph_format_crosses_the_store_whole() {
    let format = ParagraphFormat {
        align: Some(Alignment::Justified),
        indent_left: Some(ambre_core::PrintLength::new(36.0)),
        indent_first: Some(ambre_core::PrintLength::new(-18.0)),
        space_after: Some(ambre_core::PrintLength::new(6.0)),
        keep_next: Some(KeepNext::WithNext),
        keep_lines: Some(KeepLines::Together),
        ..ParagraphFormat::default()
    };
    assert_eq!(format_of(&paragraph_of(&format)), format);
}

/// `PROSE-IO-139`: a style the document holds keeps its fields, and a
/// block of the file still names it. A parent neither side holds is
/// dropped from the style written.
#[test]
fn the_document_wins_over_the_file() {
    let held = StyleSheet::of([(
        StyleId::new("Fancy".to_owned()),
        NamedStyle {
            name: Some(Opaque::new("Mine".to_owned())),
            ..NamedStyle::default()
        },
    )]);
    let import = ImportStyles::of(
        &styles(vec![
            WordStyle {
                based_on: Some("Missing".to_owned()),
                ..word("Aside", WordStyleKind::Character)
            },
            word("Fancy", WordStyleKind::Paragraph),
        ]),
        &held,
    );
    let written: Vec<&str> = import.written.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(written, ["Aside"], "the document keeps its own Fancy");
    assert_eq!(import.written[0].1.based_on, None);
    let fancy = ambre_core::Redacted::new("Fancy".to_owned());
    let aside = ambre_core::Redacted::new("Aside".to_owned());
    assert_eq!(
        import.paragraph(Some(&fancy)),
        Some(StyleId::new("Fancy".to_owned()))
    );
    assert_eq!(import.paragraph(Some(&aside)), None, "a character style");
    assert_eq!(
        import.character(Some(&aside)),
        Some(StyleId::new("Aside".to_owned()))
    );
}

/// `PROSE-IO-208`: the list style of a file is known by its id, or by its
/// name when Word spells the id in another language. An item of that style
/// stores none, and an item with no style in the same file stands in Body.
#[test]
fn an_item_of_the_list_style_of_a_file_reads_list() {
    let id = |id: &str| ambre_core::Redacted::new(id.to_owned());
    let body = StyleId::new("body".to_owned());
    for (spelled, name) in [
        ("ListParagraph", "List Paragraph"),
        ("Paragraphedeliste", "List Paragraph"),
        ("List_20_Paragraph", "List Paragraph"),
    ] {
        let list = WordStyle {
            name: name.to_owned(),
            paragraph: ParagraphFormat {
                contextual: Some(ContextualSpacing::On),
                ..ParagraphFormat::default()
            },
            ..word(spelled, WordStyleKind::Paragraph)
        };
        let file = styles(vec![list, word("Fancy", WordStyleKind::Paragraph)]);
        let mut import = ImportStyles::of(&file, &StyleSheet::default());
        let entry = &import.written[0].1;
        assert_eq!(entry.overrides, Some(BuiltInStyle::List), "{spelled}");
        assert_eq!(
            entry.paragraph.same_style_gap,
            Some(crate::message::SameStyleGap::Closed)
        );
        assert_eq!(import.item(Some(&id(spelled))), None, "{spelled}");
        assert_eq!(import.item(None), Some(body.clone()));
        assert_eq!(
            import.item(Some(&id("Fancy"))),
            Some(StyleId::new("Fancy".to_owned()))
        );
        // A document that sets List of its own keeps it, and the items of the
        // file name the style of the file.
        import.yield_to(&StyleSheet::of([(
            StyleId::new("o:list".to_owned()),
            NamedStyle {
                overrides: Some(BuiltInStyle::List),
                ..NamedStyle::default()
            },
        )]));
        assert_eq!(
            import.item(Some(&id(spelled))),
            Some(StyleId::new(spelled.to_owned()))
        );
    }
    let bare = ImportStyles::of(&styles(Vec::new()), &StyleSheet::default());
    assert_eq!(bare.item(None), None, "a format with no styles");
}
