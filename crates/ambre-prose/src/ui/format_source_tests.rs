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
    let size = SourceRow {
        property: SourceProperty::Mark(MarkRoot::FontSize.key()),
        value: SourceValue::Default,
        level: SourceLevel::Default,
    };
    assert_eq!(value_words(&size), "default");
    // A mark that turns a property off reads as the property, off
    // (`PROSE-FEAT-544`).
    let upright = SourceRow {
        property: SourceProperty::Mark(MarkRoot::Upright.key()),
        value: SourceValue::Mark(None),
        level: SourceLevel::Direct,
    };
    assert_eq!(spoken(&upright, &styles), "Italic: off, Direct");
    assert_eq!(level_words(&SourceLevel::Direct, &styles), "Direct");
}

/// `PROSE-STYLE-017`: a field the style does not set names what gives it: a
/// parent, the built-in or the document default. A field it sets names
/// nothing.
#[test]
fn a_field_the_style_does_not_set_names_what_gives_it() {
    use super::inherited_from;
    let styles = [lead()];
    let lead_id = StyleId::new("u:1".to_owned());
    let row = |property, level| SourceRow {
        property,
        value: SourceValue::Default,
        level,
    };
    let align = SourceProperty::Paragraph(ParagraphField::Align);
    let after = SourceProperty::Paragraph(ParagraphField::SpaceAfter);
    let bold = SourceProperty::Mark(MarkRoot::Bold.key());
    let sources = [
        row(
            align.clone(),
            SourceLevel::ParagraphStyle {
                style: lead_id.clone(),
                giver: None,
            },
        ),
        row(
            after.clone(),
            SourceLevel::ParagraphStyle {
                style: lead_id,
                giver: Some(StyleId::new("body".to_owned())),
            },
        ),
    ];
    assert_eq!(inherited_from(&sources, &[align], &styles), None, "its own");
    assert_eq!(
        inherited_from(&sources, &[after], &styles).as_deref(),
        Some("Body")
    );
    assert_eq!(
        inherited_from(&sources, &[bold], &styles).as_deref(),
        Some("Document default")
    );
}

/// `PROSE-UI-722`: a cross shows where the value is set. That is the
/// selection itself, or the style of the edit view and none of its parents.
#[test]
fn a_cross_shows_where_the_value_is_set() {
    use super::{Shows, ValueOwner, sets_own};
    let keep = SourceProperty::Paragraph(ParagraphField::KeepWithNext);
    let from = |level| {
        [SourceRow {
            property: keep.clone(),
            value: SourceValue::Default,
            level,
        }]
    };
    let style = |giver| SourceLevel::ParagraphStyle {
        style: StyleId::new("u:1".to_owned()),
        giver,
    };
    let own = |level, shows| sets_own(&from(level), std::slice::from_ref(&keep), shows);
    let parent = Some(StyleId::new("body".to_owned()));
    assert_eq!(
        own(SourceLevel::Direct, Shows::Selection),
        ValueOwner::Shown
    );
    assert_eq!(own(style(None), Shows::Selection), ValueOwner::Elsewhere);
    assert_eq!(own(style(None), Shows::Style), ValueOwner::Shown);
    assert_eq!(own(style(parent), Shows::Style), ValueOwner::Elsewhere);
    let other = SourceProperty::Paragraph(ParagraphField::Align);
    let sources = from(SourceLevel::Direct);
    let other = sets_own(&sources, &[other], Shows::Selection);
    assert_eq!(other, ValueOwner::Elsewhere);
}
