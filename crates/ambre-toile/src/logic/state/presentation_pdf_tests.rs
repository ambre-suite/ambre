use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::ElementKind;
use crate::logic::interop::PageSize;
use crate::logic::state::ToileState;
use ambre_core::id::{Element, Frame, Id};

/// Create a frame at `(x, y)` sized `w x h` and return its minted id.
fn frame_at(st: &mut ToileState, x: f64, y: f64, w: f64, h: f64) -> Id<Frame> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Frame,
        at: Point::new(x, y),
        size: Size::new(w, h),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let id = out
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("frame creation yields an id");
    st.frame(&id).expect("a frame")
}

/// One page is produced per slide in the deck, in playback order, each
/// clipped to its frame rect.
#[test]
fn one_page_per_slide() {
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 100.0);
    let b = frame_at(&mut st, 500.0, 0.0, 200.0, 100.0);
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![a, b] });

    let pages = st.pdf_pages(PageSize::default());
    assert_eq!(pages.len(), 2, "one page per slide");
    assert!(
        pages.iter().all(|p| p.clip.is_some()),
        "every slide page is clipped to its frame rect"
    );
}

/// A dangling `Id<Frame>` in the deck (no such element) is skipped at
/// derivation, so it produces no page.
#[test]
fn dangling_frame_is_skipped() {
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 100.0);
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a, Id::<Frame>::from_text("ghost".to_owned())],
    });

    let pages = st.pdf_pages(PageSize::default());
    assert_eq!(pages.len(), 1, "the dangling frame yields no page");
    assert!(pages[0].clip.is_some());
}

/// An empty deck with board content falls back to a single, unclipped page
/// fitted to the whole board.
#[test]
fn empty_deck_falls_back_to_one_page() {
    let mut st = ToileState::new();
    frame_at(&mut st, 0.0, 0.0, 200.0, 100.0);
    // No SetSlideOrder: the deck is empty.
    let pages = st.pdf_pages(PageSize::default());
    assert_eq!(pages.len(), 1, "empty deck -> one whole-content page");
    assert!(pages[0].clip.is_none(), "the fallback page is unclipped");
}

/// A board with no content at all yields no pages (the export then reports
/// `Empty`).
#[test]
fn empty_board_yields_no_pages() {
    let st = ToileState::new();
    assert!(st.pdf_pages(PageSize::default()).is_empty());
}

/// Create a rect shape at `(x, y)` sized `w x h` and return its minted id.
fn shape_at(st: &mut ToileState, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(crate::logic::document::values::ShapeKind::Rect),
        at: Point::new(x, y),
        size: Size::new(w, h),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    out.display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("shape creation yields an id")
}

/// Record one page onto a surface that keeps every op.
fn record(page: &crate::logic::interop::PdfPage) -> ambre_draw::testing::RecordingSurface {
    let mut s = ambre_draw::testing::RecordingSurface::new();
    crate::logic::interop::paint_page(
        &mut s,
        page,
        ambre_canvas::Theme::Light.palette(),
        &mut ambre_draw::FontContext::default(),
        &mut ambre_canvas::TextCache::new(),
        (
            &ambre_core::hash::HashMap::default(),
            &crate::ui::walk::StoredPictures::default(),
        ),
    );
    s
}

/// Covers `TOILE-IO-030`: a shape just under the frame is in view of the
/// page camera, and the page clip leaves it out.
///
/// A wide frame on a 16:9 page leaves room above and below it, so the
/// neighbour is drawn by the walk. The clip is the frame's own rect.
#[test]
fn the_page_clip_leaves_the_neighbour_out() {
    use crate::message::DisplayNode;
    use ambre_draw::testing::DrawOp;

    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 50.0);
    let near = shape_at(&mut st, 0.0, 60.0, 200.0, 20.0);
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone()],
    });

    let pages = st.pdf_pages(PageSize::default());
    let page = &pages[0];
    assert!(
        page.viewport
            .nodes
            .iter()
            .any(|n| matches!(n, DisplayNode::Element(e) if e.id == near)),
        "the neighbour is in view of the page camera"
    );
    // The walk clips in board units, under the page camera.
    let frame = st.bounds_of(&a.clone().into()).expect("frame bounds");
    let neighbour = st.bounds_of(&near).expect("shape bounds");

    let ops = record(page);
    let Some(rect) = ops.ops().iter().find_map(|op| match op {
        DrawOp::PushClip { rect } => Some(rect),
        _ => None,
    }) else {
        panic!("the page carries a clip: {:?}", ops.ops());
    };
    assert_eq!(*rect, frame, "the clip is the frame rect");
    assert!(
        rect.intersect(neighbour).area() <= 0.0,
        "the clip keeps part of the neighbour: {rect:?} {neighbour:?}"
    );
}

/// Covers `TOILE-IO-040`: the pages follow the deck, in either order.
///
/// Two frames are read back in both orders, so a builder that sorted by
/// id or by creation fails one of the two.
#[test]
fn the_pages_follow_the_playback_order() {
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 100.0);
    let b = frame_at(&mut st, 500.0, 0.0, 200.0, 100.0);
    let ra = st.bounds_of(&a.clone().into());
    let rb = st.bounds_of(&b.clone().into());

    for order in [vec![b.clone(), a.clone()], vec![a.clone(), b.clone()]] {
        st.handle_command(ToileCommand::SetSlideOrder {
            order: order.clone(),
        });
        let clips: Vec<_> = st
            .pdf_pages(PageSize::default())
            .iter()
            .map(|p| p.clip)
            .collect();
        let want: Vec<_> = order
            .iter()
            .map(|f| if *f == a { ra } else { rb })
            .collect();
        assert_eq!(clips, want, "deck {order:?}");
    }
}

/// Covers `TOILE-IO-047`: a page draws no grid dot, where the same
/// viewport walked for editing does.
#[test]
fn a_page_carries_no_grid() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};

    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 100.0);
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![a] });
    let pages = st.pdf_pages(PageSize::default());

    let page = record(&pages[0]);
    let mut board = RecordingSurface::new();
    crate::ui::render::paint_content(
        &mut board,
        &pages[0].camera,
        crate::ui::render::Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &pages[0].viewport,
            palette: ambre_canvas::Theme::Light.palette(),
            images: &ambre_core::hash::HashMap::default(),
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &ambre_core::hash::HashMap::default(),
        },
        crate::ui::walk::BoardWalk {
            font_cx: &mut ambre_draw::FontContext::default(),
            text_cache: &mut ambre_canvas::TextCache::new(),
        },
        None,
        crate::message::PresentMode::Editing,
    );
    let dot = ambre_canvas::Theme::Light.palette().grid_dot;
    let dots = |s: &RecordingSurface| {
        s.count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == dot))
    };
    assert!(dots(&board).get() > 0, "the editing walk draws the grid");
    assert_eq!(dots(&page).get(), 0, "the page drew a grid dot");
}

// -- PNG export (`toile-import-export`) ----------------------------------

/// `TOILE-IO-188`: a frame exports at twice its board size, clipped to its
/// own rect, so a neighbour in view stays off the image.
#[test]
fn a_frame_exports_at_twice_its_size_clipped_to_itself() {
    use crate::message::PngScope;
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 200.0, 50.0);
    shape_at(&mut st, 0.0, 60.0, 200.0, 20.0);
    let id: Id<Element> = a.into();
    let frame = st.bounds_of(&id).expect("frame bounds");
    let png = st
        .png_page(&PngScope::Frame(id))
        .expect("the frame exports");
    assert_eq!(
        png.size,
        ambre_core::Size::new(ambre_core::Px::new(400), ambre_core::Px::new(100))
    );
    assert_eq!(
        png.plan.clip,
        Some(frame),
        "the page is clipped to the frame"
    );
}

/// `TOILE-UI-495`: a picture of a slide is the frame's own page, its
/// longest edge at the edge of its size. An id that names no frame draws
/// nothing.
#[test]
fn a_slide_picture_is_its_frame_at_the_edge_of_its_size() {
    use crate::logic::interop::PngExportError;
    use crate::message::PageTheme::Light;
    use crate::message::SlidePictureSize;
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0, 0.0, 1600.0, 900.0);
    let mut fonts = ambre_draw::FontContext::default();
    let thumb = st
        .record_slide_png(&a, SlidePictureSize::Thumb, Light, &mut fonts)
        .expect("the frame is drawn");
    assert_eq!(
        thumb.size,
        ambre_core::Size::new(ambre_core::Px::new(256), ambre_core::Px::new(144))
    );
    let stage = st
        .record_slide_png(&a, SlidePictureSize::Stage, Light, &mut fonts)
        .expect("the frame is drawn");
    assert_eq!(stage.size.width, SlidePictureSize::Stage.edge());
    let gone = Id::<Frame>::from_text("gone".to_owned());
    assert_eq!(
        st.record_slide_png(&gone, SlidePictureSize::Thumb, Light, &mut fonts)
            .err(),
        Some(PngExportError::NoFrame)
    );
}

/// `TOILE-IO-189`: a board with no element has no image, and an element
/// that is no frame is refused as a frame.
#[test]
fn an_empty_board_or_a_shape_has_no_png() {
    use crate::logic::interop::PngExportError;
    use crate::message::PngScope;
    let mut st = ToileState::new();
    assert_eq!(
        st.png_page(&PngScope::Board).err(),
        Some(PngExportError::Empty)
    );
    let shape = shape_at(&mut st, 0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        st.png_page(&PngScope::Frame(shape)).err(),
        Some(PngExportError::NoFrame)
    );
}

/// `TOILE-IO-190`: the board's image holds its content. This thread
/// records the page, and the PDF module the converter thread runs
/// rasterizes it. The shape inks the middle, and the margin stays
/// background.
#[test]
fn a_board_png_holds_its_shape_inside_its_margin() {
    use crate::message::PngScope;
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(crate::logic::document::values::ShapeKind::Rect),
        at: Point::new(0.0, 0.0),
        size: Size::new(100.0, 100.0),
        content: InitContent::None,
        fill: Some(ambre_core::Rgba::from_channels(200, 0, 0, 255)),
        correlate: None,
    });
    let request = st
        .record_png(&PngScope::Board, &mut ambre_draw::FontContext::default())
        .expect("the board records");
    // 100 board units, 16 of margin each side, at twice the scale.
    assert_eq!(
        request.size,
        ambre_core::Size::new(ambre_core::Px::new(264), ambre_core::Px::new(264))
    );
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let Ok(ambre_convert::Converted::File(file)) =
        converter.convert(&ambre_convert::Conversion::WritePng {
            document: Box::new(request.document),
            size: request.size,
        })
    else {
        panic!("the module writes the image");
    };
    let image = image::load_from_memory(file.as_bytes())
        .expect("the file is a PNG")
        .to_rgba8();
    assert_eq!(image.dimensions(), (264, 264));
    let corner = *image.get_pixel(4, 4);
    let centre = *image.get_pixel(132, 132);
    assert_eq!(corner.0[3], 255, "the background is painted");
    assert_ne!(corner.0, [200, 0, 0, 255], "the margin is background");
    assert_eq!(centre.0, [200, 0, 0, 255], "the shape inks the middle");
}
