use super::*;
use crate::model::WordStyle;

/// The style `Normal` of a document that names its styles is
/// the default one, and no other is.
#[test]
fn the_normal_style_of_a_document_is_its_default() {
    let style = |id: &str| WordStyle {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: WordStyleKind::Paragraph,
        based_on: None,
        linked: None,
        next: None,
        numbering: None,
        paragraph: ParagraphFormat::default(),
        run: RunFormat::default(),
    };
    let document = WordDocument {
        styles: vec![style("Fancy"), style("Normal")],
        ..WordDocument::default()
    };
    let part = styles(&document, &BTreeMap::new()).into_bytes();
    let text = String::from_utf8(part).expect("the part is text");
    assert_eq!(text.matches("w:default=").count(), 1, "{text}");
    assert!(
        text.contains(r#"w:styleId="Normal" w:default="1""#),
        "{text}"
    );
}
