use super::*;
use ambre_core::id::{Comment, Footnote, Id, Reply, User};
use ambre_core::index::{Pos, Span};
use ambre_core::{Authored, Instant, Validated};

/// A refused heading level, ordinal style or line-height multiple echoes
/// the value, with the message and the `Debug` name it always had.
#[test]
fn a_refused_code_or_ratio_echoes_its_value() {
    let level = HeadingLevel::try_from(7).expect_err("past six");
    assert_eq!(level.get(), 7);
    assert_eq!(level.to_string(), "a heading level is one to six, not 7");
    assert_eq!(format!("{level:?}"), "InvalidHeadingLevel(7)");
    let style = OrderedStyle::try_from(5).expect_err("past four");
    assert_eq!(style.get(), 5);
    assert_eq!(
        style.to_string(),
        "an ordinal style is a code of zero to four, not 5"
    );
    assert_eq!(format!("{style:?}"), "InvalidOrderedStyle(5)");
    let ratio = LineSpacingMultiple::try_from(0.0).expect_err("not above zero");
    assert_eq!(ratio.get(), 0.0);
    assert_eq!(
        ratio.to_string(),
        "a line-height multiple is finite and above zero, not 0"
    );
    assert_eq!(format!("{ratio:?}"), "InvalidLineSpacingMultiple(0.0)");
}

/// A code language is a word the user typed after a fence: `Debug` prints
/// its length alone, and the empty text names no language.
#[test]
fn a_code_language_prints_its_length_alone_and_is_never_empty() {
    let lang = Validated::<CodeLang>::parse("privatelang").expect("a tag");
    assert_eq!(format!("{lang:?}"), "11 chars");
    assert_eq!(stored_code_lang(Some(&lang)), "privatelang");
    assert_eq!(stored_code_lang(None), "");
    assert_eq!(Validated::<CodeLang>::parse(""), Err(EmptyCodeLang));
}

/// A style name and a mark value print their length alone in `Debug`,
/// and none of the text a user may have typed.
#[test]
fn a_style_name_and_a_mark_value_print_their_length_alone() {
    let style = StyleId::new("My notes".to_owned());
    assert_eq!(format!("{style:?}"), "StyleId(8 chars)");
    let link = mark::MarkRoot::Link.key();
    let value = mark::validate_value(&link, Some("https://a.example")).unwrap();
    assert_eq!(format!("{value:?}"), "MarkValue(17 chars)");
    let refused = ProseRefusal::BadMarkValue {
        key: link,
        value: "Q3 layoffs".to_owned(),
    };
    let printed = format!("{refused:?}");
    assert!(printed.contains("10 chars"), "{printed}");
    assert!(!printed.contains("Q3 layoffs"), "{printed}");
    assert!(refused.to_string().contains("Q3 layoffs"));
}

/// A parse failure names its kind and quotes nothing of the foreign file.
#[test]
fn a_parse_failure_names_its_kind_alone() {
    let failed = InteropError::ParseFailed(ambre_core::FileRefusal::Malformed);
    assert_eq!(
        format!("{failed:?}"),
        "ParseFailed(a part of the file does not read)"
    );
    let large = InteropError::TooLarge(ambre_core::Count::<ambre_core::Octets>::new(9));
    assert_eq!(
        format!("{large:?}"),
        format!(
            "TooLarge({:?})",
            ambre_core::Count::<ambre_core::Octets>::new(9)
        )
    );
}

/// A heading number reads as its counters joined by dots, and there is
/// none without a counter.
#[test]
fn a_heading_number_reads_dotted_and_is_never_empty() {
    let number = HeadingNumber::new(vec![2, 1, 3]).expect("three counters");
    assert_eq!(number.to_string(), "2.1.3");
    assert_eq!(number.parts(), [2, 1, 3]);
    assert_eq!(HeadingNumber::new(vec![]), None);
}

/// Each refused action prints the words a refusal printed before it was
/// typed (`PROSE-105`).
#[test]
fn each_refused_action_keeps_its_label() {
    for (action, label) in [
        (RefusedAction::Unnamed, "that"),
        (RefusedAction::Command(ProseCommand::Undo.name()), "undoing"),
        (RefusedAction::KeepingBlock, "keeping a block"),
        (RefusedAction::RemoteUpdate, "a collaborator's update"),
        (RefusedAction::Exporting, "exporting"),
    ] {
        assert_eq!(action.label(), label);
        let error = ProseError::new(action, ProseRefusal::NestingRefused);
        assert_eq!(
            error.to_string(),
            format!("{label} refused: {}", ProseRefusal::NestingRefused)
        );
    }
}

#[test]
fn a_command_name_prints_the_words_it_was_given() {
    for (command, label) in [
        (ProseCommand::Undo, "undoing"),
        (ProseCommand::Redo, "redoing"),
        (ProseCommand::CountWords, "counting the words"),
        (
            ProseCommand::Suggestion(SuggestionVerdict::AcceptAll),
            "accepting every suggestion",
        ),
    ] {
        let name = command.name();
        assert_eq!(name.as_str(), label);
        assert_eq!(name.to_string(), label);
        assert_eq!(format!("{name:?}"), format!("CommandName({label:?})"));
        assert_eq!(RefusedAction::Command(name).to_string(), label);
    }
    assert_ne!(ProseCommand::Undo.name(), ProseCommand::Redo.name());
}

#[test]
fn every_block_discriminant_round_trips() {
    for code in 0u8..=11 {
        let block_type = BlockType::from_code(code).expect("a declared discriminant");
        assert_eq!(block_type.code(), code);
    }
    assert_eq!(BlockType::from_code(12), None);
}

#[test]
fn the_nesting_table_refuses_a_table_inside_a_cell() {
    assert!(BlockType::TableCell.accepts(BlockType::Paragraph));
    assert!(!BlockType::TableCell.accepts(BlockType::Table));
    assert!(BlockType::Table.accepts(BlockType::TableRow));
    assert!(!BlockType::Table.accepts(BlockType::Paragraph));
    assert!(!BlockType::Paragraph.accepts(BlockType::Paragraph));
}

#[test]
fn a_row_and_a_cell_are_refused_at_the_root() {
    assert!(BlockType::Paragraph.accepted_at_root());
    assert!(BlockType::Table.accepted_at_root());
    assert!(!BlockType::TableRow.accepted_at_root());
    assert!(!BlockType::TableCell.accepted_at_root());
}

/// Every command, event and listed record that holds a text the author
/// wrote prints its length in `Debug`, and none of the text.
#[test]
fn an_authored_text_prints_its_length_alone() {
    let secret = "Q3 layoffs".to_owned();
    let block_id = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let pos = Pos::<DocChar>::ZERO;
    let now = Instant::<Authored>::default();
    let comment_id = Id::<Comment>::mint();
    let reply_id = Id::<Reply>::mint();
    let footnote_id = Id::<Footnote>::mint();
    let printed = [
        format!(
            "{:?}",
            ProseCommand::InsertText {
                block_id,
                pos,
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            ProseCommand::Paste {
                at: (block_id, pos),
                over: None,
                text: secret.clone(),
                html: Some(secret.clone()),
                payload: None,
                held: crate::message::HeldMarks::default(),
            }
        ),
        format!(
            "{:?}",
            ProseCommand::Find(FindCommand::ReplaceOne {
                replacement: secret.clone(),
            })
        ),
        format!(
            "{:?}",
            ProseCommand::Find(FindCommand::ReplaceAll {
                replacement: secret.clone(),
            })
        ),
        format!(
            "{:?}",
            ProseCommand::InsertFootnote {
                block_id,
                pos,
                note_text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            ProseCommand::AddComment {
                block_id,
                range: Span::<DocChar>::new(pos, pos),
                text: secret.clone(),
                now,
            }
        ),
        format!(
            "{:?}",
            ProseCommand::ReplyToComment {
                comment_id,
                text: secret.clone(),
                now,
            }
        ),
        format!(
            "{:?}",
            ProseCommand::EditCommentReply {
                comment_id,
                reply_id,
                new_text: secret.clone(),
                now,
            }
        ),
        format!(
            "{:?}",
            ProseCommand::InsertCrossRef {
                block_id,
                pos,
                target: crate::message::CrossRefTarget::Block(block_id),
                kind: CrossRefKind::CustomText(secret.clone()),
            }
        ),
        format!(
            "{:?}",
            ProseEvent::Clipboard {
                ticket: ambre_bus::CopyTicket::FIRST,
                text: secret.clone(),
                html: secret.clone(),
                payload: ambre_core::Payload::default(),
            }
        ),
        format!(
            "{:?}",
            FootnoteEntry {
                footnote_id,
                ordinal: None,
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            CommentReply {
                reply_id,
                author: None,
                user_id: Id::<User>::mint(),
                owner: crate::message::ReplyOwner::Me,
                created_at: now,
                edited_at: None,
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            TocEntry {
                block_id,
                level: HeadingLevel::new(1).expect("a level"),
                text: secret.clone(),
                heading_number: None,
                page: None,
            }
        ),
        format!(
            "{:?}",
            ResolvedCrossRef {
                block_id,
                offset: pos,
                target: crate::message::CrossRefTarget::Block(block_id),
                shown: Some(secret.clone()),
            }
        ),
    ];
    for line in printed {
        assert!(line.contains("10 chars"), "{line}");
        assert!(!line.contains("Q3 layoffs"), "{line}");
    }
}

#[test]
fn presence_is_not_a_mutation() {
    let pos = CursorPosition {
        block_id: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0)),
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    };
    assert!(
        !ProseCommand::UpdateCursor {
            pos,
            told: crate::message::CaretAudience::Peers
        }
        .is_mutating()
    );
    assert!(
        !ProseCommand::Sync {
            seen: ambre_core::Seq::new(1),
        }
        .is_mutating()
    );
    assert!(
        ProseCommand::SplitBlock {
            block_id: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0)),
            pos: Pos::<DocChar>::ZERO
        }
        .is_mutating()
    );
}
