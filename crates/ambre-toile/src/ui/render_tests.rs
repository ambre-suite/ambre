use super::*;
use crate::message::DrawnShape;

/// The address that repeats the hex `digit` sixty-four times.
fn hh(digit: char) -> ambre_core::Validated<ambre_core::ContentHash> {
    ambre_core::Validated::<ambre_core::ContentHash>::parse(digit.to_string().repeat(64))
        .expect("a hex digit")
}
use crate::message::{DisplayConnector, DisplayElement, ElementKind, ElementStyle, ShapeKind};
use crate::ui::walk::{
    STICKY_INK, TextHost, anim_transform, contrast, resolved_text_ink, sticky_font_size,
    sticky_or_style_font_size, style_color,
};
use ambre_core::Px;
use ambre_core::Rgba;
use ambre_draw::Color;
use ambre_draw::testing::{DrawOp, RecordingSurface};

fn elem(id: &str, geom: DisplayGeom, bounds: Rect) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom,
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn cam() -> ViewportTransform {
    ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0))
}

/// `TOILE-UI-420`: the direct cubics draw the shape kurbo's arcs drew. They
/// hold the same box and, to a thousandth, the same area, at every radius
/// a card takes.
#[test]
fn a_rounded_card_keeps_the_shape_of_its_arcs() {
    use kurbo::Shape;
    let b = Rect::new(10.0, 20.0, 210.0, 140.0);
    for radius in [0.0, 3.0, 12.0, 60.0, 500.0] {
        let ours = roundrect_path(b, radius);
        let r = radius.min(60.0);
        let theirs = kurbo::RoundedRect::from_rect(b, r).to_path(0.1);
        let (o, t) = (ours.bounding_box(), theirs.bounding_box());
        let drift = [o.x0 - t.x0, o.y0 - t.y0, o.x1 - t.x1, o.y1 - t.y1];
        assert!(
            drift.iter().all(|d| d.abs() < 1e-9),
            "radius {radius}: {o:?}"
        );
        let (a, e) = (ours.area().abs(), theirs.area().abs());
        assert!((a - e).abs() / e < 1e-3, "radius {radius}: {a} against {e}");
    }
}

/// `TOILE-UI-420`: the four direct cubics draw the ellipse kurbo's arcs
/// drew. The box holds within 0.1 and the area to a thousandth, on both
/// sides of the switch.
#[test]
fn an_ellipse_keeps_the_shape_of_its_arcs() {
    use kurbo::Shape;
    for (w, h) in [(20.0, 20.0), (200.0, 80.0), (740.0, 300.0), (2000.0, 900.0)] {
        let b = Rect::new(10.0, 20.0, 10.0 + w, 20.0 + h);
        let ours = ellipse_path(b);
        let ell = kurbo::Ellipse::new(b.center(), (w / 2.0, h / 2.0), 0.0);
        let theirs = ell.to_path(0.1);
        let (o, t) = (ours.bounding_box(), theirs.bounding_box());
        let drift = [o.x0 - t.x0, o.y0 - t.y0, o.x1 - t.x1, o.y1 - t.y1];
        assert!(drift.iter().all(|d| d.abs() < 0.1), "{w}x{h}: {o:?}");
        let (a, e) = (ours.area().abs(), theirs.area().abs());
        assert!((a - e).abs() / e < 1e-3, "{w}x{h}: {a} against {e}");
    }
}

/// `TOILE-253`: a named frame carries a title band above its own top-left
/// corner, outside the frame, so it never covers what a user put inside.
/// Screen space, so it keeps one size through the zoom.
#[test]
fn a_named_frame_reserves_a_title_band_above_itself() {
    let screen = Rect::new(100.0, 200.0, 400.0, 500.0);
    let band =
        frame_title_box(screen, FrameTitle::Named("Agenda")).expect("a named frame has a band");
    assert!(
        band.y1 <= screen.y0,
        "the title covers the frame: {band:?} over {screen:?}"
    );
    assert_eq!(band.x0, screen.x0, "the band starts at the frame's corner");
    assert_eq!(band.height(), f64::from(FRAME_TITLE_HEIGHT.get()));
    // A longer title reserves a wider band, which is what the click target
    // is measured against.
    let wider =
        frame_title_box(screen, FrameTitle::Named("Agenda and next steps")).expect("a band");
    assert!(wider.width() > band.width());
}

/// `TOILE-253`, the other side: a frame nobody named reads as a
/// placeholder rather than as nothing. The board then always offers
/// somewhere to type a first name.
#[test]
fn an_unnamed_frame_reads_as_a_placeholder() {
    assert_eq!(frame_title_label("Agenda"), FrameTitle::Named("Agenda"));
    assert_eq!(frame_title_label("  Agenda "), FrameTitle::Named("Agenda"));
    let blank = frame_title_label("   ");
    assert_eq!(blank, FrameTitle::Untitled, "a blank title is not a title");
    let shown = blank.label();
    assert!(!shown.is_empty(), "the band would have nothing to show");
}

/// `TOILE-289`: a frame title's debug form prints the title's length, none of
/// it.
#[test]
fn a_frame_title_debug_form_prints_no_title() {
    let form = format!("{:?}", frame_title_label("Q3 layoffs"));
    assert!(!form.contains("layoffs"), "{form}");
    assert!(form.contains("FrameTitle(Some(10 chars))"), "{form}");
    assert_eq!(format!("{:?}", FrameTitle::Untitled), "FrameTitle(None)");
}

/// `TOILE-UI-428`: a user who hides the grid sees the ground bare, and
/// the same board shows its dots to a user who shows it.
#[test]
fn a_hidden_grid_paints_the_ground_and_no_dot() {
    let mut vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: Vec::new(),
    };
    let fills = |vp: &DisplayViewport, shown| {
        let mut surface = RecordingSurface::new();
        let mut font_cx = FontContext::new();
        let mut tc = TextCache::new();
        paint_content(
            &mut surface,
            &cam(),
            Scene {
                grid: shown,
                viewport: vp,
                palette: &LIGHT_PALETTE,
                images: &HashMap::default(),
                charts: &crate::ui::walk::ChartLayouts::default(),
                anim: &HashMap::default(),
            },
            BoardWalk {
                font_cx: &mut font_cx,
                text_cache: &mut tc,
            },
            None,
            PresentMode::Editing,
        );
        surface
            .ops()
            .iter()
            .filter_map(|o| match o {
                DrawOp::FillRect { color, .. } => Some(*color),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let hidden = fills(&vp, grid::GridShown::Hidden);
    assert_eq!(hidden, vec![LIGHT_PALETTE.ground]);
    let shown = fills(&vp, grid::GridShown::Shown);
    assert!(
        shown
            .iter()
            .filter(|c| **c == LIGHT_PALETTE.grid_dot)
            .count()
            > 1
    );
    // `TOILE-UI-430`: a tinted board lies on its tint, under dots of its own.
    vp.ground = grid::GROUNDS[1].ground;
    let tinted = grid::GroundColours::of(&LIGHT_PALETTE, vp.ground);
    let painted = fills(&vp, grid::GridShown::Shown);
    assert_eq!(painted.first(), Some(&tinted.ground));
    assert!(painted.iter().skip(1).all(|c| *c == tinted.dot) && painted.len() > 1);
}

#[test]
fn content_walk_balances_transform_and_paints_each_node() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            elem(
                "r",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(0.0, 0.0, 50.0, 50.0),
            ),
            elem(
                "e",
                DisplayGeom::Ellipse(String::new().into()),
                Rect::new(60.0, 0.0, 110.0, 50.0),
            ),
        ],
    };
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    paint_content(
        &mut surface,
        &cam(),
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &vp,
            palette: &LIGHT_PALETTE,
            images: &HashMap::default(),
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &HashMap::default(),
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        PresentMode::Editing,
    );

    // Transform stack must be balanced.
    assert!(surface.transforms_balanced());
    // One outer camera push/pop wraps the node walk; each element also pushes
    // its own transform. So total PushTransform == 1 + node_count.
    let pushes = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::PushTransform { .. }))
        .count();
    assert_eq!(pushes, 3);
    // Both shapes fill via a path (default style has a fill).
    let fills = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::FillPath { .. }))
        .count();
    assert_eq!(fills, 2);
}

// The "camera pass" test, host-run against the mock surface. With a Smart
// Animate override in the map, the animated element paints with the tweened
// opacity / fill instead of its static style. An un-overridden element keeps
// its own. Exercises the render side of the playback -> camera wiring.
#[test]
fn content_walk_applies_animation_override() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            elem(
                "a",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(0.0, 0.0, 50.0, 50.0),
            ),
            elem(
                "b",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(60.0, 0.0, 110.0, 50.0),
            ),
        ],
    };
    // Override "a" with a half-opacity blue fill at a tweened rect; leave "b".
    let mut anim = HashMap::default();
    anim.insert(
        Id::<Element>::from_text("a".into()),
        AnimatedElement {
            id: Id::<Element>::from_text("a".into()),
            bounds: Rect::new(20.0, 20.0, 70.0, 70.0),
            rotation: ambre_core::Radians::ZERO,
            opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(0.5).unwrap(),
            fill: Some(Rgba::from_bits(0x0000_FFFF)),
        },
    );
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    paint_content(
        &mut surface,
        &cam(),
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &vp,
            palette: &LIGHT_PALETTE,
            images: &HashMap::default(),
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &anim,
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        PresentMode::Presenting, // focus mode: grid suppressed
    );

    // The overridden element fills with the tweened blue at half alpha
    // (0.5 * 0xFF -> ~128); a color the default white style never produces.
    let tweened = Color::from_rgba8(0, 0, 255, 128);
    let has_tweened = surface
        .ops()
        .iter()
        .any(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == tweened));
    assert!(
        has_tweened,
        "animated element must paint its interpolated fill/opacity"
    );
}

/// `TOILE-UI-574`: the outline of a path is drawn in the box of the gesture,
/// moved and scaled, before the release writes anything.
#[test]
fn a_dragged_path_is_drawn_under_the_pointer() {
    let mut outline = kurbo::BezPath::new();
    outline.move_to((0.0, 0.0));
    outline.line_to((40.0, 0.0));
    outline.line_to((40.0, 20.0));
    outline.close_path();
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem(
            "a",
            DisplayGeom::Path(outline),
            Rect::new(0.0, 0.0, 40.0, 20.0),
        )],
    };
    let id = Id::<Element>::from_text("a".into());
    let to = Rect::new(100.0, 50.0, 180.0, 110.0);
    let mut anim = HashMap::default();
    anim.insert(
        id.clone(),
        AnimatedElement {
            id,
            bounds: to,
            rotation: ambre_core::Radians::ZERO,
            opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(1.0).unwrap(),
            fill: Some(Rgba::from_bits(0x0000_FFFF)),
        },
    );
    let mut surface = RecordingSurface::keeping_paths();
    let (mut font_cx, mut tc) = (FontContext::new(), TextCache::new());
    paint_content(
        &mut surface,
        &cam(),
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &vp,
            palette: &LIGHT_PALETTE,
            images: &HashMap::default(),
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &anim,
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        PresentMode::Presenting,
    );
    let [drawn] = surface.filled_paths() else {
        panic!("one path");
    };
    assert_eq!(kurbo::Shape::bounding_box(drawn), to);
}

/// Build an element with an explicit kind + geom + fill, for the sticky/text
/// card tests. The render path keys the card off the geom, the ink off the
/// `is_sticky` flag derived from it.
fn styled_elem(id: &str, kind: ElementKind, geom: DisplayGeom, fill: Option<Rgba>) -> DisplayNode {
    let style = ElementStyle {
        fill,
        stroke: None,
        ..ElementStyle::default()
    };
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind,
        transform: Affine::IDENTITY,
        bounds: Rect::new(0.0, 0.0, 100.0, 80.0),
        locked: crate::message::LockState::Unlocked,
        style,
        geom,
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn paint(vp: &DisplayViewport) -> RecordingSurface {
    let mut surface = RecordingSurface::keeping_paths();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    paint_content(
        &mut surface,
        &cam(),
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: vp,
            palette: &LIGHT_PALETTE,
            images: &HashMap::default(),
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &HashMap::default(),
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        PresentMode::Editing,
    );
    surface
}

/// `TOILE-UI-346`: a caption sits on a plate in the board colour, and the
/// plate is painted after the element bodies. A caption that crosses a
/// sticky is therefore drawn over the card and stays readable.
#[test]
fn a_caption_plate_is_painted_over_the_element_bodies() {
    let fill = Rgba::from_bits(0xFEF0_8AFF);
    let mut path = ambre_draw::BezPath::new();
    path.move_to((-200.0, 40.0));
    path.line_to((300.0, 40.0));
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            DisplayNode::Connector(DisplayConnector {
                id: Id::<Connector>::from_text("c".into()),
                path,
                path_type: Default::default(),
                style: ElementStyle::default(),
                arrows: crate::message::EndCaps {
                    start: crate::message::Cap::Plain,
                    end: crate::message::Cap::Arrow,
                },
                label: "yes".to_owned(),
            }),
            styled_elem(
                "s",
                ElementKind::Sticky,
                DisplayGeom::Sticky("hi".into()),
                Some(fill),
            ),
        ],
    };
    let surface = paint(&vp);
    let ops = surface.ops();
    let card = ops
        .iter()
        .position(
            |op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == style_color(fill, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE)),
        )
        .expect("the sticky paints its card");
    let plates: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            matches!(op, DrawOp::FillPath { color: Some(c) } if *c == LIGHT_PALETTE.content_bg)
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(plates.len(), 1, "one plate for the one caption");
    assert!(plates[0] > card, "the plate is painted over the card");
    // Font-availability agnostic: any caption glyphs come after the plate.
    for (i, op) in ops.iter().enumerate() {
        if let DrawOp::Glyphs { color: Some(c), .. } = op
            && *c == LIGHT_PALETTE.cell_text
        {
            assert!(i > plates[0], "the words sit on the plate");
        }
    }
}

// A sticky note paints a coloured card in the geometry pass: exactly the bug
// behind "clicking Sticky does nothing". An empty sticky used to derive as
// Text and paint no background, so it was invisible (toile-styles).
#[test]
fn sticky_paints_a_colored_card() {
    let fill = Rgba::from_bits(0xFEF0_8AFF); // sticky yellow
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![styled_elem(
            "s",
            ElementKind::Sticky,
            DisplayGeom::Sticky("hi".into()),
            Some(fill),
        )],
    };
    let surface = paint(&vp);
    // The card is a FillPath in the sticky's own colour.
    let card = surface.ops().iter().any(
        |op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == style_color(fill, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE)),
    );
    assert!(
        card,
        "a sticky must paint a coloured card in the geometry pass"
    );
    // A drop shadow is painted behind the card, in the translucent shadow colour.
    let shadow = surface.ops().iter().any(|op| {
        matches!(op, DrawOp::FillPath { color: Some(c) }
            if c.to_rgba8().to_u8_array()[..3] == [0, 0, 0] && c.to_rgba8().a > 0)
    });
    assert!(shadow, "a sticky must paint a drop shadow behind its card");
    // Any glyphs the body produces use the fixed ink, never the card colour
    // (the ink is independent of `fill`,). Font-availability agnostic:
    // if no glyphs are shaped this simply holds vacuously.
    let card_color = style_color(fill, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE);
    let ink = style_color(
        STICKY_INK,
        ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE,
    );
    for op in surface.ops() {
        if let DrawOp::Glyphs { color: Some(c), .. } = op {
            assert_eq!(*c, ink, "sticky body must use the ink, not the card colour");
            assert_ne!(*c, card_color);
        }
    }
}

#[test]
fn sticky_font_size_auto_unless_overridden() {
    let bounds = Rect::new(0.0, 0.0, 120.0, 120.0);
    let auto = ElementStyle {
        font: crate::message::FontSpec {
            size: crate::message::FontSizeChoice::AUTO,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    // Sticky on an automatic size -> size derived from the card.
    assert_eq!(
        sticky_or_style_font_size(TextHost::Sticky, &auto, bounds),
        sticky_font_size(bounds)
    );
    // A positive size overrides the auto-sizing.
    let manual = ElementStyle {
        font: crate::message::FontSpec {
            size: crate::message::FontSizeChoice::from_whole_points(Some(30)),
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    // The style holds points: 30 points lay out at 40 px.
    assert_eq!(
        sticky_or_style_font_size(TextHost::Sticky, &manual, bounds),
        ambre_core::Px::<ambre_core::Doc>::new(40.0)
    );
    // A text element has no card to track. Auto draws it at the default
    // size: 12 points lay out at 16 px, never at zero.
    assert_eq!(
        sticky_or_style_font_size(TextHost::Text, &auto, bounds),
        ambre_core::Px::<ambre_core::Doc>::new(16.0)
    );
}

#[test]
fn text_ink_precedence() {
    // Explicit text_color always wins, for sticky and text alike.
    assert_eq!(
        resolved_text_ink(
            TextHost::Sticky,
            Some(Rgba::from_bits(0x0012_3400)),
            Some(Rgba::from_bits(0x0099_9900))
        ),
        Some(Rgba::from_bits(0x0012_3400))
    );
    assert_eq!(
        resolved_text_ink(
            TextHost::Text,
            Some(Rgba::from_bits(0x0012_3400)),
            Some(Rgba::from_bits(0x0099_9900))
        ),
        Some(Rgba::from_bits(0x0012_3400))
    );
    // No text_color: a sticky uses its ink; a text element uses its fill.
    assert_eq!(
        resolved_text_ink(TextHost::Sticky, None, Some(Rgba::from_bits(0x0099_9900))),
        Some(STICKY_INK)
    );
    assert_eq!(
        resolved_text_ink(TextHost::Text, None, Some(Rgba::from_bits(0x0099_9900))),
        Some(Rgba::from_bits(0x0099_9900))
    );
    // A text element with neither falls back to the theme (None).
    assert_eq!(resolved_text_ink(TextHost::Text, None, None), None);
}

#[test]
fn sticky_font_size_tracks_the_card_and_is_clamped() {
    // Bigger card -> bigger font.
    let small = sticky_font_size(Rect::new(0.0, 0.0, 60.0, 60.0));
    let big = sticky_font_size(Rect::new(0.0, 0.0, 240.0, 240.0));
    assert!(big > small, "font must grow with the note");
    // Clamped to a legible range at the extremes.
    assert_eq!(
        sticky_font_size(Rect::new(0.0, 0.0, 4.0, 4.0)),
        ambre_core::Px::<ambre_core::Doc>::new(8.0)
    );
    assert_eq!(
        sticky_font_size(Rect::new(0.0, 0.0, 4000.0, 4000.0)),
        ambre_core::Px::<ambre_core::Doc>::new(48.0)
    );
    // A square 120x120 (the default) sits in-range.
    let default = sticky_font_size(Rect::new(0.0, 0.0, 120.0, 120.0));
    assert!(
        (ambre_core::Px::<ambre_core::Doc>::new(8.0)
            ..=ambre_core::Px::<ambre_core::Doc>::new(48.0))
            .contains(&default)
    );
}

// A free `Text` element has no card. The geometry pass paints nothing for it,
// so it emits no FillPath (only its glyphs, in the text pass). This is what
// keeps Sticky and Text visually distinct (toile-styles).
#[test]
fn text_element_paints_no_card() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![styled_elem(
            "t",
            ElementKind::Text,
            DisplayGeom::Text("hi".into()),
            Some(Rgba::from_bits(0x0000_FFFF)),
        )],
    };
    let surface = paint(&vp);
    let fills = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::FillPath { .. }))
        .count();
    assert_eq!(fills, 0, "a text element must not paint a card background");
}

/// The walk names the pictures it cannot paint, once each, and skips the
/// one already resident (`TOILE-IO-034`). Only these addresses cross the
/// bus, so what is off screen is never transferred.
#[test]
fn only_the_unresolved_pictures_are_asked_for() {
    let b = Rect::new(0.0, 0.0, 10.0, 10.0);
    let nodes = vec![
        elem("a", DisplayGeom::Image(Some(hh('1'))), b),
        elem("b", DisplayGeom::Image(Some(hh('2'))), b),
        // The same picture twice: one request, not two.
        elem("c", DisplayGeom::Image(Some(hh('2'))), b),
        // Not a picture: it names no address at all.
        elem("d", DisplayGeom::Rect(String::new().into()), b),
    ];
    let mut images = HashMap::default();
    images.insert(
        hh('1'),
        DecodedImage {
            pixels: vec![0u8; 4].into(),
            size: ambre_core::Size::new(Px::new(1), Px::new(1)),
        },
    );
    let asked =
        super::super::sharp::missing_media(&nodes, &images, &ambre_core::hash::HashSet::default());
    assert_eq!(asked, vec![hh('2')]);
}

/// `TOILE-IO-105`: a picture already asked for is not asked for again. That stops a
/// request going out on every frame that fails to paint it. That includes
/// an address the document cannot resolve and never answers.
#[test]
fn a_pending_request_is_not_repeated() {
    let b = Rect::new(0.0, 0.0, 10.0, 10.0);
    let nodes = vec![elem("a", DisplayGeom::Image(Some(hh('1'))), b)];
    let mut pending = ambre_core::hash::HashSet::default();
    pending.insert(hh('1'));
    assert!(super::super::sharp::missing_media(&nodes, &HashMap::default(), &pending).is_empty());
    // With nothing pending, the same list does ask.
    assert_eq!(
        super::super::sharp::missing_media(
            &nodes,
            &HashMap::default(),
            &ambre_core::hash::HashSet::default()
        ),
        vec![hh('1')]
    );
}

// An `Image` element whose hash is in the store paints real pixels
// (`DrawImage`), scaled to its AABB. One whose hash is absent falls back to
// a placeholder box (a path fill), per toile-media.
#[test]
fn image_paints_pixels_when_resolved_else_placeholder() {
    let bounds = Rect::new(0.0, 0.0, 40.0, 20.0);
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            elem("has", DisplayGeom::Image(Some(hh('1'))), bounds),
            elem("missing", DisplayGeom::Image(Some(hh('2'))), bounds),
        ],
    };
    // Only "h1" is decoded; "h2" is still pending.
    let mut images = HashMap::default();
    images.insert(
        hh('1'),
        DecodedImage {
            pixels: vec![255u8; 2 * 2 * 4].into(),
            size: ambre_core::Size::new(Px::new(2), Px::new(2)),
        },
    );
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    paint_content(
        &mut surface,
        &cam(),
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: &vp,
            palette: &LIGHT_PALETTE,
            images: &images,
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &HashMap::default(),
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        None,
        PresentMode::Editing,
    );

    // Exactly one real image paint, sized to the element AABB.
    let draws: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::DrawImage { size, dest } => Some((size.width.get(), size.height.get(), *dest)),
            _ => None,
        })
        .collect();
    assert_eq!(draws.len(), 1, "one resolved image paints pixels");
    assert_eq!(draws[0], (2, 2, bounds));
    // The unresolved image falls back to a placeholder path fill.
    let fills = surface.count(|o| matches!(o, DrawOp::FillPath { .. }));
    assert_eq!(fills.get(), 1, "the pending image paints a placeholder box");
    assert!(surface.transforms_balanced());
}

#[test]
fn overlay_draws_box_and_handles_for_single_selection() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem(
            "r",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
        )],
    };
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[Id::<Element>::from_text("r".into())],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    // `TOILE-UI-229`: one outline around the shape, four hollow corner
    // squares (a fill inside a border), and no rotate handle.
    let count = |f: fn(&DrawOp) -> bool| surface.ops().iter().filter(|o| f(o)).count();
    assert_eq!(
        count(|o| matches!(o, DrawOp::StrokePath { .. })),
        1,
        "the outline"
    );
    assert_eq!(
        count(|o| matches!(o, DrawOp::FillRect { .. })),
        4,
        "four squares"
    );
    assert_eq!(
        count(|o| matches!(o, DrawOp::StrokeRect { .. })),
        4,
        "hollow"
    );
    assert_eq!(
        count(|o| matches!(o, DrawOp::StrokeLine { .. })),
        0,
        "no stem"
    );
    let inside = surface.ops().iter().all(|o| match o {
        DrawOp::FillRect { color, .. } => *color == LIGHT_PALETTE.content_bg,
        _ => true,
    });
    assert!(inside, "each square is hollow");
    let shape = world_rect_to_screen(Rect::new(0.0, 0.0, 50.0, 50.0), &cam());
    let outline = surface
        .ops()
        .iter()
        .find_map(|o| match o {
            DrawOp::StrokePath { bounds, .. } => Some(*bounds),
            _ => None,
        })
        .expect("the outline");
    assert!(
        outline.contains_rect(shape),
        "the outline sits outside the shape"
    );
}

/// `TOILE-UI-584`: a frame paints its fill first, then its outline, each in the
/// colour its style stores.
#[test]
fn a_frame_paints_its_fill_then_its_outline() {
    let DisplayNode::Element(mut frame) = elem(
        "f",
        DisplayGeom::Frame("Plan".into()),
        Rect::new(0.0, 0.0, 50.0, 50.0),
    ) else {
        panic!("elem builds an element")
    };
    frame.style.fill = Some(ambre_core::Rgba::from_bits(0xFFEE_DDFF));
    frame.style.stroke = Some(ambre_core::Rgba::from_bits(0x1122_33FF));
    let (fill, stroke) = (frame.style.fill, frame.style.stroke);
    let surface = paint(&board(vec![DisplayNode::Element(frame)]));
    let painted: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillPath { color } => *color,
            DrawOp::StrokePath { color, .. } => *color,
            _ => None,
        })
        .collect();
    assert_eq!(
        painted,
        [fill, stroke].map(|c| style_color(
            c.unwrap(),
            ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE
        ))
    );
}

/// `TOILE-UI-518`: a frame that takes a dragged element wears the outline of a
/// selected shape, and no handle.
#[test]
fn a_receiving_frame_wears_the_outline_of_a_selected_shape() {
    let vp = board(vec![elem(
        "f",
        DisplayGeom::Frame("Plan".into()),
        Rect::new(0.0, 0.0, 50.0, 50.0),
    )]);
    let paint = |selection: &[Id<Element>], preview: Option<&Preview>| {
        let mut surface = RecordingSurface::new();
        paint_overlay(
            &mut surface,
            &vp,
            &cam(),
            &LIGHT_PALETTE,
            Marks {
                selection,
                preview,
                find_hits: &[],
                find_focus: None,
                gesture: &HashMap::default(),
                arrows: &[],
            },
            PresentMode::Editing,
        );
        surface.ops().to_vec()
    };
    let f = Id::<Element>::from_text("f".to_owned());
    let selected = paint(std::slice::from_ref(&f), None);
    let receiving = paint(
        &[],
        Some(&Preview::Frames {
            taking: vec![f],
            bars: Vec::new(),
        }),
    );
    assert_eq!(receiving.len(), 1, "{receiving:?}");
    assert_eq!(format!("{:?}", receiving[0]), format!("{:?}", selected[0]));
}

/// `TOILE-UI-229`: the outline of a rounded rectangle follows its
/// corners, and the outline of a square one stays square.
#[test]
fn the_outline_follows_the_rounded_corners_of_the_shape() {
    let DisplayNode::Element(mut rounded) = elem(
        "r",
        DisplayGeom::Rect(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 60.0),
    ) else {
        panic!("elem builds an element")
    };
    let curves = |e: &DisplayElement| {
        shape_outline(e, e.bounds, &cam(), ambre_core::Radians::ZERO)
            .elements()
            .iter()
            .filter(|el| matches!(el, kurbo::PathEl::CurveTo(..)))
            .count()
    };
    assert_eq!(curves(&rounded), 0, "a square shape, a square outline");
    rounded.style.corner = crate::message::SHAPE_CORNER;
    assert_eq!(curves(&rounded), 4, "one arc per corner");
}

/// `TOILE-UI-391`: a selected group wears its box and the rotate handle,
/// and no corner square.
#[test]
fn overlay_draws_no_corner_square_for_a_selected_group() {
    let bounds = Rect::new(0.0, 0.0, 50.0, 50.0);
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem("g", DisplayGeom::Group, bounds)],
    };
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[Id::<Element>::from_text("g".into())],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let handle_fills = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::FillRect { .. }))
        .count();
    assert_eq!(handle_fills, 1, "the rotate knob alone");
    let box_strokes = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::StrokeRect { .. }))
        .count();
    assert_eq!(box_strokes, 1, "the group still wears its box");
}

/// `TOILE-UI-230`: a multi-selection wears one upright union box and no
/// resize handle, even when a member is turned. The box is the crisp
/// upright rect, not four rotated edges, and the knob is the one square.
#[test]
fn a_multi_selection_wears_an_upright_union_box_and_no_resize_handle() {
    let DisplayNode::Element(mut turned) = elem(
        "b",
        DisplayGeom::Rect(String::new().into()),
        Rect::new(100.0, 0.0, 150.0, 50.0),
    ) else {
        panic!("elem builds an element")
    };
    turned.transform = Affine::rotate_about(0.5, Point::new(125.0, 25.0));
    let vp = board(vec![
        elem(
            "a",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
        ),
        DisplayNode::Element(turned),
    ]);
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[
                Id::<Element>::from_text("a".into()),
                Id::<Element>::from_text("b".into()),
            ],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let count = |f: fn(&DrawOp) -> bool| surface.ops().iter().filter(|o| f(o)).count();
    assert_eq!(count(|o| matches!(o, DrawOp::StrokeRect { .. })), 1);
    assert_eq!(
        count(|o| matches!(o, DrawOp::StrokeLine { .. })),
        0,
        "no stem"
    );
    assert_eq!(
        count(|o| matches!(o, DrawOp::FillRect { .. })),
        0,
        "no knob"
    );
    let union = surface
        .ops()
        .iter()
        .find_map(|o| match o {
            DrawOp::StrokeRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("the box");
    let a = world_rect_to_screen(Rect::new(0.0, 0.0, 50.0, 50.0), &cam());
    assert!(union.x0 <= a.x0 && union.y0 <= a.y0, "the box misses a");
    assert!(union.width() > a.width() * 2.0, "the box misses b");
}

/// `TOILE-UI-120`: a group paints nothing of its own. The node the engine
/// derives for it, painted alone, draws no fill, no border and no title.
#[test]
fn a_derived_group_paints_nothing_of_its_own() {
    use crate::logic::{InitContent, ToileCommand, ToileEvent, ToileState};
    let mut st = ToileState::new();
    let mut ids = Vec::new();
    for x in [0.0, 100.0] {
        let out = st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Rect),
            at: Point::new(x, 0.0),
            size: kurbo::Size::new(50.0, 50.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        ids.extend(out.display.iter().filter_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        }));
    }
    st.handle_command(ToileCommand::GroupElements { ids });
    let group = st
        .debug_viewport()
        .nodes
        .into_iter()
        .find(|n| matches!(n, DisplayNode::Element(e) if matches!(e.geom, DisplayGeom::Group)))
        .expect("the group is derived as a node");
    // The background and the grid are drawn either way; the group adds
    // nothing to them. A transform pushed and popped around nothing
    // draws nothing, so the stack ops are left out of the comparison.
    let drawn = |nodes: Vec<DisplayNode>| -> Vec<DrawOp> {
        paint_pass(&board(nodes), &cam(), &Pass::default())
            .ops()
            .iter()
            .filter(|o| !matches!(o, DrawOp::PushTransform { .. } | DrawOp::PopTransform))
            .cloned()
            .collect()
    };
    assert_eq!(
        drawn(vec![group]),
        drawn(Vec::new()),
        "a group painted something"
    );
}

/// `TOILE-253`, the glyphs: a named frame's title is shaped and drawn in
/// the title ink, above the frame's top edge. A frame nobody named draws
/// its placeholder in the secondary ink instead, so it is never blank.
#[test]
fn a_frame_title_is_drawn_above_the_frame_in_its_ink() {
    let bounds = Rect::new(0.0, 0.0, 300.0, 200.0);
    let top = world_rect_to_screen(bounds, &cam()).y0;
    for (title, ink) in [
        ("Agenda", LIGHT_PALETTE.cell_text),
        ("  ", LIGHT_PALETTE.header_text),
    ] {
        let vp = board(vec![elem("f", DisplayGeom::Frame(title.into()), bounds)]);
        let painted = runs(&paint_pass(&vp, &cam(), &Pass::default()));
        assert!(!painted.is_empty(), "{title:?}: no title was shaped");
        for (color, tf, depth) in painted {
            assert_eq!(color, Some(ink), "{title:?}");
            assert_eq!(depth, 0, "{title:?}: a title under the camera transform");
            assert!(
                tf.translation().y <= top,
                "{title:?}: the title covers the frame"
            );
        }
    }
}

/// `TOILE-UI-083`: presentation mode paints no editing surface. The same
/// selection that draws a box and five handles above draws neither while
/// the mode holds.
#[test]
fn overlay_paints_no_editing_surface_while_presenting() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem(
            "r",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
        )],
    };
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[Id::<Element>::from_text("r".into())],
            preview: None,
            find_hits: &[Id::<Element>::from_text("r".into())],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Presenting,
    );
    assert!(
        surface.ops().is_empty(),
        "a slide took a selection box, a handle or a find outline: {:?}",
        surface.ops()
    );
}

#[test]
fn overlay_box_follows_gesture_override_bounds() {
    // The element is committed at (0,0)-(50,50) but a live resize override
    // stretches it to (0,0)-(90,70); the selection box must track the preview.
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem(
            "r",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
        )],
    };
    let preview_bounds = Rect::new(0.0, 0.0, 90.0, 70.0);
    let mut gesture = HashMap::default();
    gesture.insert(
        Id::<Element>::from_text("r".into()),
        AnimatedElement {
            id: Id::<Element>::from_text("r".into()),
            bounds: preview_bounds,
            rotation: ambre_core::Radians::ZERO,
            opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(1.0).unwrap(),
            fill: None,
        },
    );
    let cam = cam();
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam,
        &LIGHT_PALETTE,
        Marks {
            selection: &[Id::<Element>::from_text("r".into())],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &gesture,
            arrows: &[],
        },
        PresentMode::Editing,
    );
    // The outline wraps the preview bounds, not the committed rect: it
    // sits the outline gap outside them, and the corner squares sit on
    // their corners.
    let expected = world_rect_to_screen(preview_bounds, &cam);
    let reach = f64::from(OUTLINE_GAP.get()) + f64::from(OUTLINE_WIDTH.get());
    let outline = surface
        .ops()
        .iter()
        .find_map(|o| match o {
            DrawOp::StrokePath { bounds, .. } => Some(*bounds),
            _ => None,
        })
        .expect("the outline");
    assert!(
        outline.contains_rect(expected) && expected.inflate(reach, reach).contains_rect(outline),
        "the outline must follow the live preview bounds: {outline:?}"
    );
    let se = Point::new(expected.x1, expected.y1);
    let has_corner = surface.ops().iter().any(
        |o| matches!(o, DrawOp::StrokeRect { rect, .. } if (rect.center() - se).hypot() < 1e-6),
    );
    assert!(has_corner, "a corner square must sit on the preview corner");
}

/// A selected arrow is traced and gets exactly two handles, one per end, and
/// no selection box. An arrow has no rectangle to draw (`toile-connectors`).
#[test]
fn a_selected_arrow_gets_two_handles_and_no_box() {
    let mut path = ambre_draw::BezPath::new();
    path.move_to((0.0, 0.0));
    path.line_to((100.0, 0.0));
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Connector(DisplayConnector {
            id: Id::<Connector>::from_text("c".into()),
            path,
            path_type: Default::default(),
            style: ElementStyle::default(),
            arrows: crate::message::EndCaps {
                start: crate::message::Cap::Plain,
                end: crate::message::Cap::Arrow,
            },
            label: String::new(),
        })],
    };
    let mut surface = RecordingSurface::new();
    let selected = Id::<Connector>::from_text("c".into());
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: std::slice::from_ref(&selected),
        },
        PresentMode::Editing,
    );
    let handles = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::FillRect { .. }))
        .count();
    assert_eq!(handles, 2, "one handle per end");
    assert!(
        !surface
            .ops()
            .iter()
            .any(|o| matches!(o, DrawOp::StrokeRect { .. })),
        "an arrow carries no selection box"
    );
    assert!(
        surface
            .ops()
            .iter()
            .any(|o| matches!(o, DrawOp::StrokePath { .. })),
        "the arrow's own line is traced"
    );
}

/// `TOILE-UI-351`: only an arrow selected alone re-aims, so arrows selected
/// together, or one beside an element, are traced and wear no handle.
#[test]
fn arrows_selected_together_wear_no_handle() {
    let id = |s: &str| Id::<Connector>::from_text(s.into());
    let node = |s: &str| {
        let mut path = ambre_draw::BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((100.0, 0.0));
        DisplayNode::Connector(DisplayConnector {
            id: id(s),
            path,
            path_type: Default::default(),
            style: ElementStyle::default(),
            arrows: crate::message::EndCaps {
                start: crate::message::Cap::Plain,
                end: crate::message::Cap::Arrow,
            },
            label: String::new(),
        })
    };
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![node("c"), node("d")],
    };
    let off_screen = [Id::<Element>::from_text("e".into())];
    for (selection, arrows) in [
        (&[][..], vec![id("c"), id("d")]),
        (&off_screen[..], vec![id("c")]),
    ] {
        let mut surface = RecordingSurface::new();
        paint_overlay(
            &mut surface,
            &vp,
            &cam(),
            &LIGHT_PALETTE,
            Marks {
                selection,
                preview: None,
                find_hits: &[],
                find_focus: None,
                gesture: &HashMap::default(),
                arrows: &arrows,
            },
            PresentMode::Editing,
        );
        let count = |f: fn(&DrawOp) -> bool| surface.ops().iter().filter(|o| f(o)).count();
        assert_eq!(count(|o| matches!(o, DrawOp::FillRect { .. })), 0);
        assert_eq!(
            count(|o| matches!(o, DrawOp::StrokePath { .. })),
            arrows.len()
        );
    }
}

/// `TOILE-UI-406`: a linked element gets a badge outside its top-right
/// corner; an unlinked one gets none (`toile-links`).
#[test]
fn a_linked_element_gets_a_badge() {
    let bounds = Rect::new(0.0, 0.0, 50.0, 50.0);
    let mut linked = elem("l", DisplayGeom::Rect(String::new().into()), bounds);
    if let DisplayNode::Element(e) = &mut linked {
        e.link = Some(crate::message::LinkTarget::Url("https://x.test/".into()));
    }
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            linked,
            elem("p", DisplayGeom::Rect(String::new().into()), bounds),
        ],
    };
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let badges = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::FillPath { .. }))
        .count();
    assert_eq!(badges, 1, "one badge, for the one linked element");
}

/// An arrow the display no longer holds paints nothing: a stale selection
/// leaves no handles floating on the board.
#[test]
fn a_vanished_arrow_paints_nothing() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: Vec::new(),
    };
    let mut surface = RecordingSurface::new();
    let selected = Id::<Connector>::from_text("gone".into());
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: std::slice::from_ref(&selected),
        },
        PresentMode::Editing,
    );
    assert!(surface.ops().is_empty(), "nothing is painted");
}

#[test]
fn overlay_outlines_visible_find_hits() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            elem(
                "a",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(0.0, 0.0, 50.0, 50.0),
            ),
            elem(
                "b",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(60.0, 0.0, 110.0, 50.0),
            ),
        ],
    };
    let mut surface = RecordingSurface::new();
    let hits = vec![
        Id::<Element>::from_text("a".into()),
        Id::<Element>::from_text("b".into()),
    ];
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &hits,
            find_focus: Some(&Id::<Element>::from_text("b".into())),
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    // No selection => no handles, only the two hit outlines (one per match).
    let strokes = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::StrokeRect { .. }))
        .count();
    assert_eq!(strokes, 2);
}

/// `TOILE-UI-112`, `TOILE-UI-357`: the current match wears the selection
/// accent at a heavier width, and every other match a softer tint.
#[test]
fn the_current_match_is_outlined_apart_from_the_rest() {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![
            elem(
                "a",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(0.0, 0.0, 50.0, 50.0),
            ),
            elem(
                "b",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(60.0, 0.0, 110.0, 50.0),
            ),
            elem(
                "c",
                DisplayGeom::Rect(String::new().into()),
                Rect::new(120.0, 0.0, 170.0, 50.0),
            ),
        ],
    };
    let mut surface = RecordingSurface::new();
    let hits = ["a", "b", "c"].map(|s| Id::<Element>::from_text(s.into()));
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &hits,
            find_focus: Some(&Id::<Element>::from_text("b".into())),
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let outlines: Vec<(Color, f64)> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::StrokeRect { color, width, .. } => Some((*color, width.get())),
            _ => None,
        })
        .collect();
    let [a, b, c] = outlines[..] else {
        panic!("one outline per match: {outlines:?}");
    };
    assert_eq!(a, c, "the other matches look alike");
    assert_eq!(
        b.0, LIGHT_PALETTE.selection,
        "the current one in the accent"
    );
    assert_ne!(a.0, b.0);
    assert!(b.1 > a.1, "and heavier");
}

// Build a node rotated `theta` radians about its AABB center, mirroring the
// Logic derive so the overlay / text passes see a realistic transform.
fn rotated_elem(id: &str, geom: DisplayGeom, bounds: Rect, theta: f64) -> DisplayNode {
    let c = bounds.center();
    let transform =
        Affine::translate(c.to_vec2()) * Affine::rotate(theta) * Affine::translate(-c.to_vec2());
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Sticky,
        transform,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom,
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

#[test]
fn overlay_rotates_box_and_handles_for_a_rotated_element() {
    use std::f64::consts::FRAC_PI_4;
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![rotated_elem(
            "r",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
            FRAC_PI_4,
        )],
    };
    let cam = cam();
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &vp,
        &cam,
        &LIGHT_PALETTE,
        Marks {
            selection: &[Id::<Element>::from_text("r".into())],
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    // The outline must NOT be a `stroke_rect` (that degrades to an upright
    // AABB on the WgpuSurface): it is a path turned with the shape. A
    // `stroke_rect` is the border of a hollow handle square alone.
    let side = f64::from(HANDLE_SIZE.get());
    assert!(
        surface.ops().iter().all(|o| match o {
            DrawOp::StrokeRect { rect, .. } => (rect.width() - side).abs() < 1e-6,
            _ => true,
        }),
        "a rotated outline must not use stroke_rect"
    );
    // Four handle squares at the corners, each an axis-aligned
    // (screen-aligned) square positioned at its rotated center.
    let b = world_rect_to_screen(Rect::new(0.0, 0.0, 50.0, 50.0), &cam);
    let expect_se = super::rotate_about(b.center(), ambre_core::Radians::new(FRAC_PI_4))
        * Point::new(b.x1, b.y1);
    let half = f64::from(HANDLE_SIZE.get()) / 2.0;
    let se_square = Rect::new(
        expect_se.x - half,
        expect_se.y - half,
        expect_se.x + half,
        expect_se.y + half,
    );
    let has_rotated_se_handle = surface.ops().iter().any(|o| {
        matches!(o, DrawOp::FillRect { rect, .. }
            if (rect.x0 - se_square.x0).abs() < 1e-6 && (rect.y0 - se_square.y0).abs() < 1e-6)
    });
    assert!(
        has_rotated_se_handle,
        "the SE handle must sit at its rotated position"
    );
    let handle_fills = surface
        .ops()
        .iter()
        .filter(|o| matches!(o, DrawOp::FillRect { .. }))
        .count();
    assert_eq!(handle_fills, 4);
}

/// A context holding the shipped Noto Sans face alone, read from the tree.
/// Every host then shapes the same runs, so a test on the glyphs cannot
/// pass on a surface that drew no text.
pub(crate) fn shipped_fonts() -> FontContext {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let face = std::fs::read(path).expect("the shipped face is in the tree");
    ambre_canvas::fonts::font_context_from_bytes([
        ambre_core::Payload::<ambre_core::FontBytes>::new(face),
    ])
}

fn board(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes,
    }
}

/// What one content pass needs beyond the board and the camera.
#[derive(Default)]
struct Pass {
    editing: Option<crate::ui::edit::EditTarget>,
    images: HashMap<ambre_core::Validated<ambre_core::ContentHash>, DecodedImage>,
    anim: HashMap<Id<Element>, AnimatedElement>,
    present: PresentMode,
}

/// One content pass with the shipped face.
fn paint_pass(vp: &DisplayViewport, cam: &ViewportTransform, pass: &Pass) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    let mut font_cx = shipped_fonts();
    let mut tc = TextCache::new();
    paint_content(
        &mut surface,
        cam,
        Scene {
            grid: crate::ui::grid::GridShown::Shown,
            viewport: vp,
            palette: &LIGHT_PALETTE,
            images: &pass.images,
            charts: &crate::ui::walk::ChartLayouts::default(),
            anim: &pass.anim,
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        pass.editing.as_ref(),
        pass.present,
    );
    surface
}

/// Each glyph run painted, as its colour and its origin transform, with
/// the depth of the transform stack it was painted under.
fn runs(surface: &RecordingSurface) -> Vec<(Option<Color>, Affine, usize)> {
    let mut depth = 0usize;
    let mut out = Vec::new();
    for op in surface.ops() {
        match op {
            DrawOp::PushTransform { .. } => depth += 1,
            DrawOp::PopTransform => depth -= 1,
            DrawOp::Glyphs {
                color, transform, ..
            } => out.push((*color, *transform, depth)),
            _ => {}
        }
    }
    out
}

fn filled(id: &str, fill: Rgba, bounds: Rect) -> DisplayNode {
    let DisplayNode::Element(mut e) = elem(id, DisplayGeom::Rect(String::new().into()), bounds)
    else {
        panic!("elem builds an element")
    };
    e.style.fill = Some(fill);
    e.style.stroke = None;
    DisplayNode::Element(e)
}

fn arrow(id: &str, stroke: Rgba, from: (f64, f64), to: (f64, f64)) -> DisplayNode {
    let mut path = BezPath::new();
    path.move_to(from);
    path.line_to(to);
    DisplayNode::Connector(DisplayConnector {
        id: Id::<Connector>::from_text(id.into()),
        path,
        path_type: Default::default(),
        style: ElementStyle {
            stroke: Some(stroke),
            ..ElementStyle::default()
        },
        arrows: crate::message::EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
        label: String::new(),
    })
}

fn note(id: &str, body: &str, fill: Rgba, bounds: Rect) -> DisplayNode {
    let DisplayNode::Element(mut e) = styled_elem(
        id,
        ElementKind::Sticky,
        DisplayGeom::Sticky(body.into()),
        Some(fill),
    ) else {
        panic!("styled_elem builds an element")
    };
    e.bounds = bounds;
    DisplayNode::Element(e)
}

/// `TOILE-UI-043`: the walk paints the nodes in the order it is handed,
/// an arrow between the elements around it. Reversed, the paint reverses.
#[test]
fn the_walk_paints_in_the_order_it_is_handed() {
    let (red, blue, green) = (
        Rgba::from_bits(0xFF00_00FF),
        Rgba::from_bits(0x0000_FFFF),
        Rgba::from_bits(0x00FF_00FF),
    );
    let a = filled("a", red, Rect::new(0.0, 0.0, 50.0, 50.0));
    let b = filled("b", green, Rect::new(20.0, 20.0, 70.0, 70.0));
    let c = arrow("c", blue, (-40.0, 30.0), (120.0, 30.0));
    let order = |nodes: Vec<DisplayNode>| {
        let surface = paint_pass(&board(nodes), &cam(), &Pass::default());
        let at = |want: Rgba| {
            surface
                .ops()
                .iter()
                .position(|op| match op {
                    DrawOp::FillPath { color: Some(k) } => {
                        *k == style_color(want, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE)
                    }
                    DrawOp::StrokePath { color: Some(k), .. } => {
                        *k == style_color(want, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE)
                    }
                    _ => false,
                })
                .expect("every node paints")
        };
        [at(red), at(blue), at(green)]
    };
    let [r, k, g] = order(vec![a.clone(), c.clone(), b.clone()]);
    assert!(r < k && k < g, "the arrow paints between: {r} {k} {g}");
    let [r, k, g] = order(vec![b, c, a]);
    assert!(g < k && k < r, "the order is the one handed: {r} {k} {g}");
}

/// `TOILE-UI-262`: a note's body is drawn in the ink chosen for its card,
/// never in the card colour, and it reads on every card. The runs are
/// shaped with the shipped face, so the loop cannot run empty.
#[test]
fn a_note_body_is_drawn_in_an_ink_that_reads_on_its_card() {
    let bounds = Rect::new(0.0, 0.0, 200.0, 160.0);
    let cards = [
        Rgba::from_bits(0xFEF0_8AFF),
        Rgba::from_bits(0xFFFF_FFFF),
        Rgba::from_bits(0x0000_00FF),
        STICKY_INK,
        Rgba::from_bits(0x1E3A_8AFF),
        Rgba::from_bits(0x7777_77FF),
        Rgba::from_bits(0xE539_35FF),
    ];
    for card in cards {
        let vp = board(vec![note("s", "Plan the week", card, bounds)]);
        let painted = runs(&paint_pass(&vp, &cam(), &Pass::default()));
        assert!(!painted.is_empty(), "card {card:08x}: no run was shaped");
        let ink = resolved_text_ink(TextHost::Sticky, None, Some(card)).expect("a note has an ink");
        assert_ne!(ink, card, "card {card:08x}");
        assert!(contrast(ink, card) >= 4.0, "card {card:08x}");
        for (color, _, _) in painted {
            assert_eq!(
                color,
                Some(style_color(
                    ink,
                    ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE
                )),
                "card {card:08x}"
            );
        }
    }
}

/// `TOILE-UI-264`: a group paints nothing between its own push and pop;
/// an embed and a nested document each paint the box that holds their place.
#[test]
fn a_group_paints_nothing_and_an_embed_holds_its_place() {
    let bounds = Rect::new(0.0, 0.0, 80.0, 60.0);
    let inner = |geom: DisplayGeom| {
        let surface = paint_pass(
            &board(vec![elem("x", geom, bounds)]),
            &cam(),
            &Pass::default(),
        );
        let ops = surface.ops();
        // The camera push, then the element's own push.
        let open = ops
            .iter()
            .enumerate()
            .filter(|(_, o)| matches!(o, DrawOp::PushTransform { .. }))
            .nth(1)
            .map(|(i, _)| i)
            .expect("the element pushes its transform");
        let close = open
            + ops[open..]
                .iter()
                .position(|o| matches!(o, DrawOp::PopTransform))
                .expect("and pops it");
        ops[open + 1..close].to_vec()
    };
    assert!(
        inner(DisplayGeom::Group).is_empty(),
        "a group paints nothing"
    );
    let doc = DisplayGeom::DocEmbed {
        document_id: Id::<ambre_core::id::Document>::mint(),
        doc_type: ambre_bus::DocType::Trame,
        focused: crate::message::InputFocus::Board,
    };
    for geom in [
        DisplayGeom::Embed(
            ambre_core::Validated::<crate::message::WebAddress>::parse("https://example.org").ok(),
        ),
        doc,
    ] {
        let ops = inner(geom.clone());
        assert!(
            matches!(ops[..], [DrawOp::FillPath { .. }, ..]),
            "{geom:?} paints a box: {ops:?}"
        );
    }
}

/// `TOILE-UI-044`: a body is laid out in board units and painted under the
/// camera transform, the page's layout. Its runs sit at the same board
/// point at every zoom, below the padded top of the card. The surface
/// rasterizes them at their screen size.
#[test]
fn a_body_is_laid_out_in_board_units_under_the_camera() {
    let bounds = Rect::new(-100.0, -80.0, 100.0, 80.0);
    let vp = board(vec![note(
        "s",
        "Plan",
        Rgba::from_bits(0xFEF0_8AFF),
        bounds,
    )]);
    let origin = |zoom: f64| {
        let mut cam = cam();
        cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        let painted = runs(&paint_pass(&vp, &cam, &Pass::default()));
        let (_, first, depth) = *painted.first().expect("the body is shaped");
        assert_eq!(depth, 1, "zoom {zoom}: a run under the camera transform");
        first.translation()
    };
    let one = origin(1.0);
    assert_eq!(origin(2.0), one, "the layout does not follow the zoom");
    assert_eq!(
        one.x,
        bounds.x0 + crate::ui::walk::TextHost::Sticky.inset().get()
    );
    assert!(one.y > bounds.y0 + crate::ui::walk::TextHost::Sticky.inset().get());
}

/// `TOILE-UI-265`: a rotated note rotates its body and its rules with it.
/// Each run and each rule carries the element's angle.
#[test]
fn a_rotated_note_carries_its_body_and_rules_round() {
    use std::f64::consts::FRAC_PI_6;
    let DisplayNode::Element(mut e) = rotated_elem(
        "s",
        DisplayGeom::Sticky("Plan the week".into()),
        Rect::new(0.0, 0.0, 200.0, 160.0),
        FRAC_PI_6,
    ) else {
        panic!("rotated_elem builds an element")
    };
    e.style.font.underline = ambre_core::Underline::Underlined;
    e.style.font.strikethrough = ambre_core::Strikethrough::Struck;
    let surface = paint_pass(
        &board(vec![DisplayNode::Element(e)]),
        &cam(),
        &Pass::default(),
    );
    let painted = runs(&surface);
    assert!(!painted.is_empty(), "the body is shaped");
    let ink = painted[0].0;
    for (_, tf, _) in painted {
        let c = tf.as_coeffs();
        assert!(
            (c[1].atan2(c[0]) - FRAC_PI_6).abs() < 1e-9,
            "a run turned {c:?}"
        );
    }
    let rules: Vec<f64> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            // The rules are drawn in the body's ink; other lines are chrome.
            DrawOp::StrokeLine { line, color, .. } if Some(*color) == ink => {
                Some((line.p1.y - line.p0.y).atan2(line.p1.x - line.p0.x))
            }
            _ => None,
        })
        .collect();
    assert!(
        rules.len() >= 2,
        "an underline and a strikethrough: {rules:?}"
    );
    for angle in rules {
        assert!((angle - FRAC_PI_6).abs() < 1e-9, "a rule at {angle}");
    }
}

/// `TOILE-UI-277` and `TOILE-UI-358`: the overridden element paints at the
/// override's bounds and rotation; the other one paints where it committed.
#[test]
fn an_override_moves_its_own_element_and_no_other() {
    let (at_a, at_b) = (
        Rect::new(0.0, 0.0, 40.0, 20.0),
        Rect::new(100.0, 0.0, 140.0, 20.0),
    );
    let tween = AnimatedElement {
        id: Id::<Element>::from_text("a".into()),
        bounds: Rect::new(20.0, 30.0, 80.0, 60.0),
        rotation: ambre_core::Radians::new(0.5),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(1.0).unwrap(),
        fill: None,
    };
    let mut pass = Pass::default();
    pass.images.insert(
        hh('f'),
        DecodedImage {
            pixels: vec![255u8; 2 * 2 * 4].into(),
            size: ambre_core::Size::new(Px::new(2), Px::new(2)),
        },
    );
    pass.anim.insert(tween.id.clone(), tween.clone());
    let vp = board(vec![
        elem("a", DisplayGeom::Image(Some(hh('f'))), at_a),
        elem("b", DisplayGeom::Image(Some(hh('f'))), at_b),
    ]);
    let surface = paint_pass(&vp, &cam(), &pass);
    let dests: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::DrawImage { dest, .. } => Some(*dest),
            _ => None,
        })
        .collect();
    assert_eq!(dests, vec![tween.bounds, at_b]);
    let pushes: Vec<Affine> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::PushTransform { transform } => Some(*transform),
            _ => None,
        })
        .collect();
    // The camera, then each element's own transform.
    assert_eq!(pushes[1..], [anim_transform(&tween), Affine::IDENTITY]);
}

/// `TOILE-UI-266`: the note under the inline editor paints its card and
/// no body. Its neighbour keeps its own, and nothing else changes.
#[test]
fn the_note_under_the_editor_paints_no_body() {
    let vp = board(vec![
        note(
            "a",
            "First",
            Rgba::from_bits(0xFEF0_8AFF),
            Rect::new(0.0, 0.0, 160.0, 120.0),
        ),
        note(
            "b",
            "Second note",
            Rgba::from_bits(0xFEF0_8AFF),
            Rect::new(200.0, 0.0, 360.0, 120.0),
        ),
    ]);
    let all = paint_pass(&vp, &cam(), &Pass::default());
    let editing = paint_pass(
        &vp,
        &cam(),
        &Pass {
            editing: Some(crate::ui::edit::EditTarget::Element(
                Id::<Element>::from_text("a".into()),
            )),
            ..Pass::default()
        },
    );
    // The bodies are laid out in board units, under the camera.
    let b_left = 200.0;
    let (before, after) = (runs(&all), runs(&editing));
    assert!(
        before.iter().any(|r| r.1.translation().x < b_left),
        "a has a body"
    );
    assert!(!after.is_empty(), "b keeps its body");
    assert!(
        after.iter().all(|r| r.1.translation().x >= b_left),
        "a body under the editor was painted"
    );
    let rest = |s: &RecordingSurface| -> Vec<DrawOp> {
        s.ops()
            .iter()
            .filter(|o| !matches!(o, DrawOp::Glyphs { .. }))
            .cloned()
            .collect()
    };
    assert_eq!(rest(&all), rest(&editing), "the cards are untouched");
}

/// `TOILE-UI-045` and `TOILE-UI-267`: the content pass opens on the board
/// background over the whole canvas. The grid lines follow on the board,
/// and presentation focus paints none.
#[test]
fn the_background_comes_first_and_focus_drops_the_grid() {
    let vp = board(vec![filled(
        "a",
        Rgba::from_bits(0xFF00_00FF),
        Rect::new(0.0, 0.0, 50.0, 50.0),
    )]);
    let canvas = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let dots = |s: &RecordingSurface| {
        s.count(|o| matches!(o, DrawOp::FillRect { color, .. } if *color == LIGHT_PALETTE.grid_dot))
    };
    for present in [PresentMode::Editing, PresentMode::Presenting] {
        let surface = paint_pass(
            &vp,
            &cam(),
            &Pass {
                present,
                ..Pass::default()
            },
        );
        assert_eq!(
            surface.ops().first(),
            Some(&DrawOp::FillRect {
                rect: canvas,
                color: LIGHT_PALETTE.ground
            }),
            "present {present:?}"
        );
        if present.is_presenting() {
            assert_eq!(dots(&surface).get(), 0, "focus paints no grid dot");
        } else {
            assert!(dots(&surface).get() > 0, "the board paints its grid");
        }
    }
}

/// `TOILE-UI-268`: several selected elements show their union box, and
/// neither a rotate knob nor a corner square.
#[test]
fn several_selected_elements_show_their_union_box_alone() {
    let vp = board(vec![
        elem(
            "a",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 50.0, 50.0),
        ),
        elem(
            "b",
            DisplayGeom::Rect(String::new().into()),
            Rect::new(100.0, 80.0, 150.0, 120.0),
        ),
    ]);
    let mut surface = RecordingSurface::new();
    let selection = [
        Id::<Element>::from_text("a".into()),
        Id::<Element>::from_text("b".into()),
    ];
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &selection,
            preview: None,
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let union = world_rect_to_screen(Rect::new(0.0, 0.0, 150.0, 120.0), &cam());
    let boxes: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::StrokeRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(boxes, vec![union], "one box, the union");
    let squares: Vec<Point> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::FillRect { rect, .. } => Some(rect.center()),
            _ => None,
        })
        .collect();
    assert!(squares.is_empty(), "no knob: {squares:?}");
}

/// `TOILE-UI-269`: a match the culled set does not hold is out of view,
/// and it gets no outline. The match in view gets its own.
#[test]
fn a_match_out_of_view_gets_no_outline() {
    let vp = board(vec![elem(
        "a",
        DisplayGeom::Rect(String::new().into()),
        Rect::new(0.0, 0.0, 50.0, 50.0),
    )]);
    let mut surface = RecordingSurface::new();
    let hits = [
        Id::<Element>::from_text("far".into()),
        Id::<Element>::from_text("a".into()),
    ];
    paint_overlay(
        &mut surface,
        &vp,
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: None,
            find_hits: &hits,
            find_focus: Some(&hits[0]),
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let outlines: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|o| match o {
            DrawOp::StrokeRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    let a = world_rect_to_screen(Rect::new(0.0, 0.0, 50.0, 50.0), &cam());
    assert_eq!(outlines.len(), 1, "{outlines:?}");
    assert!(outlines[0].contains(a.center()), "the outline is a's");
}

/// `TOILE-UI-270`: each preview paints over an empty overlay, on the
/// geometry it will commit. The marquee is a screen rectangle; the rest
/// are world paths under the camera, at a screen-constant width.
#[test]
fn every_preview_tracks_the_geometry_it_will_commit() {
    let mut cam = cam();
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    let r = Rect::new(10.0, 20.0, 110.0, 70.0);
    let mut pen = BezPath::new();
    pen.move_to((0.0, 0.0));
    pen.curve_to((10.0, 40.0), (60.0, 40.0), (70.0, 0.0));
    let pts = vec![
        Point::new(5.0, 5.0),
        Point::new(45.0, 25.0),
        Point::new(85.0, 5.0),
    ];
    let paint = |p: &Preview| {
        let mut surface = RecordingSurface::new();
        paint_overlay(
            &mut surface,
            &board(Vec::new()),
            &cam,
            &LIGHT_PALETTE,
            Marks {
                selection: &[],
                preview: Some(p),
                find_hits: &[],
                find_focus: None,
                gesture: &HashMap::default(),
                arrows: &[],
            },
            PresentMode::Editing,
        );
        surface.ops().to_vec()
    };
    let world = cam.world_to_screen();
    let stroked = |ops: &[DrawOp], bounds: Rect, px: f64| match ops {
        [
            DrawOp::PushTransform { transform },
            DrawOp::StrokePath {
                color,
                bounds: b,
                width,
            },
            DrawOp::PopTransform,
        ] => {
            assert_eq!(*transform, world, "under the camera");
            assert_eq!(*color, Some(LIGHT_PALETTE.selection));
            let off = [
                b.x0 - bounds.x0,
                b.y0 - bounds.y0,
                b.x1 - bounds.x1,
                b.y1 - bounds.y1,
            ];
            assert!(
                off.iter().all(|d| d.abs() < 1e-9),
                "{b:?} is not {bounds:?}"
            );
            assert_eq!(width.get() * cam.zoom.get(), px, "a screen-constant width");
        }
        other => panic!("one stroked path: {other:?}"),
    };
    let ops = paint(&Preview::Marquee(r));
    assert_eq!(
        ops,
        vec![DrawOp::StrokeRect {
            rect: world_rect_to_screen(r, &cam),
            color: LIGHT_PALETTE.selection,
            width: ambre_core::Px::<ambre_core::Surface>::new(1.0)
        }]
    );
    for shape in [
        DrawnShape::Rectangle,
        DrawnShape::Rounded,
        DrawnShape::Ellipse,
        DrawnShape::Triangle,
        DrawnShape::Flow(crate::message::FlowShape::Cylinder),
    ] {
        let area = crate::message::DrawnArea::upright(r);
        stroked(&paint(&Preview::Shape { shape, area }), r, 1.5);
    }
    let (a, b) = (Point::new(r.x1, r.y0), Point::new(r.x0, r.y1));
    let line = Preview::Shape {
        shape: DrawnShape::Line,
        area: crate::message::DrawnArea::line(a, b),
    };
    stroked(&paint(&line), r, 1.5);
    let (from, to) = (Point::new(-30.0, 10.0), Point::new(90.0, 60.0));
    stroked(
        &paint(&Preview::Connector(WireShown {
            line: polyline_path(&[from, to]),
            over: None,
        })),
        Rect::from_points(from, to),
        1.5,
    );
    stroked(&paint(&Preview::Pen(pen.clone())), pen.control_box(), 1.5);
    stroked(
        &paint(&Preview::Stroke(pts)),
        Rect::new(5.0, 5.0, 85.0, 25.0),
        2.0,
    );
}

/// `TOILE-UI-557`: over a shape, the drag of an arrow strokes the edge of the
/// shape and its five dots. It fills the place the end lands on.
#[test]
fn an_arrow_over_a_shape_shows_its_dots() {
    let edge = Rect::new(0.0, 0.0, 80.0, 40.0);
    let shown = Preview::Connector(WireShown {
        line: polyline_path(&[Point::new(-50.0, 20.0), Point::new(0.0, 20.0)]),
        over: Some(super::super::tool::Dots {
            edge: rect_path(edge),
            at: [
                Point::new(40.0, 0.0),
                Point::new(80.0, 20.0),
                Point::new(40.0, 40.0),
                Point::new(0.0, 20.0),
                Point::new(40.0, 20.0),
            ],
            lands: Point::new(0.0, 20.0),
        }),
    });
    let mut surface = RecordingSurface::new();
    paint_overlay(
        &mut surface,
        &board(Vec::new()),
        &cam(),
        &LIGHT_PALETTE,
        Marks {
            selection: &[],
            preview: Some(&shown),
            find_hits: &[],
            find_focus: None,
            gesture: &HashMap::default(),
            arrows: &[],
        },
        PresentMode::Editing,
    );
    let ops = surface.ops().to_vec();
    let strokes = ops
        .iter()
        .filter(|op| matches!(op, DrawOp::StrokePath { .. }));
    let fills = ops
        .iter()
        .filter(|op| matches!(op, DrawOp::FillPath { .. }));
    assert_eq!((strokes.count(), fills.count()), (7, 6), "{ops:?}");
}

// The generated light palette, which every host test reads.
const LIGHT_PALETTE: Palette = ambre_canvas::theme::LIGHT;

/// `TOILE-UI-446`, the painting half: a stroke with no colour of its own
/// reads on every ground, in both themes. The contrast is read off the
/// stroked path against the fill of the ground, at the WCAG 2 AA ratio.
#[test]
fn a_stroke_with_no_colour_reads_on_every_ground_in_both_themes() {
    let to_rgba = |c: Color| {
        let [r, g, b, a] = c.to_rgba8().to_u8_array();
        Rgba::from_channels(r, g, b, a)
    };
    let grounds = [
        crate::message::BoardGround::Theme,
        crate::message::BoardGround::Tint(Rgba::from_bits(0xFFFF_FFFF)),
        crate::message::BoardGround::Tint(Rgba::from_bits(0x1D1A_16FF)),
    ];
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let palette = theme.palette();
        for ground in grounds {
            let mut stroke = styled_elem(
                "d",
                ElementKind::Drawing,
                DisplayGeom::Stroke(vec![Point::new(0.0, 0.0), Point::new(50.0, 20.0)]),
                None,
            );
            if let DisplayNode::Element(e) = &mut stroke {
                e.style.stroke_w = Px::new(2.0);
            }
            let mut path = BezPath::new();
            path.move_to((0.0, 40.0));
            path.line_to((60.0, 40.0));
            // `TOILE-UI-452`: an arrow with no colour reads the same way.
            let arrow = DisplayNode::Connector(DisplayConnector {
                id: Id::<Connector>::from_text("c".into()),
                path,
                path_type: Default::default(),
                style: ElementStyle {
                    stroke: None,
                    ..ElementStyle::default()
                },
                arrows: crate::message::EndCaps {
                    start: crate::message::Cap::Plain,
                    end: crate::message::Cap::Arrow,
                },
                label: String::new(),
            });
            let vp = DisplayViewport {
                version: ambre_core::Seq::ZERO,
                grid_unit: grid::BASE_GRID,
                ground,
                pins: Vec::new(),
                slides: Default::default(),
                reactions: Default::default(),
                viewport: Default::default(),
                nodes: vec![stroke, arrow],
            };
            let mut surface = RecordingSurface::new();
            let mut font_cx = FontContext::new();
            let mut tc = TextCache::new();
            paint_content(
                &mut surface,
                &cam(),
                Scene {
                    grid: crate::ui::grid::GridShown::Hidden,
                    viewport: &vp,
                    palette,
                    images: &HashMap::default(),
                    charts: &crate::ui::walk::ChartLayouts::default(),
                    anim: &HashMap::default(),
                },
                BoardWalk {
                    font_cx: &mut font_cx,
                    text_cache: &mut tc,
                },
                None,
                PresentMode::Editing,
            );
            let floor = to_rgba(grid::GroundColours::of(palette, ground).ground);
            let inks: Vec<Rgba> = surface
                .ops()
                .iter()
                .filter_map(|op| match op {
                    DrawOp::StrokePath { color: Some(c), .. } => Some(to_rgba(*c)),
                    _ => None,
                })
                .collect();
            assert_eq!(inks.len(), 2, "{theme:?} {ground:?}: a stroke and an arrow");
            for ink in inks {
                assert!(
                    contrast(ink, floor) >= 4.5,
                    "{theme:?} {ground:?}: the ink reads at {}",
                    contrast(ink, floor)
                );
            }
        }
    }
}

/// `TOILE-UI-447`: a note casts the soft shadow of the mockup, as from a
/// light at the top left. The stack of layers widens from inside the card
/// to outside it. It shows past the right and bottom edges, and no layer
/// reaches past the top or left edge. The layers together carry the
/// mockup's alpha.
#[test]
fn a_note_casts_a_soft_shadow_to_the_right_and_below() {
    let card = Rect::new(0.0, 0.0, 120.0, 120.0);
    let layers: Vec<Rect> = crate::ui::walk::sticky_shadow_layers(card).collect();
    assert_eq!(layers.len(), 6, "six layers stand in for the blur");
    for pair in layers.windows(2) {
        assert!(pair[1].width() > pair[0].width(), "each layer is wider");
    }
    let (inner, outer) = (layers[0], layers[5]);
    assert!(
        inner.x0 > card.x0 && inner.x1 < card.x1,
        "the stack starts inside"
    );
    assert!(outer.x1 > card.x1 && outer.y1 > card.y1, "and ends outside");
    for layer in &layers {
        assert!(
            layer.x0 >= card.x0 && layer.y0 >= card.y0,
            "no shadow past the top or the left edge: {layer:?}"
        );
    }
    let alpha = u32::from(crate::ui::walk::SHADOW_LAYER.channels()[3]) * layers.len() as u32;
    assert!(
        (0x20..=0x24).contains(&alpha),
        "the layers carry #0002: {alpha:#x}"
    );
    // Painted: the six layers come first, then the card.
    let fill = Rgba::from_bits(0xFFF3_A8FF);
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![styled_elem(
            "s",
            ElementKind::Sticky,
            DisplayGeom::Sticky(String::new().into()),
            Some(fill),
        )],
    };
    let surface = paint(&vp);
    let fills: Vec<Color> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillPath { color: Some(c) } => Some(*c),
            _ => None,
        })
        .collect();
    let card_at = fills
        .iter()
        .position(|c| *c == style_color(fill, ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE))
        .expect("the card is painted");
    let shadows = fills[..card_at]
        .iter()
        .filter(|c| {
            let [r, g, b, a] = c.to_rgba8().to_u8_array();
            (r, g, b) == (0, 0, 0) && a > 0 && a < 0x10
        })
        .count();
    assert_eq!(shadows, 6, "six faint layers sit under the card");
}

/// The body of a note with an automatic size, as the walk lays it out:
/// the baseline of its last line, and its size.
fn note_body_bottom(text: &str, bounds: Rect) -> f64 {
    let mut node = styled_elem(
        "s",
        ElementKind::Sticky,
        DisplayGeom::Sticky(text.into()),
        Some(Rgba::from_bits(0xFFF3_A8FF)),
    );
    if let DisplayNode::Element(e) = &mut node {
        e.bounds = bounds;
        e.style = ElementStyle::for_kind(ElementKind::Sticky);
    }
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![node],
    };
    paint(&vp)
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs { transform, .. } => Some(transform.translation().y),
            _ => None,
        })
        .fold(f64::MIN, f64::max)
}

/// `TOILE-UI-448`: a body that outgrows its card shrinks until its last line
/// sits inside the card. A short body keeps the size that tracks the card,
/// and a body too long for any legible size stops at the floor.
#[test]
fn a_long_note_body_shrinks_to_fit_its_card_down_to_the_floor() {
    let card = Rect::new(0.0, 0.0, 120.0, 120.0);
    let long =
        "Customers find the offer mostly by word of mouth, and come back when a friend asks.";
    let bottom = note_body_bottom(long, card);
    assert!(bottom > card.y0, "the body is drawn");
    assert!(
        bottom <= card.y1 - crate::ui::walk::TextHost::Sticky.inset().get(),
        "the last line sits inside the card: {bottom}"
    );
    let style = ElementStyle::for_kind(ElementKind::Sticky);
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    let mut fit = |text: &str| {
        crate::ui::walk::fitted_body_size(
            BoardWalk {
                font_cx: &mut font_cx,
                text_cache: &mut tc,
            },
            &text.into(),
            TextHost::Sticky,
            &style,
            card,
        )
    };
    assert_eq!(
        fit("hi"),
        sticky_font_size(card),
        "a short body keeps its size"
    );
    assert!(fit(long) < sticky_font_size(card), "a long one shrinks");
    assert_eq!(
        fit(&long.repeat(40)),
        crate::ui::walk::STICKY_FONT_FLOOR,
        "and stops at the floor"
    );
}

/// `TOILE-UI-448`: the size a run states counts in the fit, so one large
/// letter shrinks the letters that follow the card.
#[test]
fn a_large_run_shrinks_the_rest_of_its_note() {
    use ambre_core::index::{Pos, Span};
    let card = Rect::new(0.0, 0.0, 120.0, 120.0);
    let style = ElementStyle::for_kind(ElementKind::Sticky);
    let (mut font_cx, mut tc) = (FontContext::new(), TextCache::new());
    let mut fit = |body: &crate::message::Body| {
        crate::ui::walk::fitted_body_size(
            BoardWalk {
                font_cx: &mut font_cx,
                text_cache: &mut tc,
            },
            body,
            crate::ui::walk::TextHost::Sticky,
            &style,
            card,
        )
    };
    let mut body = crate::message::Body::from("hi\none\ntwo");
    let plain = fit(&body);
    body.restyle(Span::new(Pos::new(0), Pos::new(2)), |look| {
        look.size = ambre_core::FontSize::new(45.0);
    });
    assert!(fit(&body) < plain, "{:?} against {plain:?}", fit(&body));
}

/// The rectangle body painted for a lone rectangle with `corner`: the first
/// filled outline of the walk.
fn painted_rect_body(corner: Px<ambre_core::StoredBoard>) -> BezPath {
    let DisplayNode::Element(mut e) = elem(
        "r",
        DisplayGeom::Rect(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 60.0),
    ) else {
        panic!("elem builds an element")
    };
    e.style.corner = corner;
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Element(e)],
    };
    paint(&vp)
        .filled_paths()
        .first()
        .cloned()
        .expect("the rectangle fills its body")
}

/// `TOILE-UI-454`: a rectangle paints the corner radius its style stores, so
/// a rectangle born with rounded corners reads rounded on the board. A square
/// one stays square.
#[test]
fn a_rectangle_paints_the_corner_radius_it_stores() {
    let curves = |p: &BezPath| {
        p.elements()
            .iter()
            .filter(|el| matches!(el, kurbo::PathEl::CurveTo(..)))
            .count()
    };
    assert_eq!(
        curves(&painted_rect_body(crate::message::SHAPE_CORNER)),
        4,
        "one arc per corner"
    );
    assert_eq!(
        curves(&painted_rect_body(Px::<ambre_core::StoredBoard>::ZERO)),
        0,
        "a square rectangle stays square"
    );
}

/// A lone arrow from (0, 40) to (200, 40) with `arrows`, its stroke `w` wide.
fn arrow_viewport(arrows: crate::message::EndCaps, w: f32) -> DisplayViewport {
    let mut path = ambre_draw::BezPath::new();
    path.move_to((0.0, 40.0));
    path.line_to((200.0, 40.0));
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Connector(DisplayConnector {
            id: Id::<Connector>::from_text("c".into()),
            path,
            path_type: Default::default(),
            style: ElementStyle {
                stroke_w: Px::<ambre_core::StoredBoard>::new(w),
                ..ElementStyle::default()
            },
            arrows,
            label: String::new(),
        })],
    }
}

/// `TOILE-UI-455`: an arrow paints a filled head at each end its caps mark,
/// and none at a plain end. The head is a triangle seven stroke widths long
/// and wide, its tip a fifth of its length past the end it marks.
#[test]
fn an_arrow_paints_a_head_at_the_end_its_caps_mark() {
    use crate::message::{Cap, EndCaps};
    let new_arrow = EndCaps {
        start: Cap::Plain,
        end: Cap::Arrow,
    };
    let surface = paint(&arrow_viewport(new_arrow, 2.0));
    let heads = surface.filled_paths();
    assert_eq!(heads.len(), 1, "one head, at the end alone");
    let head = heads[0].control_box();
    // Fourteen long, the tip 2.8 past the end at x = 200.
    assert!((head.x1 - 202.8).abs() < 1e-9, "the tip: {head:?}");
    assert!((head.x0 - 188.8).abs() < 1e-9, "the base: {head:?}");
    assert!((head.height() - 14.0).abs() < 1e-9, "the width: {head:?}");
    assert!((head.center().y - 40.0).abs() < 1e-9, "on the line");

    let both = paint(&arrow_viewport(
        EndCaps {
            start: Cap::Arrow,
            end: Cap::Arrow,
        },
        1.0,
    ));
    let starts: Vec<f64> = both
        .filled_paths()
        .iter()
        .map(|p| p.control_box().x0)
        .collect();
    assert_eq!(both.filled_paths().len(), 2, "a head at each end");
    assert!(
        starts.iter().any(|x| (x + 1.4).abs() < 1e-9),
        "the start head points back past x = 0: {starts:?}"
    );
    let plain = paint(&arrow_viewport(
        EndCaps {
            start: Cap::Plain,
            end: Cap::Plain,
        },
        1.0,
    ));
    assert!(plain.filled_paths().is_empty(), "a plain arrow has no head");
}

/// `TOILE-UI-457`: a note body starts 16 board units inside its card, the
/// 12 px padding of the mockup at its zoom of 75 percent. The inline editor
/// takes the same inset, so the body does not move when an edit opens. A
/// text element keeps the narrow inset of the other bodies.
#[test]
fn a_note_body_starts_at_the_inset_of_the_mockup() {
    use crate::ui::walk::TextHost;
    let bounds = Rect::new(-100.0, -80.0, 100.0, 80.0);
    let vp = board(vec![note(
        "s",
        "Plan",
        Rgba::from_bits(0xFEF0_8AFF),
        bounds,
    )]);
    let painted = runs(&paint_pass(&vp, &cam(), &Pass::default()));
    let (_, first, _) = *painted.first().expect("the body is shaped");
    assert_eq!(first.translation().x, bounds.x0 + 16.0, "the note inset");
    assert!(first.translation().y > bounds.y0 + 16.0, "below the inset");
    let zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(0.75);
    assert_eq!(
        crate::ui::edit::InlineEditor::pad(zoom, TextHost::Sticky.inset()).get(),
        12.0,
        "the editor of a note pads by the mockup's 12 px at 75 percent"
    );
    assert_eq!(
        crate::ui::edit::InlineEditor::pad(zoom, TextHost::Text.inset()).get(),
        3.0,
        "a text element keeps the narrow inset"
    );
}

/// `TOILE-UI-492`: a frame of the show carries its slide number in an accent
/// disc, and its title moves right of it. A frame outside the show keeps its
/// title at its corner and paints no disc.
#[test]
fn a_frame_of_the_show_paints_its_slide_number_before_its_title() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let mut vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![elem("f", DisplayGeom::Frame("Agenda".to_owned()), bounds)],
    };
    let paint = |vp: &DisplayViewport| {
        let mut surface = RecordingSurface::new();
        let mut font_cx = FontContext::new();
        let mut tc = TextCache::new();
        paint_content(
            &mut surface,
            &cam(),
            Scene {
                grid: grid::GridShown::Hidden,
                viewport: vp,
                palette: &LIGHT_PALETTE,
                images: &HashMap::default(),
                charts: &crate::ui::walk::ChartLayouts::default(),
                anim: &HashMap::default(),
            },
            BoardWalk {
                font_cx: &mut font_cx,
                text_cache: &mut tc,
            },
            None,
            PresentMode::Editing,
        );
        surface.ops().iter().any(
            |op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == LIGHT_PALETTE.selection),
        )
    };
    let band = |vp: &DisplayViewport| frame_bands(vp, &cam()).next().expect("a band").1;
    let plain = band(&vp);
    assert!(!paint(&vp), "a frame outside the show paints no number");
    vp.slides.insert(
        Id::<Element>::from_text("f".to_owned()),
        ambre_core::index::Pos::ZERO,
    );
    let numbered = band(&vp);
    assert!(
        numbered.x0 > plain.x0,
        "the title moves right of the number: {numbered:?} after {plain:?}"
    );
    assert!(paint(&vp), "the number sits in an accent disc");
}
