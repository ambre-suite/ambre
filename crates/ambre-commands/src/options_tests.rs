use super::*;
use crate::words;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

const SIDES: &[Choice<Side>] = &[
    Choice {
        value: Side::Left,
        words: words!("Left", "Gauche"),
    },
    Choice {
        value: Side::Right,
        words: words!("Right", "Droite"),
    },
];

fn ask() -> OptionsAsk<Side> {
    OptionsAsk {
        title: words!("Side", "C\u{f4}t\u{e9}"),
        notes: Vec::new(),
        questions: [Question::of(words!("Side", "C\u{f4}t\u{e9}"), SIDES)]
            .into_iter()
            .collect(),
        build: Box::new(|answers| Choice::chosen(SIDES, answers.pick(Pos::<Questions>::ZERO))),
    }
}

/// `CHROME-454`: the answers start on the first choice of each question,
/// and a set moves one question alone.
#[test]
fn the_answers_start_on_the_first_choice_and_follow_a_set() {
    let ask = ask();
    let mut answers = Answers::first(&ask.questions);
    assert_eq!(answers.pick(Pos::ZERO), Pos::ZERO);
    assert_eq!(ask.default_command(), Some(Side::Left));
    answers.set(Pos::ZERO, Pos::new(1));
    assert_eq!((ask.build)(&answers), Some(Side::Right));
    // A question the dialog does not hold changes nothing.
    answers.set(Pos::new(4), Pos::ZERO);
    assert_eq!(answers.pick(Pos::new(4)), Pos::ZERO);
    assert_eq!((ask.build)(&answers), Some(Side::Right));
}

/// A pick past the end reads the first choice, and an empty list reads
/// none.
#[test]
fn a_pick_past_the_end_reads_the_first_choice() {
    assert_eq!(Choice::chosen(SIDES, Pos::new(9)), Some(Side::Left));
    assert_eq!(Choice::<Side>::chosen(&[], Pos::ZERO), None);
}

/// `CHROME-453`: the map keeps the questions and passes the command
/// through.
#[test]
fn a_mapped_ask_keeps_its_questions_and_maps_its_command() {
    let mapped = ask().map(|side| side == Side::Right);
    assert_eq!(mapped.questions.len().get(), 1);
    let mut answers = Answers::first(&mapped.questions);
    answers.set(Pos::ZERO, Pos::new(1));
    assert_eq!((mapped.build)(&answers), Some(true));
}
