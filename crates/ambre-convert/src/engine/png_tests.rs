use ambre_core::index::Pos;
use ambre_core::{PrintLength, Pt};
use ambre_draw::list::{PrintFace, PrintPage};

use super::*;

fn page(ops: Vec<DrawOp>) -> PrintDocument {
    let mut document = PrintDocument::new(PrintPage {
        width: PrintLength::<Pt>::new(100.0),
        height: PrintLength::<Pt>::new(50.0),
    });
    document.pages.push(ops);
    document
}

fn size(width: u32, height: u32) -> Size<Px<Image>> {
    Size::new(Px::new(width), Px::new(height))
}

fn decoded(bytes: &Payload<FileBytes>) -> image::RgbaImage {
    image::load_from_memory_with_format(bytes.as_bytes(), image::ImageFormat::Png)
        .expect("the writer writes a PNG")
        .to_rgba8()
}

fn rgba_at(image: &image::RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

const RED: Rgba = Rgba::from_channels(255, 0, 0, 255);
const WHITE: Rgba = Rgba::from_channels(255, 255, 255, 255);

/// The file is a PNG of the size asked, and the page fills
/// it. A rect over the left half of the page inks the left half of the
/// raster at twice the scale. The right half keeps its paint.
#[test]
fn a_page_rasterizes_at_the_size_asked_and_fills_it() {
    let document = page(vec![
        DrawOp::FillRect {
            rect: Rect::new(0.0, 0.0, 100.0, 50.0),
            color: WHITE,
        },
        DrawOp::FillRect {
            rect: Rect::new(0.0, 0.0, 50.0, 50.0),
            color: RED,
        },
    ]);
    let file = write(&document, size(200, 100)).expect("the page writes");
    assert!(file.as_bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
    let pixmap = decoded(&file);
    assert_eq!(pixmap.dimensions(), (200, 100));
    assert_eq!(rgba_at(&pixmap, 10, 50), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&pixmap, 95, 50), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&pixmap, 105, 50), [255, 255, 255, 255]);
}

/// A clip keeps what it holds, and what lies outside it
/// is never painted; its pop gives the page back.
#[test]
fn a_clip_keeps_its_rect_alone_until_it_pops() {
    let document = page(vec![
        DrawOp::PushClip(Rect::new(0.0, 0.0, 20.0, 50.0)),
        DrawOp::FillRect {
            rect: Rect::new(0.0, 0.0, 100.0, 50.0),
            color: RED,
        },
        DrawOp::PopClip,
        DrawOp::FillRect {
            rect: Rect::new(80.0, 0.0, 100.0, 50.0),
            color: RED,
        },
    ]);
    let pixmap = decoded(&write(&document, size(100, 50)).expect("the page writes"));
    assert_eq!(rgba_at(&pixmap, 10, 25), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&pixmap, 50, 25)[3], 0, "outside the clip");
    assert_eq!(rgba_at(&pixmap, 90, 25), [255, 0, 0, 255]);
}

/// A glyph run inks the raster where the GPU surface places
/// it: at its pen position, above its baseline.
#[test]
fn a_glyph_run_inks_above_its_baseline() {
    const FACE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let bytes = std::fs::read(FACE).expect("the workspace ships its faces");
    let font = FontRef::new(&bytes).expect("the face reads");
    let id = font.charmap().map('H').expect("the face maps H");
    let mut document = page(vec![DrawOp::Glyphs {
        face: Pos::new(0),
        size: Px::new(40.0),
        glyphs: vec![PrintGlyph {
            id: Pos::new(id.to_u32()),
            advance: Px::new(30.0),
            x: Px::new(0.0),
            y: Px::new(0.0),
            cluster: Default::default(),
        }],
        text: "H".to_owned(),
        color: RED,
        transform: Affine::translate((10.0, 40.0)),
    }]);
    document.faces.push(PrintFace {
        bytes: Payload::new(bytes.clone()),
        index: Pos::new(0),
    });
    let pixmap = decoded(&write(&document, size(100, 50)).expect("the page writes"));
    let inked = |x0: u32, x1: u32, y0: u32, y1: u32| {
        (x0..x1).any(|x| (y0..y1).any(|y| rgba_at(&pixmap, x, y)[3] > 128))
    };
    // The stem of the H, left of its pen, between its cap height and its
    // baseline.
    assert!(inked(10, 20, 15, 40), "the glyph inks above its baseline");
    assert!(!inked(0, 100, 42, 50), "no ink below the baseline");
    assert!(!inked(60, 100, 0, 50), "no ink past the run");
}

/// A picture fills its destination rect with its pixels.
#[test]
fn a_picture_fills_its_rect_with_its_pixels() {
    let mut document = page(vec![DrawOp::Image {
        image: Pos::new(0),
        dest: Rect::new(50.0, 0.0, 100.0, 50.0),
    }]);
    document.images.push(PrintImage {
        pixels: Payload::new([0, 0, 255, 255].repeat(4)),
        size: size(2, 2),
    });
    let pixmap = decoded(&write(&document, size(100, 50)).expect("the page writes"));
    assert_eq!(rgba_at(&pixmap, 75, 25), [0, 0, 255, 255]);
    assert_eq!(rgba_at(&pixmap, 25, 25)[3], 0);
}

/// An edge past the bound, an empty edge and a document of
/// other than one page are refused before any pixel is allocated.
#[test]
fn a_size_past_the_bound_or_a_document_not_of_one_page_is_refused() {
    let one = page(Vec::new());
    let past = Px::<Image>::new(RASTER_EDGE.get() + 1);
    assert_eq!(
        write(&one, Size::new(past, Px::new(1))),
        Err(FileRefusal::PastBound)
    );
    assert_eq!(write(&one, size(0, 10)), Err(FileRefusal::PastBound));
    let mut two = page(Vec::new());
    two.pages.push(Vec::new());
    assert_eq!(write(&two, size(10, 10)), Err(FileRefusal::Empty));
    let none = PrintDocument::default();
    assert_eq!(write(&none, size(10, 10)), Err(FileRefusal::Empty));
}
