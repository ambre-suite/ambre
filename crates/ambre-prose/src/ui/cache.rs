//! What the view builds from a shaped run to draw it, kept between frames
//! (`features/ambre-spec-prose-page-rendering.md section 2`).
//!
//! The shaped data arrives with the layout and stays there: hit-testing and
//! the caret read it whether or not the block was ever painted
//! (`PROSE-UI-172`). What this cache holds is the drawing half, built the
//! first time a run is painted (`PROSE-UI-119`) and reused after
//! (`PROSE-UI-173`). The glyph atlas itself belongs to the drawing surface.

use ambre_core::Count;
use ambre_core::index::{Axis, Pos};
use std::collections::HashMap;

use ambre_core::id::{Footnote, Id};
use ambre_core::{Doc, Px, Seq, SeqKind};
use loro::TreeID;

use crate::logic::layout::run::{ParleyRunData, RunLine, ShapedRun};
use crate::ui::paint_marks::{FormattingMark, marks_of};

/// How many runs hold drawing state, or may.
pub enum CachedRuns {}

impl ambre_core::NarrowCount for CachedRuns {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CachedRunCount");
}

/// How many times the cache built the drawing state of a run.
pub enum Builds {}

impl ambre_core::NarrowCount for Builds {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("BuildCount");
}

/// An item of one shaped line, in the order the shaper laid them out.
#[derive(PartialEq, Eq)]
pub enum LineItem {}

impl Axis for LineItem {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LineItem");
}

/// How many runs the cache keeps drawing state for, about fifty pages
/// (`ambre-spec-budgets.md section 6`).
pub const RUN_CACHE_RUNS: Count<CachedRuns> = Count::<CachedRuns>::new(500);

/// When an entry was last painted: the cache counts each paint. Only the
/// order of two ticks means something.
enum PaintTick {}

impl SeqKind for PaintTick {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PaintTick");
}

/// Where one glyph run of a shaped run sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphRunAt {
    /// The line of the run that holds it.
    pub line: Pos<RunLine>,
    /// Its place among the items of that line.
    pub item: Pos<LineItem>,
    /// The top of its line.
    pub top: Px<Doc>,
    /// The bottom of its line, the top of the next one.
    pub bottom: Px<Doc>,
}

/// Which run an entry is for: a block, or a footnote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunKey {
    Block(TreeID),
    Note(Id<Footnote>),
    /// The marker of a list item, beside its text.
    Marker(TreeID),
}

/// The drawing half of a run: where each of its glyph runs sits, in the
/// order the shaper laid them out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunDrawState {
    /// Where each glyph run sits.
    pub glyph_runs: Vec<GlyphRunAt>,
}

impl RunDrawState {
    /// Walk a shaped run once and note where every glyph run sits.
    fn build(data: &ParleyRunData) -> Self {
        let mut glyph_runs = Vec::new();
        let tops = data.line_tops();
        for (line_index, (line, _)) in data.lines().enumerate() {
            let top = tops.get(line_index).copied().unwrap_or(Px::<Doc>::ZERO);
            // The height of the run closes the tops.
            let bottom = tops
                .get(line_index.saturating_add(1))
                .copied()
                .unwrap_or(top);
            for (item_index, item) in line.items().enumerate() {
                if matches!(item, ambre_draw::PositionedLayoutItem::GlyphRun(_)) {
                    glyph_runs.push(GlyphRunAt {
                        line: Pos::<RunLine>::from_usize(line_index),
                        item: Pos::<LineItem>::from_usize(item_index),
                        top,
                        bottom,
                    });
                }
            }
        }
        Self { glyph_runs }
    }
}

/// What a run the cache lost draws: nothing. It cannot happen, since the run
/// just inserted is never the one evicted.
static NO_GLYPHS: RunDrawState = RunDrawState {
    glyph_runs: Vec::new(),
};

#[derive(Clone, Debug)]
struct Entry {
    run: ShapedRun,
    draw: RunDrawState,
    /// The formatting marks of the run, built on the first paint that shows
    /// them (`PROSE-UI-439`).
    marks: Option<Vec<FormattingMark>>,
    used: Seq<PaintTick>,
}

/// The drawing state of the runs painted lately, bounded (`PROSE-UI-019`).
///
/// Beyond [`RUN_CACHE_RUNS`] the run painted least recently is dropped. A
/// run shaped again is a new run, and its old state is dropped with it.
#[derive(Clone, Debug)]
pub struct RunCache {
    entries: HashMap<RunKey, Entry>,
    capacity: Count<CachedRuns>,
    tick: Seq<PaintTick>,
    built: Count<Builds>,
}

impl Default for RunCache {
    fn default() -> Self {
        Self::with_capacity(RUN_CACHE_RUNS)
    }
}

impl RunCache {
    /// A cache holding at most `capacity` runs, and always at least one.
    #[must_use]
    pub fn with_capacity(capacity: Count<CachedRuns>) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(Count::<CachedRuns>::new(1)),
            tick: Seq::ZERO,
            built: Count::<Builds>::ZERO,
        }
    }

    /// How many runs hold drawing state now.
    #[must_use]
    pub fn len(&self) -> Count<CachedRuns> {
        Count::<CachedRuns>::of(self.entries.len())
    }

    /// Whether no run holds drawing state.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many times drawing state was built, over the life of the cache.
    #[must_use]
    pub fn built(&self) -> Count<Builds> {
        self.built
    }

    /// Whether `key` holds drawing state for this very run.
    #[must_use]
    pub fn holds(&self, key: RunKey, run: &ShapedRun) -> bool {
        self.entries
            .get(&key)
            .is_some_and(|entry| entry.run == *run)
    }

    /// The drawing state of a run about to be painted: built on its first
    /// paint, reused after.
    pub fn draw_state(&mut self, key: RunKey, run: &ShapedRun) -> &RunDrawState {
        self.touch(key, run);
        self.entries
            .get(&key)
            .map_or(&NO_GLYPHS, |entry| &entry.draw)
    }

    /// The formatting marks of a run about to be painted with them: built
    /// on the first paint that shows them, reused after (`PROSE-UI-439`).
    pub(crate) fn marks(&mut self, key: RunKey, run: &ShapedRun) -> &[FormattingMark] {
        self.touch(key, run);
        match self.entries.get_mut(&key) {
            Some(entry) => entry
                .marks
                .get_or_insert_with(|| marks_of(entry.run.data()))
                .as_slice(),
            None => &[],
        }
    }

    /// Mark `key` painted now, and build its drawing state when it holds
    /// none for this very run.
    fn touch(&mut self, key: RunKey, run: &ShapedRun) {
        self.tick = self.tick.next();
        let now = self.tick;
        let hit = match self.entries.get_mut(&key) {
            Some(entry) if entry.run == *run => {
                entry.used = now;
                true
            }
            _ => false,
        };
        if !hit {
            self.built = self.built.incremented();
            let entry = Entry {
                run: run.clone(),
                draw: RunDrawState::build(run.data()),
                marks: None,
                used: now,
            };
            self.entries.insert(key, entry);
            // The run just inserted is the most recent, so it survives.
            self.evict();
        }
    }

    /// Drop the least recently painted runs until the cache fits.
    fn evict(&mut self) {
        while self.len() > self.capacity {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| *key);
            match oldest {
                Some(key) => self.entries.remove(&key),
                None => return,
            };
        }
    }
}

/// The unit tests of the `cache` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "cache_tests.rs"]
mod tests;
