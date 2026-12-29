//! The window of lines an edit shapes again, between the lines of the run
//! before it that still stand (`PROSE-128`, `PROSE-UI-215`). Both threads
//! take it: the Logic thread to reflow a paragraph, and the view to draw a
//! key before the layout that carries it arrives.

use crate::logic::layout::measure::{EffectiveStyle, MarkedSpan, right_to_left};
use crate::logic::layout::run::{LocalLine, ParleyRunData, Resume, RunLine, RunSegment};
use crate::message::Align;
use ambre_core::index::{Delta, Len, Pos, Span};
use ambre_core::{Byte, Doc, Px};
use ambre_draw::ParleyBrush;
use parley::Layout;

/// How many shaped stretches a run may hold before an edit shapes it whole
/// again (`PROSE-128`). Typing at the end of a paragraph adds one per line,
/// and an edit inside it at most two. Each holds a layout alive, so the cap
/// bounds the memory a run keeps.
const MAX_SEGMENTS: Len<RunSegment> = Len::<RunSegment>::new(16);

/// How far the window an edit is shaped in reaches, as an index into the
/// lines after the edit that it may meet again. A key moves a word or two,
/// which one of the next three lines most often takes back. A window that
/// meets none is followed by the rest of the text, shaped once. A second,
/// longer window would cost more than it saves when it misses too.
const REACH: usize = 3;

/// The share of the text after the edit a window may cover, as a divisor.
/// A window that misses is shaped for nothing, so a wider one is not tried.
/// The rest is shaped at once, and a miss costs a quarter more at most.
const WINDOW_SHARE: usize = 4;

/// What shapes one stretch of text with its marks, in a style, at the width
/// of the paragraph. The Logic thread counts what it shapes, and the view
/// does not.
type ShapeFn<'a> = dyn FnMut(&str, &[MarkedSpan], &EffectiveStyle) -> Layout<ParleyBrush> + 'a;

/// Shape a window of `text` from the line before an edit, and keep the
/// lines of `previous` on both sides of it (`PROSE-128`, `PROSE-UI-215`).
///
/// Lines are broken greedily, so a line ends where it would have ended
/// whatever follows the next one. Above the window, the lines of
/// `previous` stand. Once a line of the window starts where a line of
/// `previous` started after the edit, every line after it breaks as before.
/// The window stops there, and the old lines follow, moved by the bytes
/// the edit added. A window that meets none is followed by the rest of the
/// text, shaped once.
///
/// `None` when the shortcut does not hold. A new width, style or mark ahead
/// of the edit breaks it. So do a floor on the line height, a picture
/// beside the text, justified or right-to-left text, and too many segments
/// already. A mark changed after
/// the edit only keeps the window from stopping early.
pub(super) fn reshape_window(
    previous: &ParleyRunData,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
    shape: &mut ShapeFn<'_>,
) -> Option<ParleyRunData> {
    let alike = previous.width() == Some(width)
        && previous.style() == Some(style)
        && style.at_least_floor.is_none()
        && style.align != Align::Justify
        && style.drop_cap.is_none()
        && style.beside.is_none()
        && previous.segment_count() < MAX_SEGMENTS;
    if !alike || text.chars().any(right_to_left) {
        return None;
    }
    let old = previous.drawn_text();
    let prefix: usize = old
        .chars()
        .zip(text.chars())
        .take_while(|(old, new)| old == new)
        .map(|(c, _)| c.len_utf8())
        .sum();
    // Counted in whole characters from the end, and never into the prefix,
    // so both ends fall on a character boundary of both texts.
    let suffix = old
        .chars()
        .rev()
        .zip(text.chars().rev())
        .take_while(|(old, new)| old == new)
        .map(|(c, _)| c.len_utf8())
        .sum::<usize>()
        .min(old.len() - prefix)
        .min(text.len() - prefix);
    let delta =
        Delta::<Byte>::new(i64::try_from(text.len()).ok()? - i64::try_from(old.len()).ok()?);
    let (old_suffix, new_suffix) = (old.len() - suffix, text.len() - suffix);
    let cut = previous
        .line_at_byte(Pos::<Byte>::from_usize(prefix.saturating_sub(1)))
        .saturating_sub(Len::<RunLine>::ONE);
    let start = previous.line_start(cut)?.to_usize();
    if start > prefix || !text.is_char_boundary(start) {
        return None;
    }
    if clip(
        previous.drawn_marks(),
        Span::<Byte>::from_usize_range(0..start),
    ) != clip(marks, Span::<Byte>::from_usize_range(0..start))
    {
        return None;
    }
    // The lines of `previous` a window may meet again: past the edit, and
    // with the same marks after it. Each with where it starts now.
    let same_after = clip(
        previous.drawn_marks(),
        Span::<Byte>::from_usize_range(old_suffix..old.len()),
    ) == clip(
        marks,
        Span::<Byte>::from_usize_range(new_suffix..text.len()),
    );
    let meets: Vec<(Pos<RunLine>, usize)> = if same_after {
        Span::<RunLine>::new(cut.next(), previous.line_count().as_end())
            .into_iter()
            .filter_map(|line| {
                let at = previous
                    .line_start(line)
                    .filter(|at| at.to_usize() >= old_suffix)?;
                Some((line, at.checked_offset(delta)?.to_usize()))
            })
            .collect()
    } else {
        Vec::new()
    };
    // Only the paragraph's first line is indented, and it is kept unless
    // the window starts there.
    let mut window_style = style.clone();
    if cut > Pos::<RunLine>::ZERO {
        window_style.indent_first = Px::<Doc>::ZERO;
    }
    if let Some(&(_, end)) = meets
        .get(REACH)
        .filter(|&&(_, end)| (end - start) * WINDOW_SHARE <= text.len() - start)
    {
        let window = shape(
            text.get(start..end)?,
            &clip(marks, Span::<Byte>::from_usize_range(start..end)),
            &window_style,
        );
        // The window's last line ends where its text ends, not where the
        // paragraph would break it, so it never answers.
        let met = (1..window.len().saturating_sub(1)).find_map(|local| {
            let at = start + window.get(local)?.text_range().start;
            let found = meets.binary_search_by_key(&at, |&(_, now)| now).ok()?;
            let &(line, _) = meets.get(found)?;
            Some(Resume {
                kept: Len::<LocalLine>::of(local),
                line,
                delta,
            })
        });
        if met.is_some() {
            return ParleyRunData::with_window(previous, cut, (text, marks), window, met);
        }
    }
    let window = shape(
        text.get(start..)?,
        &clip(marks, Span::<Byte>::from_usize_range(start..text.len())),
        &window_style,
    );
    ParleyRunData::with_window(previous, cut, (text, marks), window, None)
}

/// The spans of `spans` over `bytes`, cut to them and counted from its
/// start.
fn clip(spans: &[MarkedSpan], bytes: Span<Byte>) -> Vec<MarkedSpan> {
    spans
        .iter()
        .filter(|span| span.start < bytes.end && span.end > bytes.start)
        .map(|span| MarkedSpan {
            start: Pos::<Byte>::ZERO + span.start.max(bytes.start).len_from(bytes.start),
            end: Pos::<Byte>::ZERO + span.end.min(bytes.end).len_from(bytes.start),
            ..span.clone()
        })
        .collect()
}
