//! The Page section of the context panel: the paper, the orientation, the
//! margins and the bands of the document.

use ambre_chrome::commands::Reading;
use ambre_chrome::{Choice, Field, LengthField, Segmented, SelectField};
use ambre_core::{Mm, PrintLength};
use leptos::prelude::*;

use super::ProseSignals;
use super::panel::{Pick, prop};
use super::panel_lengths::Centimetres;
use crate::logic::document::{Orientation, PageFormat};
use crate::ui::panel::{self, Paper};

/// The Page section, of the page in focus or of the page under a caret.
pub(super) fn page_section(signals: ProseSignals) -> AnyView {
    let page = move || signals.page.get().unwrap_or_default();
    let write = move |format: PageFormat| signals.page_write.set(Some(format));

    // The four margins in centimetres, side by side, and the note the
    // mockup writes under them (`PROSE-UI-291`).
    let margins = move || {
        let margin = move |id,
                           label: &'static str,
                           get: fn(&PageFormat) -> PrintLength<Mm>,
                           set: fn(&mut PageFormat, PrintLength<Mm>)| {
            view! {
                <span class="ambre-prose-mini">
                    <span class="ambre-prose-mini-label">{label}</span>
                    <LengthField
                        property=prop(id)
                        value=Signal::derive(move || Reading::Uniform(Centimetres::new(get(&page()))))
                        on_write=Callback::new(move |cm: Centimetres| {
                            let mut format = page();
                            set(&mut format, cm.get());
                            write(format);
                        })
                    />
                </span>
            }
        };
        view! {
            <Field label=ambre_commands::tr!("Margins")><span></span></Field>
            <div class="ambre-prose-minis ambre-prose-minis-4">
                {margin(panel::MARGIN_TOP, ambre_commands::tr!("Top"), |f| f.margin_top, |f, m| f.margin_top = m)}
                {margin(panel::MARGIN_BOTTOM, ambre_commands::tr!("Bottom"), |f| f.margin_bottom, |f, m| f.margin_bottom = m)}
                {margin(panel::MARGIN_LEFT, ambre_commands::tr!("Left"), |f| f.margin_left, |f, m| f.margin_left = m)}
                {margin(panel::MARGIN_RIGHT, ambre_commands::tr!("Right"), |f| f.margin_right, |f, m| f.margin_right = m)}
            </div>
            <p class="ambre-prose-hint">
                {ambre_commands::tr!(
                    "In centimetres. The margins are written to the document: every collaborator sees them change."
                )}
            </p>
        }
        .into_any()
    };

    let paper = Signal::derive(move || Reading::Uniform(Pick::Paper(Paper::of(&page()))));
    let orientation =
        Signal::derive(move || Reading::Uniform(Pick::Orientation(panel::orientation_of(&page()))));
    let papers = Paper::NAMED
        .into_iter()
        .chain([Paper::Other])
        .map(|p| Choice {
            value: Pick::Paper(p),
            label: p.format_label(),
            icon: None,
        })
        .collect::<Vec<_>>();
    // The paper is a list in text, and the orientation two icons
    // (`PROSE-UI-291`, `CHROME-398`, `CHROME-400`).
    view! {
            {super::section::reach_choice(signals)}
            <Field label=ambre_commands::tr!("Format")>
                <SelectField
                    property=prop(panel::PAPER)
                    choices=papers
                    value=paper
                    on_write=Callback::new(move |p| {
                        if let Pick::Paper(p) = p
                            && let Some(format) = panel::with_paper(page(), p)
                        {
                            write(format);
                        }
                    })
                />
            </Field>
            <Field label=ambre_commands::tr!("Orientation")>
                <div class="ambre-prose-chips">
                    <Segmented
                        property=prop(panel::ORIENTATION)
                        choices=vec![
                            Choice { value: Pick::Orientation(Orientation::Portrait), label: ambre_commands::tr!("Portrait"), icon: Some(icondata::LuRectangleVertical) },
                            Choice { value: Pick::Orientation(Orientation::Landscape), label: ambre_commands::tr!("Landscape"), icon: Some(icondata::LuRectangleHorizontal) },
                        ]
                        value=orientation
                        on_write=Callback::new(move |o| {
                            if let Pick::Orientation(o) = o {
                                write(panel::with_orientation(page(), o));
                            }
                        })
                    />
                </div>
            </Field>
            {margins()}
            {super::section::bands_and_numbers(signals)}
        }
        .into_any()
}
