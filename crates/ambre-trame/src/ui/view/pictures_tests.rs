use super::*;
use ambre_core::{Image, Payload, Px, RgbaPixels, Size};

use crate::logic::floating::media::tests::{address, png, store};
use crate::message::{DecodedPicture, FloatingBody, MediaFailure, PictureShown};
use crate::ui::floating::Side;
use crate::ui::grid::CtxScope;
use crate::ui::picture_panel::{ObjectPanel, PICTURE_ACTS};

impl Wired {
    /// The sheet of [`Self::filled`] with a picture of 300 by 200 on its
    /// active cell, as the command of the creation bar makes it.
    fn pictured() -> Self {
        let mut wired = Self::filled();
        wired.send(TrameCommand::InsertPictures(vec![
            png(300, 200).into_role(),
        ]));
        wired.stored();
        wired
    }

    /// Answer the uploads the workbook waits for, and what the view asks next.
    fn stored(&mut self) {
        for outcome in store(&mut self.state, 'a') {
            for event in outcome.display {
                self.rig.answer(event);
            }
        }
        self.pump();
    }

    /// What a frame draws of the sheet.
    fn painted_content(&mut self) -> Vec<DrawOp> {
        let rig = &mut self.rig;
        let mut surface = RecordingSurface::new();
        rig.view
            .paint_content(&mut surface, &mut rig.font_cx, &mut rig.cache, None);
        surface.ops().to_vec()
    }

    /// The view hears `shown` for the picture.
    fn told(&mut self, shown: PictureShown) {
        let address = address('a');
        self.rig
            .answer(crate::TrameEvent::MediaShown { address, shown });
        self.rig.frame();
    }
}

fn samples() -> PictureShown {
    PictureShown::Ready(std::sync::Arc::new(DecodedPicture {
        pixels: Payload::<RgbaPixels>::new(vec![1, 2, 3, 255]),
        size: Size::new(Px::<Image>::new(1), Px::<Image>::new(1)),
    }))
}

/// `TRAME-UI-403`: the picture comes on the active cell, selected.
#[test]
fn a_new_picture_stands_on_the_active_cell_selected() {
    let mut wired = Wired::filled();
    wired.rig.key(Key::ArrowDown);
    wired.pump();
    wired.send(TrameCommand::InsertPictures(vec![
        png(300, 200).into_role(),
    ]));
    wired.stored();
    let picture = wired.selected().expect("selected");
    assert_eq!(picture.body, FloatingBody::Picture(Some(address('a'))));
    assert_eq!(picture.place.cell, wired.rig.view.state.active_cell());
    let (_, _, width, height) = wired.stand();
    assert!((width - 300.0).abs() < 1e-3 && (height - 200.0).abs() < 1e-3);
}

/// `TRAME-UI-408`: the view asks for the file once, and again only once the
/// pictures in view change.
#[test]
fn the_view_asks_for_the_pictures_it_shows() {
    let mut wired = Wired::pictured();
    let asked = wired.state.take_media_requests();
    assert_eq!(asked.len(), 1, "the picture that came into view");
    wired.rig.frame();
    wired.rig.frame();
    let wants = |sent: Vec<TrameCommand>| {
        let mut sent = sent.into_iter();
        sent.any(|one| matches!(one, TrameCommand::WantPictures(_)))
    };
    assert!(!wants(wired.rig.sent()));
    wired.run(cmd::DELETE_PICTURE);
    assert!(wired.charts().is_empty());
    wired.send(TrameCommand::Undo);
    wired.rig.frame();
    assert_eq!(wired.charts().len(), 1);
}

/// `TRAME-UI-408`: the box holds the samples once they come. Before that it
/// is a grey box, and a file that failed is a crossed one.
#[test]
fn a_picture_draws_its_samples_or_says_it_has_none() {
    let mut wired = Wired::pictured();
    let view = wired.selected().expect("selected");
    let at = wired.rig.view.state.floating_rect(&view);
    let drawn = |ops: &[DrawOp]| {
        ops.iter()
            .any(|op| matches!(op, DrawOp::DrawImage { dest, .. } if *dest == at))
    };
    let filled = |ops: &[DrawOp]| {
        ops.iter()
            .any(|op| matches!(op, DrawOp::FillRect { rect, .. } if *rect == at))
    };
    let waits = wired.painted_content();
    assert!(filled(&waits) && !drawn(&waits));
    wired.told(PictureShown::Failed(MediaFailure::Unavailable));
    let failed = wired.painted_content();
    assert!(filled(&failed) && !drawn(&failed));
    assert_ne!(waits, failed);
    wired.told(samples());
    assert!(drawn(&wired.painted_content()));
    // The cache let go of it.
    wired.told(PictureShown::Waiting);
    assert!(!drawn(&wired.painted_content()));
}

/// `TRAME-UI-410`: a drag of a corner keeps the shape with no key held, and
/// the sides carry no handle.
#[test]
fn a_corner_keeps_the_shape_of_a_picture() {
    let mut wired = Wired::pictured();
    let picture = wired.selected().expect("selected");
    let sides = Grip::handles_of(&picture.body);
    assert_eq!(sides.len(), 4);
    let corner = sides
        .iter()
        .copied()
        .find(|grip| grip.across == Side::End && grip.down == Side::End)
        .expect("the far corner");
    let (x, y, ..) = wired.stand();
    wired.drag(corner, (150.0, 0.0), ModifierKeys::NONE);
    wired.pump();
    let (to_x, to_y, width, height) = wired.stand();
    assert!(same((to_x, to_y, 0.0, 0.0), (x, y, 0.0, 0.0)));
    assert!(width > 310.0, "{width}");
    assert!((width / height - 1.5).abs() < 1e-3, "{width} by {height}");
    wired.send(TrameCommand::Undo);
    assert!(same(wired.stand(), (x, y, 300.0, 200.0)));
}

/// `TRAME-UI-411`: the menu of a picture holds its own commands, and each one
/// acts on it. A command of the charts leaves it alone.
#[test]
fn the_menu_of_a_picture_acts_on_it() {
    let mut wired = Wired::pictured();
    let (x, y) = wired.on(Grip::BODY);
    wired.rig.key(Key::Escape);
    wired.rig.right_click(x, y);
    assert_eq!(wired.rig.view.menu_scope, CtxScope::Picture);
    let menu = cmd::context_layout(
        CtxScope::Picture,
        cmd::SheetFilter::Unfiltered,
        crate::ui::grid::MenuLink::None,
        crate::message::Merge::Single,
    );
    let row = |&id| cmd::MenuRow::Command(id);
    let mut ids: Vec<_> = [cmd::CUT, cmd::COPY, cmd::PASTE].iter().map(row).collect();
    ids.push(cmd::MenuRow::Separator);
    ids.extend(PICTURE_ACTS.iter().map(row));
    assert_eq!(menu, ids);

    let first = wired.selected().expect("selected").id;
    wired.run(cmd::DELETE_CHART);
    assert_eq!(wired.charts().len(), 1, "a picture is no chart");
    wired.run(cmd::DUPLICATE_PICTURE);
    let copy = wired.selected().expect("the copy is selected");
    assert_eq!(copy.body, FloatingBody::Picture(Some(address('a'))));
    let order = |wired: &Wired| -> Vec<_> { wired.charts().into_iter().map(|c| c.id).collect() };
    assert_eq!(order(&wired), [first.clone(), copy.id.clone()]);
    wired.run(cmd::PICTURE_BACK);
    assert_eq!(order(&wired), [copy.id.clone(), first.clone()]);
    wired.run(cmd::PICTURE_FRONT);
    assert_eq!(order(&wired), [first.clone(), copy.id]);
    wired.press(Key::Delete, ModifierKeys::NONE);
    assert_eq!(order(&wired), [first]);
}

/// `TRAME-UI-411`: a picture is cut, copied and pasted in its document.
#[test]
fn a_picture_is_cut_copied_and_pasted() {
    let mut wired = Wired::pictured();
    let first = wired.selected().expect("selected");
    let blob = wired.clip(ClipboardWrite::Copy);
    wired.paste(&blob, PasteSource::Own);
    let copy = wired.selected().expect("the copy is selected");
    assert_ne!(copy.id, first.id);
    assert_eq!(
        (&copy.body, copy.place.size),
        (&first.body, first.place.size)
    );
    let blob = wired.clip(ClipboardWrite::Cut);
    assert_eq!(wired.charts().len(), 1);
    wired.paste(&blob, PasteSource::Own);
    assert_eq!(wired.selected().expect("back").body, first.body);
}

/// `TRAME-UI-412`: the panel shows the size and the words of the picture, and
/// a reader hears those words.
#[test]
fn a_picture_is_spoken_by_its_description() {
    let mut wired = Wired::pictured();
    let spoken = |wired: &Wired| crate::ui::floating::spoken(&wired.selected().expect("selected"));
    assert_eq!(spoken(&wired), "Picture without a description");
    let Some(ObjectPanel::Picture(panel)) = wired.rig.view.object_shown() else {
        panic!("the panel of a picture");
    };
    assert!((panel.size.width.get() - 300.0).abs() < 1e-3);
    assert_eq!(panel.description, "");
    wired.send(panel.describe("  The front of the shop "));
    assert_eq!(spoken(&wired), "The front of the shop");
    let shown = wired.rig.view.object_shown().expect("still selected");
    assert_eq!(
        shown.picture().expect("a picture").description,
        "The front of the shop"
    );
    assert_eq!(shown.chart(), None);
}

/// `TRAME-UI-409`: a clipboard that holds a page and no text is a lone
/// picture. Any text beside it goes to the cells.
#[test]
fn a_page_with_no_text_is_a_picture() {
    let page = |text: &str| ambre_bus::ClipboardBlob {
        text: text.to_owned(),
        html: Some("<img src=\"data:image/png;base64,\">".to_owned()),
        ..ambre_bus::ClipboardBlob::default()
    };
    let asks = |text: &str, form, from| {
        let mut wired = Wired::filled();
        let blob = ambre_bus::ClipboardBlob { form, ..page(text) };
        wired.rig.view.paste_clipboard(blob, from);
        wired.rig.frame();
        wired.rig.sent().into_iter().any(|one| {
            matches!(
                one,
                TrameCommand::Floating {
                    write: FloatingWrite::PastePicture { .. },
                    ..
                }
            )
        })
    };
    let (rich, plain) = (ambre_core::PasteForm::Rich, ambre_core::PasteForm::Plain);
    assert!(asks("", rich, PasteSource::Foreign));
    assert!(!asks("a", rich, PasteSource::Foreign));
    assert!(!asks("", plain, PasteSource::Foreign));
}

/// `TRAME-UI-413`: a picture lands with its corner under the pointer. A
/// header is no cell.
#[test]
fn a_drop_names_the_point_of_the_sheet() {
    let wired = Wired::filled();
    let state = &wired.rig.view.state;
    let cell = CellPos::new(ROW_1, COL_1);
    let over = state.range_pixel_rect(rect(1, 1, 1, 1)).expect("in view");
    let spot = state
        .picture_spot(pointer(over.x0 + 15.0, over.y0 + 6.0))
        .expect("a cell");
    assert_eq!(spot.cell, cell);
    // The view shows the sheet at 150 %.
    assert!((spot.inset.x.get() - 10.0).abs() < 1e-3);
    assert!((spot.inset.y.get() - 4.0).abs() < 1e-3);
    assert_eq!(state.picture_spot(pointer(2.0, 2.0)), None);
}
