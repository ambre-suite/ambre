//! The rows of the style list, and the writes of the style controls.

use super::{StyleTarget, document_rows, style_rows};
use crate::logic::document::sheet::StyleKind;
use crate::message::{
    BlockId, DocChar, ParagraphKind, ProseCommand, StyleChoice, StyleCommand, StyleEdit, StyleId,
};
use crate::ui::panel::{PickedSelection, TextValue, TextWrite};
use crate::ui::state::ProseUiState;
use ambre_core::index::Pos;
use ambre_core::{Opaque, Redacted};

fn choice(id: &str, name: &str, kind: StyleKind) -> StyleChoice {
    StyleChoice {
        id: StyleId::new(id.to_owned()),
        name: Redacted::new(name.to_owned()),
        kind,
    }
}

/// `PROSE-STYLE-013`, `PROSE-STYLE-011`. The list offers the built-ins in
/// their order, then the paragraph styles by name, then the character
/// styles by name. Of two styles of one name, the one of greater id takes a
/// number.
#[test]
fn the_list_offers_the_built_ins_then_each_kind_by_name() {
    let styles = [
        choice("u:3", "Strong", StyleKind::Character),
        choice("u:2", "note", StyleKind::Paragraph),
        choice("u:1", "Lead", StyleKind::Paragraph),
        choice("u:0", "Note", StyleKind::Paragraph),
    ];
    let rows = style_rows(&styles);
    let kinds: Vec<StyleTarget> = crate::ui::panel::KINDS
        .iter()
        .map(|(kind, _)| StyleTarget::Kind(*kind))
        .collect();
    let built: Vec<StyleTarget> = rows
        .iter()
        .take(kinds.len())
        .map(|row| row.target.clone())
        .collect();
    assert_eq!(built, kinds);
    assert_eq!(
        rows.first().map(|row| row.target.clone()),
        Some(StyleTarget::Kind(ParagraphKind::Body))
    );
    let named: Vec<(&str, &str)> = rows
        .iter()
        .skip(kinds.len())
        .filter_map(|row| Some((row.style()?.as_str(), row.label.as_str())))
        .collect();
    assert_eq!(
        named,
        [
            ("u:1", "Lead"),
            ("u:0", "Note"),
            ("u:2", "note 2"),
            ("u:3", "Strong"),
        ]
    );
    assert_eq!(document_rows(&styles).len(), 4, "one row per live style");
}

/// `PROSE-STYLE-014`: each row names its kind for a screen reader.
#[test]
fn each_row_names_its_kind() {
    let rows = document_rows(&[
        choice("u:1", "Lead", StyleKind::Paragraph),
        choice("u:2", "Strong", StyleKind::Character),
    ]);
    let spoken: Vec<String> = rows.iter().map(super::StyleRow::spoken).collect();
    assert_eq!(spoken, ["Lead, paragraph style", "Strong, character style"]);
}

/// The style controls leave as one command each. Making a style or updating
/// one reads the selection of the pick; an edit, a rename and a deletion
/// name the style alone.
#[test]
fn each_style_write_is_one_command() {
    let ui = ProseUiState::default();
    let block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let spot = (block, Pos::<DocChar>::ZERO);
    let selection = Some(PickedSelection {
        anchor: spot,
        focus: spot,
    });
    let style = StyleId::new("u:1".to_owned());
    let write = |value: TextValue, selection| ui.text_write(TextWrite { value, selection });
    let new = TextValue::NewStyle {
        name: Opaque::new("Lead".to_owned()),
        kind: StyleKind::Paragraph,
    };
    assert!(matches!(
        write(new.clone(), selection),
        Some(ProseCommand::Style(
            StyleCommand::CreateStyleFromSelection { .. }
        ))
    ));
    assert_eq!(write(new, None), None, "a new style needs a selection");
    assert!(matches!(
        write(TextValue::UpdateStyle, selection),
        Some(ProseCommand::Style(StyleCommand::UpdateStyleToMatch { .. }))
    ));
    let edit = StyleEdit::SetNext(None);
    assert!(matches!(
        write(
            TextValue::EditStyle {
                style: style.clone(),
                edit
            },
            None
        ),
        Some(ProseCommand::Style(StyleCommand::EditStyle { .. }))
    ));
    assert!(matches!(
        write(
            TextValue::RenameStyle {
                style: style.clone(),
                name: Opaque::new("Intro".to_owned()),
            },
            None
        ),
        Some(ProseCommand::Style(StyleCommand::RenameStyle { .. }))
    ));
    assert!(matches!(
        write(TextValue::DeleteStyle(style), None),
        Some(ProseCommand::Style(StyleCommand::DeleteStyle { .. }))
    ));
}

/// A control of the edit view writes into the style it edits, with no
/// selection. A value sets the field, and an empty value takes it back to
/// the parent. A write the edit view does not offer leaves nothing.
#[test]
fn a_control_of_the_edit_view_writes_into_its_style() {
    use crate::logic::document::mark::MarkRoot;
    let ui = ProseUiState::default();
    let style = StyleId::new("u:1".to_owned());
    let write = |value: TextValue| {
        ui.text_write(TextWrite {
            value: TextValue::InStyle(style.clone(), Box::new(value)),
            selection: None,
        })
    };
    let size = ambre_core::FontSize::new(14.0);
    assert!(matches!(
        write(TextValue::Size(size)),
        Some(ProseCommand::Style(StyleCommand::EditStyle {
            edit: StyleEdit::SetMark { value: Some(_), .. },
            ..
        }))
    ));
    assert_eq!(
        write(TextValue::Size(None)),
        Some(ProseCommand::Style(StyleCommand::EditStyle {
            style: style.clone(),
            edit: StyleEdit::Reset(vec![crate::message::SourceProperty::Mark(
                MarkRoot::FontSize.key()
            )]),
        }))
    );
    assert_eq!(write(TextValue::UpdateStyle), None);
    assert_eq!(
        ui.text_write(TextWrite {
            value: TextValue::ReadStyle(style.clone()),
            selection: None,
        }),
        Some(ProseCommand::Style(StyleCommand::ReadStyle { style }))
    );
    assert_eq!(
        super::mark_toggle_of(MarkRoot::Superscript, crate::message::TriState::On),
        StyleEdit::Reset(vec![crate::message::SourceProperty::Mark(
            MarkRoot::Superscript.key()
        )])
    );
    // A heading gives the bold itself, and a parent may give the other three,
    // so off is set (`PROSE-FEAT-544`).
    for (on, off) in [
        (MarkRoot::Bold, MarkRoot::Regular),
        (MarkRoot::Italic, MarkRoot::Upright),
        (MarkRoot::Underline, MarkRoot::NoUnderline),
        (MarkRoot::Strike, MarkRoot::NoStrike),
    ] {
        assert_eq!(
            super::mark_toggle_of(on, crate::message::TriState::On),
            StyleEdit::SetMark {
                key: off.key(),
                value: None,
            }
        );
    }
}

/// `PROSE-STYLE-049`: the name field refuses an empty name and the name of
/// another live style, as the Logic thread does, whatever the case. A rename
/// may keep the name of its own style.
#[test]
fn the_name_field_refuses_an_empty_or_taken_name() {
    use crate::message::StyleRefusal;
    let styles = [choice("u:1", "Lead", StyleKind::Paragraph)];
    let name = |text: &str| Opaque::new(text.to_owned());
    assert_eq!(
        super::name_refusal(&styles, &name("  "), None),
        Some(StyleRefusal::EmptyName)
    );
    assert_eq!(
        super::name_refusal(&styles, &name(" lead "), None),
        Some(StyleRefusal::NameTaken)
    );
    let own = StyleId::new("u:1".to_owned());
    assert_eq!(
        super::name_refusal(&styles, &name("Lead"), Some(&own)),
        None
    );
    assert_eq!(super::name_refusal(&styles, &name("Intro"), None), None);
}

/// `PROSE-STYLE-066`: the notice names the style and the count of paragraphs
/// it restyles. A built-in reads its label.
#[test]
fn the_notice_of_a_deletion_names_the_style_and_its_count() {
    use crate::message::{StyleGone, StyleId};
    let gone = |style: &str, name: Option<&str>, restyled| StyleGone {
        style: StyleId::new(style.to_owned()),
        stored: StyleId::new(format!("o:{style}")),
        name: name.map(|n| Opaque::new(n.to_owned())),
        restyled: ambre_core::Count::new(restyled),
    };
    assert_eq!(
        super::deleted_notice(&gone("u:1", Some("Lead"), 3)),
        "Style \u{201c}Lead\u{201d} deleted. 3 paragraphs now take its parent style."
    );
    assert_eq!(
        super::deleted_notice(&gone("body", None, 1)),
        "Style \u{201c}Body\u{201d} deleted. 1 paragraph now takes its parent style."
    );
    assert_eq!(
        super::deleted_notice(&gone("u:2", Some("Strong"), 0)),
        "Style \u{201c}Strong\u{201d} deleted. No paragraph used it."
    );
}
