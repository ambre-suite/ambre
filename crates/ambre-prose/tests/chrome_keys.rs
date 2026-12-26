//! The chords the Prose handler routes, mounted in headless Chrome.
//!
//! The handler is wasm-only, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]

use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget};
use ambre_prose::chrome::ProseHandler;
use ambre_prose::ui::commands::FIT_WINDOW;
use leptos::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A handler over fresh signals.
fn handler() -> ProseHandler {
    ProseHandler::new(
        ambre_prose::chrome::ProseSignals::new(),
        || ambre_core::Instant::<ambre_core::Authored>::new(0),
        || ambre_prose::message::TimeZone::UTC,
    )
}

/// `CHROME-387`: the chord of Fit to window lands where the zoom row leaves
/// the id, on the page and in a field. The view drains that id. The palette
/// lands there too.
#[wasm_bindgen_test]
fn the_fit_chord_reaches_the_view() {
    for target in [KeyTarget::Canvas, KeyTarget::TextField] {
        let h = handler();
        let route = h.on_key(FIT_WINDOW, target);
        assert!(
            matches!(route, KeyRoute::Run(ref a) if a.is_empty()),
            "{target:?}"
        );
        assert_eq!(h.format.get_untracked(), Some(FIT_WINDOW), "{target:?}");
    }
    let h = handler();
    assert!(h.on_command(FIT_WINDOW).is_empty());
    assert_eq!(h.format.get_untracked(), Some(FIT_WINDOW));
}

/// `PROSE-UI-537`: the two chords of the format copy, the panel and the
/// palette leave one id for the view. From a chrome field, each chord is
/// taken from the browser and does nothing.
#[wasm_bindgen_test]
fn the_chords_of_the_format_copy_reach_the_view_from_the_page_alone() {
    use ambre_prose::ui::commands::{COPY_FORMAT, HEADING_LEVELS, PASTE_FORMAT};
    let headings = HEADING_LEVELS.map(|(id, _)| id);
    for id in [COPY_FORMAT, PASTE_FORMAT].into_iter().chain(headings) {
        for (target, left) in [(KeyTarget::Canvas, Some(id)), (KeyTarget::TextField, None)] {
            let h = handler();
            let route = h.on_key(id, target);
            assert!(
                matches!(route, KeyRoute::Run(ref a) if a.is_empty()),
                "{target:?}"
            );
            assert_eq!(h.format.get_untracked(), left, "{target:?}");
        }
        let h = handler();
        assert!(h.on_command(id).is_empty());
        assert_eq!(h.format.get_untracked(), Some(id));
    }
}

/// `CHROME-278`: the zoom menu of the page offers Fit to window, then the
/// zoom to the selection while text is selected. The palette lands the zoom
/// to the selection where its row leaves the id.
#[wasm_bindgen_test]
fn the_zoom_menu_of_the_page_offers_the_zoom_to_the_selection() {
    use ambre_core::Availability;
    use ambre_prose::ui::commands::ZOOM_TO_SELECTION;
    let signals = ambre_prose::chrome::ProseSignals::new();
    let foot = ambre_prose::chrome::zoom_foot(signals);
    let ids: Vec<_> = foot.iter().map(|row| row.command.id).collect();
    assert_eq!(ids, [FIT_WINDOW, ZOOM_TO_SELECTION]);
    let shown = |row: usize| foot.get(row).map(|r| r.availability.get_untracked());
    assert_eq!(shown(0), Some(Availability::Enabled));
    assert_eq!(shown(1), Some(Availability::Disabled), "no selection");
    let block = ambre_prose::logic::outcome::block_id(loro::TreeID::new(1, 0));
    signals
        .selection
        .set(Some(ambre_prose::ui::panel::PickedSelection {
            anchor: (block, ambre_core::index::Pos::new(0)),
            focus: (block, ambre_core::index::Pos::new(4)),
        }));
    assert_eq!(shown(1), Some(Availability::Enabled), "text selected");
    let h = handler();
    assert!(h.on_command(ZOOM_TO_SELECTION).is_empty());
    assert_eq!(h.format.get_untracked(), Some(ZOOM_TO_SELECTION));
}

/// `CHROME-303`: each row of Export whose label ends on an ellipsis asks its
/// options in the shell's dialog first, and no other row does.
#[wasm_bindgen_test]
fn each_export_row_with_an_ellipsis_asks_its_options_first() {
    use ambre_chrome::ShellAction;
    let h = handler();
    for row in ambre_prose::ui::commands::FILE_MENU.exports {
        let asks = matches!(
            h.on_command(row.command).as_slice(),
            [ShellAction::AskOptions(_)]
        );
        assert_eq!(asks, row.label.en.ends_with("..."), "{}", row.label.en);
    }
}

/// `CHROME-575`: the second step of Link lands where the control leaves the
/// id, on the page and in the palette field the first step focused. The
/// key is taken from the field, so it types no K.
#[wasm_bindgen_test]
fn the_second_step_of_link_reaches_the_view_from_a_field() {
    use ambre_prose::ui::commands::LINK;
    for target in [KeyTarget::Canvas, KeyTarget::TextField] {
        let h = handler();
        let route = h.on_key(LINK, target);
        assert!(
            matches!(route, KeyRoute::Run(ref a) if a.is_empty()),
            "{target:?}"
        );
        assert_eq!(h.format.get_untracked(), Some(LINK), "{target:?}");
    }
}

/// `PROSE-UI-466`: a row of the spelling group hands its pick back to the
/// view as a spelling intent, and sends no command. The view resolves it
/// against the word the menu names.
#[wasm_bindgen_test]
fn a_spelling_row_hands_its_pick_to_the_view() {
    use ambre_prose::ui::annotate::AnnotationIntent;
    use ambre_prose::ui::commands::{SPELL_ADD, SPELL_IGNORE_ALL, SPELL_PICKS, SpellingPick};
    for id in [SPELL_PICKS[0], SPELL_PICKS[4], SPELL_IGNORE_ALL, SPELL_ADD] {
        let h = handler();
        assert!(h.on_command(id).is_empty(), "{id:?} sends nothing");
        let pick = SpellingPick::of(id);
        assert!(pick.is_some(), "{id:?} is a spelling row");
        assert_eq!(
            h.intent.get_untracked(),
            pick.map(AnnotationIntent::Spelling)
        );
    }
}

/// `FIND-020`: the two chords of the search open the panel, from the page and
/// from a text field. Left to the browser, `Ctrl+F` opens its own search.
#[wasm_bindgen_test]
fn both_find_chords_open_the_panel_from_the_page_and_from_a_field() {
    use ambre_chrome::FindMode;
    use ambre_prose::ui::commands::{FIND, REPLACE};
    for (chord, rows) in [(FIND, FindMode::Find), (REPLACE, FindMode::Replace)] {
        for target in [KeyTarget::Canvas, KeyTarget::TextField] {
            let handler = handler();
            assert!(matches!(
                handler.on_key(chord, target),
                KeyRoute::Run(actions) if actions.is_empty()
            ));
            assert_eq!(untrack(|| handler.find.rows()), Some(rows));
        }
    }
}
