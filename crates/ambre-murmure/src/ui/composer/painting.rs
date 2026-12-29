//! The painting of the composer band: its frame, its field, its controls and
//! its files.

use super::{
    ALSO_CHORD, BAR_ABOVE, BAR_CONTROLS, BAR_HEIGHT, BAR_UNDER, BOX_CORNER, BOX_LEFT, BOX_SIZE,
    CaretBox, Composer, Composing, DraftOf, FAMILY, FILES_HEIGHT, FRAME_ABOVE, FRAME_RADIUS, Focus,
    Hint, KEYCAP_CORNER, KEYCAP_EDGE, KEYCAP_FOOT, KEYCAP_GAP, KEYCAP_PAD, REMOVE_MARK, REPLY_HINT,
    SEND_WIDTH, TEXT_RIGHT, TEXT_TOP, TYPING_HEIGHT, UPLOADING, chord_look,
};
use crate::message::StyleMark;
use crate::ui::look;
use crate::ui::paint::{
    Pen, RowBounds, draw, shape, surface_px, text_height, text_width, view_rect,
};
use crate::ui::uploads::UploadFile;
use crate::ui::view::WindowWidth;
use ambre_canvas::theme::{FONT_BODY, FONT_SMALL, FONT_UI, SPACE_2, SPACE_3, SPACE_4, SPACE_8};
use ambre_canvas::{Palette, TextEditorStyle, TextSpan};
use ambre_core::char_span_to_bytes;
use ambre_core::index::Pos;
use ambre_core::{Doc, Px, Scale, Size, View};
use ambre_draw::{BezPath, Brush, Color, DrawSurface, Point, Rect};

/// The outline of `frame` with corners of `radius`, in the surface's
/// pixels. Four quarter circles, each as one cubic curve.
fn rounded(frame: Rect, radius: ambre_core::Px<ambre_core::Surface>) -> BezPath {
    // The handle length that makes a cubic curve follow a quarter circle.
    const ARC: f64 = 0.552_284_75;
    let r = radius
        .get()
        .min(frame.width() / 2.0)
        .min(frame.height() / 2.0);
    let k = r * (1.0 - ARC);
    let (x0, y0, x1, y1) = (frame.x0, frame.y0, frame.x1, frame.y1);
    let mut path = BezPath::new();
    path.move_to((x0 + r, y0));
    path.line_to((x1 - r, y0));
    path.curve_to((x1 - k, y0), (x1, y0 + k), (x1, y0 + r));
    path.line_to((x1, y1 - r));
    path.curve_to((x1, y1 - k), (x1 - k, y1), (x1 - r, y1));
    path.line_to((x0 + r, y1));
    path.curve_to((x0 + k, y1), (x0, y1 - k), (x0, y1 - r));
    path.line_to((x0, y0 + r));
    path.curve_to((x0, y0 + k), (x0 + k, y0), (x0 + r, y0));
    path.close_path();
    path
}

/// The words of an empty composer on one line of `width`. The controls sit
/// under it, so a longer name ends on an ellipsis (`MURMURE-1004`).
pub(super) fn one_line<'a>(
    font_cx: &mut ambre_draw::FontContext,
    cache: &mut ambre_canvas::TextCache,
    words: &'a str,
    width: Px<View>,
) -> std::borrow::Cow<'a, str> {
    let weight = ambre_canvas::Weight::Regular;
    let layout = shape(font_cx, cache, words, FONT_BODY, width, weight);
    let first = layout.lines().next().map(|line| line.text_range());
    match first.and_then(|first| words.get(first)) {
        Some(first) if first.len() < words.len() => format!("{}\u{2026}", first.trim_end()).into(),
        _ => words.into(),
    }
}

/// The style of a draft: the face and the size of a message body.
pub(super) fn body_style(color: Color) -> TextEditorStyle {
    TextEditorStyle {
        weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
        italic: ambre_core::Slant::Upright,
        family: FAMILY,
        base_size: FONT_BODY.unzoomed(Scale::<Doc, View>::ONE),
        color,
        underline: ambre_core::Underline::Plain,
        strikethrough: ambre_core::Strikethrough::Plain,
        line_height: ambre_canvas::LineHeight::Metrics,
    }
}

/// The span the style `mark` draws over `text`, its chars turned to bytes,
/// in the look the list draws it in too (`MURMURE-564`).
pub(super) fn span_of(text: &str, mark: &StyleMark, palette: &Palette) -> TextSpan {
    let shape = look::shape(&mark.style, char_span_to_bytes(text, mark.range));
    TextSpan {
        range: shape.range,
        weight: shape.weight,
        italic: shape.italic,
        family: shape.family,
        color: look::ink(&mark.style, palette),
        underline: shape.underline,
        strikethrough: shape.strikethrough,
        background: look::tint(&mark.style, palette),
        indent: ambre_core::Px::<ambre_core::Doc>::new(f32::from(shape.indent.get())),
        size: None,
        align: None,
    }
}

impl Composer {
    /// Paint the band of the draft `shown` at the foot of a region of
    /// `size`, over any row that reached it. The line of who types sits above
    /// the field. Answers the caret, its top-left and its height, while the
    /// composer holds the focus.
    pub fn paint<S: DrawSurface>(
        &mut self,
        pen: Pen<'_, S>,
        shown: Option<DraftOf>,
        typing: Option<&str>,
        hint: Hint<'_>,
        size: Size<Px<View>>,
    ) -> Option<CaretBox> {
        let Pen {
            surface,
            font_cx,
            cache,
            palette,
        } = pen;
        let shown = shown?;
        let (width, height) = (size.width, size.height);
        let rect = view_rect;
        let strip = height - self.band;
        surface.fill_rect(
            rect(Px::<View>::ZERO, strip, width, height),
            palette.content_bg,
        );
        // The banner of the cap lies over the room it leaves (`MURMURE-863`).
        let strip = strip + self.held_room(shown);
        let margins = self.margins;
        let mut top = match shown {
            DraftOf::Channel(_) => {
                // The line of who types sits in the row of the controls,
                // between mention and send.
                if let Some(line) = typing {
                    let row = height - margins.under - BAR_UNDER - BAR_HEIGHT;
                    let left = self.field_left() + BAR_CONTROLS + SPACE_4;
                    let right = width - margins.side - TEXT_RIGHT - SEND_WIDTH - SPACE_4;
                    let shaped = shape(
                        font_cx,
                        cache,
                        line,
                        FONT_UI,
                        width,
                        ambre_canvas::Weight::Regular,
                    );
                    let y = row + (BAR_HEIGHT - text_height(shaped)) / 2.0;
                    surface.push_clip(rect(left, row, right.max(left), row + BAR_HEIGHT));
                    let at = ambre_core::Point::new(left, y);
                    draw(surface, shaped, line, at, palette.header_text);
                    surface.pop_clip();
                }
                strip + FRAME_ABOVE
            }
            DraftOf::Thread(..) => {
                if let Some(line) = typing {
                    let shaped = shape(
                        font_cx,
                        cache,
                        line,
                        FONT_UI,
                        width - SPACE_8 * 2.0,
                        ambre_canvas::Weight::Regular,
                    );
                    let at = ambre_core::Point::new(SPACE_8, strip + SPACE_2);
                    draw(surface, shaped, line, at, palette.header_text);
                }
                strip + TYPING_HEIGHT
            }
        };
        // The files of the draft sit in a row over the field.
        self.file_chips.clear();
        if self.has_files(shown) {
            let pen = Pen {
                surface: &mut *surface,
                font_cx: &mut *font_cx,
                cache: &mut *cache,
                palette,
            };
            self.paint_files(pen, shown, top, width);
            top += FILES_HEIGHT;
        }
        // The rounded frame, on the surface ink and under the strong line,
        // its foot left to the controls (`MURMURE-787`). A thread draws the
        // same frame (`MURMURE-800`).
        let frame = rect(
            margins.side,
            top,
            width - margins.side,
            height - margins.under,
        );
        let path = rounded(frame, surface_px(FRAME_RADIUS));
        surface.fill_path(&path, &Brush::Solid(palette.content_bg));
        // A draft the cap sent back reads unsent: a line of the danger
        // colour, twice as thick (`MURMURE-863`).
        let (edge, line) = if self.held.is_some_and(|(of, _)| of == shown) {
            (palette.cell_error, 2.0)
        } else if self.focused() {
            (palette.selection, 1.0)
        } else {
            (palette.header_border, 1.0)
        };
        surface.stroke_path(&path, &Brush::Solid(edge), &ambre_draw::Stroke::new(line));
        let inner = RowBounds {
            top: top + TEXT_TOP,
            bottom: height - margins.under - BAR_UNDER - BAR_HEIGHT - BAR_ABOVE,
        };
        let (left, right) = (self.field_left(), width - margins.side - TEXT_RIGHT);
        // A thread's box opens the row of the controls, before its words
        // (`MURMURE-801`).
        self.also_box = None;
        if matches!(shown, DraftOf::Thread(..)) {
            let row = height - margins.under - BAR_UNDER - BAR_HEIGHT;
            let x = margins.side + BOX_LEFT;
            let y = row + (BAR_HEIGHT - BOX_SIZE) / 2.0;
            let square = rect(x, y, x + BOX_SIZE, y + BOX_SIZE);
            let outline = rounded(square, BOX_CORNER);
            if self.also.contains(&shown) {
                surface.fill_path(&outline, &Brush::Solid(palette.selection));
            }
            surface.stroke_path(
                &outline,
                &Brush::Solid(palette.header_border),
                &ambre_draw::Stroke::new(1.5),
            );
            // The words end before attach, emoji, mention and send.
            let label_x = x + BOX_SIZE + SPACE_3;
            let end = width - margins.side - TEXT_RIGHT - SEND_WIDTH - BAR_CONTROLS - SPACE_4;
            let room = (end - label_x).max(Px::<View>::new(1.0));
            // The chord follows the words on a desktop alone (`CHROME-057`,
            // `MURMURE-544`). Where one line holds both only once the words
            // wrap, the words take two lines; past two, the chord leaves the
            // row (`MURMURE-853`).
            let chord_text = ALSO_CHORD.to_string();
            let line = text_height(shape(
                font_cx,
                cache,
                hint.also,
                FONT_SMALL,
                width,
                ambre_canvas::Weight::Regular,
            ));
            let keycap = (self.width == WindowWidth::Desktop).then(|| {
                let chord = cache.get_or_build(font_cx, &chord_text, chord_look());
                Size::new(
                    text_width(chord) + KEYCAP_PAD + KEYCAP_PAD,
                    text_height(chord) + KEYCAP_FOOT,
                )
            });
            let beside = keycap.and_then(|cap| {
                let words_room = room - cap.width - KEYCAP_GAP;
                let words = shape(
                    font_cx,
                    cache,
                    hint.also,
                    FONT_SMALL,
                    words_room,
                    ambre_canvas::Weight::Regular,
                );
                let fits = words_room > Px::<View>::ZERO
                    && text_width(words) <= words_room
                    && text_height(words) <= line + line + Px::<View>::new(0.5);
                fits.then_some((cap, words_room))
            });
            // A row too narrow for the chord beside the words sets the
            // words on one line and the chord under them. The panel of a
            // desktop is such a row (`MURMURE-874`).
            let under = match (keycap, beside) {
                (Some(cap), None) => {
                    let words = shape(
                        font_cx,
                        cache,
                        hint.also,
                        FONT_SMALL,
                        room,
                        ambre_canvas::Weight::Regular,
                    );
                    let fits = text_width(words) <= room
                        && text_height(words) <= line + Px::<View>::new(0.5)
                        && cap.width <= room;
                    fits.then_some(cap)
                }
                _ => None,
            };
            let words_room = beside.map_or(room, |(_, r)| r);
            let words = shape(
                font_cx,
                cache,
                hint.also,
                FONT_SMALL,
                words_room,
                ambre_canvas::Weight::Regular,
            );
            let (wide, tall) = (text_width(words), text_height(words));
            // The words and a chord under them are centred on the row as
            // one block.
            let block = tall + under.map_or(Px::<View>::ZERO, |cap| cap.height);
            let label_y = row + (BAR_HEIGHT - block) / 2.0;
            draw(
                surface,
                words,
                hint.also,
                ambre_core::Point::new(label_x, label_y),
                palette.header_text,
            );
            // Beside the words, the keycap is centred on the row; under
            // them, it starts at their left edge.
            let placed = beside
                .map(|(cap, _)| {
                    (
                        cap,
                        label_x + wide + KEYCAP_GAP,
                        row + (BAR_HEIGHT - cap.height) / 2.0,
                    )
                })
                .or_else(|| under.map(|cap| (cap, label_x, label_y + tall)));
            if let Some((cap, cap_x, cap_y)) = placed {
                // The keycap of the mockup: the mono face in the muted ink,
                // on the surface, under the strong line with a heavier foot
                // (`MURMURE-854`).
                let frame = rect(cap_x, cap_y, cap_x + cap.width, cap_y + cap.height);
                let outline = rounded(frame, KEYCAP_CORNER);
                surface.fill_path(&outline, &Brush::Solid(palette.header_border));
                let face = rect(
                    cap_x + KEYCAP_EDGE,
                    cap_y + KEYCAP_EDGE,
                    cap_x + cap.width - KEYCAP_EDGE,
                    cap_y + cap.height - KEYCAP_FOOT,
                );
                surface.fill_path(
                    &rounded(face, KEYCAP_CORNER),
                    &Brush::Solid(palette.content_bg),
                );
                let chord = cache.get_or_build(font_cx, &chord_text, chord_look());
                draw(
                    surface,
                    chord,
                    &chord_text,
                    ambre_core::Point::new(cap_x + KEYCAP_PAD, cap_y + KEYCAP_EDGE),
                    palette.header_text,
                );
            }
            self.also_box = Some(rect(x, row, label_x + wide, row + BAR_HEIGHT));
        }
        self.origin = ambre_core::Point::new(left, inner.top);
        let editor = self.drafts.get_mut(&shown);
        let empty = editor.as_ref().is_none_or(|e| e.text().is_empty())
            && self.composing == Composing::Idle;
        if empty {
            let words = match shown {
                DraftOf::Channel(_) => hint.words,
                DraftOf::Thread(..) => ambre_commands::shown(&REPLY_HINT),
            };
            let words = one_line(font_cx, cache, words, right - left);
            let shaped = shape(
                font_cx,
                cache,
                &words,
                FONT_BODY,
                right - left,
                ambre_canvas::Weight::Regular,
            );
            draw(
                surface,
                shaped,
                &words,
                ambre_core::Point::new(left, inner.top),
                hint.ink,
            );
        }
        let editor = editor?;
        // A draft taller than the field shows its last lines.
        let tall = editor.layout_height().unwrap_or(Px::<View>::ZERO);
        let shift = (inner.bottom - inner.top - tall).min(Px::<View>::ZERO);
        self.origin = ambre_core::Point::new(left, inner.top + shift);
        let origin = Point::new(surface_px(left).get(), surface_px(inner.top + shift).get());
        surface.push_clip(rect(left - SPACE_4, inner.top, right, inner.bottom));
        editor.render(
            surface,
            origin,
            palette.selection,
            ambre_canvas::Caret::shown_if(self.focus == Focus::Composer),
        );
        // A quote's rule and a list's dots, in the indent of their lines.
        if let (Some(layout), Some(marks)) = (editor.layout(), self.marks.get(&shown)) {
            let text = editor.text();
            for mark in crate::logic::style::normalized(&marks.styles) {
                let bytes = char_span_to_bytes(&text, mark.range);
                for at in look::margin(layout, &text, &mark.style, bytes) {
                    let at = Rect::new(
                        at.x0 + origin.x,
                        at.y0 + origin.y,
                        at.x1 + origin.x,
                        at.y1 + origin.y,
                    );
                    surface.fill_rect(at, look::margin_ink(palette));
                }
            }
        }
        surface.pop_clip();
        let caret = editor.caret_local().filter(|_| self.focused())?;
        // The surface takes the caret in the same logical pixels; only the
        // float narrows.
        let (x, y, tall) = (
            (origin.x + caret.x0) as f32,
            (origin.y + caret.y0) as f32,
            caret.height() as f32,
        );
        Some(CaretBox {
            at: ambre_core::Point::new(Px::<View>::new(x), Px::<View>::new(y)),
            tall: Px::<View>::new(tall),
        })
    }

    /// Paint the files of the draft `shown` as a row of chips from `top`.
    /// The uploaded files come first, a press takes one off, and those that
    /// still upload follow (`MURMURE-132`). A chip past the width is left out.
    fn paint_files<S: DrawSurface>(
        &mut self,
        pen: Pen<'_, S>,
        shown: DraftOf,
        top: Px<View>,
        width: Px<View>,
    ) {
        let Pen {
            surface,
            font_cx,
            cache,
            palette,
        } = pen;
        let ready = self.uploads.ready(shown).iter().map(|file| {
            let size = crate::ui::uploads::size_label(file.size);
            (format!("{} ({size}) {REMOVE_MARK}", file.name), true)
        });
        let uploading = self.uploads.uploading(shown).into_iter().map(|name| {
            (
                format!("{name}, {}", ambre_commands::shown(&UPLOADING)),
                false,
            )
        });
        let chips: Vec<(String, bool)> = ready.chain(uploading).collect();
        let mut x = SPACE_8;
        for (index, (label, removable)) in chips.into_iter().enumerate() {
            let words = shape(
                font_cx,
                cache,
                &label,
                FONT_UI,
                width,
                ambre_canvas::Weight::Regular,
            );
            let chip_w = text_width(words) + SPACE_4 * 2.0;
            if x + chip_w > width - SPACE_4 {
                break;
            }
            let (y0, y1) = (top + SPACE_2, top + FILES_HEIGHT - SPACE_2);
            let chip = view_rect(x, y0, x + chip_w, y1);
            surface.fill_rect(chip, palette.header_bg);
            surface.stroke_rect(
                chip,
                palette.cell_border,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
            let ink = if removable {
                palette.cell_text
            } else {
                palette.header_text
            };
            let label_y = y0 + (y1 - y0 - text_height(words)) / 2.0;
            draw(
                surface,
                words,
                &label,
                ambre_core::Point::new(x + SPACE_4, label_y),
                ink,
            );
            if removable {
                self.file_chips
                    .push((chip, Pos::<UploadFile>::from_usize(index)));
            }
            x += chip_w + SPACE_4;
        }
    }
}
