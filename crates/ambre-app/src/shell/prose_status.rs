// ambre-app/src/shell/prose_status.rs
// ============================================================================
// The figures of a Prose document, in the status band every application
// shares (`PROSE-FEAT-040`). The page view publishes them; this reads them.
// ============================================================================

use ambre_client_core::{
    FormattingMarks, LastSigns, SettingChange, SettingValue, SettingWord, UserSettings,
};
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
        // The headings list of this user, view state alone, at the end of the
        // band the list opens on (`PROSE-UI-552`).
        <ambre_prose::chrome::ProseHeadingsToggle signals=signals />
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
            label=ambre_chrome::commands::tr!("Ruler")
            title=ambre_chrome::commands::tr!("Show the ruler")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.ruler_shown.get() == RulerShown::Shown)
            })
            on_press=Callback::new(move |()| signals.ruler_shown.update(|shown| *shown = shown.toggled()))
        />
        // The page breaks of this user, view state alone (`CHROME-275`,
        // `PROSE-UI-297`).
        <ambre_chrome::ViewToggle
            icon=icondata::LuSquareSplitVertical
            label=ambre_chrome::commands::tr!("Page breaks")
            title=ambre_chrome::commands::tr!("Show the page breaks")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.page_breaks.get() == PageBreaks::Shown)
            })
            on_press=Callback::new(move |()| signals.page_breaks.update(|breaks| *breaks = breaks.toggled()))
        />
        // The formatting marks of this user, view state alone, homed here
        // and nowhere else (`PROSE-UI-440`, `PROSE-UI-442`).
        <ambre_chrome::ViewToggle
            icon=icondata::LuPilcrow
            label=ambre_chrome::commands::tr!("Formatting marks")
            title=ambre_chrome::commands::tr!(
                "Show the formatting marks"
            )
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(signals.formatting_marks.get() == FormattingMarks::Shown)
            })
            on_press=Callback::new(move |()| signals.formatting_marks.update(|marks| *marks = marks.toggled()))
        />
        // Fit to window and the zoom to the selection sit under the ladder.
        // A row reaches the view through the signal every control of the
        // page sets (`PROSE-UI-298`, `CHROME-278`).
        <ambre_chrome::ZoomChip
            zoom=zoom
            range=ambre_prose::ui::zoom::ZOOM_RANGE
            title=ambre_chrome::commands::tr!("Page zoom")
            app="Prose"
            foot=ambre_prose::chrome::zoom_foot(signals)
            on_command=Callback::new(move |id| signals.format.set(Some(id)))
        />
    }
}

/// The ruler this device showed last, read at boot before the settings of
/// the account answer (`PROSE-UI-308`).
const RULER_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.prose.ruler");

/// The formatting marks this device showed last, read at boot before the
/// settings of the account answer (`PROSE-UI-444`).
const MARKS_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.prose.marks");

/// Bind the ruler of this user to the account (`PROSE-UI-307`,
/// `PROSE-UI-308`), as [`bind_choice`] states. Called once per Prose page,
/// inside the reactive owner of the shell, before the ruler renders.
pub(crate) fn bind_ruler(
    shown: RwSignal<RulerShown>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) {
    bind_choice(
        shown,
        account,
        outbox,
        (RULER_KEY, |settings| settings.prose_ruler),
        SettingChange::ProseRuler,
    );
}

/// Bind the formatting marks of this user to the account (`PROSE-UI-443`,
/// `PROSE-UI-444`), as [`bind_choice`] states. Called once per Prose page,
/// inside the reactive owner of the shell.
pub(crate) fn bind_marks(
    shown: RwSignal<FormattingMarks>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) {
    bind_choice(
        shown,
        account,
        outbox,
        (MARKS_KEY, |settings| settings.prose_marks),
        SettingChange::ProseMarks,
    );
}

/// Bind the last special characters this user inserted to the account
/// (`SETTINGS-085`).
///
/// This device keeps none of them outside the account, since they tell what a
/// user writes. Those inserted before the account answers go before the ones
/// it holds.
pub(crate) fn bind_signs(
    last: RwSignal<LastSigns>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) {
    // What the account holds, `None` until it answers.
    let held = StoredValue::new(None);
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        let answer = settings.prose_signs;
        let first = held.get_value().is_none();
        held.set_value(Some(answer));
        let now = if first {
            last.get_untracked().over(answer)
        } else {
            answer
        };
        last.set(now);
    });
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let now = last.get();
        if held.get_value().is_none_or(|held| held == now) {
            return;
        }
        held.set_value(Some(now));
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting {
                change: SettingChange::ProseSigns(now),
            });
        });
    });
}

/// Bind one view choice of this user to the account: the word `key` this
/// device kept, then the value `read` takes from the account.
///
/// The device's own word sets the choice at once. So a page boots with what
/// it showed last, and nothing shows and then leaves. Once the account
/// answers, its choice wins. A press of the toggle reaches the account
/// through `outbox` as `change`, and a value that came from the account is
/// never written back.
fn bind_choice<V>(
    shown: RwSignal<V>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
    (key, read): (StaticKey<StorageKeys>, fn(&UserSettings) -> V),
    change: fn(V) -> SettingChange,
) where
    V: SettingValue + Copy + Send + Sync + 'static,
{
    let kept = crate::platform::stored_word(key)
        .and_then(|word| V::from_word(&SettingWord::new(word)))
        .unwrap_or_default();
    shown.set(kept);
    // What the account holds, as the choice last applied it.
    // Before the account answers, the word of the device counts as held, so a
    // change made meanwhile leaves too (`SETTINGS-080`).
    let applied = StoredValue::new(kept);
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        let held = read(&settings);
        applied.set_value(held);
        shown.set(held);
    });
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let now = shown.get();
        crate::platform::keep_setting_word(key, &now.to_word());
        if now == applied.get_value() {
            return;
        }
        applied.set_value(now);
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting {
                change: change(now),
            });
        });
    });
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "prose_status_tests.rs"]
mod tests;
