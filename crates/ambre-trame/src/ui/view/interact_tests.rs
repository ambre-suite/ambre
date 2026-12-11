use super::fit_column_width;
use ambre_canvas::TextCache;
use ambre_draw::FontContext;

/// A column with content is sized from it; an empty one takes the default
/// width (`trame-resize`).
#[test]
fn a_column_fit_sizes_from_content_or_defaults_when_empty() {
    let (mut font_cx, mut cache) = (FontContext::new(), TextCache::new());
    let empty = fit_column_width(&[], &mut font_cx, &mut cache);
    assert_eq!(empty, crate::ui::grid::COL_WIDTH);
    let blank = crate::DisplayCell::default();
    assert_eq!(
        fit_column_width(&[blank], &mut font_cx, &mut cache),
        empty,
        "a blank measures nothing"
    );
    let cell = crate::DisplayCell {
        text: "content".to_owned(),
        ..Default::default()
    };
    let sized = fit_column_width(&[cell], &mut font_cx, &mut cache);
    assert!(sized >= crate::ui::grid::MIN_COL_WIDTH);
    assert_ne!(sized, empty, "content is measured, not defaulted");
}
