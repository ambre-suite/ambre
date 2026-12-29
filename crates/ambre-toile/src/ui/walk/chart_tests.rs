//! Tests of the painter of a chart: its place, its inks and its kept layouts.

use ambre_canvas::theme::{DARK, LIGHT};
use ambre_core::Validated;
use ambre_core::hash::HashMap;
use ambre_draw::DocumentWalk as _;
use ambre_draw::testing::{DrawOp, RecordingSurface};

use super::*;
use crate::logic::ToileState;
use crate::message::{ChartContent, DisplayElement, ElementKind, InitContent, ToileCommand};
use crate::ui::walk::{BoardView, BoardWalk, StoredPictures};
use ambre_chart::FileCell;

/// The chart a board of `cells` shows at `size`.
fn shared(cells: Vec<Vec<FileCell>>, size: kurbo::Size) -> SharedChart {
    let mut state = ToileState::new();
    state.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Chart,
        at: kurbo::Point::ZERO,
        size,
        content: InitContent::Chart(Box::new(ChartContent {
            cells,
            ..ChartContent::default()
        })),
        fill: None,
        correlate: None,
    });
    let nodes = state.debug_viewport().nodes;
    let [DisplayNode::Element(element)] = nodes.as_slice() else {
        panic!("one chart: {nodes:?}");
    };
    let DisplayGeom::Chart(chart) = &element.geom else {
        panic!("a chart: {element:?}");
    };
    chart.clone()
}

fn word_of(word: &str) -> Validated<ChartText> {
    Validated::new(word.to_owned())
}

fn word(word: &str) -> FileCell {
    FileCell::Text(word_of(word))
}

fn sales(name: &str, size: kurbo::Size) -> SharedChart {
    let number = |value| FileCell::Number(Bounded::new(value).expect("a finite number"));
    shared(
        vec![
            vec![FileCell::Empty, word(name)],
            vec![word(name), number(1.0)],
            vec![word("June"), number(2.0)],
        ],
        size,
    )
}

fn board(chart: &SharedChart, at: Rect, style: ElementStyle) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: crate::ui::grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Element(DisplayElement {
            id: id(),
            kind: ElementKind::Chart,
            transform: Affine::IDENTITY,
            bounds: at,
            locked: crate::message::LockState::Unlocked,
            style,
            geom: DisplayGeom::Chart(chart.clone()),
            link: None,
            frame: None,
            group: None,
            laid: None,
            placed_by: Default::default(),
        })],
    }
}

fn id() -> Id<Element> {
    Id::from_text("e".to_owned())
}

/// A view and what it needs to lay its charts out.
struct Rig {
    fonts: FontContext,
    cache: TextCache,
    charts: ChartLayouts,
}

impl Rig {
    fn new() -> Self {
        Self {
            fonts: crate::ui::render::tests::shipped_fonts(),
            cache: TextCache::new(),
            charts: ChartLayouts::default(),
        }
    }

    fn refresh(&mut self, viewport: &DisplayViewport) {
        let still = HashMap::default();
        self.charts
            .refresh(viewport, &still, &mut self.fonts, &mut self.cache);
    }

    fn paint(&mut self, viewport: &DisplayViewport, palette: &Palette) -> Vec<DrawOp> {
        self.refresh(viewport);
        let mut surface = RecordingSurface::new();
        let view = BoardView {
            viewport,
            palette,
            images: &HashMap::default(),
            files: &StoredPictures::default(),
            charts: &self.charts,
            anim: &HashMap::default(),
            muted_body: None,
            muted_caption: None,
        };
        BoardWalk {
            font_cx: &mut self.fonts,
            text_cache: &mut self.cache,
        }
        .walk(&view, Rect::new(0.0, 0.0, 2000.0, 2000.0), &mut surface);
        // What stands before the chart is the ground of the board.
        let ops = surface.ops().iter();
        ops.skip_while(|op| !matches!(op, DrawOp::PushTransform { .. }))
            .cloned()
            .collect()
    }
}

/// The look a chart is born with: no fill and no border.
fn bare() -> ElementStyle {
    ElementStyle {
        fill: None,
        stroke: None,
        ..ElementStyle::default()
    }
}

const AT: Rect = Rect::new(100.0, 50.0, 580.0, 370.0);

/// The card a chart stands on: its place on the board and its colour.
fn card(ops: &[DrawOp]) -> (Rect, Color) {
    let mut at = Affine::IDENTITY;
    for op in ops {
        match op {
            DrawOp::PushTransform { transform } => at *= *transform,
            DrawOp::FillRect { rect, color } => return (at.transform_rect_bbox(*rect), *color),
            _ => {}
        }
    }
    panic!("a chart paints its card first");
}

/// `TOILE-UI-605`: a chart fills its box, whatever the size its letters were
/// laid out for, and its card is the one of the theme.
#[test]
fn a_chart_fills_its_box_on_a_card_of_the_theme() {
    for at in [AT, Rect::new(0.0, 0.0, 1920.0, 1080.0)] {
        for (palette, inks) in [(&LIGHT, ChartInks::LIGHT), (&DARK, ChartInks::DARK)] {
            let chart = sales("Paper", at.size());
            let ops = Rig::new().paint(&board(&chart, at, bare()), palette);
            let (place, colour) = card(&ops);
            for (side, wanted) in [
                (place.x0, at.x0),
                (place.y0, at.y0),
                (place.x1, at.x1),
                (place.y1, at.y1),
            ] {
                assert!((side - wanted).abs() < 0.01, "{place:?} in {at:?}");
            }
            assert_eq!(colour, inks.surface);
            assert!(ops.iter().any(|op| matches!(op, DrawOp::Glyphs { .. })));
        }
    }
}

/// `TOILE-UI-605`: a picked fill is the ground of the chart. The letters
/// follow it, so a dark fill takes the light ones in a light theme.
#[test]
fn the_letters_follow_the_fill_of_the_card() {
    let mut style = bare();
    for (fill, inks) in [
        (0x1020_30FF, ChartInks::DARK),
        (0xFFF2_CCFF, ChartInks::LIGHT),
        // The hue of a faint fill decides, since the ground behind is unknown.
        (0x1020_3010, ChartInks::DARK),
    ] {
        style.fill = Some(Rgba::from_bits(fill));
        for palette in [&LIGHT, &DARK] {
            let worn = board_inks(&style, palette);
            assert_eq!(worn.text, inks.text, "{fill:x}");
            assert_eq!(rgba(worn.surface), Rgba::from_bits(fill));
        }
    }
}

/// `TOILE-UI-605`: the opacity of a chart fades its card, its marks and its
/// letters alike.
#[test]
fn an_opacity_fades_the_whole_chart() {
    let mut style = bare();
    let chart = sales("Paper", AT.size());
    let alphas = |ops: &[DrawOp]| -> Vec<f32> {
        ops.iter()
            .filter_map(|op| match op {
                DrawOp::FillRect { color, .. } | DrawOp::StrokeLine { color, .. } => Some(*color),
                DrawOp::StrokePath { color, .. }
                | DrawOp::FillPath { color }
                | DrawOp::Glyphs { color, .. } => *color,
                _ => None,
            })
            .map(|color| color.components[3])
            .collect()
    };
    let whole = alphas(&Rig::new().paint(&board(&chart, AT, style.clone()), &LIGHT));
    style.opacity = Bounded::new(0.5).expect("a half");
    let faded = alphas(&Rig::new().paint(&board(&chart, AT, style), &LIGHT));
    assert_eq!(whole.len(), faded.len());
    assert!(!whole.is_empty());
    for (whole, faded) in whole.iter().zip(&faded) {
        assert!((whole * 0.5 - faded).abs() < 0.01, "{whole} then {faded}");
    }
}

/// `TOILE-UI-604`: a chart that did not change keeps its layout as it moves.
/// Another drawing, another size, or a chart that left the view, does not.
#[test]
fn a_layout_is_kept_until_its_chart_changes() {
    let mut rig = Rig::new();
    let chart = sales("Paper", AT.size());
    // A mark in the kept layout: one that is made again loses it.
    let kept = |rig: &mut Rig, viewport: &DisplayViewport| {
        let held = rig.charts.held.get_mut(&id()).expect("a layout");
        let mut layout_cx = LayoutContext::new();
        let mut shaper = Shaper {
            font_cx: &mut rig.fonts,
            layout_cx: &mut layout_cx,
        };
        held.laid = Laid::notice(word_of("mark"), held.laid.size(), &mut shaper);
        rig.refresh(viewport);
        let mut surface = RecordingSurface::new();
        let laid = rig.charts.laid(&id()).expect("a layout");
        laid.paint(&ChartInks::LIGHT, &mut surface);
        surface
            .count(|op| matches!(op, DrawOp::Glyphs { .. }))
            .get()
            == 1
    };
    rig.refresh(&board(&chart, AT, bare()));
    let moved = AT + ambre_draw::Vec2::new(40.0, 0.0);
    assert!(kept(&mut rig, &board(&chart, moved, bare())));
    let wide = Rect::new(0.0, 0.0, 700.0, 320.0);
    assert!(!kept(&mut rig, &board(&chart, wide, bare())));
    let other = sales("Ink", wide.size());
    assert!(!kept(&mut rig, &board(&other, wide, bare())));
    let mut empty = board(&other, wide, bare());
    empty.nodes.clear();
    rig.refresh(&empty);
    assert!(rig.charts.laid(&id()).is_none());
}

/// `CHART-057`: a chart with no number says so on its card.
#[test]
fn a_chart_with_no_number_says_so() {
    let chart = shared(
        vec![vec![FileCell::Empty, word("A")], vec![word("x"), word("y")]],
        AT.size(),
    );
    let ops = Rig::new().paint(&board(&chart, AT, bare()), &LIGHT);
    assert!(ops.iter().any(|op| matches!(op, DrawOp::Glyphs { .. })));
    assert_eq!(card(&ops).1, ChartInks::LIGHT.surface);
}

/// `CHART-061`: a chart with letters the shipped faces lack asks for theirs.
/// A browser cache does not count its requests.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_chart_asks_for_the_faces_its_letters_lack() {
    let mut rig = Rig::new();
    rig.refresh(&board(&sales("Paper", AT.size()), AT, bare()));
    assert!(rig.cache.lazy_fonts_requested().is_zero());
    rig.refresh(&board(&sales("売上", AT.size()), AT, bare()));
    assert!(!rig.cache.lazy_fonts_requested().is_zero());
}

/// `TOILE-UI-617`: the painter raises the surface around a chart, so a shape
/// over it covers its letters.
#[test]
fn a_shape_over_a_chart_covers_its_letters() {
    let size = kurbo::Size::new(480.0, 320.0);
    let at = Rect::from_origin_size(kurbo::Point::ZERO, size);
    let viewport = board(&sales("May", size), at, bare());
    let mut rig = Rig::new();
    rig.refresh(&viewport);
    let ops = rig.paint(&viewport, &LIGHT);
    let raised = |op: &DrawOp| matches!(op, DrawOp::Raise);
    let letters = |op: &DrawOp| matches!(op, DrawOp::Glyphs { .. });
    let first = ops.iter().position(raised).expect("a raise");
    let last = ops.iter().rposition(raised).expect("a raise");
    assert!(ops[first..last].iter().any(letters));
    assert!(!ops[..first].iter().chain(&ops[last..]).any(letters));
}
