use super::*;
#[cfg(not(target_arch = "wasm32"))]
use crate::message::Body;
use crate::message::{
    DisplayElement, DisplayGeom, DisplayNode, ElementKind, ElementStyle, ShapeKind,
};
use ambre_canvas::Theme;
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Px};
use ambre_draw::Affine;

/// The converter the Logic thread's host build hands in: the engine,
/// linked in place.
fn converter() -> Converter {
    Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine")
}

/// The export, written through [`converter`].
fn export_pdf(
    pages: &[PdfPage],
    page: PageSize,
    palette: &Palette,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    images: &HashMap<ambre_core::Validated<ambre_core::ContentHash>, DecodedImage>,
) -> Result<ambre_core::Payload<ambre_client_core::FileBytes>, PdfExportError> {
    super::export_pdf(
        pages,
        page,
        palette,
        font_cx,
        text_cache,
        images,
        &converter(),
    )
}

fn rect_node(id: &str, bounds: Rect) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Rect(Default::default()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn one_page() -> PdfPage {
    let frame = Rect::new(0.0, 0.0, 200.0, 100.0);
    let mut camera = ViewportTransform::new(ambre_draw::Size::new(1280.0, 720.0));
    camera.fit_bounds(frame, 0.08);
    PdfPage {
        viewport: DisplayViewport {
            reactions: Default::default(),
            pins: Vec::new(),
            slides: Default::default(),
            viewport: Default::default(),
            nodes: vec![rect_node("a", Rect::new(10.0, 10.0, 90.0, 90.0))],
            version: ambre_core::Seq::ZERO,
            grid_unit: Px::<Board>::new(20.0),
            ground: crate::message::BoardGround::Theme,
        },
        camera,
        clip: Some(frame),
    }
}

/// A single page renders to a well-formed, non-trivial PDF. No fonts are
/// registered here, so text (none present) is irrelevant; the rect proves the
/// content walk reached the krilla surface.
#[test]
fn export_yields_a_pdf() {
    let palette = Theme::Light.palette();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    let bytes = export_pdf(
        &[one_page()],
        PageSize::default(),
        palette,
        &mut font_cx,
        &mut tc,
        &HashMap::default(),
    )
    .expect("export must succeed");
    assert!(
        bytes.as_bytes().starts_with(b"%PDF"),
        "output must be a PDF"
    );
    assert!(
        bytes.len().get() > 400,
        "content stream should be non-trivial"
    );
}

/// Export is deterministic: two runs of the same pages produce identical
/// bytes.
#[test]
fn export_is_byte_stable() {
    let palette = Theme::Light.palette();
    let run = || {
        let mut font_cx = FontContext::new();
        let mut tc = TextCache::new();
        export_pdf(
            &[one_page()],
            PageSize::default(),
            palette,
            &mut font_cx,
            &mut tc,
            &HashMap::default(),
        )
        .expect("export must succeed")
    };
    assert_eq!(run(), run(), "identical input must yield identical bytes");
}

/// The faces the application ships, read off the tree. A running peer gets
/// the same bytes from the Main thread (`LogicCommand::LoadFonts`).
fn shipped_faces() -> Vec<Vec<u8>> {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    ["NotoSans-Regular.ttf", "DejaVuSerif.ttf"]
        .iter()
        .filter_map(|file| std::fs::read(format!("{DIR}{file}")).ok())
        .collect()
}

/// One page holding a word, so the export has something to shape.
fn a_page_with_text() -> PdfPage {
    let mut page = one_page();
    page.viewport
        .nodes
        .push(DisplayNode::Element(DisplayElement {
            id: Id::<Element>::from_text("t".to_owned()),
            kind: ElementKind::Text,
            transform: Affine::IDENTITY,
            bounds: Rect::new(100.0, 10.0, 190.0, 40.0),
            locked: crate::message::LockState::Unlocked,
            style: ElementStyle::default(),
            geom: DisplayGeom::Text("Ambre".into()),
            link: None,
            frame: None,
            group: None,
            laid: None,
            placed_by: Default::default(),
        }));
    page
}

/// Two peers holding the same faces export one file (`PDF-010`).
///
/// Each run builds its own sealed context, as a second peer would, and
/// feeds it the shipped faces. A sealed context discovers nothing of the
/// machine, so what shapes the word is what was registered and nothing
/// else. The empty context is the control: its file differs, so the faces
/// really reached the page and the equality is not two empty pages.
#[test]
fn two_peers_holding_the_same_faces_export_one_file() {
    let palette = Theme::Light.palette();
    let faces = shipped_faces();
    assert!(!faces.is_empty(), "the workspace ships its faces");
    let run = |faces: &[Vec<u8>]| {
        let mut font_cx = ambre_draw::sealed_font_context();
        for bytes in faces {
            ambre_draw::register_face(
                &mut font_cx,
                &ambre_draw::FontFace::new(ambre_core::Payload::new(bytes.clone())),
            );
        }
        let mut tc = TextCache::new();
        export_pdf(
            &[a_page_with_text()],
            PageSize::default(),
            palette,
            &mut font_cx,
            &mut tc,
            &HashMap::default(),
        )
        .expect("export must succeed")
    };
    let alice = run(&faces);
    let bob = run(&faces);
    assert_eq!(
        alice, bob,
        "one document and one set of faces make one file"
    );
    assert_ne!(alice, run(&[]), "the shipped faces shaped the word");
}

/// A word on an exported slide reads back as its characters (`PDF-005`).
///
/// The body is set in the shipped serif, which ligates "ffi", and carries
/// a combining acute. An independent extractor reads the written file, so
/// a page of shapes alone reads back empty. The extractor is a host
/// dev-dependency.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_exported_word_reads_back_as_its_characters() {
    let text = "office cafe\u{301}";
    let mut page = one_page();
    let mut style = ElementStyle::default();
    style.font.family = Some(ambre_core::FontFamily::Serif);
    page.viewport
        .nodes
        .push(DisplayNode::Element(DisplayElement {
            id: Id::<Element>::from_text("t".to_owned()),
            kind: ElementKind::Text,
            transform: Affine::IDENTITY,
            bounds: Rect::new(10.0, 10.0, 190.0, 60.0),
            locked: crate::message::LockState::Unlocked,
            style,
            geom: DisplayGeom::Text(text.into()),
            link: None,
            group: None,
            frame: None,
            laid: None,
            placed_by: Default::default(),
        }));
    let mut font_cx = ambre_draw::testing::shipped_font_context();
    let bytes = export_pdf(
        &[page],
        PageSize::default(),
        Theme::Light.palette(),
        &mut font_cx,
        &mut TextCache::new(),
        &HashMap::default(),
    )
    .expect("export must succeed");
    let read = pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads");
    let compact = |t: &str| t.split_whitespace().collect::<String>();
    assert_eq!(compact(&read), compact(text));
}

/// `TOILE-IO-219`: the page draws the runs, the alignments and the markers the
/// board draws. A marker is no letter of the body, so an extractor that reads
/// it back shows it was drawn. A bold run and a centred paragraph each change
/// the file.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_formatted_text_leaves_as_the_board_draws_it() {
    use ambre_core::index::{Pos, Span};
    use ambre_core::{Bounded, ListItem, ListKind, OrderedStyle, TextAlign, Weight};
    let export = |body: Body| {
        let mut page = one_page();
        page.viewport
            .nodes
            .push(DisplayNode::Element(DisplayElement {
                id: Id::<Element>::from_text("t".to_owned()),
                kind: ElementKind::Text,
                transform: Affine::IDENTITY,
                bounds: Rect::new(10.0, 10.0, 190.0, 90.0),
                locked: crate::message::LockState::Unlocked,
                style: ElementStyle::default(),
                geom: DisplayGeom::Text(body),
                link: None,
                frame: None,
                group: None,
                laid: None,
                placed_by: Default::default(),
            }));
        export_pdf(
            &[page],
            PageSize::default(),
            Theme::Light.palette(),
            &mut ambre_draw::testing::shipped_font_context(),
            &mut TextCache::new(),
            &HashMap::default(),
        )
        .expect("export must succeed")
    };
    let first = Span::<ambre_core::Char>::new(Pos::new(0), Pos::new(4));
    let plain = Body::from("plan\nmore");
    let mut bold = plain.clone();
    bold.restyle(first, |look| look.weight = Some(Weight::Bold));
    let mut centred = plain.clone();
    centred.realign(first, |look| look.align = Some(TextAlign::Center));
    let mut listed = plain.clone();
    listed.realign(Span::new(Pos::new(0), Pos::new(9)), |look| {
        look.list = Some(ListItem {
            kind: ListKind::Ordered(OrderedStyle::Decimal),
            level: Bounded::MIN,
        });
    });
    let base = export(plain);
    assert_ne!(export(bold), base, "the bold face reaches the page");
    assert_ne!(export(centred), base, "the line moves");
    let read = pdf_extract::extract_text_from_mem(export(listed).as_bytes()).expect("it reads");
    let read: String = read.split_whitespace().collect();
    for held in ["1.", "2.", "plan", "more"] {
        assert!(read.contains(held), "{held}: {read}");
    }
}

/// An empty page list is rejected rather than producing a zero-page PDF.
#[test]
fn empty_pages_is_an_error() {
    let palette = Theme::Light.palette();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    let err = export_pdf(
        &[],
        PageSize::default(),
        palette,
        &mut font_cx,
        &mut tc,
        &HashMap::default(),
    )
    .unwrap_err();
    assert_eq!(err, PdfExportError::Empty);
}

/// `TOILE-IO-038`: the bytes of a multi-page export are a PDF document. A
/// page count of N produces N pages; the multi-page path stays balanced
/// (clip push/pop per page) and serializes.
#[test]
fn multiple_pages_serialize() {
    let palette = Theme::Light.palette();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    let pages = vec![one_page(), one_page(), one_page()];
    let bytes = export_pdf(
        &pages,
        PageSize::default(),
        palette,
        &mut font_cx,
        &mut tc,
        &HashMap::default(),
    )
    .expect("export must succeed");
    assert!(bytes.as_bytes().starts_with(b"%PDF"));
}

/// Covers `CANVAS-029`: a page is the screen's walk, unchanged, over the
/// frame's region.
///
/// Both record onto the same kind of surface, from the same faces, at the
/// same camera. The region the walk clips to is the one thing that differs:
/// the frame on the page, the visible board on the screen.
#[test]
fn the_page_and_the_screen_share_one_walk() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};

    let palette = Theme::Light.palette();
    let page = a_page_with_text();
    let mut font_cx = ambre_draw::sealed_font_context();
    for bytes in shipped_faces() {
        ambre_draw::register_face(
            &mut font_cx,
            &ambre_draw::FontFace::new(ambre_core::Payload::new(bytes)),
        );
    }
    let mut tc = TextCache::new();
    let images = HashMap::default();

    let mut printed = RecordingSurface::new();
    paint_page(
        &mut printed,
        &page,
        palette,
        &mut font_cx,
        &mut tc,
        (&images, &StoredPictures::default()),
    );
    let mut screen = RecordingSurface::new();
    crate::ui::render::paint_content(
        &mut screen,
        &page.camera,
        crate::ui::render::Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &page.viewport,
            palette,
            images: &images,
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &HashMap::default(),
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        crate::message::PresentMode::Presenting,
    );

    let frame = page.clip.expect("the page has a frame");
    let regions = |ops: &[DrawOp]| -> Vec<Rect> {
        ops.iter()
            .filter_map(|op| match op {
                DrawOp::PushClip { rect } => Some(*rect),
                _ => None,
            })
            .collect()
    };
    assert_eq!(regions(printed.ops()), [frame]);
    assert_eq!(regions(screen.ops()), [page.camera.visible_world()]);
    let rest = |ops: &[DrawOp]| -> Vec<DrawOp> {
        ops.iter()
            .filter(|op| !matches!(op, DrawOp::PushClip { .. }))
            .cloned()
            .collect()
    };
    assert!(
        screen.ops().len() > 4,
        "the walk drew the shape and the word"
    );
    assert_eq!(rest(printed.ops()), rest(screen.ops()));
}

// proptest is a host dev-dependency: it pulls `wait-timeout`, which does
// not build on wasm32. The other tests still compile for wasm.
#[cfg(not(target_arch = "wasm32"))]
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(32))]

    /// Whatever the camera, the zoom and the canvas size, the screen
    /// draws the board's walk for the region it shows, call for call
    /// (`CANVAS-074`). The surface exposes no density, so the walk
    /// cannot read one.
    #[test]
    fn the_screen_draws_the_walk_at_any_camera(
        x in -400.0f64..600.0,
        y in -300.0f64..400.0,
        zoom in 0.1f64..8.0,
        width in 200.0f64..2000.0,
        height in 200.0f64..1400.0,
        present: bool,
    ) {
        use ambre_draw::testing::RecordingSurface;

        let palette = Theme::Light.palette();
        let page = a_page_with_text();
        let mut font_cx = ambre_draw::sealed_font_context();
        for bytes in shipped_faces() {
            ambre_draw::register_face(&mut font_cx, &ambre_draw::FontFace::new(ambre_core::Payload::new(bytes)));
        }
        let mut tc = TextCache::new();
        let images = HashMap::default();
        let anim = HashMap::default();
        let camera = ViewportTransform {
            center: ambre_draw::Point::new(x, y),
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom),
            size: ambre_draw::Size::new(width, height),
        };

        let mut screen = RecordingSurface::new();
        crate::ui::render::paint_content(&mut screen, &camera, crate::ui::render::Scene { grid: crate::ui::grid::GridShown::Shown, viewport: &page.viewport, palette, images: &images, charts: &crate::ui::walk::ChartLayouts::default(), anim: &anim }, BoardWalk { font_cx: &mut font_cx, text_cache: &mut tc }, None, if present {
                crate::message::PresentMode::Presenting
            } else {
                crate::message::PresentMode::Editing
            });
        let view = BoardView {
            viewport: &page.viewport,
            palette,
            images: &images,
            files: &StoredPictures::default(),
            charts: &crate::ui::walk::ChartLayouts::default(), anim: &anim,
            muted_body: None,
            muted_caption: None,
        };
        let mut walked = RecordingSurface::new();
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        }
        .walk(&view, camera.visible_world(), &mut walked);
        proptest::prop_assert!(screen.holds_walk(&walked));
    }
}

/// A page with a shape and a word draws no image. The text is glyphs and
/// the shape is a path, both vector (`PDF-012`). A walk that
/// rasterized either one would record an image paint here.
#[test]
fn a_page_without_a_picture_paints_no_image() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};

    let palette = Theme::Light.palette();
    let mut font_cx = ambre_draw::sealed_font_context();
    for bytes in shipped_faces() {
        ambre_draw::register_face(
            &mut font_cx,
            &ambre_draw::FontFace::new(ambre_core::Payload::new(bytes)),
        );
    }
    let mut tc = TextCache::new();
    let mut page = RecordingSurface::new();
    paint_page(
        &mut page,
        &a_page_with_text(),
        palette,
        &mut font_cx,
        &mut tc,
        (&HashMap::default(), &StoredPictures::default()),
    );
    assert!(
        page.count(|op| matches!(op, DrawOp::Glyphs { .. })).get() >= 1,
        "the word is drawn as glyphs"
    );
    assert!(
        page.count(|op| matches!(op, DrawOp::FillPath { .. } | DrawOp::FillRect { .. }))
            .get()
            >= 1,
        "the shape is drawn as a vector fill"
    );
    assert_eq!(
        page.count(|op| matches!(op, DrawOp::DrawImage { .. }))
            .get(),
        0,
        "a page with no picture rasterized something"
    );
}
