//! The build of a shaped run: its segments from the layouts the shaper
//! returned, and the line index across them
//! (`features/ambre-spec-prose-page-rendering.md section 2`).

use super::run::{
    LineAt, LocalByte, LocalLine, ParleyRunData, Resume, RunChar, RunLine, RunSegment, Segment,
};
use crate::logic::layout::measure::{EffectiveStyle, MarkedSpan};
use ambre_core::index::{IdxVec, Len, Pos};
use ambre_core::{Byte, Doc, Px};
use ambre_draw::{Layout, ParleyBrush};
use std::sync::Arc;

impl ParleyRunData {
    /// The run of `text` as `layout` shaped it, `indent` from the left of
    /// the content box.
    #[must_use]
    pub fn new(text: &str, layout: Layout<ParleyBrush>, indent: Px<Doc>) -> Self {
        let mut char_starts: IdxVec<RunChar, Pos<Byte>> = text
            .char_indices()
            .map(|(at, _)| Pos::<Byte>::from_usize(at))
            .collect();
        char_starts.push(Len::<Byte>::of(text.len()).as_end());
        let lines = Len::<LocalLine>::of(layout.len());
        let mut data = Self {
            segments: IdxVec::<RunSegment, _>::from(vec![Segment {
                layout: Arc::new(layout),
                start: Pos::<Byte>::ZERO,
                local_start: Pos::<LocalByte>::ZERO,
                skip: Pos::<LocalLine>::ZERO,
                lines,
                first_line: Pos::<RunLine>::ZERO,
            }]),
            lines: IdxVec::<RunLine, _>::new(),
            height: Px::<Doc>::ZERO,
            char_starts,
            indent,
            text: text.to_owned(),
            style: None,
            marks: Vec::new(),
            width: None,
            cap: None,
            numbers: Vec::new(),
            stored: None,
        };
        data.index_lines();
        data
    }

    /// The run of `text` whose letter, the bytes before `end`, stands apart
    /// as a drop cap, and whose text after it `layout` shaped
    /// (`PROSE-FEAT-386`).
    pub(super) fn with_rest(
        text: &str,
        end: Pos<Byte>,
        layout: Layout<ParleyBrush>,
        indent: Px<Doc>,
    ) -> Self {
        let mut data = Self::new(text, layout, indent);
        if let Some(segment) = data.segments.get_mut(Pos::<RunSegment>::ZERO) {
            segment.start = end;
        }
        data
    }

    /// Make the run at least `height` tall: the lines a drop cap spans when
    /// the text is shorter than they are (`PROSE-FEAT-389`).
    pub(super) fn stretch_to(&mut self, height: Px<Doc>) {
        self.height = self.height.max(height);
    }

    /// The run `previous` holds with its lines from `cut` on replaced by
    /// `window`, which is `text` shaped from the start of that line
    /// (`PROSE-128`). The lines above `cut` keep their glyphs.
    ///
    /// With `resume`, the run keeps only the window's first `kept` lines.
    /// The lines of `previous` from `line` on follow them, moved by `delta`
    /// bytes (`PROSE-UI-215`). Without it, the window runs to the end.
    ///
    /// The caller has checked that `text` and `previous` agree up to `cut`,
    /// and from `line` on, in text and in marks.
    pub(crate) fn with_window(
        previous: &Self,
        cut: Pos<RunLine>,
        (text, marks): (&str, &[MarkedSpan]),
        window: Layout<ParleyBrush>,
        resume: Option<Resume>,
    ) -> Option<Self> {
        let start = previous.line_start(cut)?;
        let mut segments = IdxVec::<RunSegment, _>::from(Vec::with_capacity(
            previous.segments.len().to_usize() + 2,
        ));
        for segment in &previous.segments {
            if segment.first_line >= cut {
                break;
            }
            let mut kept = segment.clone();
            let above = cut.len_from(segment.first_line).as_axis::<LocalLine>();
            kept.lines = kept.lines.min(above);
            segments.push(kept);
        }
        let lines = resume.map_or(Len::<LocalLine>::of(window.len()), |resume| resume.kept);
        segments.push(Segment {
            layout: Arc::new(window),
            start,
            local_start: Pos::<LocalByte>::ZERO,
            skip: Pos::<LocalLine>::ZERO,
            lines,
            first_line: cut,
        });
        if let Some(resume) = resume {
            let at = previous.lines.get(resume.line)?;
            let later = previous.segments.iter_enumerated();
            for (index, segment) in later.filter(|(index, _)| *index >= at.segment) {
                let mut kept = segment.clone();
                if index == at.segment {
                    if at.local < segment.skip {
                        return None;
                    }
                    let dropped = at.local.len_from(segment.skip);
                    if dropped > segment.lines {
                        return None;
                    }
                    kept.skip = at.local;
                    kept.lines = segment.lines.saturating_sub(dropped);
                    kept.local_start = Pos::<LocalByte>::from_usize(
                        segment.layout_line(at.local)?.text_range().start,
                    );
                    kept.start = segment.to_run(kept.local_start);
                }
                kept.start = kept.start.checked_offset(resume.delta)?;
                segments.push(kept);
            }
        }
        let mut data = Self::new(text, Layout::new(), previous.indent);
        data.segments = segments;
        data.style = previous.style.clone();
        data.marks = marks.to_vec();
        data.width = previous.width;
        data.index_lines();
        Some(data)
    }

    /// Record the style and the marks the text was shaped in.
    pub(crate) fn shaped_as(&mut self, style: &EffectiveStyle, marks: &[MarkedSpan]) {
        self.style = Some(style.clone());
        self.marks = marks.to_vec();
    }

    /// Record the style, the marks and the width the text was shaped in.
    pub(crate) fn shaped_in(
        &mut self,
        style: &EffectiveStyle,
        marks: &[MarkedSpan],
        width: Px<Doc>,
    ) {
        self.style = Some(style.clone());
        self.marks = marks.to_vec();
        self.width = Some(width);
    }

    ///
    /// The shaper rounds each baseline from the height summed above it. A
    /// line keeps its pixel only when its shift is rounded the same way. It
    /// is the rounded top in the run less the rounded top in its segment.
    fn index_lines(&mut self) {
        let mut lines = IdxVec::<RunLine, _>::new();
        let mut top = Px::<Doc>::ZERO;
        let mut y = 0.0_f64;
        for index in self.segments.positions() {
            let Some(segment) = self.segments.get_mut(index) else {
                continue;
            };
            segment.first_line = lines.len().as_end();
            let mut local_y: f64 = segment
                .layout
                .lines()
                .take(segment.skip.to_usize())
                .map(|line| f64::from(line.metrics().line_height))
                .sum();
            let kept = segment
                .kept()
                .into_iter()
                .filter_map(|local| segment.layout_line(local).map(|line| (local, line)));
            for (local, line) in kept {
                let height = line.metrics().line_height;
                lines.push(LineAt {
                    segment: index,
                    local,
                    top,
                    shift: Px::<Doc>::new((y.round() - local_y.round()) as f32),
                });
                top += Px::<Doc>::new(height);
                y += f64::from(height);
                local_y += f64::from(height);
            }
        }
        self.lines = lines;
        self.height = Px::<Doc>::new(y as f32);
    }
}
