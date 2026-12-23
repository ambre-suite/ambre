//! The choices of the drop cap field of the context panel: its places, its
//! lines and the fonts of its letter (`PROSE-UI-449`).

use ambre_chrome::Choice;

use crate::message::DropCapPlace;
use crate::ui::panel;

/// The choices of the three drop cap controls: places, lines and fonts.
type CapChoices<P> = (Vec<Choice<P>>, Vec<Choice<P>>, Vec<Choice<P>>);

/// The choices of the three drop cap controls, each made a pick of the
/// panel by the function given for it.
pub(super) fn cap_choices<P>(
    place: impl Fn(DropCapPlace) -> P,
    lines: impl Fn(u8) -> P,
    font: impl Fn(usize) -> P,
) -> CapChoices<P> {
    let places = panel::DROP_CAP_PLACES
        .into_iter()
        .map(|(value, label)| Choice {
            value: place(value),
            label: ambre_commands::shown(&label),
            icon: None,
        })
        .collect();
    let counts = (2..=5_u8)
        .zip(["2", "3", "4", "5"])
        .map(|(count, label)| Choice {
            value: lines(count),
            label,
            icon: None,
        })
        .collect();
    let fonts = panel::DROP_CAP_FONTS
        .into_iter()
        .enumerate()
        .map(|(index, (_, label))| Choice {
            value: font(index),
            label: ambre_commands::shown(&label),
            icon: None,
        })
        .collect();
    (places, counts, fonts)
}
