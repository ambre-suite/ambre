use super::*;
use crate::message::{
    DisplayGeom, DisplayNode, DisplayViewport, ElementKind, ListItem, ListKind, ShapeKind, TextEdit,
};
use crate::ui::walk::{BoardView, StoredPictures};
use ambre_canvas::TextCache;
use ambre_core::hash::HashMap;
use ambre_core::id::{Element, Id};
use ambre_core::{Bounded, FontSize, OrderedStyle, TextAlign, Weight};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{DocumentWalk as _, Rect};

const BOX: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

fn letters(from: usize, to: usize) -> Span<Char> {
    Span::new(Pos::<Char>::from_usize(from), Pos::<Char>::from_usize(to))
}

/// What the walk draws of a rectangle of `style` that holds `body`.
fn drawn(body: Body, style: ElementStyle) -> Vec<DrawOp> {
    let mut font_cx = crate::ui::render::tests::shipped_fonts();
    let mut text_cache = TextCache::new();
    let mut surface = RecordingSurface::new();
    let viewport = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: crate::ui::grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Element(DisplayElement {
            id: Id::<Element>::from_text("e".to_owned()),
            kind: ElementKind::Shape(ShapeKind::Rect),
            transform: Affine::IDENTITY,
            bounds: BOX,
            locked: crate::message::LockState::Unlocked,
            style,
            geom: DisplayGeom::Rect(body),
            link: None,
            frame: None,
            group: None,
            laid: None,
            placed_by: Default::default(),
        })],
    };
    let view = BoardView {
        viewport: &viewport,
        palette: &ambre_canvas::theme::LIGHT,
        images: &HashMap::default(),
        files: &StoredPictures::default(),
        charts: &crate::ui::walk::ChartLayouts::default(),
        anim: &HashMap::default(),
        muted_body: None,
        muted_caption: None,
    };
    BoardWalk {
        font_cx: &mut font_cx,
        text_cache: &mut text_cache,
    }
    .walk(&view, BOX, &mut surface);
    surface.ops().to_vec()
}

/// A style of a known size and ink.
fn style() -> ElementStyle {
    let mut style = ElementStyle::default();
    style.font.size = crate::message::FontSizeChoice::picked(FontSize::new(20.0));
    style
}

/// The start of each run of glyphs, and its ink.
fn runs(ops: &[DrawOp]) -> Vec<(Point, Color)> {
    ops.iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                transform,
                color: Some(ink),
                ..
            } => Some((transform.translation().to_point(), *ink)),
            _ => None,
        })
        .collect()
}

/// The number of rules drawn under or through the letters.
fn rules(ops: &[DrawOp]) -> usize {
    ops.iter()
        .filter(|op| matches!(op, DrawOp::StrokeLine { .. }))
        .count()
}

fn list(text: &str, kind: ListKind) -> Body {
    let mut body = Body::from(text);
    body.realign(letters(0, text.chars().count()), |look| {
        look.list = Some(ListItem {
            kind,
            level: Bounded::new(0).expect("the first level"),
        });
    });
    body
}

/// `TOILE-UI-501`: each run is drawn in its own ink, and only the run that
/// asks for a rule gets one.
#[test]
fn a_run_is_drawn_in_its_own_ink_and_rules() {
    let red = Rgba::from_channels(200, 0, 0, 255);
    let mut body = Body::from("one two three");
    let plain = drawn(body.clone(), style());
    assert_eq!(runs(&plain).len(), 1);
    let (_, base) = runs(&plain)[0];

    body.restyle(letters(4, 7), |look| {
        look.ink = Some(red);
        look.underline = Some(ambre_core::Underline::Underlined);
    });
    let ops = drawn(body, style());
    let inks: Vec<Color> = runs(&ops).into_iter().map(|(_, ink)| ink).collect();
    assert_eq!(
        inks,
        [base, style_color(red, style().opacity), base],
        "the middle run alone is red"
    );
    assert_eq!(rules(&ops), rules(&plain) + 1);
}

/// `TOILE-UI-501`: a run can turn off what its element sets.
#[test]
fn a_run_turns_off_the_rule_of_its_element() {
    let mut style = style();
    style.font.underline = ambre_core::Underline::Underlined;
    let plain = rules(&drawn("one two".into(), style.clone()));
    let mut body = Body::from("one two");
    body.restyle(letters(0, 7), |look| {
        look.underline = Some(ambre_core::Underline::Plain);
    });
    assert_eq!(rules(&drawn(body, style)) + 1, plain);
}

/// `TOILE-UI-501`: a bold run of a plain element, and a plain run of a bold
/// one, each state their own weight. A run that sets a size states it.
#[test]
fn a_run_states_its_weight_and_its_size() {
    let mut body = Body::from("one two");
    body.restyle(letters(4, 7), |look| {
        look.weight = Some(Weight::Bold);
        look.size = FontSize::new(40.0);
    });
    let spans = body_spans(TextHost::Text, &body, &style(), Px::new(20.0));
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].weight, None);
    assert_eq!(spans[0].size, None);
    assert!(spans[1].weight.is_some());
    let size = FontSize::new(40.0).map(|size| {
        let size: Px<Doc> = size.to_px();
        hundredths(size)
    });
    assert_eq!(spans[1].size, size);
}

/// `TOILE-UI-503`: a paragraph is set as it says, else as the style says,
/// else as its host does. A shape centres its text.
#[test]
fn a_paragraph_is_aligned_as_it_says_and_else_as_its_element() {
    let left_of = |align: Option<TextAlign>, own: Option<TextAlign>| {
        let mut style = style();
        style.align = align;
        let mut body = Body::from("one");
        body.realign(letters(0, 0), |look| look.align = own);
        runs(&drawn(body, style))[0].0.x
    };
    let centred = left_of(None, None);
    let start = left_of(Some(TextAlign::Left), None);
    let end = left_of(Some(TextAlign::Right), None);
    assert!(start < centred && centred < end);
    assert_eq!(left_of(None, Some(TextAlign::Right)), end);
    assert_eq!(
        left_of(Some(TextAlign::Right), Some(TextAlign::Left)),
        start
    );
}

/// `TOILE-UI-504`: a body stands at the top, in the middle or at the bottom
/// of its box. An unset place is the one of its host.
#[test]
fn a_body_stands_where_its_style_says() {
    let top_of = |place| {
        let mut style = style();
        style.place = place;
        runs(&drawn("one".into(), style))[0].0.y
    };
    let middle = top_of(Some(CellVAlign::Middle));
    assert!(top_of(Some(CellVAlign::Top)) < middle);
    assert!(middle < top_of(Some(CellVAlign::Bottom)));
    assert_eq!(top_of(None), middle, "a label is centred down its box");
    let drop = |place| body_drop(TextHost::Text, place, Px::<Board>::new(10.0), Px::new(30.0));
    assert_eq!(
        drop(Some(CellVAlign::Bottom)).get(),
        0.0,
        "an overflow starts at the top"
    );
    assert_eq!(drop(None).get(), 0.0);
}

/// `TOILE-UI-506`: each item of a list is drawn with its marker on its first
/// line. The marker stands left of the text.
#[test]
fn an_item_is_drawn_with_its_marker_beside_it() {
    let mut style = style();
    style.align = Some(TextAlign::Left);
    let plain = runs(&drawn("one\ntwo".into(), style.clone()));
    let kinds = [ListKind::Bullet, ListKind::Ordered(OrderedStyle::Decimal)];
    for kind in kinds {
        let found = runs(&drawn(list("one\ntwo", kind), style.clone()));
        // The walk draws the two lines first, then the markers.
        let (lines, markers) = found.split_at(2);
        for line in lines {
            let marker = markers
                .iter()
                .find(|marker| (line.0.y - marker.0.y).abs() < 0.01)
                .expect("a marker on the baseline of each item");
            assert!(marker.0.x < line.0.x, "left of the text");
            assert!(marker.0.x >= plain[0].0.x - 0.01, "inside the box");
            assert!(line.0.x > plain[0].0.x, "the text moved right");
        }
    }
}

/// `TOILE-UI-506`: an item with no letter yet has its marker, so a person who
/// opens a line sees the list go on.
#[test]
fn an_empty_item_has_its_marker() {
    let mut body = list("one\n", ListKind::Bullet);
    body.realign(letters(4, 4), |look| {
        TextEdit::List(Some(ListKind::Bullet)).on_paragraph(look);
    });
    assert_eq!(runs(&drawn(body, style())).len(), 3);
}

/// `TOILE-UI-512`: the last item of a text, left with no letter, loses its
/// marker when the editor closes. The lines above keep their place, even in a
/// text that stands at the bottom of its box.
#[test]
fn an_empty_last_item_leaves_the_lines_where_they_were() {
    let mut open = Body::from("milk\n");
    open.realign(letters(0, 5), |look| {
        look.list = Some(ListItem {
            kind: ListKind::Bullet,
            level: Bounded::MIN,
        });
    });
    open.realign(letters(5, 5), |look| {
        TextEdit::List(Some(ListKind::Bullet)).on_paragraph(look);
    });
    let mut closed = open.clone();
    closed.drop_unheld();
    assert_ne!(open, closed, "the empty item loses its look");
    let style = ElementStyle {
        place: Some(CellVAlign::Bottom),
        ..style()
    };
    let (open, closed) = (drawn(open, style.clone()), drawn(closed, style));
    let (open, closed) = (runs(&open), runs(&closed));
    assert_eq!(open.len(), closed.len() + 1, "one marker goes");
    let highest =
        |runs: &[(Point, Color)]| runs.iter().map(|(at, _)| at.y).fold(f64::MAX, f64::min);
    assert_eq!(highest(&open), highest(&closed));
    assert!(closed.iter().all(|run| open.contains(run)));
}
