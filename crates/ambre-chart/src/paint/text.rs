//! The texts of a chart, shaped on the faces of the application.

use ambre_core::Validated;
use ambre_draw::{
    Affine, Brush, BundledFamily, Color, DrawSurface, FontContext, FontWeight, Layout,
    LayoutContext, LayoutText, ParleyBrush, Point, PositionedLayoutItem, Rect, StyleProperty,
    text_builder,
};

use super::inks::Ink;
use crate::look::ChartText;

/// What a text of a chart is, which sets its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Title,
    /// A name of the legend.
    Name,
    /// A tick, a label or the title of an axis.
    Axis,
}

/// The two contexts a text is shaped with. The screen, the Logic thread and
/// the PDF each hold their own.
pub struct Shaper<'a> {
    pub font_cx: &'a mut FontContext,
    pub layout_cx: &'a mut LayoutContext<ParleyBrush>,
}

/// One text at its place.
pub(super) struct Written {
    pub(super) layout: Layout<ParleyBrush>,
    pub(super) text: Validated<ChartText>,
    /// The top left corner.
    pub(super) at: Point,
    pub(super) ink: Ink,
}

impl Shaper<'_> {
    /// Shape `text` at the origin, on lines of `width` at most.
    pub(super) fn write(
        &mut self,
        text: Validated<ChartText>,
        role: Role,
        width: f64,
        ink: Ink,
    ) -> Written {
        let mut builder = text_builder(
            self.layout_cx,
            self.font_cx,
            text.as_str(),
            BundledFamily::Sans,
        );
        builder.push_default(StyleProperty::FontSize(match role {
            Role::Title => 14.0,
            Role::Name => 11.5,
            Role::Axis => 11.0,
        }));
        if role == Role::Title {
            builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
        }
        let mut layout = builder.build();
        // parley lays out in f32.
        layout.break_all_lines(Some(width as f32));
        Written {
            layout,
            text,
            at: Point::ZERO,
            ink,
        }
    }
}

impl Written {
    pub(super) fn width(&self) -> f64 {
        f64::from(self.layout.width())
    }

    pub(super) fn height(&self) -> f64 {
        f64::from(self.layout.height())
    }

    pub(super) fn bounds(&self) -> Rect {
        Rect::from_origin_size(self.at, (self.width(), self.height()))
    }

    /// The text with its top left corner at `at`.
    pub(super) fn from(self, at: impl Into<Point>) -> Self {
        Self {
            at: at.into(),
            ..self
        }
    }

    /// The text ending at `right`, its middle at `middle`.
    pub(super) fn ending(self, right: f64, middle: f64) -> Self {
        let at = (right - self.width(), middle - self.height() / 2.0);
        self.from(at)
    }

    /// The text centred on `centre`.
    pub(super) fn centred(self, centre: Point) -> Self {
        let at = centre - (self.width() / 2.0, self.height() / 2.0);
        self.from(at)
    }
}

impl Written {
    pub(super) fn paint<S: DrawSurface + ?Sized>(&self, color: Color, surface: &mut S) {
        let brush = Brush::Solid(color);
        for line in self.layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let at = self.at + (f64::from(run.offset()), f64::from(run.baseline()));
                surface.draw_glyphs(
                    &run,
                    LayoutText::whole(self.text.as_str()),
                    &brush,
                    Affine::translate(at.to_vec2()),
                );
            }
        }
    }
}
