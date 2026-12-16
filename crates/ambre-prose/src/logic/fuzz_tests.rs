use super::*;
use crate::logic::interop::{IrListStyle, IrRun};

fn paragraph(text: &str) -> IrBlock {
    IrBlock::Paragraph {
        style: None,
        styled: ambre_prose_form::OwnStyle::default(),
        runs: vec![IrRun {
            text: text.to_owned(),
            ..IrRun::default()
        }],
        tabs: Vec::new(),
    }
}

fn bytes(ir: &ProseIr) -> Payload<FormBytes> {
    ambre_prose_form::encode(ir).expect("a form encodes")
}

fn raw(bytes: &[u8]) -> Payload<FormBytes> {
    Payload::new(bytes.to_vec())
}

/// A form of many slices lands on the author and on the peer alike.
#[test]
fn a_form_lands_whole_on_both_peers() {
    let ir = ProseIr {
        blocks: (0..30).map(|i| paragraph(&format!("p{i}"))).collect(),
        ..ProseIr::default()
    };
    let encoded = bytes(&ir);
    assert!(
        encoded.as_bytes().len() <= MAX_INPUT.get() as usize,
        "{}",
        encoded.as_bytes().len()
    );
    assert_eq!(import_form(&encoded), Ok(Landing::Completed));
}

/// Bytes that hold no form read as nothing, and import nothing.
#[test]
fn bytes_that_hold_no_form_are_unread() {
    assert_eq!(import_form(&raw(&[0xff; 7])), Ok(Landing::Unread));
    assert_eq!(import_form(&raw(&[0; 1025])), Ok(Landing::Unread));
}

/// A list nested past the bound reads as nothing. The decode of the
/// deepest input the bound lets through holds the stack of a test thread.
#[test]
fn a_form_nested_past_the_bound_is_unread() {
    // Four bytes a level: the deepest list the bound lets through.
    let mut block = paragraph("leaf");
    for _ in 0..240 {
        block = IrBlock::ListItem {
            style: IrListStyle::Bullet,
            runs: Vec::new(),
            children: vec![block],
        };
    }
    let ir = ProseIr {
        blocks: vec![block],
        ..ProseIr::default()
    };
    let encoded = bytes(&ir);
    assert!(
        encoded.as_bytes().len() <= MAX_INPUT.get() as usize,
        "{}",
        encoded.as_bytes().len()
    );
    assert_eq!(import_form(&encoded), Ok(Landing::Unread));
}
