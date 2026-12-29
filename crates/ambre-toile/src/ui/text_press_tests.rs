use super::*;
use crate::message::ElementStyle;
use crate::ui::style::Styled;
use crate::ui::text_shown::{Paragraphs, TextShown};
use ambre_core::index::Len;
use ambre_core::{Bounded, FontWeight, OrderedStyle};

fn model() -> StyleModel {
    StyleModel {
        chart: None,
        wire: None,
        text: Some(TextShown {
            align: Reading::Uniform(TextAlign::Center),
            place: Reading::Mixed,
            list: Reading::Uniform(None),
            paragraphs: Paragraphs::Some,
            letters: None,
        }),
        base: ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

const SWITCHES: [StaticKey<Properties>; 6] = [
    panel::BOLD,
    panel::ITALIC,
    panel::UNDERLINE,
    panel::STRIKETHROUGH,
    panel::BULLETS,
    panel::NUMBERS,
];

/// `TOILE-UI-514`: a press on a switch the text does not hold turns it on, and
/// a second press gives back what was there.
#[test]
fn a_switch_turns_on_and_off() {
    for id in SWITCHES {
        let [change] = changes(id) else {
            panic!("a switch writes one change: {id:?}")
        };
        let mut model = model();
        assert_eq!(held(&model, change), Held::Nowhere, "{id:?}");
        assert_eq!(press(held(&model, change), change), *change);
        change.on_element(&mut model.base);
        if let (TextEdit::List(kind), Some(text)) = (change, model.text.as_mut()) {
            text.list = Reading::Uniform(*kind);
        }
        assert_eq!(held(&model, change), Held::All, "{id:?}");
        assert_ne!(press(held(&model, change), change), *change, "{id:?}");
    }
}

/// `TOILE-UI-514`: a press on a mixed switch turns it on for all.
#[test]
fn a_mixed_switch_turns_on() {
    let mut model = model();
    model.mixed.bold = Mix::Mixed;
    model.base.font.weight = Bounded::<FontWeight>::BOLD;
    let bold = TextEdit::Weight(Weight::Bold);
    assert_eq!(held(&model, &bold), Held::Part);
    assert_eq!(press(held(&model, &bold), &bold), bold);
}

/// A list of letters is a list of numbers for its button, and no bullet.
#[test]
fn a_list_of_any_number_style_holds_the_button_of_the_numbers() {
    let mut model = model();
    model.text.as_mut().expect("a text").list =
        Reading::Uniform(Some(ListKind::Ordered(OrderedStyle::LowerAlpha)));
    assert_eq!(held(&model, &changes(panel::NUMBERS)[0]), Held::All);
    assert_eq!(held(&model, &changes(panel::BULLETS)[0]), Held::Nowhere);
}

/// `TOILE-UI-580`: each style of number has its seat, which holds that style
/// alone. A press on Numbers takes any of them off.
#[test]
fn each_style_of_number_has_its_seat() {
    let seats = changes(panel::NUMBERING);
    assert_eq!(seats.len(), 5);
    for (at, seat) in seats.iter().enumerate() {
        let TextEdit::List(kind) = seat else {
            panic!("a seat of the numbers writes a list: {seat:?}")
        };
        let mut model = model();
        model.text.as_mut().expect("a text").list = Reading::Uniform(*kind);
        let read: Vec<_> = seats.iter().map(|seat| seated(&model, seat)).collect();
        for (other, got) in read.into_iter().enumerate() {
            let wanted = if other == at {
                Held::All
            } else {
                Held::Nowhere
            };
            assert_eq!(got, wanted, "seat {other} over the style {at}");
        }
        let numbers = &changes(panel::NUMBERS)[0];
        assert_eq!(press(held(&model, numbers), numbers), TextEdit::List(None));
    }
}

/// `TOILE-UI-515`: each alignment has its seat, and a level waits for a list.
#[test]
fn a_seat_reads_its_alignment_and_a_level_waits_for_a_list() {
    let mut model = model();
    let seats: Vec<_> = changes(panel::ALIGN_TEXT)
        .iter()
        .map(|seat| held(&model, seat))
        .collect();
    let (on, off) = (Held::All, Held::Nowhere);
    assert_eq!(seats, [off, on, off, off]);
    let places = changes(panel::PLACE_TEXT);
    assert!(places.iter().all(|seat| held(&model, seat) == Held::Part));

    let level = &changes(panel::LEVEL_IN)[0];
    assert_eq!(availability(&model, level), Availability::Disabled);
    model.text.as_mut().expect("a text").list = Reading::Mixed;
    assert_eq!(availability(&model, level), Availability::Enabled);
}

/// `TOILE-UI-515`: a list waits for a paragraph, which a text never written
/// does not hold. An editor open on it does.
#[test]
fn a_list_waits_for_a_paragraph() {
    let mut model = model();
    let [bullets] = changes(panel::BULLETS) else {
        panic!("one change")
    };
    assert_eq!(availability(&model, bullets), Availability::Enabled);
    let text = model.text.as_mut().unwrap();
    text.paragraphs = Paragraphs::None;
    assert_eq!(availability(&model, bullets), Availability::Disabled);
    model.text.as_mut().unwrap().letters = Some(Len::new(0));
    assert_eq!(availability(&model, bullets), Availability::Enabled);
}
