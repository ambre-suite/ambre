use super::*;

/// The subtitle reads nothing selected over the page, and the words of
/// a text selection (`CHROME-241`).
#[test]
fn the_subtitle_counts_the_selected_words() {
    assert_eq!(PanelKind::Page.subtitle(None), "nothing selected");
    assert_eq!(PanelKind::Text.subtitle(Some(Count::of(1))), "1 word");
    assert_eq!(PanelKind::Text.subtitle(Some(Count::of(4))), "4 words");
    assert_eq!(PanelKind::Text.subtitle(None), "");
}
use crate::doc::Orientation;

#[test]
fn each_bar_reaches_the_panel_and_holds_no_clipboard() {
    for kind in PanelKind::ALL {
        assert_eq!(
            ambre_commands::bar_defects(kind.bar(), commands::COMMANDS, PROPERTIES),
            vec![],
            "{kind:?}"
        );
        for entry in kind.bar() {
            if let Reach::Command(id) = entry {
                assert!(
                    TEXT_COMMANDS.contains(id) || ACTION_COMMANDS.contains(id),
                    "{id:?} is in a section of the panel"
                );
            }
        }
    }
}

/// `PROSE-UI-276`: the review section shows over the page and over a
/// selection, with the caret in a suggestion or not. A selection never
/// hides the suggestion-mode control.
#[test]
fn the_review_section_shows_whatever_is_selected() {
    for kind in PanelKind::ALL {
        for at_caret in [CaretSuggestion::Outside, CaretSuggestion::Held] {
            let shown = sections(kind, at_caret);
            assert_eq!(shown.last(), Some(&REVIEW), "{kind:?} {at_caret:?}");
        }
    }
    let command =
        ambre_commands::find(commands::COMMANDS, commands::SUGGEST_CHANGES).expect("declared");
    assert_eq!(command.home, ambre_commands::Home::ContextPanel);
    assert_eq!(REVIEW_COMMANDS, [commands::SUGGEST_CHANGES]);
}

#[test]
fn a_paper_keeps_the_orientation_and_a_turn_swaps_the_dimensions() {
    let a4 = PageFormat::default();
    assert_eq!(Paper::of(&a4), Paper::A4);
    let wide = with_orientation(a4, Orientation::Landscape);
    assert_eq!(orientation_of(&wide), Orientation::Landscape);
    assert_eq!(Paper::of(&wide), Paper::A4, "a turned A4 is still A4");
    let letter = with_paper(wide, Paper::Letter).expect("a named paper");
    assert_eq!(Paper::of(&letter), Paper::Letter);
    assert_eq!(orientation_of(&letter), Orientation::Landscape);
    assert_eq!(letter.margin_left, a4.margin_left, "the margins stay");
    assert_eq!(with_paper(a4, Paper::Other), None);
}

/// The page's context menu lists cut, copy and paste first. Then come
/// commands the text and actions sections show (`CHROME-182`,
/// `CHROME-209`). They are bold, italic and the link, then the comment
/// and clearing the formatting (`CHROME-179`, `CHROME-214`).
#[test]
fn the_page_menu_opens_on_the_clipboard_then_reaches_the_panel() {
    assert_eq!(
        commands::CONTEXT_MENU,
        [
            commands::CUT,
            commands::COPY,
            commands::PASTE,
            commands::BOLD,
            commands::ITALIC,
            commands::LINK,
            commands::COMMENT_SELECTION,
            commands::CLEAR_FORMATTING,
        ]
    );
    assert_eq!(commands::MENU_GROUP_ENDS, [commands::PASTE, commands::LINK]);
    let menu: Vec<Reach> = commands::CONTEXT_MENU
        .into_iter()
        .map(Reach::Command)
        .collect();
    assert_eq!(
        ambre_commands::menu_defects(&menu, commands::COMMANDS, PROPERTIES),
        vec![]
    );
    for id in commands::CONTEXT_MENU {
        assert!(
            commands::MENU_CLIPBOARD.contains(&id)
                || TEXT_COMMANDS.contains(&id)
                || ACTION_COMMANDS.contains(&id),
            "{id:?} is a control of the text or actions section"
        );
    }
}

/// Cut, copy and paste live in the context menu (`CHROME-178`). Every
/// formatting command of the page reaches the text section
/// (`CHROME-166`). The format bar shows the declared list (`CHROME-150`).
#[test]
fn the_clipboard_homes_in_the_menu_and_the_panel_holds_every_formatting_command() {
    use ambre_commands::{Home, shared};
    for id in [shared::CUT, shared::COPY, shared::PASTE] {
        let command = ambre_commands::find(commands::COMMANDS, id).expect("declared");
        assert_eq!(command.home, Home::ContextMenu, "{id:?}");
    }
    for command in commands::COMMANDS
        .iter()
        .filter(|c| c.category.as_str() == "format")
    {
        assert!(
            TEXT_COMMANDS.contains(&command.id) || ACTION_COMMANDS.contains(&command.id),
            "{:?} is in the panel",
            command.id
        );
    }
    let bar: Vec<Reach> = commands::BAR_MARKS
        .iter()
        .map(|(id, _)| Reach::Command(*id))
        .chain([
            Reach::Command(commands::LINK),
            Reach::Property(KIND),
            Reach::Command(commands::COMMENT_SELECTION),
        ])
        .collect();
    assert_eq!(bar, PanelKind::Text.bar());
}
