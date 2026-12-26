//! Tests of the burst of the style panel.

use ambre_core::Rgba;
use ambre_core::id::{Element, Id};

use super::{Ask, Held, Msg, State};
use crate::message::{LookEdit, TextEdit};
use crate::ui::style::Styled;

fn on(id: &str) -> Styled {
    Styled::Elements(vec![Id::<Element>::from_text(id.to_owned())])
}

fn fill(id: &str, bits: u32) -> Held {
    let ink = LookEdit::Fill(Some(Rgba::from_bits(bits)));
    Held::Look(on(id), vec![ink])
}

/// `CHROME-688`, `TOILE-UI-540`: a drag leaves as its last value alone, on the
/// shape it was made on. A change of another shape stays apart.
#[test]
fn a_burst_leaves_once_with_the_last_value_of_each_shape() {
    let mut state = State::default();
    for edit in [fill("a", 1), fill("a", 2), fill("b", 3)] {
        assert_eq!(state.update(Msg::Changed(edit)), [Ask::Wait]);
    }
    let sent = vec![fill("a", 2), fill("b", 3)];
    assert_eq!(state.update(Msg::Settled), [Ask::Send(sent)]);
    assert_eq!(state.update(Msg::Settled), [], "a burst leaves once");
}

/// `TOILE-UI-540`: the writes that wait join by what they name.
/// A second value of a field replaces the first there. A write to another
/// element, or to its text, stays apart.
#[test]
fn held_writes_join_by_the_elements_they_name() {
    let opacity = |v| LookEdit::Opacity(ambre_core::Bounded::clamped(v));
    let ink = |bits| TextEdit::Ink(Some(Rgba::from_bits(bits)));
    let mut state = State::default();
    for edit in [
        Held::Look(on("a"), vec![opacity(0.2)]),
        Held::Text(on("a"), ink(1)),
        Held::Look(on("b"), vec![opacity(0.9)]),
        Held::Look(on("a"), vec![LookEdit::Fill(None)]),
        Held::Look(on("a"), vec![opacity(0.5)]),
        Held::Text(on("b"), ink(3)),
        Held::Text(on("a"), ink(2)),
    ] {
        state.update(Msg::Changed(edit));
    }
    assert_eq!(
        state.waiting,
        [
            Held::Look(on("a"), vec![LookEdit::Fill(None), opacity(0.5)]),
            Held::Look(on("b"), vec![opacity(0.9)]),
            Held::Text(on("b"), ink(3)),
            Held::Text(on("a"), ink(2)),
        ]
    );
}

/// Random messages, on the host tier.
#[cfg(not(target_arch = "wasm32"))]
mod random {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// `CHROME-688`: whatever the order, each shape ends on the last value
        /// the user gave it, and no command goes out with nothing in it.
        #[test]
        fn each_shape_ends_on_its_last_value(
            steps in proptest::collection::vec(
                prop_oneof![3 => (0..3_usize, any::<u32>()).prop_map(Some), 1 => Just(None)],
                0..40,
            ),
        ) {
            const NAMES: [&str; 3] = ["a", "b", "c"];
            let mut state = State::default();
            let (mut wanted, mut got) = ([None; 3], [None; 3]);
            for step in steps.into_iter().chain([None]) {
                let msg = match step {
                    Some((shape, bits)) => {
                        wanted[shape] = Some(bits);
                        Msg::Changed(fill(NAMES[shape], bits))
                    }
                    None => Msg::Settled,
                };
                for ask in state.update(msg) {
                    let Ask::Send(edits) = ask else { continue };
                    prop_assert!(!edits.is_empty());
                    for edit in edits {
                        for (at, name) in NAMES.iter().enumerate() {
                            if let Held::Look(to, look) = &edit
                                && *to == on(name)
                                && let [LookEdit::Fill(Some(ink))] = look.as_slice()
                            {
                                got[at] = Some(ink.bits());
                            }
                        }
                    }
                }
            }
            prop_assert_eq!(got, wanted);
        }
    }
}
