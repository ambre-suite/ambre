// ambre-trame/src/render/tests.rs
// Renderer unit tests (moved verbatim out of render.rs).

use super::content::{Under, bar_ground, rgb};
use super::*;
use crate::logic::test_support::at;
use ambre_canvas::{TextCache, Theme};
use ambre_core::Rgb;
use ambre_core::index::{Delta, Len, Pos};
use ambre_core::{Doc, Px, Surface};
use ambre_draw::FontContext;
use ambre_draw::testing::{DrawOp, RecordingSurface};

/// A shared empty column-width map for uniform-layout fixtures.
fn empty_widths() -> &'static crate::logic::hash::HashMap<Pos<Col>, ambre_core::Px<ambre_core::Doc>>
{
    use std::sync::OnceLock;
    static EMPTY: OnceLock<crate::logic::hash::HashMap<Pos<Col>, ambre_core::Px<ambre_core::Doc>>> =
        OnceLock::new();
    EMPTY.get_or_init(crate::logic::hash::HashMap::default)
}

/// A shared empty row-height map for uniform-layout fixtures.
fn empty_heights() -> &'static crate::logic::hash::HashMap<Pos<Row>, ambre_core::Px<ambre_core::Doc>>
{
    use std::sync::OnceLock;
    static EMPTY: OnceLock<crate::logic::hash::HashMap<Pos<Row>, ambre_core::Px<ambre_core::Doc>>> =
        OnceLock::new();
    EMPTY.get_or_init(crate::logic::hash::HashMap::default)
}

/// 800x600 surface, uniform 80x20 cells, 50x24 headers, origin at (0,0).
fn layout() -> GridLayout<'static> {
    GridLayout {
        hidden_rows: &[],
        header_width: Px::<Surface>::new(50.0),
        header_height: Px::<Surface>::new(24.0),
        top: Px::<Surface>::ZERO,
        col_width: ambre_core::Px::<ambre_core::Doc>::new(80.0),
        row_height: ambre_core::Px::<ambre_core::Doc>::new(20.0),
        col_widths: empty_widths(),
        row_heights: empty_heights(),
        origin_col: Pos::<Col>::new(0),
        origin_row: Pos::<Row>::new(0),
        frozen_rows: Len::<Row>::ZERO,
        frozen_cols: Len::<Col>::ZERO,
        width: Px::<Surface>::new(800.0),
        height: Px::<Surface>::new(600.0),
        total_cols: Len::<Col>::new(1000),
        total_rows: Len::<Row>::new(100_000),
        zoom: ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0),
    }
}

fn harness() -> (RecordingSurface, FontContext, TextCache) {
    (
        RecordingSurface::new(),
        FontContext::new(),
        TextCache::new(),
    )
}

#[test]
fn cell_rect_maps_index_to_pixels() {
    let l = layout();
    let r = l.cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)));
    assert_eq!((r.x0, r.y0), (50.0, 24.0));
    let r = l.cell_rect(CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(1)));
    assert_eq!((r.x0, r.y0), (50.0 + 80.0, 24.0 + 2.0 * 20.0));
}

#[test]
fn variable_metrics_shift_cells_and_hit_test() {
    let mut l = layout();
    // Column 1 widened to 200, row 0 heightened to 50 (absolute keys).
    let cols = crate::logic::hash::HashMap::from_iter([(
        Pos::<Col>::new(1),
        ambre_core::Px::<ambre_core::Doc>::new(200.0),
    )]);
    let rows = crate::logic::hash::HashMap::from_iter([(
        Pos::<Row>::new(0),
        ambre_core::Px::<ambre_core::Doc>::new(50.0),
    )]);
    l.col_widths = &cols;
    l.row_heights = &rows;

    // col_w / row_h report the per-axis values, default elsewhere.
    assert_eq!(l.col_w(Pos::<Col>::new(1)), Px::<Surface>::new(200.0));
    assert_eq!(l.col_w(Pos::<Col>::new(2)), Px::<Surface>::new(80.0));
    assert_eq!(l.row_h(Pos::<Row>::new(0)), Px::<Surface>::new(50.0));
    assert_eq!(l.row_h(Pos::<Row>::new(1)), Px::<Surface>::new(20.0));

    // cell_rect: col 2 starts after the widened col 1; row 1 starts below the
    // tall row 0.
    let r = l.cell_rect(CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(2)));
    assert_eq!(r.x0, 50.0 + 80.0 + 200.0); // header + col0(80) + col1(200)
    assert_eq!(r.y0, 24.0 + 50.0); // header + row0(50)
    assert_eq!(r.x1 - r.x0, 80.0);
    assert_eq!(r.y1 - r.y0, 20.0);

    // col_at / row_at invert the mapping through the variable bands.
    let px = Px::<Surface>::new;
    assert_eq!(l.col_at(px(50.0 + 80.0 + 10.0)), Some(Pos::<Col>::new(1))); // inside the wide col 1
    assert_eq!(
        l.col_at(px(50.0 + 80.0 + 200.0 + 5.0)),
        Some(Pos::<Col>::new(2))
    );
    assert_eq!(l.row_at(px(24.0 + 25.0)), Some(Pos::<Row>::new(0))); // inside the tall row 0
    assert_eq!(l.row_at(px(24.0 + 50.0 + 5.0)), Some(Pos::<Row>::new(1)));
}

/// A coordinate that is not finite lies in no band. A NaN once walked every
/// column of the grid before it answered none.
#[test]
fn a_coordinate_that_is_not_finite_hits_no_line() {
    let l = layout();
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(l.col_at(Px::<Surface>::new(bad)), None);
        assert_eq!(l.row_at(Px::<Surface>::new(bad)), None);
    }
}

#[test]
fn cell_rect_collapses_over_hidden_rows() {
    let mut l = layout();
    // Rows 2 and 3 are filtered out (sorted slice).
    let hidden = [Pos::<Row>::new(2), Pos::<Row>::new(3)];
    l.hidden_rows = &hidden;
    assert!(
        l.is_hidden(Pos::<Row>::new(2))
            && l.is_hidden(Pos::<Row>::new(3))
            && !l.is_hidden(Pos::<Row>::new(4))
    );
    // Row 4 draws on the 3rd slot (rows 0,1 above; 2,3 collapsed).
    assert_eq!(l.visible_offset(Pos::<Row>::new(4)), Delta::<Row>::new(2));
    let r = l.cell_rect(CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(0)));
    assert_eq!(r.y0, 24.0 + 2.0 * 20.0);
    // Slot 2 maps back to absolute row 4, not row 2.
    assert_eq!(l.row_at_slot(Len::<Row>::new(2)), Some(Pos::<Row>::new(4)));
}

#[test]
fn cell_rect_accounts_for_scroll_origin() {
    let mut l = layout();
    l.origin_col = Pos::<Col>::new(3);
    l.origin_row = Pos::<Row>::new(5);
    // The origin cell sits at the content top-left.
    let r = l.cell_rect(CellPos::new(Pos::<Row>::new(5), Pos::<Col>::new(3)));
    assert_eq!((r.x0, r.y0), (50.0, 24.0));
}

#[test]
fn draw_cells_on_fills_each_and_counts_nonempty_text() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    let cells = vec![
        (at(0, 0), CellContent::plain("hi")),
        (at(1, 1), CellContent::plain("")),
    ];
    let drawn = draw_cells_on(
        &mut s,
        &l,
        palette,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
        cells,
        |_| true,
    );

    // Both cells get a content_bg fill...
    assert_eq!(
        s.count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == palette.content_bg))
            .get(),
        2,
    );
    // ...but only the non-empty one is counted.
    assert_eq!(drawn, ambre_core::Count::<ambre_canvas::CellsDrawn>::new(1));
    assert!(s.clips_balanced());
}

/// A cell that shows a web address draws its text underlined, and a cell
/// that shows anything else draws none (`TRAME-UI-216`).
#[test]
fn a_cell_that_shows_or_stores_a_web_address_draws_underlined() {
    let l = layout();
    let palette = Theme::Light.palette();
    let underlines = |text: &'static str, link: Option<&ambre_core::LinkUrl>| {
        let (mut s, mut fc, mut tc) = harness();
        draw_cells_on(
            &mut s,
            &l,
            palette,
            TextPen {
                font_cx: &mut fc,
                cache: &mut tc,
                pass: TextPass::WithText,
            },
            vec![(
                at(0, 0),
                CellContent {
                    link,
                    ..CellContent::plain(text)
                },
            )],
            |_| true,
        );
        s.count(|op| matches!(op, DrawOp::StrokeLine { .. })).get()
    };
    assert!(underlines(" https://ambre.dev ", None) > 0);
    assert_eq!(underlines("ambre.dev", None), 0);
    assert_eq!(underlines("javascript:alert(1)", None), 0);
    // A stored link draws its text underlined, and a stored address the
    // host opens not draws it plain.
    let web = ambre_core::LinkUrl::from("https://ambre.dev/report");
    let mail = ambre_core::LinkUrl::from("mailto:a@b.c");
    assert!(underlines("Q3 report", Some(&web)) > 0);
    assert_eq!(underlines("Q3 report", Some(&mail)), 0);
}

#[test]
fn spill_width_stops_at_first_non_empty_neighbour() {
    use super::cells::spill_width;
    let l = layout(); // col_width 80, 1000 cols

    // All neighbours empty: capped at `need`, not at the column boundary.
    let px = Px::<Surface>::new;
    let all_empty = |_: CellPos| true;
    assert_eq!(
        spill_width(
            &l,
            CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            Delta::<Col>::new(1),
            px(100.0),
            &all_empty
        ),
        px(100.0)
    );

    // Column 3 is occupied: spilling right from col 0 covers cols 1+2 (160px)
    // then stops, even though `need` asks for more.
    let occupied_3 = |at: CellPos| at.col != Pos::<Col>::new(3);
    assert_eq!(
        spill_width(
            &l,
            CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            Delta::<Col>::new(1),
            px(1000.0),
            &occupied_3
        ),
        px(160.0)
    );

    // Spilling left from col 5 with col 3 occupied covers cols 4 only (80px).
    assert_eq!(
        spill_width(
            &l,
            CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(5)),
            Delta::<Col>::new(-1),
            px(1000.0),
            &occupied_3
        ),
        px(80.0)
    );

    // An immediately non-empty neighbour yields no spill (text clips to cell).
    assert_eq!(
        spill_width(&l, at(0, 0), Delta::<Col>::new(1), px(1000.0), &|_| false),
        Px::<Surface>::ZERO
    );

    // The grid edge bounds the leftward walk at column 0.
    assert_eq!(
        spill_width(
            &l,
            CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(1)),
            Delta::<Col>::new(-1),
            px(1000.0),
            &all_empty
        ),
        px(80.0)
    );
}

#[test]
fn draw_grid_lines_on_strokes_with_grid_color() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, _fc, _tc) = harness();

    draw_grid_lines_on(&mut s, &l, palette.grid_line, l.content_area());

    assert!(
        s.count(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == palette.grid_line))
            .get()
            > 0
    );
}

#[test]
fn col_headers_draw_bg_separator_and_active_tint() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    draw_col_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks {
            active: Some(Pos::<Col>::new(0)),
            ..StripMarks::default()
        },
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    // The full-width header strip.
    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_bg
        ))
        .get()
            >= 1
    );
    // The active-column tint.
    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_active
        ))
        .get()
            >= 1
    );
    // The bottom separator plus one per-column hairline: strictly more than the
    // single bottom line, proving the inter-column separators are drawn.
    assert!(
        s.count(|op| matches!(
            op, DrawOp::StrokeLine { color, .. } if *color == palette.header_border
        ))
        .get()
            >= 2
    );
    assert!(s.clips_balanced());
    // The head of the active column alone reads in the accent
    // (`TRAME-UI-213`).
    assert_eq!(
        s.count(|op| matches!(
            op, DrawOp::Glyphs { color: Some(c), .. } if *c == palette.selection
        ))
        .get(),
        1
    );
    assert!(
        s.count(|op| matches!(
            op, DrawOp::Glyphs { color: Some(c), .. } if *c == palette.header_text
        ))
        .get()
            >= 1
    );
}

#[test]
fn col_headers_draw_hover_tint() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    // Hover column 1 while column 0 is active: both tints must be present.
    draw_col_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks {
            active: Some(Pos::<Col>::new(0)),
            hover: Some(Pos::<Col>::new(1)),
            ..StripMarks::default()
        },
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_hover
        ))
        .get()
            >= 1
    );
}

#[test]
fn col_headers_skip_hover_tint_on_active_column() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    // Hover lands on the active column -> the active tint wins, no hover fill.
    draw_col_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks {
            active: Some(Pos::<Col>::new(0)),
            hover: Some(Pos::<Col>::new(0)),
            ..StripMarks::default()
        },
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    assert_eq!(
        s.count(
            |op| matches!(op, DrawOp::FillRect { color, .. } if *color == palette.header_hover)
        )
        .get(),
        0,
    );
}

#[test]
fn row_headers_draw_hover_tint() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    // Hover a non-active row -> hover tint present.
    draw_row_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks {
            hover: Some(Pos::<Row>::new(1)),
            ..StripMarks::default()
        },
        CornerHover::Plain,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_hover
        ))
        .get()
            >= 1
    );
}

#[test]
fn row_headers_draw_corner_hover_tint() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    // Hovering the top-left corner tints it with header_hover.
    draw_row_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks::default(),
        CornerHover::Hovered,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_hover
        ))
        .get()
            >= 1
    );
}

#[test]
fn row_headers_draw_per_row_separators() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    draw_row_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks::default(),
        CornerHover::Plain,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    // The right separator plus one per-row hairline: strictly more than the
    // single right line, proving the inter-row separators are drawn.
    assert!(
        s.count(|op| matches!(
            op, DrawOp::StrokeLine { color, .. } if *color == palette.header_border
        ))
        .get()
            >= 2
    );
    assert!(s.clips_balanced());
}

#[test]
fn row_headers_skip_tint_when_inactive() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    // No active row -> no header_active fill, just bg + separator.
    draw_row_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks::default(),
        CornerHover::Plain,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    assert_eq!(
        s.count(
            |op| matches!(op, DrawOp::FillRect { color, .. } if *color == palette.header_active)
        )
        .get(),
        0,
    );
    assert!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, .. } if *color == palette.header_bg
        ))
        .get()
            >= 1
    );
    assert!(s.clips_balanced());
}

#[test]
fn row_headers_draw_active_tint() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();

    draw_row_headers_on(
        &mut s,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks {
            active: Some(Pos::<Row>::new(2)),
            ..StripMarks::default()
        },
        CornerHover::Plain,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );

    // One tint, over the band of row 2 alone.
    let top = l.row_top(Pos::<Row>::new(2)).get();
    assert_eq!(
        s.count(|op| matches!(
            op, DrawOp::FillRect { color, rect, .. }
                if *color == palette.header_active && rect.y0 == top && rect.y1 == top + 20.0
        ))
        .get(),
        1,
    );
    assert!(s.clips_balanced());
}

/// The advance of `label` shaped alone at the header size, start-aligned.
fn header_label_width(fc: &mut FontContext, label: &str) -> f64 {
    let mut cache = TextCache::new();
    let lyt = cache.get_or_build(
        fc,
        label,
        ambre_canvas::Look::body(
            HEADER_SIZE.zoomed(layout().zoom),
            Px::<ambre_core::View>::new(1000.0),
        ),
    );
    f64::from(lyt.width())
}

/// The left edge of each glyph run a recording holds, in draw order.
fn run_lefts(s: &RecordingSurface) -> Vec<f64> {
    s.ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs { transform, .. } => Some(transform.translation().x),
            _ => None,
        })
        .collect()
}

/// `TRAME-UI-209`: a label sits centred in its header. The row number sits
/// across the strip and the column letter across its column, as the `th`
/// cells of the shared chrome mockup centre them.
#[test]
fn header_labels_sit_centred_in_their_headers() {
    let l = layout();
    let palette = Theme::Light.palette();
    let (mut rows, mut fc, mut tc) = harness();
    draw_row_headers_on(
        &mut rows,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks::default(),
        CornerHover::Plain,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );
    let lefts = run_lefts(&rows);
    // Rows 1 and 10: a label of one digit and of two digits.
    for (row, slot) in [(0_u32, 0_usize), (9, 9)] {
        let label = row_label(Pos::<Row>::new(row));
        let left = *lefts
            .get(slot)
            .expect("a glyph run per row, so a font was found");
        let centre = left + header_label_width(&mut fc, &label) / 2.0;
        let strip_centre = l.header_width.get() / 2.0;
        assert!(
            (centre - strip_centre).abs() < 0.5,
            "row {label}: centre {centre}, strip centre {strip_centre}"
        );
    }

    let mut cols = RecordingSurface::new();
    draw_col_headers_on(
        &mut cols,
        &l,
        palette,
        HeaderGround::Plain,
        StripMarks::default(),
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
    );
    let lefts = run_lefts(&cols);
    for (col, slot) in [(0_u32, 0_usize), (3, 3)] {
        let at = Pos::<Col>::new(col);
        let label = col_label(at);
        let left = *lefts
            .get(slot)
            .expect("a glyph run per column, so a font was found");
        let centre = left + header_label_width(&mut fc, &label) / 2.0;
        let col_centre = l.col_left(at).get() + l.col_w(at).get() / 2.0;
        assert!(
            (centre - col_centre).abs() < 0.5,
            "column {label}: centre {centre}, column centre {col_centre}"
        );
    }
    assert!(rows.clips_balanced() && cols.clips_balanced());
}

#[test]
fn row_label_is_the_one_based_number() {
    assert_eq!(row_label(Pos::<Row>::new(0)), "1");
    assert_eq!(row_label(Pos::<Row>::new(9)), "10");
    assert_eq!(row_label(Pos::<Row>::new(u32::MAX)), "4294967296");
}

#[test]
fn col_label_matches_spreadsheet_convention() {
    assert_eq!(col_label(Pos::<Col>::new(0)), "A");
    assert_eq!(col_label(Pos::<Col>::new(25)), "Z");
    assert_eq!(col_label(Pos::<Col>::new(26)), "AA");
    assert_eq!(col_label(Pos::<Col>::new(701)), "ZZ");
    assert_eq!(col_label(Pos::<Col>::new(702)), "AAA");
}

/// Draw one cell at `(row, col)` with every neighbour empty, and return the ops.
fn draw_one(l: &GridLayout<'_>, row: u32, col: u32, content: CellContent<'_>) -> Vec<DrawOp> {
    let palette = Theme::Light.palette();
    let (mut s, mut fc, mut tc) = harness();
    let drawn = draw_cells_on(
        &mut s,
        l,
        palette,
        TextPen {
            font_cx: &mut fc,
            cache: &mut tc,
            pass: TextPass::WithText,
        },
        [(at(row, col), content)],
        |_| true,
    );
    assert_eq!(
        drawn,
        ambre_core::Count::<ambre_canvas::CellsDrawn>::new(1),
        "the cell has text, so it is drawn"
    );
    assert!(s.clips_balanced());
    s.ops().to_vec()
}

/// The one clip rect pushed by a draw. Panics if the text pushed none, so a
/// missing font fails loudly instead of passing over an empty stack.
fn the_clip(ops: &[DrawOp]) -> Rect {
    let clips: Vec<_> = ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::PushClip { rect } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(clips.len(), 1, "one clip, so the text was shaped: {ops:?}");
    clips[0]
}

const LONG: &str = "a line of text much wider than its own column";

#[test]
fn a_spill_runs_in_the_direction_of_the_alignment() {
    // `TRAME-UI-096`: left text spills right, right text spills left, centred
    // text spills both ways.
    let l = layout();
    let rect = l.cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(3)));
    let with = |h_align| {
        let mut c = CellContent::plain(LONG);
        c.h_align = h_align;
        the_clip(&draw_one(&l, 0, 3, c))
    };
    let left = with(crate::message::CellHAlign::Left);
    assert_eq!(left.x0, rect.x0);
    assert!(left.x1 > rect.x1);
    let right = with(crate::message::CellHAlign::Right);
    assert!(right.x0 < rect.x0);
    assert_eq!(right.x1, rect.x1);
    let center = with(crate::message::CellHAlign::Centre);
    assert!(center.x0 < rect.x0 && center.x1 > rect.x1);
    for clip in [left, right, center] {
        assert_eq!(
            (clip.y0, clip.y1),
            (rect.y0, rect.y1),
            "a spill is horizontal"
        );
    }
}

#[test]
fn a_wrapped_cell_is_cut_at_its_own_box() {
    // `TRAME-UI-097`: wrap takes the cell out of the spill and clips it.
    let l = layout();
    let mut c = CellContent::plain(LONG);
    c.wrap = ambre_core::Wrapping::Wrap;
    let ops = draw_one(&l, 0, 3, c);
    assert_eq!(
        the_clip(&ops),
        l.cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(3)))
    );
}

#[test]
fn a_clipped_cell_is_cut_at_its_own_box_with_no_ellipsis() {
    // `TRAME-UI-211`: clip takes the cell out of the spill, beside empty or
    // full neighbours. The whole line draws, cut at the cell's edge, with no
    // ellipsis.
    let l = layout();
    let palette = Theme::Light.palette();
    let draw = |wrap, is_empty: fn(CellPos) -> bool| {
        let (mut s, mut fc, mut tc) = harness();
        let mut c = CellContent::plain(LONG);
        c.wrap = wrap;
        draw_cells_on(
            &mut s,
            &l,
            palette,
            TextPen {
                font_cx: &mut fc,
                cache: &mut tc,
                pass: TextPass::WithText,
            },
            [(at(0, 3), c)],
            is_empty,
        );
        assert!(s.clips_balanced());
        s.ops().to_vec()
    };
    let glyphs = |ops: &[DrawOp]| {
        ops.iter()
            .map(|op| match op {
                DrawOp::Glyphs { glyph_count, .. } => glyph_count.get(),
                _ => 0,
            })
            .sum::<u32>()
    };
    let whole = glyphs(&draw(ambre_core::Wrapping::Overflow, |_| true));
    for is_empty in [(|_| true) as fn(CellPos) -> bool, |_| false] {
        let ops = draw(ambre_core::Wrapping::Clip, is_empty);
        assert_eq!(the_clip(&ops), l.cell_rect(at(0, 3)), "no spill");
        assert_eq!(glyphs(&ops), whole, "the whole line, with no ellipsis");
    }
}

#[test]
fn text_taller_than_its_row_is_cut_at_the_row() {
    // `TRAME-UI-098`: newlines push the text below the row, and the clip is the
    // cell's own rect, so nothing paints over the row below.
    let l = layout();
    let ops = draw_one(&l, 0, 0, CellContent::plain("a\nb\nc\nd"));
    assert_eq!(
        the_clip(&ops),
        l.cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)))
    );
}

#[test]
fn a_vertical_alignment_never_lifts_text_above_the_top() {
    // `TRAME-UI-099`: text taller than the box sits at the top for every align.
    use super::content::{TextFit, cell_v_offset};
    use crate::message::CellVAlign;
    let fit = |box_h: f64, text_h: f64| TextFit {
        box_height: Px::<Surface>::new(box_h),
        text_height: Px::<Surface>::new(text_h),
    };
    for v in [CellVAlign::Top, CellVAlign::Middle, CellVAlign::Bottom] {
        assert_eq!(
            cell_v_offset(v, fit(20.0, 50.0)),
            Px::<Surface>::ZERO,
            "{v:?}"
        );
        assert!(
            cell_v_offset(v, fit(20.0, 10.0)) >= Px::<Surface>::ZERO,
            "{v:?}"
        );
    }
    assert_eq!(
        cell_v_offset(CellVAlign::Bottom, fit(20.0, 10.0)),
        Px::<Surface>::new(10.0)
    );
}

#[test]
fn glyphs_scale_with_the_zoom() {
    // `TRAME-UI-100`: the baseline drop from the cell top is a font metric, so
    // it is four times larger at a zoom of four.
    let drop = |zoom: f64| {
        let mut l = layout();
        l.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(zoom);
        let top = l
            .cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)))
            .y0;
        let mut c = CellContent::plain("Ag");
        c.v_align = crate::message::CellVAlign::Top;
        let ops = draw_one(&l, 0, 0, c);
        let y = ops
            .iter()
            .find_map(|op| match op {
                DrawOp::Glyphs { transform, .. } => Some(transform.translation().y),
                _ => None,
            })
            .expect("a glyph run, so a font was found");
        y - top
    };
    let (one, four) = (drop(1.0), drop(4.0));
    assert!(one > 0.0);
    // Line metrics round to whole pixels, so the ratio is near four, not exact.
    let ratio = four / one;
    assert!((3.5..4.5).contains(&ratio), "zoom 1: {one}, zoom 4: {four}");
}

/// `TRAME-UI-347`: a bar lies between its two fractions of the cell, over the
/// fill and under the text. One of no width draws nothing.
#[test]
fn a_bar_lies_over_the_fill_and_under_the_text() {
    let l = layout();
    let share = |n| ambre_core::Bounded::<ambre_core::UnitFraction>::new(n).expect("a share");
    let blue = Rgb::from_bits(0x63_8E_C6);
    let mut c = CellContent::plain("12");
    c.bar = Some(crate::message::CellBar {
        from: share(0.25),
        to: share(0.75),
        color: blue,
    });
    let fills = |ops: &[DrawOp]| -> Vec<Rect> {
        ops.iter()
            .filter_map(|op| match op {
                DrawOp::FillRect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect()
    };
    let ops = draw_one(&l, 0, 0, c);
    // The cell is 80 by 20 at (50, 24), and the bar keeps 2 px from its edges.
    let bar = Rect::new(52.0 + 19.0, 26.0, 52.0 + 57.0, 42.0);
    assert_eq!(fills(&ops), [l.cell_rect(at(0, 0)), bar]);
    let last_fill = ops
        .iter()
        .rposition(|op| matches!(op, DrawOp::FillRect { .. }));
    let text = ops
        .iter()
        .position(|op| matches!(op, DrawOp::Glyphs { .. }));
    assert!(text.is_some() && last_fill < text, "the text comes last");
    c.bar = c.bar.map(|bar| crate::message::CellBar {
        to: bar.from,
        ..bar
    });
    assert_eq!(fills(&draw_one(&l, 0, 0, c)).len(), 1);
}

/// `TRAME-UI-350`: the text of a cell reads over its bar, in either theme and
/// whatever the colour of the bar.
#[test]
fn a_text_reads_over_its_bar() {
    let of = |c: Color| {
        let c = c.to_rgba8();
        Rgb::from_channels(c.r, c.g, c.b)
    };
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let palette = theme.palette();
        let under = Under {
            fill: palette.content_bg,
            ink: palette.cell_text,
        };
        for bar in [0xA9_D8_B5, 0x63_8E_C6, 0xFF_FF_FF, 0x00_00_00, 0xF8_69_6B] {
            let drawn = of(bar_ground(Rgb::from_bits(bar), under));
            let contrast = drawn.contrast(of(under.ink));
            assert!(contrast >= 4.5, "{theme:?}, {bar:06x}: {contrast}");
        }
    }
}

/// The colour of the first text drawn among `ops`.
fn ink_of(ops: &[DrawOp]) -> Rgb {
    ops.iter()
        .find_map(|op| match op {
            DrawOp::Glyphs { color, .. } => *color,
            _ => None,
        })
        .map(|c| {
            let c = c.to_rgba8();
            Rgb::from_channels(c.r, c.g, c.b)
        })
        .expect("the text is drawn")
}

/// `content` drawn as a cell, then as a merged block, in `theme`.
fn both_ways(theme: Theme, content: CellContent<'_>) -> [Vec<DrawOp>; 2] {
    let l = layout();
    let palette = theme.palette();
    let (mut s, mut fc, mut tc) = harness();
    let pen = TextPen {
        font_cx: &mut fc,
        cache: &mut tc,
        pass: TextPass::WithText,
    };
    draw_cells_on(&mut s, &l, palette, pen, [(at(0, 0), content)], |_| true);
    let cell = s.ops().to_vec();
    let (mut s, mut fc, mut tc) = harness();
    let pen = TextPen {
        font_cx: &mut fc,
        cache: &mut tc,
        pass: TextPass::WithText,
    };
    let span = crate::CellRect::spanning(at(0, 0), at(1, 1)).extent();
    draw_merges_on(&mut s, &l, palette, pen, [(at(0, 0), span, content)]);
    [cell, s.ops().to_vec()]
}

/// `TRAME-UI-348`: a text that names no colour reads over the fill of its cell
/// in either theme, and one that names a colour keeps it.
#[test]
fn a_text_reads_over_the_fill_of_its_cell() {
    let fills = [
        0xF3_B7_A8, 0xFF_F2_CC, 0xFF_FF_FF, 0x1F_1F_1F, 0x00_00_00, 0x76_76_76, 0xC0_00_00,
    ];
    for theme in [Theme::Light, Theme::Dark] {
        for fill in fills.map(Rgb::from_bits) {
            let mut content = CellContent::plain("12");
            content.bg = Some(fill);
            for ops in both_ways(theme, content) {
                let contrast = ink_of(&ops).contrast(fill);
                assert!(contrast >= 4.5, "{theme:?}, {fill}: {contrast}");
            }
            content.fg = Some(fill);
            for ops in both_ways(theme, content) {
                assert_eq!(ink_of(&ops), fill, "a colour picked stays");
            }
        }
    }
}

/// `TRAME-UI-350`: over a fill and a bar at once, the text of a cell that names
/// no colour reads on both.
#[test]
fn a_text_reads_over_a_fill_and_its_bar() {
    let colours = [
        0xF3_B7_A8, 0xFF_FF_FF, 0x1F_1F_1F, 0x00_00_00, 0x76_76_76, 0xC0_00_00,
    ];
    for theme in [Theme::Light, Theme::Dark] {
        for fill in colours.map(Rgb::from_bits) {
            for bar in colours.map(Rgb::from_bits) {
                let mut content = CellContent::plain("12");
                content.bg = Some(fill);
                let ink = ink_of(&both_ways(theme, content)[0]);
                let under = Under {
                    fill: rgb(fill),
                    ink: rgb(ink),
                };
                let ground = bar_ground(bar, under).to_rgba8();
                let ground = Rgb::from_channels(ground.r, ground.g, ground.b);
                let contrast = ground.contrast(ink);
                assert!(contrast >= 4.5, "{theme:?}, {fill}, {bar}: {contrast}");
            }
        }
    }
}

#[test]
fn a_fill_and_a_border_stop_at_the_cell_edge() {
    // `TRAME-UI-139`: the text spills, the fill does not. It takes the cell
    // rect and is emitted before the clip opens.
    let l = layout();
    let rect = l.cell_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(3)));
    let mut c = CellContent::plain(LONG);
    c.bg = Some(Rgb::from_bits(0x00ff_0000));
    let ops = draw_one(&l, 0, 3, c);
    assert!(the_clip(&ops).x1 > rect.x1, "the text spills");
    let fill = ops
        .iter()
        .position(|op| matches!(op, DrawOp::FillRect { .. }));
    let clip = ops
        .iter()
        .position(|op| matches!(op, DrawOp::PushClip { .. }));
    assert!(fill < clip);
    for op in &ops {
        if let DrawOp::FillRect { rect: r, .. } = op {
            assert_eq!(*r, rect);
        }
    }
    let edge = Some(crate::message::BorderPen {
        line: crate::message::BorderLine::Thick,
        colour: None,
    });
    c.borders = crate::message::Borders {
        top: edge,
        right: edge,
        bottom: edge,
        left: edge,
    };
    let mut s = RecordingSurface::new();
    draw_cell_borders_on(&mut s, [(rect, c)], Theme::Light.palette().cell_border);
    let lines = s.count(|op| {
        let DrawOp::StrokeLine { line, .. } = *op else {
            return false;
        };
        let inside = |p: ambre_draw::Point| {
            (rect.x0..=rect.x1).contains(&p.x) && (rect.y0..=rect.y1).contains(&p.y)
        };
        assert!(inside(line.p0) && inside(line.p1), "{op:?}");
        true
    });
    assert_eq!(lines.get(), 4);
}

#[test]
fn a_cell_size_in_points_lays_out_as_prose_lays_it_out() {
    // The bus carries points. Prose lays twelve points out at sixteen pixels
    // through `FontSize::to_px`, and a cell must not lay out twelve pixels.
    let twelve = ambre_core::FontSize::from_whole_points(12);
    assert_eq!(cell_font_size(Some(twelve)), twelve.to_px());
    assert_eq!(cell_font_size(Some(twelve)), Px::<Doc>::new(16.0));
    // A cell with no size keeps the body default, which is its points laid out.
    assert_eq!(cell_font_size(None), BODY_SIZE);
    assert_eq!(BODY_FONT.to_px(), BODY_SIZE);
}

/// A cell with no size draws at 11 points, the `Noto Sans 11` of the
/// mockup's panel (`TRAME-327`).
#[test]
fn a_cell_with_no_size_draws_at_eleven_points() {
    assert_eq!(BODY_FONT, ambre_core::FontSize::from_whole_points(11));
    assert_eq!(
        cell_font_size(None),
        ambre_core::FontSize::from_whole_points(11).to_px()
    );
}

/// `TRAME-UI-197`: a row never resized takes the line of the shipped body
/// font at the 11 point default, and 3 px above and below it. The line is
/// read from the font file itself, so a new default font moves the row.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_default_row_is_the_line_of_the_default_font_and_its_padding() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let font = std::fs::read(path).expect("the shipped body font reads");
    let be16 = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let table = |tag: &[u8; 4]| {
        (0..usize::from(be16(4)))
            .map(|i| 12 + 16 * i)
            .find(|rec| &font[*rec..*rec + 4] == tag)
            .map(|rec| {
                u32::from_be_bytes([font[rec + 8], font[rec + 9], font[rec + 10], font[rec + 11]])
                    as usize
            })
            .expect("the table exists")
    };
    let (head, hhea) = (table(b"head"), table(b"hhea"));
    let em = f32::from(be16(head + 18));
    let ascent = f32::from(be16(hhea + 4) as i16);
    let descent = f32::from(be16(hhea + 6) as i16);
    let gap = f32::from(be16(hhea + 8) as i16);
    let line = BODY_SIZE.get() * (ascent - descent + gap) / em;
    assert!((crate::BODY_LINE.get() - line).abs() < 0.01, "{line}");
    assert_eq!(crate::ROW_HEIGHT.get(), (line + 6.0).round());
    assert_eq!(crate::ROW_HEIGHT.get(), 26.0, "the row of the mockup");
}

/// A cell's words, drawn by the screen's own cell walk and written through
/// the converter module, read back as characters (`PDF-005`).
///
/// One cell is set in the shipped serif, which ligates "ffi", and one carries
/// a combining acute. An independent extractor reads the written file, so a
/// page of shapes alone reads back empty. The converter and the extractor
/// are host dev-dependencies.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_cell_written_to_pdf_reads_back_as_its_characters() {
    use ambre_convert::{Conversion, Converted, Converter};
    use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
    let mut document = PrintDocument::new(PrintPage {
        width: ambre_core::PrintLength::new(800.0),
        height: ambre_core::PrintLength::new(600.0),
    });
    let mut tables = RecorderTables::default();
    let mut recorder = ListRecorder::new(&mut document, &mut tables);
    let serif = ambre_core::FontFamily::Serif;
    let mut ligated = CellContent::plain("office");
    ligated.font = Some(&serif);
    let cells = vec![
        (at(0, 0), CellContent::plain("Revenue")),
        (at(1, 0), ligated),
        (at(2, 0), CellContent::plain("cafe\u{301}")),
    ];
    let mut font_cx = ambre_draw::testing::shipped_font_context();
    let mut cache = TextCache::new();
    // The rows take the grid's own height. The 20 px rows of the shared
    // layout set the lines of the body size too close. A text reader then
    // joins them into one line.
    let grid = GridLayout {
        row_height: crate::ROW_HEIGHT,
        ..layout()
    };
    draw_cells_on(
        &mut recorder,
        &grid,
        Theme::Light.palette(),
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        cells,
        |_| true,
    );
    recorder.finish();
    let converter = Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let Ok(Converted::File(bytes)) = converter.convert(&Conversion::WritePdf {
        document: Box::new(document),
    }) else {
        panic!("the page writes");
    };
    let read = pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads");
    let words: Vec<&str> = read.split_whitespace().collect();
    assert_eq!(words, ["Revenue", "office", "cafe\u{301}"]);
}

#[test]
fn a_cut_head_is_the_longest_that_fits_with_its_ellipsis() {
    // `TRAME-UI-204`: the head that the ellipsis follows is the longest one
    // that fits the room, and a room too narrow holds the ellipsis alone.
    use super::cells::cut_to_room;
    let ten_a_char = |t: &str| Px::<Surface>::new(10.0 * t.chars().count() as f64);
    let cut = |text: &str, room: f64| cut_to_room(text, Px::<Surface>::new(room), ten_a_char);
    assert_eq!(cut("Communication", 90.0).text, "Communic\u{2026}");
    assert_eq!(cut("Communication", 90.0).width, Px::<Surface>::new(90.0));
    assert_eq!(cut("Communication", 99.0).text, "Communic\u{2026}");
    assert_eq!(cut("abc", 5.0).text, "\u{2026}");
    // A head never splits a character.
    assert_eq!(cut("\u{e9}t\u{e9}s", 30.0).text, "\u{e9}t\u{2026}");
}

#[test]
fn a_line_cut_by_a_neighbour_draws_its_head_and_an_ellipsis() {
    // `TRAME-UI-204`: a neighbour that holds text stops the spill, and the
    // line draws fewer glyphs than it holds, its head and the ellipsis.
    let l = layout();
    let palette = Theme::Light.palette();
    let glyphs = |is_empty: fn(CellPos) -> bool| {
        let (mut s, mut fc, mut tc) = harness();
        draw_cells_on(
            &mut s,
            &l,
            palette,
            TextPen {
                font_cx: &mut fc,
                cache: &mut tc,
                pass: TextPass::WithText,
            },
            [(at(0, 3), CellContent::plain(LONG))],
            is_empty,
        );
        s.ops()
            .iter()
            .map(|op| match op {
                DrawOp::Glyphs { glyph_count, .. } => glyph_count.get(),
                _ => 0,
            })
            .sum::<u32>()
    };
    let spilled = glyphs(|_| true);
    let cut = glyphs(|_| false);
    assert!(cut > 1 && cut < spilled, "{cut} glyphs of {spilled}");
}

/// How many glyphs `ops` draw.
fn glyphs_of(ops: &[DrawOp]) -> u32 {
    ops.iter()
        .map(|op| match op {
            DrawOp::Glyphs { glyph_count, .. } => glyph_count.get(),
            _ => 0,
        })
        .sum()
}

/// The zooms the narrow-number tests draw at.
const ZOOMS: [f64; 4] = [0.5, 1.0, 1.5, 4.0];

/// The layout of the suite at `zoom`, its columns `width` wide.
fn layout_at(zoom: f64, width: f32) -> GridLayout<'static> {
    let mut l = layout();
    l.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(zoom);
    l.col_width = ambre_core::Px::<ambre_core::Doc>::new(width);
    l
}

/// `TRAME-UI-266`: beside empty neighbours, and whatever its wrapping, a
/// formatted number wider than its column draws marks inside its own cell,
/// at each zoom.
#[test]
fn a_number_too_wide_for_its_column_draws_marks_at_each_zoom() {
    use ambre_core::Wrapping;
    let text = "1,234,567,890.00";
    let mut counts = Vec::new();
    for zoom in ZOOMS {
        for wrap in [Wrapping::Overflow, Wrapping::Wrap, Wrapping::Clip] {
            let l = layout_at(zoom, 80.0);
            let mut c = CellContent::plain(text);
            c.wrap = wrap;
            c.overwide = crate::message::Overwide::Marks;
            let ops = draw_one(&l, 0, 3, c);
            assert!(
                !ops.iter().any(
                    |op| matches!(op, DrawOp::PushClip { rect } if *rect != l.cell_rect(at(0, 3)))
                ),
                "a number never spills"
            );
            counts.push(glyphs_of(&ops));
        }
    }
    let first = counts[0];
    assert!(
        (2..text.len() as u32).contains(&first),
        "marks, never the whole number: {first}"
    );
    // The marks a room holds may differ by one: the shaped size rounds.
    assert!(
        counts.iter().all(|&n| n.abs_diff(first) <= 1),
        "one row of marks at every zoom: {counts:?}"
    );
}

/// `TRAME-UI-270`: a column as wide as its number and the padding shows the
/// number whole, at each zoom.
#[test]
fn a_number_that_fits_its_column_draws_whole_at_each_zoom() {
    let text = "1234567.89";
    let (_, mut fc, mut tc) = harness();
    let look = ambre_canvas::Look::body(BODY_SIZE, Px::<Doc>::new(f32::MAX));
    let width = tc.get_or_build(&mut fc, text, look).width() + 2.0 * CELL_PAD_X.get();
    for zoom in ZOOMS {
        let mut c = CellContent::plain(text);
        c.overwide = crate::message::Overwide::Marks;
        let ops = draw_one(&layout_at(zoom, width), 0, 3, c);
        assert_eq!(glyphs_of(&ops), text.len() as u32, "at zoom {zoom}");
        // One column narrower by a digit, and no digit is left.
        let mut c = CellContent::plain(text);
        c.overwide = crate::message::Overwide::Marks;
        let ops = draw_one(&layout_at(zoom, width - 8.0), 0, 3, c);
        assert!(glyphs_of(&ops) < text.len() as u32, "at zoom {zoom}");
    }
}

/// `TRAME-UI-266`: the room of a merged block is its span, and a number the
/// span cannot hold draws marks too.
#[test]
fn a_number_too_wide_for_its_merged_block_draws_marks() {
    let text = "1,234,567,890,123,456,789.00";
    let glyphs = |cols: u32| {
        let l = layout();
        let (mut s, mut fc, mut tc) = harness();
        let mut c = CellContent::plain(text);
        c.overwide = crate::message::Overwide::Marks;
        c.wrap = ambre_core::Wrapping::Wrap;
        let span = MergeSpan {
            rows: Len::<Row>::ONE,
            cols: Len::<Col>::new(cols),
        };
        draw_merges_on(
            &mut s,
            &l,
            Theme::Light.palette(),
            TextPen {
                font_cx: &mut fc,
                cache: &mut tc,
                pass: TextPass::WithText,
            },
            [(at(0, 0), span, c)],
        );
        glyphs_of(s.ops())
    };
    assert_eq!(glyphs(8), text.len() as u32, "eight columns hold it");
    let marked = glyphs(2);
    assert!(marked > 2 && marked < text.len() as u32, "{marked} marks");
}

/// The row strip sizes itself with the digit advance of the shipped header
/// face (`TRAME-UI-198`). Each of the ten digits of Noto Sans, found through
/// its character map, advances `HEADER_DIGIT` at the header size.
#[test]
fn the_row_strip_digit_is_the_advance_of_the_header_face() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let font = std::fs::read(path).expect("the shipped body font reads");
    let be16 = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let be32 = |at: usize| {
        u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize
    };
    let table = |tag: &[u8; 4]| {
        (0..usize::from(be16(4)))
            .map(|i| 12 + 16 * i)
            .find(|rec| &font[*rec..*rec + 4] == tag)
            .map(|rec| be32(rec + 8))
            .expect("the table exists")
    };
    let (head, hhea, hmtx, cmap) = (
        table(b"head"),
        table(b"hhea"),
        table(b"hmtx"),
        table(b"cmap"),
    );
    let em = f32::from(be16(head + 18));
    let metrics = usize::from(be16(hhea + 34));
    // The Windows Unicode subtable, format 4: segments of code points.
    let sub = (0..usize::from(be16(cmap + 2)))
        .map(|i| cmap + 4 + 8 * i)
        .find(|rec| be16(*rec) == 3 && be16(*rec + 2) == 1)
        .map(|rec| cmap + be32(rec + 4))
        .expect("a Unicode BMP subtable");
    assert_eq!(be16(sub), 4, "a segment map");
    let segs = usize::from(be16(sub + 6)) / 2;
    let glyph = |c: u16| {
        let ends = sub + 14;
        let starts = ends + 2 * segs + 2;
        let deltas = starts + 2 * segs;
        let ranges = deltas + 2 * segs;
        let s = (0..segs)
            .find(|s| be16(ends + 2 * s) >= c)
            .expect("a segment");
        assert!(be16(starts + 2 * s) <= c, "the digit is mapped");
        let offset = usize::from(be16(ranges + 2 * s));
        let gid = if offset == 0 {
            c.wrapping_add(be16(deltas + 2 * s))
        } else {
            let at = ranges + 2 * s + offset + 2 * usize::from(c - be16(starts + 2 * s));
            be16(at).wrapping_add(be16(deltas + 2 * s))
        };
        usize::from(gid)
    };
    for digit in u16::from(b'0')..=u16::from(b'9') {
        let gid = glyph(digit).min(metrics - 1);
        let advance = HEADER_SIZE.get() * f32::from(be16(hmtx + 4 * gid)) / em;
        assert!(
            (crate::HEADER_DIGIT.get() - advance).abs() < 1e-4,
            "{digit}: {advance}"
        );
    }
}
