use super::*;
use crate::logic::ProseState;
use crate::message::{BandState, BlockInit, BlockType, DocChar, HeaderField, HfTarget, PageStart};
use crate::ui::band::{BandPick, BandSide, ReadsOnly};
use crate::ui::commands as c;
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::SendResult;
use ambre_commands::ModifierKeys;
use ambre_core::{Bounded, Mm, PrintLength};

/// A view of two sections, the second one on its side, and what it sent.
struct Desk {
    logic: ProseState,
    ui: ProseUiState,
    /// The text of the first section, the break, the text of the second one.
    first: BlockId,
    opened: BlockId,
    second: BlockId,
}

impl Desk {
    fn new() -> Self {
        let mut logic = ProseState::new().expect("a document");
        logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
        let mut append = |init, text: &str| {
            let after_id = logic.root_blocks().last().copied();
            logic.handle_command(ProseCommand::InsertBlock {
                parent_id: None,
                after_id,
                init,
                style_id: None,
            });
            let block_id = *logic.root_blocks().last().expect("a block");
            if !text.is_empty() {
                logic.handle_command(ProseCommand::InsertText {
                    block_id,
                    pos: Pos::<DocChar>::ZERO,
                    text: text.to_owned(),
                });
            }
            block_id
        };
        let first = append(BlockInit::Paragraph, "the first part");
        let opened = append(BlockInit::SectionBreak, "");
        let second = append(BlockInit::Paragraph, "the second part");
        let mut desk = Self {
            logic,
            ui: ProseUiState::default(),
            first,
            opened,
            second,
        };
        desk.ui
            .resize(Px::<View>::new(1600.0), Px::<View>::new(1000.0));
        let on_its_side = PageEdit::Sheet {
            width: PrintLength::<Mm>::new(297.0),
            height: PrintLength::<Mm>::new(210.0),
        };
        desk.run(ProseCommand::SetSection {
            block_id: opened,
            edit: SectionEdit::Page(on_its_side),
        });
        desk
    }

    /// Carry a command out, and take what it changed.
    fn run(&mut self, command: ProseCommand) {
        for event in &self.logic.handle_command(command).display {
            self.ui.apply_event(event);
        }
        self.lay();
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    /// Make the window as narrow as a phone, which reads a flow.
    fn narrow(&mut self) {
        self.ui
            .resize(Px::<View>::new(400.0), Px::<View>::new(1000.0));
        crate::ui::tests::follow(&mut self.ui, &mut self.logic);
        assert!(self.ui.shaped.layout.flow.is_some());
    }

    fn input(&mut self, input: ProseInput) -> Vec<ProseCommand> {
        let mut sent = Vec::new();
        let _ = self.ui.handle_input(&input, &mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        sent.retain(|command| !matches!(command, ProseCommand::Sync { .. }));
        self.ui.syncs.clear();
        for command in sent.clone() {
            self.run(command);
        }
        sent
    }

    fn pick(&mut self, pick: SectionPick) {
        if let Some(command) = self.ui.pick_section(pick) {
            self.run(command);
        }
    }

    fn caret(&mut self, block: BlockId) {
        self.ui.set_caret((block, Pos::<DocChar>::ZERO));
        self.ui.settle_reach();
    }

    /// Change the left margin with the panel.
    fn margin(&mut self, to: f32) {
        let wanted = PageFormat {
            margin_left: PrintLength::<Mm>::new(to),
            ..self.ui.page_here()
        };
        for command in self.ui.page_commands(wanted) {
            self.run(command);
        }
    }

    fn margins(&self) -> [f32; 2] {
        let sections = self.logic.sections();
        [0, 1].map(|at| sections[at].page.margin_left.get())
    }
}

/// `PROSE-UI-763`: the panel shows the page of the section of the caret, and
/// the head names it. A document of one section names none.
#[test]
fn the_panel_shows_the_section_of_the_caret() {
    let mut desk = Desk::new();
    for (block, words, width) in [
        (desk.first, "section 1 of 2", 210.0),
        (desk.second, "section 2 of 2", 297.0),
    ] {
        desk.caret(block);
        let shown = desk.ui.section_shown().expect("two sections");
        assert_eq!(shown.subtitle(), words);
        assert_eq!(desk.ui.page_here().width.get(), width);
    }
    // A flow has no page, and names the same section.
    desk.narrow();
    let shown = desk.ui.section_shown().expect("two sections in a flow");
    assert_eq!(shown.subtitle(), "section 2 of 2");
    assert_eq!(desk.ui.page_here().width.get(), 297.0);
    desk.run(ProseCommand::DeleteBlock {
        block_id: desk.opened,
    });
    assert_eq!(desk.ui.section_shown(), None);
}

/// `PROSE-UI-764`, `PROSE-UI-772`: a control of the page changes the section of the caret, or
/// every section once the user asks for the whole document. The choice goes
/// back when the caret leaves the section.
#[test]
fn a_control_of_the_page_changes_the_section_or_the_document() {
    let mut desk = Desk::new();
    desk.caret(desk.second);
    desk.margin(31.0);
    assert_eq!(desk.margins(), [20.0, 31.0]);
    desk.caret(desk.first);
    desk.margin(25.0);
    assert_eq!(desk.margins(), [25.0, 31.0]);
    desk.pick(SectionPick::Reach(PageReach::Document));
    desk.margin(40.0);
    assert_eq!(desk.margins(), [40.0, 40.0]);
    let widths: Vec<_> = desk.logic.sections().iter().map(|s| s.page.width).collect();
    assert_ne!(widths[0], widths[1], "the margin alone changed");
    let reach = |desk: &Desk| desk.ui.section_shown().expect("two sections").reach;
    assert_eq!(reach(&desk), PageReach::Document);
    desk.caret(desk.second);
    assert_eq!(reach(&desk), PageReach::Section);
    desk.caret(desk.first);
    assert_eq!(
        reach(&desk),
        PageReach::Section,
        "the choice does not return"
    );
}

/// `PROSE-UI-765`, `PROSE-UI-772`: the switches of the header and the footer change the bands
/// the section draws. Those of a section with its own leave the others.
#[test]
fn a_section_with_its_own_bands_changes_them_alone() {
    let mut desk = Desk::new();
    desk.caret(desk.second);
    let shown = |desk: &Desk| {
        let sections = desk.logic.sections();
        [0, 1].map(|at| sections[at].bands.header_enabled.is_on())
    };
    let turn = |state| ProseInput::Band(BandPick::Side(BandSide::Header, state));
    // A repeated band is the one of the document.
    desk.input(turn(BandState::On));
    assert_eq!(shown(&desk), [true, true]);
    desk.pick(SectionPick::Bands(SectionBands::Own));
    desk.input(turn(BandState::Off));
    assert_eq!(shown(&desk), [true, false]);
    let bands = desk.ui.section_shown().expect("two sections").bands;
    assert_eq!(bands, SectionBands::Own);
}

/// `PROSE-UI-767`: Header in a section with its own bands enters the band of
/// that section, and the frame names it. A field lands there.
#[test]
fn the_frame_names_the_section_that_holds_the_band() {
    let mut desk = Desk::new();
    desk.caret(desk.second);
    desk.pick(SectionPick::Bands(SectionBands::Own));
    desk.ui.viewport.scroll_y = desk.ui.column.page_top_y(Pos::<Page>::new(1));
    desk.input(ProseInput::Format(c::INSERT_HEADER));
    let focus = desk.ui.band_focus().expect("the caret is in the header");
    assert_eq!(focus.label(), "Header of section 2");
    desk.input(ProseInput::Band(BandPick::Field(HeaderField::PageNumber)));
    let text = |at: usize, desk: &Desk| {
        let band = desk.logic.sections()[at].bands.header.block;
        band.and_then(|band| desk.logic.text_of(&block_id(band)))
    };
    assert_eq!(text(1, &desk).as_deref(), Some("\u{fffc}"));
    assert!(text(0, &desk).unwrap_or_default().is_empty());
    assert_eq!(focus.target, HfTarget::Regular);
}

/// `PROSE-UI-766`: a section starts its page numbers at a number of its own,
/// or continues those of the one before. The first section has no choice.
#[test]
fn the_page_numbers_of_a_section_start_again_or_continue() {
    let mut desk = Desk::new();
    desk.caret(desk.second);
    let first_number = |desk: &Desk| desk.ui.section_shown().expect("two").first_number.get();
    assert_eq!(first_number(&desk), 2);
    let start = PageNumbering::From(Bounded::<PageStart>::saturating_from(7));
    desk.pick(SectionPick::Numbers(start));
    assert_eq!(first_number(&desk), 7);
    desk.pick(SectionPick::Numbers(PageNumbering::Continue));
    assert_eq!(first_number(&desk), 2);
    desk.caret(desk.first);
    assert!(desk.ui.section_shown().expect("two").is_first());
    assert_eq!(desk.ui.pick_section(SectionPick::Numbers(start)), None);
}

/// `PROSE-UI-768`: an editor reads the name of a section over its first page,
/// and at its line in a flow. A reader gets none.
#[test]
fn an_editor_reads_the_name_of_a_later_section() {
    let mut desk = Desk::new();
    desk.ui.viewport.scroll_y = desk.ui.column.page_top_y(Pos::<Page>::new(1)) * 0.9;
    let names = desk.ui.section_names().names;
    let words: Vec<_> = names.iter().map(|name| name.words.as_str()).collect();
    assert_eq!(words, ["Section 2: A4, landscape"]);
    // A page wider than the window, moved sideways, keeps its name in view.
    desk.ui
        .resize(Px::<View>::new(500.0), Px::<View>::new(1000.0));
    desk.ui.scroll_across(Px::<View>::new(300.0));
    assert_eq!(desk.ui.section_names().names[0].at.x, NAME_EDGE);
    desk.ui.set_access(ReadsOnly::Reads);
    assert!(desk.ui.section_names().names.is_empty());
    desk.ui.set_access(ReadsOnly::Writes);
    desk.narrow();
    desk.ui.viewport.scroll_y = Px::<Doc>::ZERO;
    assert_eq!(desk.ui.section_names().names.len(), 1);
}

/// `PROSE-UI-769`: Backspace at the start of a section, and Delete before it,
/// remove the break. The text takes the page before, and one undo gives the
/// section back.
#[test]
fn a_key_beside_a_break_removes_it() {
    for (forward, key) in [(false, ProseKey::Backspace), (true, ProseKey::Delete)] {
        let mut desk = Desk::new();
        let caret = if forward {
            (desk.first, Pos::<DocChar>::new(14))
        } else {
            (desk.second, Pos::<DocChar>::ZERO)
        };
        desk.ui.set_caret(caret);
        let mods = ModifierKeys::NONE;
        let sent = desk.input(ProseInput::Key { key, mods });
        let gone = ProseCommand::DeleteBlock {
            block_id: desk.opened,
        };
        assert_eq!(sent, [gone]);
        assert_eq!(desk.logic.sections().len(), 1);
        assert_eq!(desk.ui.page_here().width.get(), 210.0);
        desk.run(ProseCommand::Undo);
        assert_eq!(desk.logic.sections()[1].page.width.get(), 297.0);
    }
}

/// `PROSE-UI-770`: each command of the break menu sets its break at the caret
/// in the place of the selection, and the caret goes past it. A header holds
/// none, and a caret nowhere sets none.
#[test]
fn each_break_command_lands_at_the_caret() {
    for (id, kind) in [
        (c::INSERT_PAGE_BREAK, BlockType::PageBreak),
        (c::INSERT_SECTION_BREAK, BlockType::SectionBreak),
    ] {
        let mut desk = Desk::new();
        assert!(desk.input(ProseInput::Format(id)).is_empty());
        desk.ui.cursor = Some(crate::message::CursorPosition {
            block_id: desk.first,
            offset: Pos::<DocChar>::new(9),
            anchor: Some((desk.first, Pos::<DocChar>::new(3))),
        });
        desk.input(ProseInput::Format(id));
        let blocks = desk.logic.root_blocks().split_off(1);
        assert_eq!(desk.logic.text_of(&blocks[0]).as_deref(), Some("the"));
        assert_eq!(desk.logic.block_type_of(&blocks[1]), Some(kind));
        assert_eq!(desk.logic.text_of(&blocks[2]).as_deref(), Some(" part"));
        assert_eq!(desk.ui.cursor.map(|caret| caret.block_id), Some(blocks[2]));
        desk.input(ProseInput::Format(c::INSERT_HEADER));
        assert!(desk.input(ProseInput::Format(id)).is_empty(), "a header");
    }
}

/// `PROSE-UI-773`: a break at the caret opens a page out of the window, and
/// the view follows the caret there. It stays where a user scrolls next.
#[test]
fn the_view_follows_a_caret_a_break_moves() {
    for at in [0, 9] {
        let mut desk = Desk::new();
        desk.ui
            .resize(Px::<View>::new(1600.0), Px::<View>::new(500.0));
        desk.caret(desk.first);
        desk.ui.set_caret((desk.first, Pos::<DocChar>::new(at)));
        assert_eq!(desk.ui.viewport.scroll_y, Px::<Doc>::ZERO);
        desk.input(ProseInput::Format(c::INSERT_SECTION_BREAK));
        assert_eq!(desk.ui.page_in_view(), Some(Pos::<Page>::new(1)), "{at}");
        desk.ui.viewport.scroll_y = Px::<Doc>::ZERO;
        desk.margin(25.0);
        assert_eq!(desk.ui.viewport.scroll_y, Px::<Doc>::ZERO);
    }
}
