//! The ids an export names each style by.

use super::{file_id, word_styles};
use crate::logic::document::BuiltInStyle;
use crate::logic::document::sheet::{NamedStyle, StyleLife, StyleSheet};
use crate::message::{HeadingLevel, StyleId};

fn id(text: &str) -> StyleId {
    StyleId::new(text.to_owned())
}

/// `PROSE-STYLE-037`: a built-in name and an entry in its place leave
/// under the Word id of the role. A deleted style leaves as its parent.
#[test]
fn a_style_leaves_under_the_id_of_its_role_or_of_its_live_parent() {
    let sheet = StyleSheet::of([
        (
            id("o:heading-1"),
            NamedStyle {
                overrides: Some(BuiltInStyle::Heading(HeadingLevel::H1)),
                ..NamedStyle::default()
            },
        ),
        (
            id("u:gone"),
            NamedStyle {
                based_on: Some(id("u:lead")),
                life: StyleLife::Deleted,
                ..NamedStyle::default()
            },
        ),
        (id("u:lead"), NamedStyle::default()),
    ]);
    let file = |text: &str| file_id(&sheet, &id(text));
    assert_eq!(file("body").as_deref(), Some("Normal"));
    assert_eq!(file("quote").as_deref(), Some("Quote"));
    assert_eq!(file("o:heading-1").as_deref(), Some("Heading1"));
    assert_eq!(file("u:gone").as_deref(), Some("u:lead"));
    let written: Vec<(String, String)> = word_styles(&sheet)
        .into_iter()
        .map(|style| (style.id, style.name))
        .collect();
    assert_eq!(
        written,
        [
            ("Heading1".to_owned(), "heading 1".to_owned()),
            ("u:lead".to_owned(), "u:lead".to_owned()),
        ]
    );
}
