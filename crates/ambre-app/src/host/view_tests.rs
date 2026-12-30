//! The body of a Toile note beside the mockup, measured off the glyph runs
//! the board walk paints in the browser.
//!
//! The note is the one `research/mockups/shared-chrome.html` draws: 170 by
//! 130 board units, a lemon card, a body of 10 points in ink `#4a4020`. Each
//! run is one line, so its origin gives the baseline of that line. The test
//! fetches the shipped faces from `/fonts/`, as the application does: a font
//! embedded in a binary is refused (`CANVAS-018`). So it lives in the crate
//! whose root holds those faces, which the test runner serves.

use ambre_canvas::{TextCache, Theme};
use ambre_core::id::{Element, Id};
use ambre_core::{FontBytes, FontFamily, FontSize, Payload, Rgba, StaticKey};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{Affine, Color, Rect};
use ambre_toile::message::{
    BoardGround, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementKind,
    ElementStyle, FontSizeChoice, LockState, PresentMode,
};
use ambre_toile::ui::ViewportTransform;
use ambre_toile::ui::grid::GridShown;
use ambre_toile::ui::render::{Scene, paint_content};
use ambre_toile::ui::walk::BoardWalk;
use wasm_bindgen_test::wasm_bindgen_test;

/// The words of the mockup's note.
const WORDS: &str = "Customers find the offer mostly by word of mouth.";

/// The lines the mockup breaks those words into, at its wrap of 104 px at
/// its board zoom of 75 percent. A run draws no glyph for the space it
/// breaks at, so a line holds one glyph per character here.
const MOCKUP_LINES: [&str; 3] = ["Customers find the", "offer mostly by word", "of mouth."];

/// The card of the mockup's note, in board units.
const CARD: Rect = Rect::new(10.0, 300.0, 180.0, 430.0);

/// The inset of a note body, in board units.
const INSET: f64 = 16.0;

/// The lemon card and the ink the mockup draws on it.
const LEMON: Rgba = Rgba::from_bits(0xFFF3_A8FF);
const MOCKUP_INK: Rgba = Rgba::from_bits(0x4A40_20FF);

/// The faces the walk may shape the body in: the sans, and the serif with
/// the face that stands in for it.
async fn shipped_fonts() -> ambre_draw::FontContext {
    let mut faces = Vec::new();
    // The runner serves the root of this crate, so `/fonts/` holds the faces
    // the application ships, at the paths the application fetches them from.
    for path in [
        "/fonts/NotoSans-Regular.ttf",
        "/fonts/DejaVuSerif.ttf",
        "/fonts/NotoSerif-Regular.ttf",
    ] {
        let bytes = ambre_canvas::host::fetch_bytes(StaticKey::new(path)).await;
        faces.push(Payload::<FontBytes>::new(bytes.unwrap()));
    }
    ambre_canvas::fonts::font_context_from_bytes(faces)
}

/// The mockup's note, in `family`, with the style the chrome shots give it.
fn mockup_note(family: FontFamily) -> DisplayNode {
    let mut style = ElementStyle::for_kind(ElementKind::Sticky);
    style.fill = Some(LEMON);
    style.text_color = Some(MOCKUP_INK);
    style.font.family = Some(family);
    style.font.size = FontSizeChoice::fixed(FontSize::from_whole_points(10)).unwrap();
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text("note".to_owned()),
        kind: ElementKind::Sticky,
        transform: Affine::IDENTITY,
        bounds: CARD,
        locked: LockState::Unlocked,
        style,
        geom: DisplayGeom::Sticky(WORDS.into()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

/// Each glyph run of the body, as its glyph count, its colour and its origin,
/// shaped on `font_cx`.
fn body_runs(
    font_cx: &mut ambre_draw::FontContext,
    node: DisplayNode,
    theme: Theme,
) -> Vec<(u32, Option<Color>, Affine)> {
    let vp = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: ambre_toile::ui::grid::BASE_GRID,
        ground: BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes: vec![node],
    };
    let mut surface = RecordingSurface::new();
    // The context holds every face the body asks for. A cache that fetches
    // would arm the lazy serif in the background. Those fetches would still
    // run when the next test of the page fetches its own faces.
    let mut cache = TextCache::over_held_faces();
    paint_content(
        &mut surface,
        &ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0)),
        Scene {
            grid: GridShown::Hidden,
            viewport: &vp,
            palette: theme.palette(),
            images: &Default::default(),
            charts: &ambre_toile::ui::walk::ChartLayouts::default(),
            anim: &Default::default(),
        },
        BoardWalk {
            font_cx,
            text_cache: &mut cache,
        },
        None,
        PresentMode::Editing,
    );
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                glyph_count,
                color,
                transform,
            } => Some((glyph_count.get(), *color, *transform)),
            _ => None,
        })
        .collect()
}

/// The baselines of the runs of `runs`, top to bottom.
fn baselines(runs: &[(u32, Option<Color>, Affine)]) -> Vec<f64> {
    runs.iter().map(|(_, _, at)| at.translation().y).collect()
}

/// The line height: in both themes, the baselines of a note
/// body stand 1.45 times its size apart, as the mockup sets them. The
/// shaper sets each baseline on a whole unit. So one pitch is off by up to
/// a unit, and the span from the first to the last line by less than one.
#[wasm_bindgen_test]
async fn a_note_body_sets_its_lines_as_the_mockup() {
    let pitch = f64::from(FontSize::from_whole_points(10).to_px().get()) * 1.45;
    let mut font_cx = shipped_fonts().await;
    for theme in [Theme::Light, Theme::Dark] {
        let lines = baselines(&body_runs(
            &mut font_cx,
            mockup_note(FontFamily::Serif),
            theme,
        ));
        assert!(!lines.is_empty(), "{theme:?}: the body paints no line");
        let (first, last) = (lines.first().unwrap(), lines.last().unwrap());
        let gaps = u32::try_from(lines.len() - 1).unwrap();
        assert!(gaps >= 1, "{theme:?}: the body breaks into lines");
        let span = last - first;
        assert!(
            (span - pitch * f64::from(gaps)).abs() < 1.0,
            "{theme:?}: {gaps} gaps span {span} units, not {gaps} times {pitch}"
        );
        for (above, below) in lines.iter().zip(lines.iter().skip(1)) {
            assert!(
                (below - above - pitch).abs() <= 1.0,
                "{theme:?}: two lines stand {} units apart, not {pitch}",
                below - above
            );
        }
    }
}

/// The wrap: in both themes, a note body in the serif
/// breaks into the lines of the mockup, each starting at the inset. The
/// width left between the two insets holds "offer mostly by word".
#[wasm_bindgen_test]
async fn a_note_body_wraps_as_the_mockup() {
    let mut font_cx = shipped_fonts().await;
    for theme in [Theme::Light, Theme::Dark] {
        let runs = body_runs(&mut font_cx, mockup_note(FontFamily::Serif), theme);
        let counts: Vec<u32> = runs.iter().map(|(count, _, _)| *count).collect();
        let mockup: Vec<u32> = MOCKUP_LINES
            .iter()
            .map(|line| u32::try_from(line.chars().count()).unwrap())
            .collect();
        assert_eq!(
            counts, mockup,
            "{theme:?}: the glyphs of each line against {MOCKUP_LINES:?}"
        );
        for (_, _, at) in &runs {
            assert!(
                (at.translation().x - (CARD.x0 + INSET)).abs() < 0.01,
                "{theme:?}: a line starts off the inset"
            );
        }
    }
}

/// The ink: in both themes, every run of a note body draws
/// in the ink its style names, opaque, as the mockup draws `#4a4020`.
#[wasm_bindgen_test]
async fn a_note_body_draws_the_ink_of_the_mockup() {
    let [r, g, b, a] = MOCKUP_INK.channels();
    let mut font_cx = shipped_fonts().await;
    for theme in [Theme::Light, Theme::Dark] {
        let runs = body_runs(&mut font_cx, mockup_note(FontFamily::Serif), theme);
        assert!(!runs.is_empty(), "{theme:?}: the body paints");
        for (_, color, _) in runs {
            assert_eq!(
                color.map(|c| c.to_rgba8().to_u8_array()),
                Some([r, g, b, a]),
                "{theme:?}: the ink of a run"
            );
        }
    }
}
