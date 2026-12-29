use super::*;
use crate::message::TextEdit;
use ambre_core::index::{Pos, Span};
use ambre_core::{OrderedStyle, Rgba, Weight, char_len};

fn letters(from: usize, to: usize) -> Span<Char> {
    Span::new(Pos::<Char>::from_usize(from), Pos::<Char>::from_usize(to))
}

/// What the switches of a body in a plain element read.
fn fold(body: &Body) -> StyleFold {
    let mut fold = StyleFold::default();
    fold.add_body(&ElementStyle::default(), Some(body));
    fold
}

/// `TOILE-UI-513`: a look some letters alone have reads as mixed, and one
/// every letter has reads as the look of the whole.
#[test]
fn a_look_of_some_letters_reads_mixed_and_of_all_reads_on() {
    let mut body = Body::from("one two\nthree");
    body.restyle(letters(0, 3), |look| look.weight = Some(Weight::Bold));
    let some = fold(&body);
    assert!(some.mixed.bold.is_mixed());
    assert!(!some.mixed.italic.is_mixed(), "no other field is mixed");

    let whole = char_len(body.text()).span();
    body.restyle(whole, |look| {
        look.weight = Some(Weight::Bold);
        look.ink = Some(Rgba::from_bits(0xff00_00ff));
    });
    let all = fold(&body);
    let base = all.base.expect("a text has a style");
    assert_eq!(all.mixed, MixedFlags::default());
    assert!(base.font.weight.is_bold());
    assert_eq!(base.text_color, Some(Rgba::from_bits(0xff00_00ff)));
}

/// A body whose looks lie on its breaks alone still has the style of its
/// element, so the panel does not leave.
#[test]
fn a_look_on_a_break_alone_leaves_the_style_of_the_element() {
    let mut body = Body::from("\n");
    body.restyle(letters(0, 1), |look| look.weight = Some(Weight::Bold));
    assert_eq!(fold(&body).base, Some(ElementStyle::default()));
}

/// `TOILE-UI-513`: the paragraphs read as they are drawn: as they state, else
/// as the element states, else as its host sets one.
#[test]
fn paragraphs_read_as_they_are_drawn() {
    let mut style = ElementStyle::default();
    let mut body = Body::from("one\ntwo");
    let plain = TextShown::of(TextHost::Shape, &style, &body);
    assert_eq!(plain.align, Reading::Uniform(TextAlign::Center));
    assert_eq!(plain.place, Reading::Uniform(CellVAlign::Middle));
    assert_eq!(plain.list, Reading::Uniform(None));

    style.align = Some(TextAlign::Right);
    style.place = Some(CellVAlign::Bottom);
    body.realign(letters(0, 0), |look| {
        look.align = Some(TextAlign::Justify);
        TextEdit::List(Some(ListKind::Bullet)).on_paragraph(look);
    });
    let some = TextShown::of(TextHost::Shape, &style, &body);
    assert_eq!(some.align, Reading::Mixed);
    assert_eq!(some.place, Reading::Uniform(CellVAlign::Bottom));
    assert_eq!(some.list, Reading::Mixed);
    let last = TextShown::of(TextHost::Shape, &style, &body.slice(letters(4, 7)));
    assert_eq!(last.align, Reading::Uniform(TextAlign::Right));
}

/// An empty line between two items does not make the list read as mixed.
#[test]
fn an_empty_line_does_not_count() {
    let mut body = Body::from("one\n\ntwo\n");
    let kind = ListKind::Ordered(OrderedStyle::Decimal);
    for at in [0, 5] {
        body.realign(letters(at, at), |look| {
            TextEdit::List(Some(kind)).on_paragraph(look);
        });
    }
    let shown = TextShown::of(TextHost::Text, &ElementStyle::default(), &body);
    assert_eq!(shown.list, Reading::Uniform(Some(kind)));
}

/// The panel counts the letters selected, and names no count for a caret.
#[test]
fn a_selection_of_letters_is_counted() {
    let shown = |count: u32| TextShown {
        paragraphs: Paragraphs::Some,
        letters: Some(Len::new(count)),
        ..TextShown::of(TextHost::Text, &ElementStyle::default(), &Body::default())
    };
    assert_eq!(shown(0).selected(), None);
    assert_eq!(shown(1).selected().as_deref(), Some("1 character selected"));
    assert_eq!(
        shown(15).selected().as_deref(),
        Some("15 characters selected")
    );
}
