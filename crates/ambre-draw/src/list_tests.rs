use super::*;

fn page() -> PrintPage {
    PrintPage {
        width: PrintLength::new(100.0),
        height: PrintLength::new(50.0),
    }
}

#[test]
fn a_page_records_each_call_in_order() {
    let mut doc = PrintDocument::new(page());
    let mut tables = RecorderTables::default();
    let mut rec = ListRecorder::new(&mut doc, &mut tables);
    rec.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
    rec.fill_rect(
        Rect::new(1.0, 1.0, 2.0, 2.0),
        Color::from_rgba8(1, 2, 3, 255),
    );
    rec.pop_clip();
    rec.finish();
    assert_eq!(
        doc.pages,
        vec![vec![
            DrawOp::PushClip(Rect::new(0.0, 0.0, 10.0, 10.0)),
            DrawOp::FillRect {
                rect: Rect::new(1.0, 1.0, 2.0, 2.0),
                color: Rgba::from_channels(1, 2, 3, 255),
            },
            DrawOp::PopClip,
        ]]
    );
}

#[test]
fn one_image_enters_the_table_once_across_pages() {
    let pixels = Payload::<RgbaPixels>::new(vec![255; 4]);
    let source = ImageSource {
        key: ImageKey::new(7),
        pixels: &pixels,
        size: ambre_core::Size::new(Px::new(1), Px::new(1)),
    };
    let mut doc = PrintDocument::new(page());
    let mut tables = RecorderTables::default();
    for _ in 0..2 {
        let mut rec = ListRecorder::new(&mut doc, &mut tables);
        rec.draw_image(&source, Rect::new(0.0, 0.0, 1.0, 1.0));
        rec.finish();
    }
    assert_eq!(doc.images.len(), 1);
    assert_eq!(doc.pages.len(), 2);
}

#[test]
fn a_gradient_records_nothing() {
    let mut doc = PrintDocument::new(page());
    let mut tables = RecorderTables::default();
    let mut rec = ListRecorder::new(&mut doc, &mut tables);
    let gradient = Brush::Gradient(peniko::Gradient::default());
    rec.fill_path(&BezPath::new(), &gradient);
    rec.finish();
    assert_eq!(doc.pages, vec![Vec::new()]);
}

#[test]
fn a_colour_survives_the_packing() {
    let color = Color::from_rgba8(10, 20, 30, 40);
    assert_eq!(color_of(rgba_of(color)).to_rgba8(), color.to_rgba8());
}

/// A page keeps the size it was given until another one says
/// a new size, and a size said twice is written once.
#[test]
fn each_page_keeps_the_size_it_was_given() {
    let turned = PrintPage {
        width: page().height,
        height: page().width,
    };
    let mut doc = PrintDocument::default();
    for size in [page(), page(), turned, turned, page()] {
        doc.resize(size);
        doc.pages.push(Vec::new());
    }
    let read: Vec<_> = (0..5)
        .map(|at| doc.size_of(Pos::<PrintedPages>::new(at)))
        .collect();
    let sizes = [page(), page(), turned, turned, page()].map(Some);
    assert_eq!(read, sizes);
    assert_eq!(doc.sizes.len(), 2);
    assert_eq!(PrintDocument::default().size_of(Pos::ZERO), None);
}
