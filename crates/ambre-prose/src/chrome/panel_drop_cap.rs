//! The choices of the drop cap field of the context panel: its places, its
//! lines and the fonts of its letter (`PROSE-UI-449`).

use ambre_chrome::commands::Reading;
use ambre_chrome::{Choice, Field, Segmented, SelectField};
use leptos::prelude::*;

use super::panel::{Pick, prop};
use crate::message::{DropCapPlace, SelectionValues};
use crate::ui::panel::{self, TextValue};

/// The choices of the three drop cap controls: places, lines and fonts.
type CapChoices<P> = (Vec<Choice<P>>, Vec<Choice<P>>, Vec<Choice<P>>);

/// The choices of the three drop cap controls, each made a pick of the
/// panel by the function given for it.
fn cap_choices<P>(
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

/// The drop cap: its place, its lines and the font of its letter. A paragraph
/// with none reads the defaults (`PROSE-UI-449`).
pub(super) fn cap_field(
    values: Memo<SelectionValues>,
    on_write: Callback<TextValue>,
) -> impl IntoView {
    // The drop cap: its place, its lines and the font of its letter
    // (`PROSE-UI-449`). A paragraph with none reads the defaults.
    let (cap_places, cap_lines, cap_fonts) =
        cap_choices(Pick::DropCap, Pick::CapLines, Pick::CapFont);
    let cap = move || values.with(|v| v.drop_cap.clone());
    let cap_reading = move |read: fn(Option<&crate::message::DropCap>) -> Pick| match cap() {
        Reading::Uniform(cap) => Reading::Uniform(read(cap.as_ref())),
        Reading::Mixed => Reading::Mixed,
    };
    view! {
        <Field label=ambre_commands::tr!("Drop cap")>
            <div class="ambre-prose-chips">
                <Segmented
                    property=prop(panel::DROP_CAP)
                    choices=cap_places
                    value=Signal::derive(move || cap_reading(|cap| Pick::DropCap(crate::message::DropCapPlace::of(cap))))
                    on_write=Callback::new(move |pick: Pick| {
                        let Pick::DropCap(place) = pick else { return };
                        on_write.run(panel::drop_cap_write(Some(place), None, None));
                    })
                />
            </div>
            <div class="ambre-prose-minis ambre-prose-minis-2">
                <SelectField
                    property=prop(panel::DROP_CAP_LINES)
                    choices=cap_lines
                    value=Signal::derive(move || cap_reading(|cap| {
                        Pick::CapLines(cap.map_or(3, |cap| cap.lines.get()))
                    }))
                    on_write=Callback::new(move |pick: Pick| {
                        let Pick::CapLines(lines) = pick else { return };
                        let lines = ambre_core::Bounded::<crate::message::DropCapLines>::new(lines);
                        on_write.run(panel::drop_cap_write(None, lines, None));
                    })
                />
                <SelectField
                    property=prop(panel::DROP_CAP_FONT)
                    choices=cap_fonts
                    value=Signal::derive(move || cap_reading(|cap| {
                        let font = cap.and_then(|cap| cap.font.clone());
                        let index = panel::DROP_CAP_FONTS.iter().position(|(f, _)| *f == font);
                        Pick::CapFont(index.unwrap_or(0))
                    }))
                    on_write=Callback::new(move |pick: Pick| {
                        let Pick::CapFont(index) = pick else { return };
                        let Some((font, _)) = panel::DROP_CAP_FONTS.get(index) else { return };
                        on_write.run(panel::drop_cap_write(None, None, Some(font.clone())));
                    })
                />
            </div>
        </Field>
    }
}
