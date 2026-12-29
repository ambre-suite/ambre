use super::*;
use crate::logic::document::PageFormat;

/// The subtitle counts the words of a text selection (`CHROME-241`), in the
/// language of the interface.
#[test]
fn the_subtitle_counts_the_selected_words() {
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let four = PanelKind::Text.subtitle(Some(Count::of(4)), None, TableFocus::Outside);
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(four, "4 mots");
    assert_eq!(
        PanelKind::Text.subtitle(Some(Count::of(1)), None, TableFocus::Outside),
        "1 word"
    );
    assert_eq!(
        PanelKind::Text.subtitle(Some(Count::of(4)), None, TableFocus::Outside),
        "4 words"
    );
    assert_eq!(
        PanelKind::Text.subtitle(None, None, TableFocus::Outside),
        "\u{2026}",
        "the count is on its way"
    );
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
        PanelKind::Caret.subtitle(None, second, TableFocus::Outside),
        "no selection \u{b7} paragraph 2"
    );
    assert_eq!(
        PanelKind::Caret.subtitle(None, None, TableFocus::Outside),
        "no selection"
    );
    assert_eq!(PanelKind::Page.title(), "Document");
    assert_eq!(
        PanelKind::Page.subtitle(None, None, TableFocus::Outside),
        "nothing in focus"
    );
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
    for kind in [
        PanelKind::Page,
        PanelKind::Caret,
        PanelKind::Text,
        PanelKind::CaretInCell,
    ] {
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
            PanelKind::of(selected, caret, PageSetup::Shown, TableFocus::Outside),
            PanelKind::Page
        );
    }
    assert_eq!(
        PanelKind::of(
            TextSelected::Empty,
            caret,
            PageSetup::Closed,
            TableFocus::Outside
        ),
        PanelKind::Caret
    );
    assert_eq!(
        PanelKind::of(
            TextSelected::Held,
            caret,
            PageSetup::Closed,
            TableFocus::Outside
        ),
        PanelKind::Text
    );
    assert_eq!(
        PanelKind::of(
            TextSelected::Empty,
            None,
            PageSetup::Closed,
            TableFocus::Outside
        ),
        PanelKind::Page
    );
}
use crate::logic::document::Orientation;

#[test]
fn each_bar_reaches_the_panel_and_holds_no_clipboard() {
    for kind in PanelKind::ALL {
        // The properties of a table are declared in their own table.
        let defects: Vec<_> =
            ambre_commands::bar_defects(kind.bar(), commands::COMMANDS, PROPERTIES)
                .into_iter()
                .filter(|defect| {
                    !matches!(defect, ambre_commands::ReachDefect::Undeclared(Reach::Property(id))
                    if crate::ui::panel::TABLE_PROPERTIES.iter().any(|p| p.id == *id))
                })
                .collect();
        assert_eq!(defects, vec![], "{kind:?}");
        for entry in kind.bar() {
            if let Reach::Command(id) = entry {
                assert!(
                    TEXT_COMMANDS.contains(id)
                        || ACTION_COMMANDS.contains(id)
                        || commands::TABLE_MENU.contains(id),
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
    let shown = sections(PanelKind::Caret, CaretSuggestion::Held, LostNotes::Absent);
    assert_eq!(shown.first(), Some(&SUGGESTION));
    assert_eq!(shown[1..], *PanelKind::Caret.sections());
    assert_eq!(
        sections(
            PanelKind::Caret,
            CaretSuggestion::Outside,
            LostNotes::Absent
        ),
        PanelKind::Caret.sections()
    );
    for kind in PanelKind::ALL {
        for at_caret in [CaretSuggestion::Outside, CaretSuggestion::Held] {
            assert!(
                sections(kind, at_caret, LostNotes::Absent)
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

/// `PROSE-UI-294`: the paragraph style list offers the body, the six headings,
/// the quote and the list, in that order.
#[test]
fn the_paragraph_style_list_offers_the_six_headings() {
    let labels: Vec<&str> = KINDS.iter().map(|(_, words)| words.en).collect();
    let [body, headings @ .., quote, list] = labels.as_slice() else {
        panic!("{labels:?}");
    };
    assert_eq!([*body, *quote, *list], ["Body", "Quote", "List"]);
    assert_eq!(
        headings.join(", "),
        (1..=6)
            .map(|n| format!("Heading {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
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

/// `PROSE-UI-683`: a code block names itself in the style lists. A selection
/// that also holds a paragraph reads Mixed, and a paragraph its style.
#[test]
fn the_style_lists_name_a_code_block_code() {
    use crate::message::{BlockInit, DocChar, ProseCommand, ProseEvent, SelectionValues};
    use ambre_core::index::Pos;
    let mut state = crate::logic::ProseState::with_peer(ambre_core::PeerId::new(1))
        .expect("a document is built");
    let code = crate::ui::tests::append(&mut state, BlockInit::CodeBlock { lang: None }, "a = 1");
    let text = crate::ui::tests::append(&mut state, BlockInit::Paragraph, "After");
    let mut read = |from, to| -> SelectionValues {
        state
            .handle_command(ProseCommand::ReadMarks {
                anchor: (from, Pos::<DocChar>::ZERO),
                focus: (to, Pos::<DocChar>::from_usize(3)),
            })
            .display
            .into_iter()
            .find_map(|event| match event {
                ProseEvent::SelectionMarks { marks, .. } => Some(marks.values),
                _ => None,
            })
            .expect("the selection is read")
    };
    assert_eq!(style_words(&read(code, code)).en, "Code");
    assert_eq!(style_words(&read(code, text)).en, "Mixed");
    assert_eq!(style_words(&read(text, text)).en, "Body");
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
/// and clearing the formatting (`CHROME-179`, `CHROME-214`). The four cases
/// end the menu (`PROSE-UI-727`).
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
            commands::SENTENCE_CASE,
            commands::LOWER_CASE,
            commands::UPPER_CASE,
            commands::CAPITAL_PER_WORD,
        ]
    );
    assert_eq!(
        commands::MENU_GROUP_ENDS,
        [commands::PASTE, commands::LINK, commands::CLEAR_FORMATTING]
    );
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
                || commands::CASE_MENU.contains(&id)
                || ACTION_COMMANDS.contains(&id),
            "{id:?} is a control of the text or actions section"
        );
    }
}

/// Cut, copy and paste live in the context menu (`CHROME-178`), as the
/// entries of a block menu do. Every other formatting command of the page reaches the text section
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
        .filter(|c| c.category.as_str() == "format" && c.home != Home::ContextMenu)
    {
        assert!(
            TEXT_COMMANDS.contains(&command.id)
                || commands::CASE_MENU.contains(&command.id)
                || command.id == commands::CHANGE_CASE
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
            Reach::Command(commands::COPY_FORMAT),
        ])
        .collect();
    assert_eq!(bar, PanelKind::Text.bar());
}

fn n(value: u32) -> ambre_core::Count<GridCount> {
    ambre_core::Count::new(value)
}

/// `PROSE-UI-472`: with the caret in a cell, the panel shows the sections of
/// a caret, then Cell open. Rows and columns, Table and the page follow, folded.
#[test]
fn a_caret_in_a_cell_adds_the_cell_then_the_folded_table_sections() {
    let caret = Some(Pos::<Flow>::from_usize(0));
    let kind = PanelKind::of(
        TextSelected::Empty,
        caret,
        PageSetup::Closed,
        TableFocus::Caret,
    );
    assert_eq!(kind, PanelKind::CaretInCell);
    assert_eq!(
        kind.sections(),
        [
            PARAGRAPH_STYLE,
            TEXT,
            PARAGRAPH,
            ACTIONS,
            CELL,
            ROWS_COLS,
            TABLE,
            PAGE_AT_CARET
        ]
    );
    let folded: Vec<_> = kind
        .sections()
        .iter()
        .filter(|s| kind.folds_first(**s))
        .copied()
        .collect();
    assert_eq!(folded, [ACTIONS, ROWS_COLS, TABLE, PAGE_AT_CARET]);
}

/// `PROSE-UI-473`: over a selection of cells, Cell and Rows and columns
/// open, then Table, Text and Paragraph folded.
#[test]
fn a_selection_of_cells_opens_cell_and_rows_and_columns() {
    let focus = TableFocus::Cells {
        cells: n(4),
        rows: n(2),
        cols: n(2),
    };
    let kind = PanelKind::of(TextSelected::Held, None, PageSetup::Closed, focus);
    assert_eq!(kind, PanelKind::Cells);
    assert_eq!(kind.sections(), [CELL, ROWS_COLS, TABLE, TEXT, PARAGRAPH]);
    let open: Vec<_> = kind
        .sections()
        .iter()
        .filter(|s| !kind.folds_first(**s))
        .copied()
        .collect();
    assert_eq!(open, [CELL, ROWS_COLS]);
}

/// `PROSE-UI-474`: over a selected table, Table and Cell open, then Rows
/// and columns, Text and Paragraph folded.
#[test]
fn a_selected_table_opens_table_and_cell() {
    let focus = TableFocus::Table {
        rows: n(4),
        cols: n(3),
    };
    let kind = PanelKind::of(TextSelected::Empty, None, PageSetup::Closed, focus);
    assert_eq!(kind, PanelKind::Table);
    assert_eq!(kind.sections(), [TABLE, CELL, ROWS_COLS, TEXT, PARAGRAPH]);
    let open: Vec<_> = kind
        .sections()
        .iter()
        .filter(|s| !kind.folds_first(**s))
        .copied()
        .collect();
    assert_eq!(open, [TABLE, CELL]);
}

/// `PROSE-UI-475`: the head reads `Cells` over the count of the selection,
/// and `Table` over its rows and columns.
#[test]
fn the_head_names_the_cells_or_the_table_and_counts_them() {
    let cells = TableFocus::Cells {
        cells: n(4),
        rows: n(2),
        cols: n(2),
    };
    assert_eq!(PanelKind::Cells.title(), "Cells");
    assert_eq!(
        PanelKind::Cells.subtitle(None, None, cells),
        "4 cells \u{b7} 2 rows, 2 columns"
    );
    assert_eq!(
        PanelKind::Cells.subtitle(Some(Count::of(5)), None, cells),
        "5 words in 4 cells \u{b7} 2 rows, 2 columns"
    );
    let table = TableFocus::Table {
        rows: n(4),
        cols: n(1),
    };
    assert_eq!(PanelKind::Table.title(), "Table");
    assert_eq!(
        PanelKind::Table.subtitle(None, None, table),
        "4 rows, 1 column"
    );
}

/// `CHROME-698`: a reader reads the page as one line. Four equal margins
/// read once, and others read in order.
#[test]
fn the_page_of_a_reader_reads_as_one_line() {
    ambre_commands::show_locale(ambre_commands::Locale::En);
    let metric = ambre_client_core::MeasureSystem::Metric;
    let mut page = PageFormat::default();
    let one = page_words(&page, metric);
    assert!(one.starts_with("A4, portrait, margins of "), "{one}");
    assert!(!one.contains('/'), "{one}");
    page.margin_top = page.margin_top + page.margin_top;
    std::mem::swap(&mut page.width, &mut page.height);
    let four = page_words(&page, metric);
    assert!(four.starts_with("A4, landscape, margins of "), "{four}");
    assert_eq!(four.matches(" / ").count(), 3, "{four}");
}
