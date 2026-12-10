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
