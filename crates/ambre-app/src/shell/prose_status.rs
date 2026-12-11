// ambre-app/src/shell/prose_status.rs
// ============================================================================
// The figures of a Prose document, in the status band every application
// shares (`PROSE-FEAT-040`). The page view publishes them; this reads them.
// ============================================================================

use ambre_client_core::{SettingChange, SettingValue, SettingWord, UserSettings};
use ambre_core::{Doc, Scale, StaticKey, StorageKeys, View};
use ambre_prose::ui::column::PageBreaks;
use ambre_prose::ui::ruler::RulerShown;
use ambre_prose::ui::state::StatusFigures;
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
        // `PROSE-UI-297`).
        <ambre_chrome::ViewToggle
            icon=icondata::LuSquareSplitVertical
            label=ambre_chrome::commands::tr!("Page breaks", "Sauts de page")
            title=ambre_chrome::commands::tr!("Show the page breaks", "Afficher les sauts de page")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.page_breaks.get() == PageBreaks::Shown)
            })
            on_press=Callback::new(move |()| signals.page_breaks.update(|breaks| *breaks = breaks.toggled()))
        />
        // Fit to window and the zoom to the selection sit under the ladder.
        // A row reaches the view through the signal every control of the
        // page sets (`PROSE-UI-298`, `CHROME-278`).
        <ambre_chrome::ZoomChip
            zoom=zoom
            range=ambre_prose::ui::zoom::ZOOM_RANGE
            title=ambre_chrome::commands::tr!("Page zoom", "Zoom de la page")
            app="Prose"
            foot=ambre_prose::chrome::zoom_foot(signals)
            on_command=Callback::new(move |id| signals.format.set(Some(id)))
        />
    }
}

/// The ruler this device showed last, read at boot before the settings of
/// the account answer (`PROSE-UI-308`).
const RULER_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.prose.ruler");

/// Bind the ruler of this user to the account (`PROSE-UI-307`). Called once
/// per Prose page, inside the reactive owner of the shell, before the ruler
/// renders.
///
/// The device's own word sets the ruler at once. So a page boots with the
/// ruler it showed last, and no ruler shows and then leaves (`PROSE-UI-308`). Once the account answers, its choice wins. A press of
/// the toggle reaches the account through `outbox`, and a value that came
/// from the account is never written back.
pub(crate) fn bind_ruler(
    shown: RwSignal<RulerShown>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) {
    let kept = crate::platform::stored_word(RULER_KEY)
        .and_then(|word| RulerShown::from_word(&SettingWord::new(word)))
        .unwrap_or_default();
    shown.set(kept);
    // What the account holds, as the ruler last applied it.
    let applied = StoredValue::new(None::<RulerShown>);
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        applied.set_value(Some(settings.prose_ruler));
        shown.set(settings.prose_ruler);
    });
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let now = shown.get();
        crate::platform::keep_setting_word(RULER_KEY, &now.to_word());
        let Some(held) = applied.get_value() else {
            return;
        };
        if now == held {
            return;
        }
        applied.set_value(Some(now));
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting {
                change: SettingChange::ProseRuler(now),
            });
        });
    });
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "prose_status_tests.rs"]
mod tests;
