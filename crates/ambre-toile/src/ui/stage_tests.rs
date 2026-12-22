use super::*;
use crate::message::{DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementKind};
use crate::message::{ElementStyle, ShapeKind};
use crate::ui::grid;
use ambre_canvas::TextCache;

const LIGHT_PALETTE: ambre_canvas::Palette = ambre_canvas::theme::LIGHT;
use ambre_core::hash::HashMap;
use ambre_core::id::{Element, Id};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{Affine, FontContext, Size};

fn cam() -> ViewportTransform {
    ViewportTransform::new(Size::new(1000.0, 800.0))
}

fn board() -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: grid::BASE_GRID,
        snap: crate::message::GridSnap::Free,
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![DisplayNode::Element(DisplayElement {
            id: Id::<Element>::from_text("r".to_owned()),
            kind: ElementKind::Shape(ShapeKind::Rect),
            transform: Affine::IDENTITY,
            bounds: Rect::new(0.0, 0.0, 50.0, 50.0),
            locked: crate::message::LockState::Unlocked,
            style: ElementStyle::default(),
            geom: DisplayGeom::Rect(String::new()),
            link: None,
            group: None,
        })],
    }
}

fn paint(stage: Stage) -> RecordingSurface {
    let vp = board();
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    paint_stage(
        &mut surface,
        &cam(),
        Scene {
            grid: grid::GridShown::Shown,
            viewport: &vp,
            palette: &LIGHT_PALETTE,
            images: &HashMap::default(),
            anim: &HashMap::default(),
        },
        BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        stage,
    );
    surface
}

/// `TOILE-UI-470`: the show paints the letterbox over the whole screen, then
/// the slide clipped to its frame on screen, and nothing outside it.
#[test]
fn the_slide_paints_inside_its_frame_and_the_rest_is_letterbox() {
    let window = Rect::new(100.0, 50.0, 900.0, 500.0);
    let surface = paint(Stage {
        window,
        blank: None,
    });
    assert!(matches!(
        surface.ops().first(),
        Some(DrawOp::FillRect { rect, color }) if *color == LETTERBOX && *rect == Rect::new(0.0, 0.0, 1000.0, 800.0)
    ));
    assert_eq!(
        surface.clip_rects().first(),
        Some(&window),
        "the first clip is the frame"
    );
    assert!(surface.clips_balanced());
    assert!(
        surface
            .count(|op| matches!(op, DrawOp::PushTransform { .. }))
            .get()
            >= 1,
        "the board walk runs inside the clip"
    );
}

/// `TOILE-UI-479`: a blank screen paints its colour alone, and no slide.
#[test]
fn a_blank_screen_paints_its_colour_alone() {
    for (blank, colour) in [
        (Blank::Black, Color::from_rgba8(0, 0, 0, 255)),
        (Blank::White, Color::from_rgba8(255, 255, 255, 255)),
    ] {
        let surface = paint(Stage {
            window: Rect::new(0.0, 0.0, 10.0, 10.0),
            blank: Some(blank),
        });
        assert_eq!(surface.ops().len(), 1, "{blank:?}");
        assert_eq!(surface.fill_colors(), [colour]);
    }
}

/// `TOILE-UI-470`: the window is the frame on screen. A glide widens it to
/// both frames, and a slide with no frame takes the screen.
#[test]
fn the_window_follows_the_frame_on_screen() {
    let cam = cam();
    let to = cam
        .screen_to_world()
        .transform_rect_bbox(Rect::new(100.0, 100.0, 500.0, 400.0));
    let from = cam
        .screen_to_world()
        .transform_rect_bbox(Rect::new(600.0, 100.0, 1400.0, 400.0));
    let near = |a: Rect, b: Rect| {
        (a.x0 - b.x0).abs() + (a.y0 - b.y0).abs() + (a.x1 - b.x1).abs() + (a.y1 - b.y1).abs() < 1e-6
    };
    assert!(near(
        stage_window(&cam, Some(from), Some(to), Glide::Still),
        Rect::new(100.0, 100.0, 500.0, 400.0)
    ));
    assert!(
        near(
            stage_window(&cam, Some(from), Some(to), Glide::Moving),
            Rect::new(100.0, 100.0, 1000.0, 400.0)
        ),
        "the union, cut to the screen"
    );
    assert!(near(
        stage_window(&cam, None, None, Glide::Still),
        Rect::new(0.0, 0.0, 1000.0, 800.0)
    ));
}
