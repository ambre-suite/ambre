// ambre-app/src/shell/prose_status.rs
// ============================================================================
// The figures of a Prose document, in the status band every application
// shares (`PROSE-FEAT-040`). The page view publishes them; this reads them.
// ============================================================================

use ambre_core::{Doc, Scale, View};
use ambre_prose::ui::StatusFigures;
use ambre_prose::view::column::PageBreaks;
use ambre_prose::view::ruler::RulerShown;
use leptos::prelude::*;

/// The Prose content of the shared status bar slot: its label, the figures
/// the page view last published and the ruler toggle. The page zoom closes the band
/// (`CHROME-206`).
#[component]
pub(crate) fn ProseFigures(
    figures: RwSignal<Option<StatusFigures>>,
    zoom: RwSignal<Scale<Doc, View>>,
    signals: crate::host::ProseSignals,
) -> impl IntoView {
    view! {
        <ambre_chrome::StatusLabel label="Prose" />
        <span class="statusbar-stats">
            {move || {
                figures.get().map(|figures| {
                    figures
                        .labels()
                        .map(|figure| view! { <span class="stat">{figure.to_owned()}</span> })
                        .into_iter()
                        .collect_view()
                })
            }}
        </span>
        // Suggestion mode stays in view while the panel is folded
        // (`PROSE-UI-275`).
        <ambre_prose::chrome::ProseModeChip signals=signals />
        <span class="spacer"></span>
        // The ruler of this user, view state alone (`PROSE-UI-284`), with the
        // ruler glyph of the mockup.
        <ambre_chrome::ViewToggle
            icon=icondata::LuRulerDimensionLine
            label=ambre_chrome::commands::tr!("Ruler", "R\u{e8}gle")
            title=ambre_chrome::commands::tr!("Show the ruler", "Afficher la r\u{e8}gle")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.ruler_shown.get() == RulerShown::Shown)
            })
            on_press=Callback::new(move |()| signals.ruler_shown.update(|shown| *shown = shown.toggled()))
        />
        // The page breaks of this user, view state alone (`CHROME-275`,
        // `PROSE-UI-377`).
        <ambre_chrome::ViewToggle
            icon=icondata::LuSquareSplitVertical
            label=ambre_chrome::commands::tr!("Page breaks", "Sauts de page")
            title=ambre_chrome::commands::tr!("Show the page breaks", "Afficher les sauts de page")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.page_breaks.get() == PageBreaks::Shown)
            })
            on_press=Callback::new(move |()| signals.page_breaks.update(|breaks| *breaks = breaks.toggled()))
        />
        // Fit to window under the ladder; the row reaches the view through
        // the signal every control of the page sets (`PROSE-UI-378`).
        <ambre_chrome::ZoomChip
            zoom=zoom
            range=ambre_prose::view::zoom::ZOOM_RANGE
            title=ambre_chrome::commands::tr!("Page zoom", "Zoom de la page")
            app="Prose"
            foot=ambre_prose::chrome::zoom_foot()
            on_command=Callback::new(move |id| signals.format.set(Some(id)))
        />
    }
}
