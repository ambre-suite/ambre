// Tests -- headless: draw primitives, serialize, assert a valid PDF.
// No GPU, no fonts required (glyph path exercised separately once shaping is
// wired into a Logic-thread test harness).

use ambre_draw::{Affine, BezPath, Brush, DrawSurface, ImageKey, ImageSource, Px, Rect};
use krilla::Document;
use krilla::page::PageSettings;
use kurbo::{Point as KurboPoint, Stroke as KurboStroke};
use peniko::color::palette;

use super::*;

/// Render a page exercising every geometry primitive plus the clip and
/// transform stacks, then serialize. A well-formed PDF starts with "%PDF"
/// and is non-trivial in size -- proof the content stream was written.
#[test]
fn renders_primitives_to_valid_pdf() {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(200.0, 200.0).unwrap());
    {
        let mut surface = page.surface();
        let mut s = KrillaSurface::new(&mut surface);

        s.fill_rect(Rect::new(10.0, 10.0, 90.0, 90.0), palette::css::RED);
        s.stroke_rect(
            Rect::new(100.0, 10.0, 190.0, 90.0),
            palette::css::BLUE,
            Px::<ambre_draw::Surface>::new(2.0),
        );
        s.stroke_line(
            ambre_draw::Line::new((10.0, 100.0), (190.0, 100.0)),
            palette::css::BLACK,
            Px::<ambre_draw::Surface>::new(1.0),
        );

        // Clip + transform stacks, balanced.
        s.push_transform(Affine::translate((0.0, 100.0)));
        s.push_clip(Rect::new(0.0, 0.0, 100.0, 100.0));
        s.fill_rect(Rect::new(-50.0, -50.0, 150.0, 150.0), palette::css::GREEN);
        s.pop_clip();
        s.pop_transform();

        // Arbitrary path fill + stroke.
        let mut bez = BezPath::new();
        bez.move_to(KurboPoint::new(120.0, 120.0));
        bez.line_to(KurboPoint::new(180.0, 120.0));
        bez.quad_to(KurboPoint::new(180.0, 180.0), KurboPoint::new(120.0, 180.0));
        bez.close_path();
        s.fill_path(&bez, &Brush::Solid(palette::css::ORANGE));
        s.stroke_path(
            &bez,
            &Brush::Solid(palette::css::PURPLE),
            &KurboStroke::new(3.0),
        );
    }
    page.finish();

    let bytes = doc.finish().expect("PDF serialization must succeed");
    assert!(bytes.starts_with(b"%PDF"), "output must be a PDF");
    assert!(bytes.len() > 400, "content stream should be non-trivial");
}

/// A raster image embeds into the page and enlarges the content stream. A
/// tiny 2x2 RGBA source is enough to prove the `raster-images` path links and
/// runs; a degenerate destination is skipped without panic.
#[test]
fn draws_a_raster_image() {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(100.0, 100.0).unwrap());
    {
        let mut surface = page.surface();
        let mut s = KrillaSurface::new(&mut surface);
        // 2x2 opaque RGBA checkerboard.
        let pixels = ambre_draw::Payload::new(vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ]);
        let src = ImageSource {
            key: ImageKey::new(1),
            pixels: &pixels,
            size: ambre_core::Size::new(ambre_draw::Px::new(2), ambre_draw::Px::new(2)),
        };
        s.draw_image(&src, Rect::new(10.0, 10.0, 90.0, 90.0));
        // Degenerate destination: no-op, no panic.
        s.draw_image(&src, Rect::new(50.0, 50.0, 50.0, 50.0));
        // Malformed source (wrong length): skipped.
        let bad = ImageSource {
            key: ImageKey::new(2),
            pixels: &ambre_draw::Payload::new(vec![0, 1, 2]),
            size: ambre_core::Size::new(ambre_draw::Px::new(2), ambre_draw::Px::new(2)),
        };
        s.draw_image(&bad, Rect::new(0.0, 0.0, 10.0, 10.0));
    }
    page.finish();
    let bytes = doc.finish().expect("PDF serialization must succeed");
    assert!(bytes.starts_with(b"%PDF"));
    assert!(bytes.len() > 400, "an embedded image should grow the PDF");
}

/// A degenerate (inverted) rect produces no geometry but must not panic and
/// must leave the surface usable.
#[test]
fn degenerate_rect_is_a_noop() {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(100.0, 100.0).unwrap());
    {
        let mut surface = page.surface();
        let mut s = KrillaSurface::new(&mut surface);
        s.fill_rect(Rect::new(50.0, 50.0, 10.0, 10.0), palette::css::RED);
        s.fill_rect(Rect::new(20.0, 20.0, 80.0, 80.0), palette::css::BLUE);
    }
    page.finish();
    let bytes = doc.finish().expect("PDF serialization must succeed");
    assert!(bytes.starts_with(b"%PDF"));
}

/// Clip push/pop must stay balanced even for a zero-area clip rect.
#[test]
fn zero_area_clip_stays_balanced() {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(100.0, 100.0).unwrap());
    {
        let mut surface = page.surface();
        let mut s = KrillaSurface::new(&mut surface);
        s.push_clip(Rect::new(50.0, 50.0, 50.0, 50.0));
        s.fill_rect(Rect::new(0.0, 0.0, 100.0, 100.0), palette::css::RED);
        s.pop_clip();
        s.fill_rect(Rect::new(0.0, 0.0, 100.0, 100.0), palette::css::GREEN);
    }
    page.finish();
    let bytes = doc.finish().expect("PDF serialization must succeed");
    assert!(bytes.starts_with(b"%PDF"));
}

/// `CANVAS-115`: krilla keeps the last fill and the last stroke. Each shape
/// and each text of the page is still painted one way alone.
#[test]
fn a_shape_takes_no_paint_from_the_shape_before_it() {
    let mut font_cx = ambre_draw::testing::shipped_font_context();
    let mut layout_cx = ambre_draw::LayoutContext::new();
    let text = "Total";
    let family = ambre_draw::BundledFamily::Sans;
    let mut layout = ambre_draw::text_builder(&mut layout_cx, &mut font_cx, text, family).build();
    layout.break_all_lines(None);

    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(200.0, 200.0).unwrap());
    {
        let mut surface = page.surface();
        let mut s = KrillaSurface::new(&mut surface);
        let square = Rect::new(10.0, 10.0, 90.0, 90.0);
        let path = kurbo::Shape::to_path(&square, 0.1);
        let ink = Brush::Solid(palette::css::BLUE);
        let width = Px::<ambre_draw::Surface>::new(2.0);
        // Each filled shape follows a stroked one, and the other way round.
        s.stroke_rect(square, palette::css::BLUE, width);
        s.fill_rect(square, palette::css::RED);
        s.stroke_path(&path, &ink, &KurboStroke::new(3.0));
        s.fill_path(&path, &ink);
        s.stroke_line(
            ambre_draw::Line::new((0.0, 0.0), (9.0, 9.0)),
            palette::css::BLUE,
            width,
        );
        for line in layout.lines() {
            for item in line.items() {
                if let ambre_draw::PositionedLayoutItem::GlyphRun(run) = item {
                    let whole = ambre_draw::LayoutText::whole(text);
                    s.draw_glyphs(&run, whole, &ink, Affine::IDENTITY);
                }
            }
        }
    }
    page.finish();
    let bytes = doc.finish().expect("PDF serialization must succeed");

    let file = lopdf::Document::load_mem(&bytes).expect("a PDF");
    let page = *file.get_pages().values().next().expect("a page");
    let content = file.get_page_content(page).expect("a content stream");
    let content = lopdf::content::Content::decode(&content).expect("the operators");
    let painted: Vec<&str> = content
        .operations
        .iter()
        .map(|op| op.operator.as_str())
        .filter(|op| ["f", "f*", "S", "s", "B", "B*", "b", "b*"].contains(op))
        .collect();
    assert_eq!(painted, ["S", "f", "S", "f", "S"]);
    // The text fills its glyphs: mode 0, which a file may leave unsaid.
    let modes = content.operations.iter().filter(|op| op.operator == "Tr");
    for mode in modes {
        assert_eq!(mode.operands.first().and_then(|m| m.as_i64().ok()), Some(0));
    }
}
