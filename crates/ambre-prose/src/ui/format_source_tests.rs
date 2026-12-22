//! The words of the rows of the Format source section.

use super::{level_words, spoken, value_words};
use crate::logic::document::mark::MarkRoot;
use crate::logic::document::sheet::StyleKind;
use crate::message::{
    Align, ParagraphField, ParagraphStyle, SourceLevel, SourceProperty, SourceRow, SourceValue,
    StyleChoice, StyleId,
};

fn lead() -> StyleChoice {
    StyleChoice {
        id: StyleId::new("u:1".to_owned()),
        name: ambre_core::Redacted::new("Lead".to_owned()),
        kind: StyleKind::Paragraph,
    }
}

/// `PROSE-STYLE-022`: a row speaks its property, its value and its level. A
/// parent that gives the property follows the style the text names.
#[test]
fn a_row_speaks_its_property_value_and_level() {
    let styles = [lead()];
    let row = SourceRow {
        property: SourceProperty::Paragraph(ParagraphField::Align),
        value: SourceValue::Paragraph(ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        }),
        level: SourceLevel::ParagraphStyle {
            style: StyleId::new("u:1".to_owned()),
            giver: Some(StyleId::new("body".to_owned())),
        },
    };
    assert_eq!(spoken(&row, &styles), "Alignment: centre, Lead from Body");
    let bold = SourceRow {
        property: SourceProperty::Mark(MarkRoot::Bold.key()),
        value: SourceValue::Mark(None),
        level: SourceLevel::BuiltIn(StyleId::new("heading-1".to_owned())),
    };
    assert_eq!(spoken(&bold, &styles), "Bold: on, Heading 1 (built-in)");
    assert_eq!(value_words(&SourceValue::Default), "default");
    assert_eq!(level_words(&SourceLevel::Direct, &styles), "Direct");
}
