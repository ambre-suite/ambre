use super::*;

/// The subtitle counts the words of a text selection (`CHROME-241`).
#[test]
fn the_subtitle_counts_the_selected_words() {
    assert_eq!(PanelKind::Text.subtitle(Some(Count::of(1)), None), "1 word");
    assert_eq!(
        PanelKind::Text.subtitle(Some(Count::of(4)), None),
        "4 words"
    );
    assert_eq!(PanelKind::Text.subtitle(None, None), "");
}

/// `PROSE-UI-319`, `PROSE-UI-320`: a caret reads `Caret` over `no
/// selection` and its paragraph, and nothing in focus reads `Document`
/// over `nothing in focus`.
#[test]
fn the_head_names_the_caret_and_its_paragraph_or_nothing_in_focus() {
    ambre_commands::show_locale(ambre_commands::Locale::En);
    let second = Some(Pos::<Flow>::from_usize(1));
    assert_eq!(PanelKind::Caret.title(), "Caret");
    assert_eq!(
        PanelKind::Caret.subtitle(None, second),
        "no selection \u{b7} paragraph 2"
    );
    assert_eq!(PanelKind::Caret.subtitle(None, None), "no selection");
    assert_eq!(PanelKind::Page.title(), "Document");
    assert_eq!(PanelKind::Page.subtitle(None, None), "nothing in focus");
}

/// `PROSE-UI-309` to `PROSE-UI-313`, `PROSE-UI-291`: the sections of
/// each kind, in order, and the two that start folded.
#[test]
fn each_kind_shows_its_sections_in_the_order_of_the_mockup() {
    let source = crate::ui::format_source::FORMAT_SOURCE;
    let text = [PARAGRAPH_STYLE, TEXT, PARAGRAPH, ACTIONS, source];
    assert_eq!(PanelKind::Text.sections(), &text);
    assert_eq!(
        PanelKind::Caret.sections()[..5],
        text,
        "a caret shows the text sections"
    );
    assert!(PanelKind::Text.folds_first(source) && PanelKind::Caret.folds_first(source));
    assert_eq!(PanelKind::Caret.sections().last(), Some(&PAGE_AT_CARET));
    assert!(
        !PanelKind::Text.sections().contains(&PAGE)
            && !PanelKind::Text.sections().contains(&PAGE_AT_CARET),
        "a selection shows no page"
    );
    // The Styles section follows the default styles.
    assert_eq!(
        PanelKind::Page.sections(),
        &[PAGE, DEFAULT_STYLES, crate::ui::style_list::STYLES]
    );
    for kind in PanelKind::ALL {
        assert!(kind.folds_first(ACTIONS), "{kind:?}");
        assert!(!kind.folds_first(TEXT), "{kind:?}");
    }
    assert!(PanelKind::Caret.folds_first(PAGE_AT_CARET));
    assert!(
        !PanelKind::Page.folds_first(PAGE),
        "Page setup... opens the page"
    );
}

/// `PROSE-UI-323`, `PROSE-UI-325`: Page setup... shows
/// the page over a caret or a selection, and a caret comes back once it
/// closes. Nothing in focus shows the page.
#[test]
fn page_setup_shows_the_page_whatever_holds_the_focus() {
    let caret = Some(Pos::<Flow>::from_usize(0));
    for selected in [TextSelected::Empty, TextSelected::Held] {
        assert_eq!(
            PanelKind::of(selected, caret, PageSetup::Shown),
            PanelKind::Page
        );
    }
    assert_eq!(
        PanelKind::of(TextSelected::Empty, caret, PageSetup::Closed),
        PanelKind::Caret
    );
    assert_eq!(
        PanelKind::of(TextSelected::Held, caret, PageSetup::Closed),
        PanelKind::Text
    );
    assert_eq!(
        PanelKind::of(TextSelected::Empty, None, PageSetup::Closed),
        PanelKind::Page
    );
}
use crate::logic::document::Orientation;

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

/// `PROSE-UI-317`, `PROSE-UI-321`: the suggestion section comes first
/// with the caret in a suggestion. No section holds the suggestion mode,
/// which homes in the status bar.
#[test]
fn the_suggestion_comes_first_and_no_section_holds_the_mode() {
    let shown = sections(PanelKind::Caret, CaretSuggestion::Held);
    assert_eq!(shown.first(), Some(&SUGGESTION));
    assert_eq!(shown[1..], *PanelKind::Caret.sections());
    assert_eq!(
        sections(PanelKind::Caret, CaretSuggestion::Outside),
        PanelKind::Caret.sections()
    );
    for kind in PanelKind::ALL {
        for at_caret in [CaretSuggestion::Outside, CaretSuggestion::Held] {
            assert!(
                sections(kind, at_caret)
                    .iter()
                    .all(|key| key.as_str() != "prose.review"),
                "{kind:?} {at_caret:?}"
            );
        }
    }
    let command =
        ambre_commands::find(commands::COMMANDS, commands::SUGGEST_CHANGES).expect("declared");
    assert_eq!(command.home, ambre_commands::Home::StatusBar);
}

/// `PROSE-UI-294`: the paragraph style list offers Body, Heading 1,
/// Heading 2, Quote and List, in that order.
#[test]
fn the_paragraph_style_list_offers_five_styles() {
    let labels: Vec<&str> = KINDS.iter().map(|(_, words)| words.en).collect();
    assert_eq!(labels, ["Body", "Heading 1", "Heading 2", "Quote", "List"]);
}

/// `PROSE-UI-290`: the trigger of the bar list names the style of the
/// selection, and the list marks it when it offers it. A style the list
/// leaves out still names itself, and several styles read Mixed.
#[test]
fn the_bar_list_names_the_style_of_the_selection() {
    use crate::message::ListStyle;
    use crate::message::{HeadingLevel, ParagraphKind};
    use ambre_commands::Reading::{Mixed, Uniform};
    let named = |kind| bar_style_words(kind).en;
    assert_eq!(named(Uniform(Some(ParagraphKind::Body))), "Body");
    assert_eq!(
        named(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H2)))),
        "Heading 2"
    );
    assert_eq!(named(Uniform(Some(ParagraphKind::Quote))), "Quote");
    assert_eq!(
        named(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H5)))),
        "Heading 5"
    );
    assert_eq!(
        named(Uniform(Some(ParagraphKind::List(ListStyle::Bullet)))),
        "List"
    );
    assert_eq!(named(Mixed), "Mixed");
    assert_eq!(bar_style_words(Mixed).fr, "Mixte");
    assert_eq!(
        bar_kind(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H1)))),
        Some(ParagraphKind::Heading(HeadingLevel::H1))
    );
    assert_eq!(
        bar_kind(Uniform(Some(ParagraphKind::List(ListStyle::Bullet)))),
        None
    );
    assert_eq!(bar_kind(Mixed), None);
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
            TEXT_COMMANDS.contains(&command.id)
                || ACTION_COMMANDS.contains(&command.id)
                || commands::STYLE_COMMANDS.contains(&command.id),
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
