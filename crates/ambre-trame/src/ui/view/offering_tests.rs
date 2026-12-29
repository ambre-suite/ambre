//! The functions offered to the name being typed in a cell, and the keys that
//! take one.

use super::*;
use crate::ui::completion::FormulaHelp;

impl Rig {
    /// A view whose editor holds `text`, painted once.
    fn typing(text: &str) -> Self {
        let mut rig = Self::new();
        rig.frame();
        rig.type_text(text);
        rig.frame();
        rig.sent();
        rig
    }

    /// The name the list would give, or `None` with no list.
    fn chosen(&self) -> Option<&'static str> {
        match self.view.formula_help() {
            FormulaHelp::Offers { offers, chosen } => {
                crate::ui::completion::offer_at(&offers, chosen).map(|f| f.name)
            }
            _ => None,
        }
    }

    fn buffer(&mut self) -> Option<String> {
        self.frame();
        self.view.editor.as_ref().map(|ed| ed.text())
    }
}

/// `TRAME-UI-372`: the arrows choose a function, around the ends, and `Tab`
/// takes it. Its arguments then show.
#[test]
fn tab_takes_the_function_the_arrows_chose() {
    let mut rig = Rig::typing("=1+su");
    assert_eq!(rig.chosen(), Some("SUM"));
    rig.key(Key::ArrowDown);
    assert_eq!(rig.chosen(), Some("SUMIF"));
    rig.key(Key::ArrowUp);
    rig.key(Key::ArrowUp);
    assert_ne!(rig.chosen(), Some("SUM"), "the choice goes around the end");
    rig.key(Key::ArrowDown);
    rig.key(Key::ArrowDown);
    rig.key(Key::Tab);
    assert_eq!(rig.buffer().as_deref(), Some("=1+SUMIF("));
    assert!(matches!(
        rig.view.formula_help(),
        FormulaHelp::Call { function, argument: Pos::ZERO } if function.name == "SUMIF"
    ));
    assert_eq!(committed(&rig.sent()), None, "the formula stays open");
}

/// `TRAME-UI-372`: `Tab` right after a key, before any paint, takes the
/// function of the whole name.
#[test]
fn tab_before_the_paint_reads_the_last_key() {
    let mut rig = Rig::typing("=A");
    rig.type_text("V");
    rig.key(Key::Tab);
    rig.frame();
    assert_eq!(rig.buffer().as_deref(), Some("=AVERAGE("));
}

/// `TRAME-UI-372`: `Enter` ends the formula with its list open, and takes no
/// function.
#[test]
fn enter_ends_the_formula_whatever_the_list_offers() {
    let mut rig = Rig::typing("=SU");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=SU"));
}

/// `TRAME-UI-372`: a first `Escape` closes the list, and it opens again on
/// another name. The next one cancels the formula. `Tab` on a closed list
/// commits, as with no list.
#[test]
fn escape_closes_the_list_before_the_formula() {
    let mut rig = Rig::typing("=SU");
    rig.key(Key::Escape);
    assert_eq!(rig.chosen(), None);
    assert!(rig.view.is_editing());
    rig.type_text("M");
    rig.frame();
    assert_eq!(rig.chosen(), Some("SUM"));
    rig.key(Key::Escape);
    rig.key(Key::Escape);
    rig.frame();
    assert!(!rig.view.is_editing());
    assert_eq!(committed(&rig.sent()), None);

    let mut rig = Rig::typing("=SU");
    rig.key(Key::Escape);
    rig.key(Key::Tab);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=SU"));
}

/// `TRAME-UI-372`: a press on a function of the list takes that one.
#[test]
fn a_press_on_a_function_takes_it() {
    let mut rig = Rig::typing("=su");
    rig.view.formula.action = Some(FormulaAction::TakeOffer(Pos::new(2)));
    rig.frame();
    assert_eq!(rig.buffer().as_deref(), Some("=SUMIFS("));
}

/// `TRAME-UI-170`: a list asks the Logic thread nothing.
#[test]
fn a_list_asks_the_logic_thread_nothing() {
    let mut rig = Rig::typing("=S");
    assert!(rig.chosen().is_some());
    rig.key(Key::ArrowDown);
    rig.key(Key::Tab);
    rig.frame();
    let sent = rig.sent();
    assert!(sent.is_empty(), "sent {sent:?}");
}
