//! The numbering a paragraph style gives its paragraphs, through a package
//! and back.

use ambre_core::{Bounded, Redacted};
use ambre_docx::model::{
    Block, Inline, ListDepth, ListKind, ListMembership, NumberFormat, Paragraph, Run, WordDocument,
    WordId, WordStyle, WordStyleKind,
};

/// A paragraph style under the id `id`, which is also its name.
fn style(id: &str, numbering: Option<ListKind>) -> WordStyle {
    WordStyle {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: WordStyleKind::Paragraph,
        numbering,
        ..WordStyle::default()
    }
}

/// `PROSE-STYLE-035`: a style that numbers its paragraphs reads back with
/// the kind of that numbering. A paragraph that names it and a list of its
/// own keeps its own list.
#[test]
fn a_numbered_style_reads_back_with_its_numbering() {
    let roman = ListKind::Numbered(NumberFormat::UpperRoman);
    let document = WordDocument {
        styles: vec![
            style("Dots", Some(ListKind::Bullet)),
            style("Plain", None),
            style("Steps", Some(roman)),
        ],
        body: vec![Block::Paragraph(Paragraph {
            style: Some(Redacted::new("Steps".to_owned())),
            list: Some(ListMembership {
                list: WordId::new(1),
                level: Bounded::<ListDepth>::of_u8::<0>(),
                kind: roman,
                marker: None,
            }),
            inlines: vec![Inline::Run(Run::plain("One"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let bytes = ambre_docx::write(&document).expect("writes");
    let decoded = ambre_docx::read(bytes.as_bytes()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}
