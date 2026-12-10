// ambre-commands/src/options.rs
// ============================================================================
// The options an export asks before it writes its file (`CHROME-303`).
//
// A row of the Export submenu whose label ends on an ellipsis does not write
// at once. Its application answers an `OptionsAsk`: the questions the dialog
// shows, and the command the answers become. The shell draws one dialog for
// every application, so the dialog knows no format. The application knows no
// DOM, so its questions and its build are host functions a unit test drives.
// ============================================================================

use ambre_core::index::{Axis, IdxVec, Pos};

use crate::TitleWords;

/// The choices of one question: `Pos<Choices>` names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Choices {}

impl Axis for Choices {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Choice");
}

/// The questions of one dialog: `Pos<Questions>` names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Questions {}

impl Axis for Questions {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Question");
}

/// One choice an application offers: the value it sends, and the words a
/// person reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<T> {
    pub value: T,
    pub words: TitleWords,
}

impl<T: Copy> Choice<T> {
    /// The value of the choice at `pick` in `choices`, or of the first choice
    /// for a pick past the end. `None` for an empty list alone.
    #[must_use]
    pub fn chosen(choices: &[Self], pick: Pos<Choices>) -> Option<T> {
        choices
            .get(pick.to_usize())
            .or_else(|| choices.first())
            .map(|choice| choice.value)
    }
}

/// One question of the dialog: its label, and the words of each choice. The
/// first choice is the default each opening shows (`CHROME-454`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub label: TitleWords,
    pub choices: IdxVec<Choices, TitleWords>,
}

impl Question {
    /// The question `label` over `choices`, in their order.
    #[must_use]
    pub fn of<T>(label: TitleWords, choices: &[Choice<T>]) -> Self {
        Self {
            label,
            choices: choices.iter().map(|choice| choice.words).collect(),
        }
    }
}

/// The choice the dialog shows for each question, in the order of the
/// questions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    picks: IdxVec<Questions, Pos<Choices>>,
}

impl Answers {
    /// The first choice of each of `questions`: what each opening shows
    /// (`CHROME-454`).
    #[must_use]
    pub fn first(questions: &IdxVec<Questions, Question>) -> Self {
        Self {
            picks: questions.iter().map(|_| Pos::<Choices>::ZERO).collect(),
        }
    }

    /// The choice shown for `question`. A question the dialog does not hold
    /// reads its first choice.
    #[must_use]
    pub fn pick(&self, question: Pos<Questions>) -> Pos<Choices> {
        self.picks
            .get(question)
            .copied()
            .unwrap_or(Pos::<Choices>::ZERO)
    }

    /// Show `choice` for `question`. A question the dialog does not hold
    /// changes nothing.
    pub fn set(&mut self, question: Pos<Questions>, choice: Pos<Choices>) {
        if let Some(pick) = self.picks.get_mut(question) {
            *pick = choice;
        }
    }
}

/// The command the answers of a dialog become. `None` when the application
/// acts through a signal of its own and the shell has nothing to send.
pub type Build<C> = Box<dyn Fn(&Answers) -> Option<C>>;

/// What an export asks before it writes its file (`CHROME-303`). It holds a
/// heading, the lines that state what the file holds, the questions, and the
/// command the answers become.
pub struct OptionsAsk<C> {
    /// The format of the file, which heads the dialog.
    pub title: TitleWords,
    /// What the file holds that no question changes. Empty for an export
    /// whose questions say it all.
    pub notes: Vec<TitleWords>,
    /// The questions, in the order the dialog shows them.
    pub questions: IdxVec<Questions, Question>,
    /// The command the answers become. `None` when the application acts
    /// through a signal of its own and the shell has nothing to send.
    pub build: Build<C>,
}

impl<C: 'static> OptionsAsk<C> {
    /// The same ask, the command its answers become passed through `f`. The
    /// launcher embeds an application's command into the sum the Logic thread
    /// takes with it.
    #[must_use]
    pub fn map<D: 'static>(self, f: fn(C) -> D) -> OptionsAsk<D> {
        let build = self.build;
        OptionsAsk {
            title: self.title,
            notes: self.notes,
            questions: self.questions,
            build: Box::new(move |answers| build(answers).map(f)),
        }
    }

    /// The command the answers each question starts on become: the export a
    /// press on Export sends when the person changes nothing.
    #[must_use]
    pub fn default_command(&self) -> Option<C> {
        (self.build)(&Answers::first(&self.questions))
    }
}

#[cfg(test)]
mod tests {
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
}
