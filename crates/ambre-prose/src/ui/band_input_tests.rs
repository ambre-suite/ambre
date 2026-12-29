//! The way into a header or a footer, the way back, and what its caret may
//! do there (`features/ambre-spec-prose-headers-footers.md section 4`).

use super::*;
use crate::logic::document::{Bands, read_bands};
use crate::message::{Align, BandState, FirstPage, HeaderField, HfTarget, Page};
use crate::ui::band::{BandFocus, BandPick, BandSide, ReadsOnly};
use crate::ui::commands::{INSERT_FOOTER, INSERT_HEADER, INSERT_PAGE_NUMBER};

const HEAD: usize = "the running head".len();

impl Rig {
    /// Deliver, then lay out, as the host does over the next frames.
    pub(super) fn settle(&mut self) {
        self.deliver();
        self.lay();
        let mut sent = Vec::new();
        let _ = self.ui.replay(&mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        self.take_sent(sent);
        self.deliver();
    }

    /// Two presses at one place, inside the window of a double press.
    fn double(&mut self, at: (f32, f32)) {
        self.ui.last_press = None;
        self.press(at, false, Instant::<PageLoad>::new(0.0));
        self.input(ProseInput::Release);
        self.press(at, false, Instant::<PageLoad>::new(100.0));
        self.input(ProseInput::Release);
    }

    /// A point of `page`, `down` from the top of its sheet, one inch in.
    fn sheet_point(&self, page: u32, down: Px<Doc>) -> (f32, f32) {
        let ui = &self.ui;
        let at = ui.column.doc_to_screen(
            &ui.viewport,
            Pos::<Page>::new(page),
            Px::<Doc>::new(96.0),
            down,
        );
        (at.x.get(), at.y.get())
    }

    fn bands(&self) -> Bands {
        read_bands(self.logic.document(), self.logic.roots())
    }

    fn place(&self) -> (BlockId, u32) {
        (self.caret().block_id, self.caret().offset.get())
    }
}

/// A caret in the body, at its fourth character.
fn in_body(rig: &mut Rig) -> BlockId {
    let body = rig.blocks()[0];
    let at = rig.point_of(body, 4);
    assert!(rig.press(at, false, Instant::<PageLoad>::new(-9_000.0)));
    rig.input(ProseInput::Release);
    assert_eq!(rig.place(), (body, 4));
    body
}

fn focus(rig: &Rig) -> Option<(BandSide, HfTarget)> {
    rig.ui.band_focus().map(|f| (f.side, f.target))
}

/// `PROSE-UI-620`: a double press in the margin of a page whose header is
/// hidden shows the header and puts the caret in it. The margin at the
/// bottom does the same with the footer. One press alone does neither.
#[test]
fn a_double_press_in_a_margin_shows_the_band_and_enters_it() {
    for (side, down) in [(BandSide::Header, 20.0), (BandSide::Footer, 1100.0)] {
        let mut rig = Rig::new(&["the body of the page"]);
        in_body(&mut rig);
        let at = rig.sheet_point(0, Px::<Doc>::new(down));
        rig.press(at, false, Instant::<PageLoad>::new(0.0));
        assert!(rig.sent.is_empty(), "{side:?}: one press writes nothing");
        rig.double(at);
        assert_eq!(rig.sent, [side.shown(None, BandState::On)]);
        rig.settle();
        assert_eq!(focus(&rig), Some((side, HfTarget::Regular)));
        let bands = rig.bands();
        let block = match side {
            BandSide::Header => bands.header.block,
            BandSide::Footer => bands.footer.block,
        };
        let block = block.map(crate::logic::outcome::block_id);
        assert_eq!(Some(rig.caret().block_id), block);
    }
}

/// `PROSE-UI-620`: on a shown band nothing is written, and the caret lands
/// at the end of its text.
#[test]
fn a_double_press_by_a_shown_band_writes_nothing() {
    let (mut rig, header, _) = banded();
    in_body(&mut rig);
    rig.double(rig.sheet_point(0, Px::<Doc>::new(20.0)));
    assert!(rig.sent.is_empty());
    assert_eq!(rig.place(), (header, HEAD as u32));
}

/// `PROSE-UI-602`: the Header and the Footer commands put the caret in the
/// band of the page in view, and show it when it is hidden.
#[test]
fn the_commands_enter_the_band_of_the_page_in_view() {
    for (id, side) in [
        (INSERT_HEADER, BandSide::Header),
        (INSERT_FOOTER, BandSide::Footer),
    ] {
        let mut rig = Rig::new(&["the body of the page"]);
        rig.input(ProseInput::Format(id));
        assert_eq!(rig.sent, [side.shown(None, BandState::On)]);
        rig.settle();
        assert_eq!(focus(&rig), Some((side, HfTarget::Regular)));
        assert_eq!(rig.ui.band.page, Some(Pos::<Page>::ZERO));
    }
}

/// `PROSE-UI-603`: text typed while the band is on its way lands in it, and
/// none of it in the body.
#[test]
fn text_typed_while_the_band_is_awaited_lands_in_it() {
    let mut rig = Rig::new(&["the body of the page"]);
    let body = in_body(&mut rig);
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.type_text("abc");
    rig.settle();
    rig.deliver();
    let header = rig.bands().header.block.expect("a header");
    let header = crate::logic::outcome::block_id(header);
    assert_eq!(rig.logic.text_of(&header).as_deref(), Some("abc"));
    assert_eq!(
        rig.logic.text_of(&body).as_deref(),
        Some("the body of the page")
    );
}

/// `PROSE-UI-603`: Escape and a press come before the band: the text typed
/// after them goes to the body.
#[test]
fn escape_ends_the_wait_for_a_band() {
    let mut rig = Rig::new(&["the body of the page"]);
    let body = in_body(&mut rig);
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.key(ProseKey::Escape, false, false);
    rig.settle();
    assert_eq!(rig.place(), (body, 4));
    assert_eq!(focus(&rig), None);
}

/// `PROSE-UI-604`: Escape puts the caret back where it was in the body. A
/// press in the body puts it where the press is.
#[test]
fn escape_goes_back_and_a_press_goes_where_it_lands() {
    let (mut rig, header, _) = banded();
    let body = in_body(&mut rig);
    rig.input(ProseInput::Format(INSERT_HEADER));
    assert_eq!(rig.place(), (header, HEAD as u32));
    rig.type_text("!");
    rig.settle();
    rig.key(ProseKey::Escape, false, false);
    assert_eq!(rig.place(), (body, 4));
    assert_eq!(rig.ui.band_frame(), None);
    rig.input(ProseInput::Format(INSERT_HEADER));
    assert!(rig.ui.band_frame().is_some());
    rig.press(
        rig.point_of(body, 9),
        false,
        Instant::<PageLoad>::new(5_000.0),
    );
    assert_eq!(rig.place(), (body, 9));
    assert_eq!(rig.ui.band_frame(), None);
}

/// `PROSE-UI-605`, `PROSE-UI-606`: the frame surrounds the band and names
/// it, and the body is veiled. An empty band shows its hint until a letter is
/// typed.
#[test]
fn the_band_is_framed_and_the_body_is_veiled() {
    let mut rig = Rig::new(&["the body of the page"]);
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.settle();
    let frame = rig.ui.band_frame().expect("a frame");
    let [(body, (_, tall))] = frame.bodies[..] else {
        panic!("one page, one veil");
    };
    let end = frame.at.y + frame.size.1;
    assert!((body.y - end).get().abs() < 1.0 && tall.get() > 0.0);
    assert_eq!(
        (frame.focus.label(), frame.focus.hint()),
        ("Header".to_owned(), "Header")
    );
    let crate::ui::note::LineHint { at, tall, .. } =
        frame.hint.expect("an empty band shows its hint");
    assert!(at.x > frame.at.x && at.y > frame.at.y);
    assert!(at.y + tall < end + Px::<View>::new(1.0));
    rig.type_text("a");
    assert_eq!(rig.ui.band_frame().expect("a frame").hint, None);
    // The frame leaves with the caret.
    rig.settle();
    rig.key(ProseKey::Escape, false, false);
    assert_eq!(rig.ui.band_frame(), None);
}

/// `PROSE-UI-605`: entering a band shows the whole of it, with its label and
/// the margin beside it, from anywhere on the page.
#[test]
fn entering_a_band_shows_it_whole_with_its_label() {
    let mut rig = Rig::new(&["the body of the page"]);
    rig.ui
        .resize(Px::<View>::new(1200.0), Px::<View>::new(500.0));
    rig.settle();
    for command in [INSERT_FOOTER, INSERT_HEADER] {
        rig.input(ProseInput::Format(command));
        rig.settle();
        let frame = rig.ui.band_frame().expect("a frame");
        assert!(frame.at.y.get() >= 20.0, "{command:?} {:?}", frame.at);
        assert!(frame.at.y + frame.size.1 < frame.canvas.1, "{command:?}");
    }
}

/// `PROSE-UI-607`: a phone shows its pages while the caret is in a band, and
/// its flow again after.
#[test]
fn a_narrow_canvas_shows_its_pages_while_a_band_is_written() {
    let mut rig = Rig::new(&["the body of the page"]);
    rig.ui
        .resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
    let ask = |rig: &mut Rig| {
        let asked = rig.ui.flow_request().expect("the layout is asked for");
        let outcome = rig.logic.handle_view_command(asked);
        for event in &outcome.display {
            rig.ui.apply_event(event);
        }
        rig.settle();
    };
    ask(&mut rig);
    assert!(rig.ui.shown_flow().is_some());
    rig.input(ProseInput::Format(INSERT_FOOTER));
    rig.settle();
    ask(&mut rig);
    assert_eq!(rig.ui.shown_flow(), None);
    assert_eq!(focus(&rig), Some((BandSide::Footer, HfTarget::Regular)));
    rig.key(ProseKey::Escape, false, false);
    ask(&mut rig);
    assert!(rig.ui.shown_flow().is_some());
}

/// `PROSE-UI-615`: on a canvas narrower than the page, typing at the end of
/// a line keeps the caret in view.
#[test]
fn the_caret_of_a_band_stays_in_view_sideways() {
    let (mut rig, ..) = banded();
    rig.ui
        .resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
    rig.input(ProseInput::Format(INSERT_HEADER));
    let left = rig.ui.shaped.layout.first_part.sheet.margin_left - Px::<Doc>::new(24.0);
    assert_eq!(rig.ui.viewport.scroll_x, left);
    rig.type_text(" and a longer title that runs far to the right");
    rig.settle();
    let shown = rig.ui.viewport.scroll_x + rig.ui.viewport.visible_width();
    let header = rig.caret().block_id;
    let run = rig.ui.run_of(header).expect("a run");
    let at = rig.ui.to_laid(header, rig.caret().offset);
    let caret = rig.ui.shaped.layout.first_part.sheet.margin_left
        + Px::<Doc>::new(run.caret_box(at).x0 as f32);
    assert!(caret < shown, "{caret:?} is past {shown:?}");
}

/// `PROSE-UI-609`: Enter in a band does nothing, over a selection too.
#[test]
fn enter_in_a_band_does_nothing() {
    let (mut rig, header, _) = banded();
    rig.input(ProseInput::Format(INSERT_HEADER));
    assert!(rig.key(ProseKey::Enter, false, false));
    rig.ui.select_all();
    assert!(rig.key(ProseKey::Enter, false, false));
    assert!(rig.sent.is_empty());
    assert_eq!(
        rig.logic.text_of(&header).as_deref(),
        Some("the running head")
    );
}

/// `PROSE-UI-610`: a picture, a table and a separator have no place in a
/// band: their commands send nothing.
#[test]
fn a_band_takes_no_block() {
    use crate::ui::commands::{INSERT_SEPARATOR, INSERT_TABLE, INSERT_TEXT};
    let (mut rig, ..) = banded();
    rig.input(ProseInput::Format(INSERT_HEADER));
    for id in [INSERT_SEPARATOR, INSERT_TABLE, INSERT_TEXT] {
        rig.input(ProseInput::Format(id));
    }
    assert!(rig.sent.is_empty(), "{:?}", rig.sent);
    assert_eq!(
        rig.ui.table_room(),
        crate::ui::table_picker::TableRoom::Closed
    );
}

/// `PROSE-UI-611`: a reader has no way in, and a caret they put in a shown
/// band draws no frame.
#[test]
fn a_reader_has_no_way_into_a_band() {
    let (mut rig, header, _) = banded();
    let body = in_body(&mut rig);
    rig.ui.set_access(ReadsOnly::Reads);
    rig.input(ProseInput::Format(INSERT_HEADER));
    assert_eq!(rig.place(), (body, 4));
    let at = band_point(&rig, header, 3, 0);
    rig.press(at, false, Instant::<PageLoad>::new(5_000.0));
    assert_eq!(rig.place(), (header, 3));
    assert_eq!((rig.ui.band_focus(), rig.ui.band_frame()), (None, None));
    assert!(rig.sent.is_empty());
}

/// `PROSE-UI-612`: a field of the panel lands at the caret, in place of the
/// text selected, and the caret goes after it. The switches and the
/// alignment write one command each.
#[test]
fn the_picks_of_the_panel_act_on_the_band_of_the_caret() {
    let (mut rig, header, _) = banded();
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.input(ProseInput::Band(BandPick::Field(HeaderField::Title)));
    rig.settle();
    assert_eq!(rig.place(), (header, HEAD as u32 + 1));
    rig.type_text("x");
    rig.settle();
    let carrier = crate::logic::document::CARRIER;
    let text = |rig: &Rig| rig.logic.text_of(&header);
    assert_eq!(text(&rig), Some(format!("the running head{carrier}x")));
    rig.ui.select_all();
    rig.input(ProseInput::Band(BandPick::Field(HeaderField::PageNumber)));
    rig.settle();
    assert_eq!(text(&rig), Some(carrier.to_string()));
    rig.input(ProseInput::Band(BandPick::Align(Align::Right)));
    rig.settle();
    let align = rig.ui.band_focus().map(|focus: BandFocus| focus.align);
    assert_eq!(align, Some(Align::Right));
    rig.input(ProseInput::Band(BandPick::Leave));
    assert_eq!(rig.ui.band_focus(), None);
}

/// `PROSE-UI-614`: hiding the band that holds the caret gives the caret
/// back to the body. Giving the first page its own bands moves the caret to
/// the header the page draws now.
#[test]
fn a_band_that_leaves_its_page_lets_the_caret_go() {
    let (mut rig, header, _) = banded();
    let body = in_body(&mut rig);
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.input(ProseInput::Band(BandPick::FirstPage(FirstPage::OwnBands)));
    rig.settle();
    assert_eq!(focus(&rig), Some((BandSide::Header, HfTarget::FirstPage)));
    assert_ne!(rig.caret().block_id, header);
    rig.input(ProseInput::Band(BandPick::Side(
        BandSide::Header,
        BandState::Off,
    )));
    rig.settle();
    assert_eq!(rig.place(), (body, 4));
}

/// `PROSE-UI-613`: the page number command shows the footer, writes the
/// number, and leaves the caret after it, ready for more text.
#[test]
fn the_page_number_command_leaves_the_caret_after_the_number() {
    let mut rig = Rig::new(&["the body of the page"]);
    rig.input(ProseInput::Format(INSERT_PAGE_NUMBER));
    rig.settle();
    assert_eq!(focus(&rig), Some((BandSide::Footer, HfTarget::Regular)));
    assert_eq!(rig.caret().offset, Pos::<DocChar>::new(1));
    rig.type_text("/");
    rig.settle();
    let carrier = crate::logic::document::CARRIER;
    assert_eq!(
        rig.logic.text_of(&rig.caret().block_id),
        Some(format!("{carrier}/"))
    );
}

/// `PROSE-UI-618`: a field is one step of the arrow, whatever it shows, and
/// one Backspace takes it whole.
#[test]
fn a_field_is_one_step_and_one_backspace() {
    let (mut rig, header, _) = banded();
    rig.logic
        .handle_view_command(ProseCommand::SetDocumentName {
            name: ambre_core::Validated::parse("A long name").ok(),
        });
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.input(ProseInput::Band(BandPick::Field(HeaderField::Title)));
    rig.settle();
    let end = HEAD as u32;
    rig.key(ProseKey::Left, false, false);
    assert_eq!(rig.place(), (header, end));
    rig.key(ProseKey::Right, false, false);
    assert_eq!(rig.place(), (header, end + 1));
    rig.key(ProseKey::Backspace, false, false);
    rig.settle();
    assert_eq!(rig.place(), (header, end));
    assert_eq!(
        rig.logic.text_of(&header).as_deref(),
        Some("the running head")
    );
}

/// `PROSE-UI-619`: select all takes the band, and the ends of the document
/// are the ends of the band.
#[test]
fn select_all_and_the_ends_stay_in_the_band() {
    let (mut rig, header, _) = banded();
    rig.input(ProseInput::Format(INSERT_HEADER));
    rig.key(ProseKey::Home, false, true);
    assert_eq!(rig.place(), (header, 0));
    rig.key(ProseKey::End, false, true);
    assert_eq!(rig.place(), (header, HEAD as u32));
    rig.key(ProseKey::SelectAll, false, true);
    assert_eq!(
        rig.ui.selection(),
        Some((
            (header, Pos::<DocChar>::ZERO),
            (header, Pos::<DocChar>::new(HEAD as u32))
        ))
    );
}
