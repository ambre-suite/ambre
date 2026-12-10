use super::{CELL_FONT_SIZE_MAX, CellStyle, FontSize};

/// A cell size a peer stored past the cap reads as the cap, and a size
/// in range keeps its bytes (`CANVAS-088`).
#[test]
fn a_cell_size_past_the_cap_reads_as_the_cap() {
    let sized = |points| CellStyle {
        size: Some(FontSize::from_whole_points(points)),
        ..CellStyle::default()
    };
    let huge = postcard::to_allocvec(&sized(4000)).expect("encodes");
    let read = postcard::from_bytes::<CellStyle>(&huge).expect("decodes");
    assert_eq!(read.size, Some(CELL_FONT_SIZE_MAX));
    assert_eq!(CELL_FONT_SIZE_MAX.points(), 409.0);
    let twelve = postcard::to_allocvec(&sized(12)).expect("encodes");
    let read = postcard::from_bytes::<CellStyle>(&twelve).expect("decodes");
    assert_eq!(postcard::to_allocvec(&read).expect("encodes"), twelve);
}
