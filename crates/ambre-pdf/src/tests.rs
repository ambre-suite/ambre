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
