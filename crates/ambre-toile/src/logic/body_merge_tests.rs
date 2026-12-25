use super::*;
use ambre_core::{Flag as _, TextAlign, Weight};
use proptest::prelude::*;

use crate::message::{ParagraphLook, Run};

fn span(start: u32, end: u32) -> Span<Char> {
    Span::<Char>::new(Pos::new(start), Pos::new(end))
}

fn bold(body: &mut Body, start: u32, end: u32) {
    body.restyle(span(start, end), |look| {
        look.weight = Some(Weight::from_bool(true));
    });
}

fn italic(body: &mut Body, start: u32, end: u32) {
    body.restyle(span(start, end), |look| {
        look.slant = Some(ambre_core::Slant::from_bool(true));
    });
}

fn align(body: &mut Body, at: u32, align: TextAlign) {
    body.realign(span(at, at), |look| look.align = Some(align));
}

/// The letters that draw bold, in order.
fn bold_letters(body: &Body) -> String {
    let look = |i| body.run_at(Pos::from_usize(i)).0.weight;
    body.text()
        .chars()
        .enumerate()
        .filter(|(i, _)| look(*i) == Some(Weight::from_bool(true)))
        .map(|(_, c)| c)
        .collect()
}

#[test]
fn a_word_set_bold_stays_bold_past_what_a_peer_typed_before_it() {
    let base = Body::from("one two");
    let mut typed = base.clone();
    bold(&mut typed, 4, 7);
    let (merged, edits) = merge_body(&base, &Body::from("zero one two"), &typed);
    assert_eq!(merged.text(), "zero one two");
    assert!(edits.is_empty());
    assert_eq!(bold_letters(&merged), "two");
}

#[test]
fn two_looks_set_on_one_word_both_hold() {
    let base = Body::from("one two");
    let (mut stored, mut typed) = (base.clone(), base.clone());
    italic(&mut stored, 0, 3);
    bold(&mut typed, 0, 3);
    let (merged, _) = merge_body(&base, &stored, &typed);
    let look = merged.run_at(Pos::ZERO).0;
    assert!(look.weight.is_some() && look.slant.is_some(), "{look:?}");
}

#[test]
fn a_letter_typed_beside_the_same_letter_of_a_peer_keeps_its_own_look() {
    let base = Body::from("x");
    let mut typed = Body::from("abx");
    bold(&mut typed, 0, 1);
    let (merged, _) = merge_body(&base, &Body::from("ax"), &typed);
    assert_eq!(merged.text(), "aabx");
    assert_eq!(merged.run_at(Pos::ZERO).0, RunLook::default());
    assert_eq!(bold_letters(&merged), "a");
}

#[test]
fn an_alignment_a_peer_set_survives_a_word_typed_at_the_start() {
    let base = Body::from("one\ntwo");
    let mut stored = base.clone();
    align(&mut stored, 4, TextAlign::Center);
    let (merged, _) = merge_body(&base, &stored, &Body::from("one\nand two"));
    let looks: Vec<_> = merged.paragraphs().map(|(_, _, look)| look.align).collect();
    assert_eq!(looks, [None, Some(TextAlign::Center)]);
}

#[test]
fn a_paragraph_typed_whole_takes_the_look_it_was_typed_in() {
    let base = Body::from("one");
    let mut typed = Body::from("one\ntwo");
    align(&mut typed, 4, TextAlign::Right);
    let (merged, _) = merge_body(&base, &Body::from("one!"), &typed);
    assert_eq!(merged.text(), "one!\ntwo");
    let looks: Vec<_> = merged.paragraphs().map(|(_, _, look)| look.align).collect();
    assert_eq!(looks, [None, Some(TextAlign::Right)]);
}

/// A body of few letters, with looks on some of them.
fn body() -> impl Strategy<Value = Body> {
    let run = (0u32..5, any::<bool>(), any::<bool>()).prop_map(|(len, b, i)| Run {
        len: ambre_core::index::Len::new(len),
        look: RunLook {
            weight: b.then(|| Weight::from_bool(true)),
            slant: i.then(|| ambre_core::Slant::from_bool(true)),
            ..RunLook::default()
        },
    });
    let paragraph = (0u8..5).prop_map(|code| ParagraphLook {
        align: TextAlign::from_code(code),
        list: None,
    });
    (
        "[ab\n]{0,10}",
        proptest::collection::vec(run, 0..5),
        proptest::collection::vec(paragraph, 0..4),
    )
        .prop_map(|(text, runs, looks)| {
            let mut body = Body::from_parts(text, runs, looks);
            body.drop_unheld();
            body
        })
}

proptest! {
    /// With no change of a peer, the merge is what the editor showed. With no
    /// change of the editor, it is what the document holds.
    #[test]
    fn a_change_of_one_side_alone_is_kept_whole(base in body(), other in body()) {
        prop_assert_eq!(&merge_body(&base, &base, &other).0, &other);
        prop_assert_eq!(&merge_body(&base, &other, &base).0, &other);
    }

    /// The looks never move a letter: the merged text is the merge of the
    /// texts.
    #[test]
    fn the_letters_merge_as_plain_text_does(
        base in body(), stored in body(), typed in body(),
    ) {
        let (merged, edits) = merge_body(&base, &stored, &typed);
        let plain = merge_edits(base.text(), stored.text(), typed.text());
        prop_assert_eq!(merged.text(), plain.text);
        prop_assert_eq!(edits.len(), plain.edits.len());
    }

    /// Every letter typed anew keeps the look it was typed in.
    #[test]
    fn a_letter_typed_anew_keeps_its_look(base in body(), stored in body(), word in "[xyz]{1,4}", at in 0u32..11) {
        let len = ambre_core::char_len(base.text()).get();
        let at = Pos::<Char>::new(at.min(len));
        let mut typed = base.clone();
        let look = RunLook { weight: Some(Weight::from_bool(true)), ..RunLook::default() };
        typed.splice(Span::new(at, at), &word, look.clone());
        let (merged, _) = merge_body(&base, &stored, &typed);
        let kept: String = merged.text().chars().enumerate()
            .filter(|(i, c)| "xyz".contains(*c) && merged.run_at(Pos::from_usize(*i)).0 == look)
            .map(|(_, c)| c).collect();
        prop_assert_eq!(kept, word);
    }
}
