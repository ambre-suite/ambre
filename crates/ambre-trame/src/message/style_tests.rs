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

/// A cell with no stored alignment sits at the bottom. A stored `Middle`
/// keeps its byte, so an existing document reads as it was written
/// (`TRAME-326`).
#[test]
fn a_cell_with_no_stored_alignment_sits_at_the_bottom() {
    use super::VAlign;
    assert_eq!(CellStyle::default().v_align, VAlign::Bottom);
    let bytes = |v: VAlign| postcard::to_allocvec(&v).expect("encodes");
    assert_eq!(bytes(VAlign::Top), [0]);
    assert_eq!(bytes(VAlign::Middle), [1]);
    assert_eq!(bytes(VAlign::Bottom), [2]);
    let read = postcard::from_bytes::<VAlign>(&[1]).expect("decodes");
    assert_eq!(read, VAlign::Middle);
}
