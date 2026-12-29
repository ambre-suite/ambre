// ambre-trame/src/logic/fill.rs Autofill / fill handle (`trame-autofill`).
//
// The UI drags the fill handle from the selection's bottom-right corner and
// emits `FillRange { src, dest, mode }`. `dest` contains `src` and extends it
// along a single axis (the handle locks to one direction). The Logic thread is
// the only holder of document data, so the fill happens here. That covers
// numeric series extrapolation, source tiling, relative-formula reindexing and
// style carry. Submodule of `logic`, so it reaches the parent's private
// fields/helpers through `use super::*`.

use super::cells::EngineLayouts;
use super::number_format::{ShownAs, shown_as};
use super::validation_gate::Gate;
use super::*;
use crate::logic::formula::shift::shift_formula;
use crate::logic::formula::text::CellText;
use crate::message::{CellFloat, DateParts, FillMode};
use ambre_bus::{Col, Row};
use ambre_core::Flag as _;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Delta, Len};
use ambre_core::{Bounded, FracDay, Instant, Months, SheetDateTime, TimeSpan};

/// A cell's or a tile's place in its fill line's series, counted from the
/// source origin. Signed: a fill runs either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Term(i64);

impl Term {
    /// The item of `items` this term copies, cycling through them.
    fn pick<T>(self, items: &[T]) -> Option<&T> {
        let len = i64::try_from(items.len()).ok().filter(|&n| n > 0)?;
        let at = usize::try_from(self.0.rem_euclid(len)).ok()?;
        items.get(at)
    }

    /// The term of a row, `delta` rows from the source origin.
    fn of_row(delta: Delta<Row>) -> Self {
        Self(delta.get())
    }

    /// The term of a column, `delta` columns from the source origin.
    fn of_col(delta: Delta<Col>) -> Self {
        Self(delta.get())
    }
}

/// A series a fill line extrapolates, from the value at the source origin.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Series {
    /// A constant difference between two neighbours: numbers, and dates a
    /// number of days apart.
    Linear {
        /// The value at the source origin, finite.
        start: Bounded<CellFloat>,
        /// The step, held as given: `1` for a lone number, so it survives
        /// where one is below the spacing of the floats. The difference of
        /// two finite sources may pass the largest number, and every term
        /// but the start then does too.
        step: f64,
    },
    /// Dates a constant number of months apart (`TRAME-UI-258`).
    Monthly {
        /// The month at the source origin, and the day each term aims at. A
        /// month too short for that day takes its last one.
        start: DateParts,
        /// The step between two neighbours. A year is twelve months.
        step: TimeSpan<Months>,
        /// The time of day every source holds.
        time: TimeSpan<FracDay>,
    },
}

impl Series {
    /// The value at `term`, `None` past the largest number: the series stops
    /// there (`TRAME-UI-180`).
    fn at(self, term: Term) -> Option<Bounded<CellFloat>> {
        let value = match self {
            Self::Linear { start, step } => start.get() + term.0 as f64 * step,
            Self::Monthly { start, step, time } => {
                let months = TimeSpan::<Months>::new(step.get() * term.0);
                start.plus_months(months).serial().get() as f64 + time.get()
            }
        };
        Bounded::<CellFloat>::new(value)
    }

    /// The monthly series `dates` form, `None` when they form none. The day
    /// each term aims at is the latest of the sources: 31 January then 28
    /// February aim at the 31st.
    fn monthly(dates: &[Bounded<CellFloat>]) -> Option<Self> {
        // Past this many days the arithmetic of a calendar has no use.
        if dates.iter().any(|d| d.get().abs() > 1e9) {
            return None;
        }
        let moment = |d: &Bounded<CellFloat>| Instant::<SheetDateTime>::new(d.get());
        let first = moment(dates.first()?);
        let parts: Vec<DateParts> = dates
            .iter()
            .map(|d| DateParts::of_day(moment(d).day()))
            .collect();
        let day = parts.iter().map(|p| p.day).max()?;
        let start = DateParts {
            day,
            ..*parts.first()?
        };
        let month = |p: &DateParts| p.year.get() * 12 + i64::from(p.month.get());
        let step = month(parts.get(1)?) - month(&start);
        // Two dates of one month are some days apart.
        if step == 0 {
            return None;
        }
        let series = Self::Monthly {
            start,
            step: TimeSpan::new(step),
            time: first.time_of_day(),
        };
        let falls_on = |(term, date): (i64, &Bounded<CellFloat>)| {
            series
                .at(Term(term))
                .is_some_and(|v| (v.get() - date.get()).abs() < 1e-9)
        };
        (0..).zip(dates).all(falls_on).then_some(series)
    }
}

/// One tile of a merged fill along one axis (`TRAME-UI-134`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tile<L: Line> {
    /// The tile's signed block offset from the source.
    pub(super) term: Term,
    /// The tile's first line.
    pub(super) first: Pos<L>,
    /// How many lines the tile covers, cut at the drag edge.
    pub(super) len: Len<L>,
}

/// What every write of one fill reads, built once.
struct Batch {
    gate: Gate,
    others: EngineLayouts,
}

impl TrameState {
    /// Autofill `src` into `dest` (`trame-autofill`). `dest` contains `src`. The
    /// cells of `dest \ src` are filled by extrapolating a numeric series, or by
    /// tiling/copying the source values per fill line. A fill line is a column
    /// for a vertical fill, a row for a horizontal one.
    ///
    /// A copied formula's relative references reindex by its tile offset, and
    /// an anchored axis stays (`TRAME-367`). Each source cell's
    /// style is carried verbatim. The whole fill is a single undo group. Returns
    /// a `DataReset` so the UI re-fetches the filled region, plus the CRDT delta.
    pub(super) fn fill_range(
        &mut self,
        sheet_id: &Id<Sheet>,
        src: CellRect,
        dest: CellRect,
        mode: FillMode,
    ) -> TrameOutcome {
        // Range ops only ever target the active sheet (the UI activates it first).
        if *sheet_id != self.active_sheet {
            return TrameOutcome::display_only(vec![]);
        }
        // `dest` must contain `src`; otherwise the drag is malformed -> no-op.
        if !dest.contains(src.top_left) || !dest.contains(src.bottom_right) {
            return TrameOutcome::display_only(vec![]);
        }
        let rows_extended = dest.rows() != src.rows();
        let cols_extended = dest.cols() != src.cols();
        if !rows_extended && !cols_extended {
            // No extension: nothing to fill.
            return TrameOutcome::display_only(vec![]);
        }

        // Materialize every destination cell up front (`TRAME-UI-073`). Each
        // `materialize` is its own excluded-origin commit, and one between two
        // value writes splits the fill into one undo item per cell. Done first,
        // the value writes land in one trailing commit, as `paste_range` does.
        self.add_lines_for(dest.cells().filter(|&at| !src.contains(at)));

        // A source tiled by equal merged blocks (one block or a uniform grid of
        // them) fills block by block, not cell by cell. Every tile is re-merged
        // (Excel behaviour, `trame-autofill`).
        // The rules are read once for the fill (`TRAME-FEAT-081`).
        let mut batch = Batch {
            gate: self.gate(),
            others: self.other_engine_indices(),
        };
        if let Some(block) = self.merged_source_block(src) {
            return self.fill_merged(src, dest, mode, block, &mut batch);
        }

        // The fill handle locks to one axis; prefer the row axis when both look
        // extended (a diagonal drag), matching the handle's bottom-right anchor.
        if rows_extended {
            self.fill_vertical(src, dest, mode, &mut batch);
        } else {
            self.fill_horizontal(src, dest, mode, &mut batch);
        }

        self.finish_cell_writes()
    }

    /// Return the block extent when `src` is exactly tiled by equal merged
    /// blocks (`trame-autofill`). That means one merge, or a uniform grid of
    /// identically sized merges, each with its master at the tile corner. `None`
    /// for a plain selection or a mix of sizes, which then falls back to the
    /// per-cell fill.
    fn merged_source_block(&self, src: CellRect) -> Option<MergeSpan> {
        let end = self.merges.get(&src.top_left).copied()?;
        let block = CellRect::spanning(src.top_left, end).extent();
        let (bh, bw) = (block.rows.get(), block.cols.get());
        if !src.row_count().get().is_multiple_of(bh) || !src.col_count().get().is_multiple_of(bw) {
            return None;
        }
        for top in src.rows().into_iter().step_by(bh as usize) {
            for left in src.cols().into_iter().step_by(bw as usize) {
                let master = CellPos::new(top, left);
                if self.merges.get(&master).copied() != Some(block.last_from(master)) {
                    return None;
                }
            }
        }
        Some(block)
    }

    /// Autofill a merged source (one block or a uniform grid of `block`-sized
    /// blocks) over `dest` (`trame-autofill`). Tiles the blocks along the drag
    /// axis and re-merges every tile to the block span. Each lane perpendicular
    /// to the drag extrapolates independently from its own source blocks: a
    /// numeric series progresses, otherwise the source blocks are copied
    /// cyclically. A copied formula's relative refs reindex by the tile offset.
    /// Tiles align on the source, and a tile the drag edge cuts is written to
    /// that edge (`TRAME-UI-134`); source tiles are skipped.
    fn fill_merged(
        &mut self,
        src: CellRect,
        dest: CellRect,
        mode: FillMode,
        block: MergeSpan,
        batch: &mut Batch,
    ) -> TrameOutcome {
        let (bh, bw) = (block.rows.get() as usize, block.cols.get() as usize);
        if dest.rows() != src.rows() {
            // Each block column is a lane; fill it from its own stack of masters.
            for left in src.cols().into_iter().step_by(bw) {
                let masters: Vec<CellPos> = src
                    .rows()
                    .into_iter()
                    .step_by(bh)
                    .map(|top| CellPos::new(top, left))
                    .collect();
                let sources: Vec<CellText<SourceForm>> =
                    masters.iter().map(|&m| self.cell_source(m)).collect();
                let series = self.series_of(mode, masters.iter().copied(), &sources);
                let tiles = merged_tiles(
                    src.top_left.row,
                    src.bottom_right.row,
                    dest.top_left.row,
                    dest.bottom_right.row,
                    block.rows,
                );
                for tile in tiles {
                    let master = CellPos::new(tile.first, left);
                    let extent = MergeSpan::new(tile.len, block.cols);
                    let rect = CellRect::spanning(master, extent.last_from(master));
                    let picked = (tile.term.pick(&masters), tile.term.pick(&sources));
                    if let (Some(&src_master), Some(src_raw)) = picked {
                        self.fill_merged_tile(
                            rect,
                            tile.term,
                            (src_raw, src_master),
                            series,
                            batch,
                        );
                    }
                }
            }
        } else {
            // Each block row is a lane; fill it from its own row of masters.
            for top in src.rows().into_iter().step_by(bh) {
                let masters: Vec<CellPos> = src
                    .cols()
                    .into_iter()
                    .step_by(bw)
                    .map(|left| CellPos::new(top, left))
                    .collect();
                let sources: Vec<CellText<SourceForm>> =
                    masters.iter().map(|&m| self.cell_source(m)).collect();
                let series = self.series_of(mode, masters.iter().copied(), &sources);
                let tiles = merged_tiles(
                    src.top_left.col,
                    src.bottom_right.col,
                    dest.top_left.col,
                    dest.bottom_right.col,
                    block.cols,
                );
                for tile in tiles {
                    let master = CellPos::new(top, tile.first);
                    let extent = MergeSpan::new(block.rows, tile.len);
                    let rect = CellRect::spanning(master, extent.last_from(master));
                    let picked = (tile.term.pick(&masters), tile.term.pick(&sources));
                    if let (Some(&src_master), Some(src_raw)) = picked {
                        self.fill_merged_tile(
                            rect,
                            tile.term,
                            (src_raw, src_master),
                            series,
                            batch,
                        );
                    }
                }
            }
        }
        // Rebuild the derived merge caches over the new entries and let masked /
        // unmasked cells rejoin the engine before the standard write tail flushes.
        self.rebuild_merges();
        self.reseed_engine();
        self.finish_cell_writes()
    }

    /// Write and merge one autofill `tile`. `term` is the tile's signed block
    /// offset from the source along the drag axis (`0` = first source block).
    /// `src_raw` / `src_master` are the source block this tile copies (cyclic
    /// for a multi-block source). The covered cells are cleared so the merge is
    /// accepted. The master gets the series/copied value and the source block's
    /// style, and a merge entry is recorded for the tile.
    fn fill_merged_tile(
        &mut self,
        tile: CellRect,
        term: Term,
        (src_raw, src_master): (&CellText<SourceForm>, CellPos),
        series: Option<Series>,
        batch: &mut Batch,
    ) {
        let master = tile.top_left;
        let text = if let Some(series) = series {
            let Some(value) = series.at(term) else {
                self.write_refusals.push(WriteRefusal::PastLargestNumber);
                return;
            };
            format_number(value)
        } else if src_raw.is_formula() {
            shift_formula(
                src_raw,
                master.row - src_master.row,
                master.col - src_master.col,
            )
        } else {
            src_raw.clone()
        };
        // A tile whose value a rule refuses is left as it was.
        if !self.opens(&batch.gate, tile) || !self.pass_gate(&batch.gate, master, text.as_str()) {
            return;
        }
        // The whole tile needs its lines, its far corner last, once the
        // series is known to reach it. A tile short of them is left as it
        // was, and the refusal is reported once (`TRAME-243`).
        if let Err(refused) = self.materialize(tile.bottom_right) {
            self.write_refusals.push(WriteRefusal::from(refused));
            return;
        }
        // Clear the covered cells first: merge_cells/rebuild only accept an empty
        // block, and a previous value there would otherwise be masked.
        for at in tile.cells().filter(|&at| at != master) {
            self.write_cell_of(at, &CellText::<SourceForm>::default(), &mut batch.others);
        }
        self.write_cell_of(master, &text, &mut batch.others);
        // Carry the source master's formatting onto the tile master.
        self.carry_style(src_master, master);
        // A tile cut down to one cell by the drag edge is a plain cell.
        if !tile.is_single_cell()
            && let Err(refused) = self.insert_merge_entry(tile)
        {
            self.write_refusals.push(WriteRefusal::from(refused));
        }
    }

    /// Fill the rows of `dest` outside `src` for every source column,
    /// independently per column (each column is one fill line along the row axis).
    fn fill_vertical(&mut self, src: CellRect, dest: CellRect, mode: FillMode, batch: &mut Batch) {
        let origin = src.top_left.row;
        for col in src.cols() {
            let sources: Vec<CellText<SourceForm>> = src
                .rows()
                .into_iter()
                .map(|r| self.cell_source(CellPos::new(r, col)))
                .collect();
            let line = src.rows().into_iter().map(|r| CellPos::new(r, col));
            let series = self.series_of(mode, line, &sources);
            for row in dest.rows() {
                if src.rows().contains(row) {
                    continue; // inside the source block -- left untouched.
                }
                // Signed: fill may go up or down.
                let term = Term::of_row(row - origin);
                let k = term.0.rem_euclid(sources.len().max(1) as i64) as u32;
                let from = CellPos::new(origin + Len::<Row>::new(k), col);
                self.fill_one(
                    CellPos::new(row, col),
                    from,
                    (term, &sources),
                    series,
                    batch,
                );
            }
        }
    }

    /// Fill the columns of `dest` outside `src` for every source row.
    fn fill_horizontal(
        &mut self,
        src: CellRect,
        dest: CellRect,
        mode: FillMode,
        batch: &mut Batch,
    ) {
        let origin = src.top_left.col;
        for row in src.rows() {
            let sources: Vec<CellText<SourceForm>> = src
                .cols()
                .into_iter()
                .map(|c| self.cell_source(CellPos::new(row, c)))
                .collect();
            let line = src.cols().into_iter().map(|c| CellPos::new(row, c));
            let series = self.series_of(mode, line, &sources);
            for col in dest.cols() {
                if src.cols().contains(col) {
                    continue;
                }
                let term = Term::of_col(col - origin);
                let k = term.0.rem_euclid(sources.len().max(1) as i64) as u32;
                let from = CellPos::new(row, origin + Len::<Col>::new(k));
                self.fill_one(
                    CellPos::new(row, col),
                    from,
                    (term, &sources),
                    series,
                    batch,
                );
            }
        }
    }

    /// Write one filled cell at `at`. `term` is its signed position along the
    /// fill axis relative to the source origin (`0` = first source cell).
    /// `sources` are the source line's raw strings. With a detected `series`
    /// the cell gets the extrapolated number. Otherwise the source value at the
    /// tiled position is copied (formulas reindexed by the tile offset). The
    /// tiled source cell `from` supplies the carried style in both cases.
    fn fill_one(
        &mut self,
        at: CellPos,
        from: CellPos,
        (term, sources): (Term, &[CellText<SourceForm>]),
        series: Option<Series>,
        batch: &mut Batch,
    ) {
        let text = if let Some(series) = series {
            let Some(value) = series.at(term) else {
                self.write_refusals.push(WriteRefusal::PastLargestNumber);
                return;
            };
            format_number(value)
        } else {
            // Tiled source index: wrap into the source line so a fill longer
            // than the source repeats the pattern (an upward fill stays in range).
            let k = term.0.rem_euclid(sources.len().max(1) as i64) as usize;
            match sources.get(k) {
                Some(raw) if raw.is_formula() => {
                    shift_formula(raw, at.row - from.row, at.col - from.col)
                }
                Some(raw) => raw.clone(),
                None => CellText::<SourceForm>::default(),
            }
        };
        // A cell whose value a rule refuses keeps its value and its style.
        if !self.pass_gate(&batch.gate, at, text.as_str()) {
            return;
        }
        // The value and the carried style both need the cell's lines. A cell
        // short of them is refused once, and the refusal is reported. A cell
        // with no line is blank and unstyled already, so an empty value with
        // no style to carry leaves nothing to refuse (`TRAME-243`).
        if let Err(refused) = self.materialize(at) {
            if !text.as_str().is_empty() || self.carries_style(from) {
                self.write_refusals.push(WriteRefusal::from(refused));
            }
            return;
        }
        self.write_cell_of(at, &text, &mut batch.others);
        self.carry_style(from, at);
    }

    /// The series the `sources` of the cells `line` extrapolate, if any.
    fn series_of(
        &self,
        mode: FillMode,
        mut line: impl Iterator<Item = CellPos>,
        sources: &[CellText<SourceForm>],
    ) -> Option<Series> {
        let kind = if line.all(|at| self.shown_as(at) == ShownAs::Date) {
            ShownAs::Date
        } else {
            ShownAs::Number
        };
        series_params(mode, kind, sources)
    }

    /// What `at` shows a number as.
    fn shown_as(&self, at: CellPos) -> ShownAs {
        shown_as(&self.styles.get(&at).unwrap_or(&self.style_base).format)
    }

    /// Whether `from` holds a style a fill carries: bold, italic or a rich
    /// style.
    fn carries_style(&self, from: CellPos) -> bool {
        self.bold.contains(&from) || self.italic.contains(&from) || self.styles.contains_key(&from)
    }

    /// Carry the formatting of `from` (bold/italic + rich style) onto `to`.
    fn carry_style(&mut self, from: CellPos, to: CellPos) {
        let cell = ClipboardCell {
            bold: Weight::from_bool(self.bold.contains(&from)),
            italic: Slant::from_bool(self.italic.contains(&from)),
            style: self
                .styles
                .get(&from)
                .cloned()
                .unwrap_or_else(|| self.style_base.clone()),
            ..Default::default()
        };
        self.apply_pasted_style(to, &cell);
    }
}

/// The tiles a merged fill writes along one axis (`TRAME-UI-134`), in order.
/// The source runs `s1..=s2`, the drag `d1..=d2`, in blocks of `block` lines.
///
/// Tiles sit on the source's own block grid, so an upward fill never lands on
/// the source. A tile the destination edge cuts is kept, cut to that edge, so
/// every line between the source and the edge is written. Source tiles are
/// left out.
pub(super) fn merged_tiles<L: Line>(
    s1: Pos<L>,
    s2: Pos<L>,
    d1: Pos<L>,
    d2: Pos<L>,
    block: Len<L>,
) -> Vec<Tile<L>> {
    let mut tiles = Vec::new();
    // Before the source, walking back from it one block at a time.
    // A tile that would start before the axis is cut at its first line.
    let mut term = -1;
    let mut next = s1;
    while let Some(last) = next.prev() {
        if last < d1 {
            break;
        }
        let first = next.checked_sub(block);
        let lo = first.unwrap_or(Pos::ZERO).max(d1);
        tiles.push(Tile {
            term: Term(term),
            first: lo,
            len: last.len_from(lo) + Len::ONE,
        });
        let Some(first) = first else { break };
        next = first;
        term -= 1;
    }
    tiles.reverse();
    // From the source on, walking forward; the source's own tiles are skipped.
    let mut term = 0;
    let mut first = s1;
    while first <= d2 {
        if first > s2 {
            let last = (first + block).prev().unwrap_or(first).min(d2);
            tiles.push(Tile {
                term: Term(term),
                first,
                len: last.len_from(first) + Len::ONE,
            });
        }
        let next = first + block;
        if next <= first {
            break;
        }
        first = next;
        term += 1;
    }
    tiles
}

/// Decide whether a fill line extrapolates a series, and which. `kind` says
/// what the sheet reads the sources as.
///
/// - One number: copied, and extended by one under [`FillMode::Inverted`].
/// - One date: extended by one day, and copied under `Inverted`
///   (`TRAME-UI-257`).
/// - Several dates a constant number of months apart: that series.
/// - Several numbers or dates in an arithmetic progression: that one.
/// - Anything else, and several values under `Inverted`: `None`, the line is
///   copied.
///
/// A step past the largest number is still a series. It stops at its first
/// filled term, with a notice (`TRAME-UI-180`).
fn series_params(
    mode: FillMode,
    kind: ShownAs,
    sources: &[CellText<SourceForm>],
) -> Option<Series> {
    // Every source cell must be a plain numeric literal (a formula or text breaks
    // the series and the line falls back to copy/reindex).
    let nums: Vec<Bounded<CellFloat>> = sources.iter().map(parse_num).collect::<Option<_>>()?;
    match (nums.as_slice(), mode, kind) {
        ([only], FillMode::Inverted, ShownAs::Number) | ([only], FillMode::Auto, ShownAs::Date) => {
            Some(Series::Linear {
                start: *only,
                step: 1.0,
            })
        }
        ([first, second, rest @ ..], FillMode::Auto, kind) => {
            if kind == ShownAs::Date
                && let Some(series) = Series::monthly(&nums)
            {
                return Some(series);
            }
            let step = second.get() - first.get();
            let arithmetic = rest
                .iter()
                .zip(nums.iter().skip(1))
                .all(|(v, prev)| (v.get() - prev.get() - step).abs() < 1e-9);
            arithmetic.then_some(Series::Linear {
                start: *first,
                step,
            })
        }
        _ => None,
    }
}

/// Parse a plain numeric literal, or `None` for empty / non-numeric / formula
/// cells (which cannot participate in a numeric series).
fn parse_num(raw: &CellText<SourceForm>) -> Option<Bounded<CellFloat>> {
    let t = raw.as_str().trim();
    if t.is_empty() || t.starts_with('=') {
        return None;
    }
    crate::logic::formula::types::finite_number(t).and_then(Bounded::<CellFloat>::new)
}

/// Render an extrapolated series value as cell text: an integral value drops the
/// decimals (`3.0 -> "3"`), otherwise Rust's shortest round-trip form is used.
fn format_number(value: Bounded<CellFloat>) -> CellText<SourceForm> {
    let v = value.get();
    CellText::<SourceForm>::new(if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    })
}
