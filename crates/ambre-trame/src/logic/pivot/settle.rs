//! The pivot tables of a workbook, each kept true to its source.
//!
//! An edit marks the tables it reaches. They are worked out again in an order
//! that puts each one after those it reads. The pass over a long source runs
//! a slice at a time, between two commands.

use std::rc::Rc;

use ambre_bus::{CellPos, CellRect, Row};
use ambre_core::id::{Id, Pivot};
use ambre_core::index::{Axis, IdxVec, Len, Pos};

use super::pass::{Pass, Progress};
use super::reach::{Group, looped, order};
use super::settings::{Settings, SourceRow};
use super::source::{Cells, Lines, Range};
use super::spoken::{Corner, Shown};
use super::table::PivotTable;
use crate::logic::document::SheetIndex;
use crate::logic::formula::engine::FormulaEngine;
use crate::logic::formula::placed::{Block, Touch, Touched, WorkedOut};
use crate::logic::formula::types::{EngineSheet, FormulaError};
use crate::logic::hash::HashMap;
use crate::{LAST_COL, LAST_ROW};

/// The lines of every sheet, as the engine takes them.
pub(super) type Indices = HashMap<Pos<EngineSheet>, SheetIndex>;

/// The most cells a table covers, as a range a formula reads.
const MAX_CELLS: usize = 1_000_000;

/// The pivot tables of a workbook, the smaller id first.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Tabled {}

impl Axis for Tabled {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Tabled");
}

/// A pivot table as the document asks for it, its lines at the places of now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::logic) struct Asked {
    pub(in crate::logic) id: Id<Pivot>,
    pub(in crate::logic) sheet: Pos<EngineSheet>,
    pub(in crate::logic) corner: CellPos,
    /// `None` once the range is gone.
    pub(in crate::logic) source: Option<Range>,
    pub(in crate::logic) settings: Settings,
}

/// Where a table stands, or why it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::logic) enum Standing {
    /// Nothing is asked of it yet, or its figures are still to come.
    #[default]
    Nowhere,
    Over(CellRect),
    /// A filled cell, a merged block or another table is in the way, the
    /// first of them here.
    Blocked(CellPos),
    /// It asks for more cells than a sheet or a table may have.
    TooLarge,
    /// It reads itself.
    Circular,
    /// The range it reads is gone.
    NoSource,
}

/// What is left to do for a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stale {
    Fresh,
    /// Find its place again, over the same figures.
    Place,
    /// Read its source again.
    Pass,
}

/// A pivot table and what was worked out for it.
#[derive(Debug)]
pub(in crate::logic) struct Worked {
    asked: Asked,
    /// The last row that counts, and the lines of the source up to the one
    /// past it.
    last: Pos<Row>,
    read: Lines,
    /// The lines under the table.
    under: Lines,
    shown: Option<Shown>,
    standing: Standing,
    stale: Stale,
    /// The pass a slice left unfinished.
    pass: Option<Box<Pass>>,
    /// The tables it was worked out with, whose figures could reach its own.
    together: Vec<Id<Pivot>>,
}

impl Worked {
    fn new(asked: Asked) -> Self {
        Self {
            asked,
            last: Pos::ZERO,
            read: Lines::default(),
            under: Lines::default(),
            shown: None,
            standing: Standing::Nowhere,
            stale: Stale::Pass,
            pass: None,
            together: Vec::new(),
        }
    }

    pub(in crate::logic) const fn asked(&self) -> &Asked {
        &self.asked
    }

    pub(in crate::logic) const fn standing(&self) -> Standing {
        self.standing
    }

    /// The last row that counts.
    pub(super) const fn last(&self) -> Pos<Row> {
        self.last
    }

    /// Where the last row it counted stands in `index` now.
    pub(super) fn last_counted(&self, index: &SheetIndex) -> Option<Pos<Row>> {
        let source = self.asked.source?;
        let row = self.last.len_from(source.rect.top_left.row);
        index.row_pos(&self.read.row(row)?)
    }

    /// The cells it asks for.
    pub(super) fn needs(&self) -> CellRect {
        let corner = self.asked.corner;
        let Some(shown) = &self.shown else {
            return CellRect::cell(corner);
        };
        let (height, width) = (shown.table.height(), shown.table.width());
        CellRect::spanning(
            corner,
            CellPos::new(
                corner.row + Len::new(height.get().saturating_sub(1)),
                corner.col + Len::new(width.get().saturating_sub(1)),
            ),
        )
    }

    /// The first cell no figure could count, and how many come after it.
    pub(super) fn unread(&self) -> Option<(CellPos, Len<SourceRow>)> {
        let left_out = self.shown()?.table.left_out()?;
        let first = self.asked.source?.rect.top_left;
        let at = CellPos::new(
            first.row.next() + Len::new(left_out.row.get()),
            first.col + Len::new(left_out.column.get()),
        );
        Some((at, left_out.more))
    }

    pub(super) const fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// A source that changed starts its pass again.
    fn mark(&mut self, stale: Stale) {
        if stale == Stale::Pass {
            self.pass = None;
        }
        self.stale = self.stale.max(stale);
    }

    /// Whether its own figures could reach it. It is then settled in a few
    /// runs, and a run can meet a cell the last one does not. So a change
    /// anywhere under it asks for all of them again.
    fn is_looped(&self) -> bool {
        !self.together.is_empty()
    }

    /// The cells it covers now.
    pub(super) fn covers(&self) -> Option<CellRect> {
        match self.standing {
            Standing::Over(rect) => Some(rect),
            _ => None,
        }
    }

    /// The cells a reader finds a value of it in: those it covers, or the
    /// corner that holds its error.
    fn occupies(&self) -> Option<CellRect> {
        match self.standing {
            Standing::Nowhere => None,
            Standing::Over(rect) => Some(rect),
            _ => Some(CellRect::cell(self.asked.corner)),
        }
    }

    /// Every cell it could cover, whatever its figures.
    pub(super) fn could_cover(&self) -> Option<CellRect> {
        (!self.asked.settings.is_empty())
            .then(|| CellRect::spanning(self.asked.corner, CellPos::new(LAST_ROW, LAST_COL)))
    }

    /// Whether it reads the value of a cell of `rect`: a title, or a row that
    /// counts in a column its settings name.
    pub(super) fn reads_in(&self, sheet: Pos<EngineSheet>, rect: CellRect) -> bool {
        let Some(source) = self.asked.source.filter(|source| source.sheet == sheet) else {
            return false;
        };
        let rows = source.rect.top_left.row.through(self.last);
        let read = rect.rows();
        rows.start < read.end
            && read.start < rows.end
            && source
                .used(&self.asked.settings)
                .iter()
                .any(|column| rect.cols().contains(*column))
    }

    /// Take the settings of now. Another source or other settings ask for a
    /// new pass, and another corner for a new place.
    fn ask(&mut self, asked: Asked) {
        let same_read = match (self.asked.source, asked.source) {
            // A column with no title shows its letters, which follow its place.
            (Some(a), Some(b)) => {
                (a.sheet, a.grows, a.rect.top_left.col) == (b.sheet, b.grows, b.rect.top_left.col)
            }
            (None, None) => true,
            _ => false,
        };
        if !same_read || self.asked.settings != asked.settings {
            self.mark(Stale::Pass);
        } else if self.asked != asked {
            self.mark(Stale::Place);
        }
        self.asked = asked;
    }

    /// Mark what the changes of the engine and of the lines leave to do.
    fn follow(&mut self, engine: &FormulaEngine, touched: &Touched, indices: &Indices) {
        if *touched == Touched::All {
            self.mark(Stale::Pass);
        }
        if let Touched::Cells(cells) = touched {
            for (cell, touch) in cells {
                let Some(at) = indices
                    .get(&cell.sheet)
                    .and_then(|index| Some((cell.row.pos(index)?, cell.col.pos(index)?)))
                else {
                    continue;
                };
                self.touch(cell.sheet, CellPos::new(at.0, at.1), *touch);
            }
        }
        let source = self
            .asked
            .source
            .and_then(|source| Some((source, indices.get(&source.sheet)?)));
        if let Some((source, index)) = source {
            self.last = source.last_row(engine, index);
            // One row more: a row inserted or deleted just under the source
            // can bring others in.
            let read = CellRect::spanning(
                source.rect.top_left,
                CellPos::new(self.last.next(), source.rect.bottom_right.col),
            );
            let read = Lines::of(read, index);
            if read != self.read {
                self.read = read;
                self.mark(Stale::Pass);
            }
        }
        if self.lines_under(indices) != self.under {
            self.mark(Stale::Place);
        }
    }

    /// The lines the table stands on, or the ones up to the cell in its way.
    fn lines_under(&self, indices: &Indices) -> Lines {
        let rect = match self.standing {
            _ if self.is_looped() => CellRect::spanning(
                self.asked.corner,
                indices
                    .get(&self.asked.sheet)
                    .and_then(SheetIndex::used_range)
                    .map_or(self.asked.corner, |used| used.bottom_right),
            ),
            Standing::Over(rect) => rect,
            Standing::Blocked(at) => CellRect::spanning(self.asked.corner, at),
            _ => return Lines::default(),
        };
        indices
            .get(&self.asked.sheet)
            .map_or_else(Lines::default, |index| Lines::of(rect, index))
    }

    fn touch(&mut self, sheet: Pos<EngineSheet>, at: CellPos, touch: Touch) {
        let under = match self.standing {
            _ if self.is_looped() => true,
            Standing::Over(rect) => rect.contains(at),
            Standing::Blocked(_) => true,
            _ => false,
        };
        if touch == Touch::Text && under && sheet == self.asked.sheet {
            self.mark(Stale::Place);
        }
        if self.reads_in(sheet, CellRect::cell(at)) {
            self.mark(Stale::Pass);
        }
        // A cell in a column nobody reads still says whether its row is empty.
        let source = self.asked.source.filter(|source| source.sheet == sheet);
        if touch == Touch::Text
            && let Some(source) = source
            && source.rect.cols().contains(at.col)
            && source.rect.top_left.row <= at.row
            && at.row <= self.last.next()
        {
            self.mark(Stale::Pass);
        }
    }

    /// Where the table would stand over `shown`.
    fn find_place(&self, engine: &FormulaEngine, around: &Around<'_>) -> Standing {
        if self.asked.settings.is_empty() {
            return Standing::Nowhere;
        }
        if self.asked.source.is_none() {
            return Standing::NoSource;
        }
        if self.shown.is_none() {
            return Standing::Nowhere;
        }
        let rect = self.needs();
        let cells = rect
            .row_count()
            .to_usize()
            .saturating_mul(rect.col_count().to_usize());
        if rect.bottom_right.row > LAST_ROW || rect.bottom_right.col > LAST_COL || cells > MAX_CELLS
        {
            return Standing::TooLarge;
        }
        let first_of = |other: CellRect| {
            other.overlaps(rect).then(|| {
                CellPos::new(
                    other.top_left.row.max(rect.top_left.row),
                    other.top_left.col.max(rect.top_left.col),
                )
            })
        };
        let filled = around
            .index
            .and_then(|index| engine.first_filled(self.asked.sheet, rect, index));
        around
            .taken
            .iter()
            .filter_map(|other| first_of(*other))
            .chain(filled)
            .min_by_key(|at| (at.row, at.col))
            .map_or(Standing::Over(rect), Standing::Blocked)
    }
}

/// What can stand in the way of a table.
struct Around<'a> {
    /// The merged blocks of the sheet, and the tables that stay before it.
    taken: Vec<CellRect>,
    index: Option<&'a SheetIndex>,
}

/// What a caller gives the tables: the engine, the lines and the merges.
pub(in crate::logic) struct Ground<'a> {
    pub(in crate::logic) engine: &'a mut FormulaEngine,
    pub(in crate::logic) indices: &'a Indices,
    /// The merged blocks of each sheet that holds a table.
    pub(in crate::logic) merges: &'a HashMap<Pos<EngineSheet>, Vec<CellRect>>,
}

/// The pivot tables of a workbook.
#[derive(Debug, Default)]
pub(in crate::logic) struct PivotTables {
    tables: IdxVec<Tabled, Worked>,
    /// The merged blocks as last seen.
    merges: HashMap<Pos<EngineSheet>, Vec<CellRect>>,
}

impl PivotTables {
    pub(in crate::logic) fn iter(&self) -> impl Iterator<Item = &Worked> {
        self.tables.iter()
    }

    pub(in crate::logic) fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// Whether a table waits for the rest of its pass.
    pub(in crate::logic) fn is_pending(&self) -> bool {
        self.tables.iter().any(|table| table.pass.is_some())
    }

    /// Take the tables the document asks for, and work out each one a change
    /// reached. `left` bounds the rows read. Past it, the next call goes on.
    pub(in crate::logic) fn settle(
        &mut self,
        ground: &mut Ground<'_>,
        asked: Vec<Asked>,
        mut left: Len<SourceRow>,
    ) -> Progress {
        let list = self.ask(ground, asked);
        if self.tables.is_empty() {
            ground.engine.stop_watching();
            return Progress::Done;
        }
        let touched = ground.engine.take_touched();
        self.follow(ground, &touched);
        if touched == Touched::All {
            self.stand_again(ground);
        }
        // A change that marks no table can still open or close a loop.
        if list == List::Same
            && touched.is_empty()
            && self.tables.iter().all(|table| table.stale == Stale::Fresh)
        {
            return Progress::Done;
        }
        // One walk along the order. A table marks only those after it.
        for group in order(&self.tables, ground.engine, ground.indices) {
            self.note_together(&group);
            match group {
                Group::Alone(at) => {
                    if self.work_out(ground, at, &mut left) == Progress::More {
                        return Progress::More;
                    }
                }
                Group::Looped(members) => self.work_out_loop(ground, &members),
            }
            let touched = ground.engine.take_touched();
            self.follow(ground, &touched);
        }
        Progress::Done
    }

    /// Follow the list of the document. A table that is gone, that moved or
    /// that lost its last field leaves its cells before any other reads them.
    fn ask(&mut self, ground: &mut Ground<'_>, mut asked: Vec<Asked>) -> List {
        asked.sort_by(|a, b| a.id.cmp(&b.id));
        if self.tables.iter().map(Worked::asked).eq(&asked) {
            return List::Same;
        }
        for at in self.tables.positions() {
            let stays = |table: &Worked| {
                asked
                    .iter()
                    .find(|asked| asked.id == table.asked.id)
                    .is_some_and(|asked| {
                        !asked.settings.is_empty()
                            && (asked.sheet, asked.corner)
                                == (table.asked.sheet, table.asked.corner)
                    })
            };
            // An engine that started again holds no cell of a table, and may
            // number the sheets another way.
            if !ground.engine.restarted() && !self.tables.get(at).is_none_or(stays) {
                self.put(ground, at, Standing::Nowhere);
            }
        }
        let mut held: HashMap<Id<Pivot>, Worked> = std::mem::take(&mut self.tables)
            .into_iter()
            .map(|table| (table.asked.id.clone(), table))
            .collect();
        self.tables = asked
            .into_iter()
            .map(|asked| match held.remove(&asked.id) {
                Some(mut table) => {
                    table.ask(asked);
                    table
                }
                None => Worked::new(asked),
            })
            .collect();
        List::Changed
    }

    /// Mark what the changes since the last look leave to do.
    fn follow(&mut self, ground: &Ground<'_>, touched: &Touched) {
        for table in self.tables.iter_mut() {
            table.follow(ground.engine, touched, ground.indices);
        }
        if self.merges != *ground.merges {
            self.merges.clone_from(ground.merges);
            for table in self.tables.iter_mut() {
                table.mark(Stale::Place);
            }
        }
    }

    /// Work out again each table whose loop opened, closed or changed.
    fn note_together(&mut self, group: &Group) {
        let (members, looped) = match group {
            Group::Alone(at) => (std::slice::from_ref(at), None),
            Group::Looped(members) => (members.as_slice(), Some(members)),
        };
        let together: Vec<Id<Pivot>> = looped
            .into_iter()
            .flatten()
            .filter_map(|at| Some(self.tables.get(*at)?.asked.id.clone()))
            .collect();
        for at in members {
            if let Some(table) = self.tables.get_mut(*at)
                && table.together != together
            {
                table.together.clone_from(&together);
                table.mark(Stale::Pass);
            }
        }
    }

    /// Show the old figures of each table after the engine started again, so
    /// a long pass leaves no hole on the screen.
    fn stand_again(&mut self, ground: &mut Ground<'_>) {
        for at in self.tables.positions() {
            if let Some(table) = self.tables.get(at)
                && table.shown.is_some()
            {
                self.stand(ground, at);
            }
        }
    }

    /// Do what is left for one table that no figure of its own reaches.
    fn work_out(
        &mut self,
        ground: &mut Ground<'_>,
        at: Pos<Tabled>,
        left: &mut Len<SourceRow>,
    ) -> Progress {
        let Some(table) = self.tables.get_mut(at) else {
            return Progress::Done;
        };
        match table.stale {
            Stale::Fresh => return Progress::Done,
            Stale::Place => {}
            Stale::Pass => {
                let pass = table.pass.take();
                match read(table, ground, pass, left) {
                    Read::Done(shown) => table.shown = shown,
                    Read::More(pass) => {
                        table.pass = Some(pass);
                        return Progress::More;
                    }
                }
            }
        }
        self.stand(ground, at);
        if let Some(table) = self.tables.get_mut(at) {
            table.stale = Stale::Fresh;
        }
        Progress::Done
    }

    /// Find the place of a table and put its cells there. The tables after it
    /// look at theirs again, and those that read it at their source.
    fn stand(&mut self, ground: &mut Ground<'_>, at: Pos<Tabled>) {
        let Some(table) = self.tables.get(at) else {
            return;
        };
        let sheet = table.asked.sheet;
        let around = Around {
            taken: ground
                .merges
                .get(&sheet)
                .into_iter()
                .flatten()
                .copied()
                .chain(
                    self.tables
                        .iter()
                        .take(at.to_usize())
                        .filter(|before| before.asked.sheet == sheet)
                        .filter_map(Worked::covers),
                )
                .collect(),
            index: ground.indices.get(&sheet),
        };
        let standing = table.find_place(ground.engine, &around);
        self.put(ground, at, standing);
    }

    /// Give a table its `standing`, and its cells to the engine.
    fn put(&mut self, ground: &mut Ground<'_>, at: Pos<Tabled>, standing: Standing) {
        let Some(table) = self.tables.get_mut(at) else {
            return;
        };
        let (before, read_before) = (table.covers(), table.occupies());
        table.standing = standing;
        let sheet = table.asked.sheet;
        let corner = CellRect::cell(table.asked.corner);
        let error =
            |error| -> (CellRect, Rc<dyn WorkedOut>) { (corner, Rc::new(Corner { error })) };
        let cells = match standing {
            Standing::Nowhere => None,
            Standing::Over(rect) => table
                .shown
                .clone()
                .map(|shown| (rect, Rc::new(shown) as Rc<dyn WorkedOut>)),
            Standing::Blocked(_) | Standing::TooLarge => Some(error(FormulaError::Blocked)),
            Standing::Circular => Some(error(FormulaError::CircularReference)),
            Standing::NoSource => Some(error(FormulaError::BrokenRef)),
        };
        // A formula follows the lines of the cells it reads. One that read
        // the table may read a blank now, where its line went.
        let left = ground
            .indices
            .get(&sheet)
            .map_or_else(Vec::new, |index| table.under.moved_to(index, read_before));
        table.under = table.lines_under(ground.indices);
        let (after, read_after) = (table.covers(), table.occupies());
        let id = table.asked.id.clone();
        let block = cells.map(|(rect, cells)| Block { sheet, rect, cells });
        ground.engine.place(&id, block, &left, ground.indices);
        let changed: Vec<CellRect> = [read_before, read_after].into_iter().flatten().collect();
        for (other, table) in self.tables.iter_mut().enumerate() {
            if changed.iter().any(|rect| table.reads_in(sheet, *rect)) {
                table.mark(Stale::Pass);
            }
            let meets = match table.standing {
                _ if table.is_looped() => before != after,
                Standing::Over(rect) => after.is_some_and(|after| after.overlaps(rect)),
                Standing::Blocked(_) => before != after,
                _ => false,
            };
            if other > at.to_usize() && table.asked.sheet == sheet && meets {
                table.mark(Stale::Place);
            }
        }
    }

    /// Settle tables whose figures can reach each other, in one go.
    ///
    /// They start with no figure and run in the order of their ids, until a
    /// run changes nothing. So the figures depend on the document alone. A
    /// table that truly reads itself, or that never comes to rest, shows the
    /// circular error, and the others settle again without it
    /// (`PIVOT-014`).
    fn work_out_loop(&mut self, ground: &mut Ground<'_>, members: &[Pos<Tabled>]) {
        let fresh = |at: &Pos<Tabled>| {
            self.tables
                .get(*at)
                .is_none_or(|table| table.stale == Stale::Fresh)
        };
        if members.iter().all(fresh) {
            return;
        }
        let mut free: Vec<Pos<Tabled>> = members.to_vec();
        while !free.is_empty() {
            for at in members {
                let standing = if free.contains(at) {
                    Standing::Nowhere
                } else {
                    Standing::Circular
                };
                self.put(ground, *at, standing);
            }
            let mut moving = free.clone();
            for _ in 0..=free.len() {
                moving.clear();
                for &at in &free {
                    if self.run(ground, at) == Ran::Moved {
                        moving.push(at);
                    }
                }
                if moving.is_empty() {
                    break;
                }
            }
            let mut caught = looped(&self.tables, &free, ground.engine, ground.indices);
            if caught.is_empty() {
                caught = moving;
            }
            if caught.is_empty() {
                break;
            }
            free.retain(|at| !caught.contains(at));
        }
        for at in members {
            if !free.contains(at) {
                self.put(ground, *at, Standing::Circular);
            }
        }
        // What they changed marks the tables after them, never them.
        let touched = ground.engine.take_touched();
        self.follow(ground, &touched);
        for at in members {
            if let Some(table) = self.tables.get_mut(*at) {
                table.stale = Stale::Fresh;
            }
        }
    }

    /// Work out a table whole, and say whether a cell of it changed.
    fn run(&mut self, ground: &mut Ground<'_>, at: Pos<Tabled>) -> Ran {
        let Some(table) = self.tables.get_mut(at) else {
            return Ran::Still;
        };
        let before = (table.standing, table.shown.take());
        let mut left = Len::new(u32::MAX);
        if let Read::Done(shown) = read(table, ground, None, &mut left) {
            table.shown = shown;
        }
        self.stand(ground, at);
        let Some(table) = self.tables.get(at) else {
            return Ran::Still;
        };
        let same = table.standing == before.0
            && match (&table.shown, &before.1) {
                (Some(now), Some(then)) => table.covers().is_none() || now.same_cells(then),
                (None, None) => true,
                _ => false,
            };
        if same { Ran::Still } else { Ran::Moved }
    }
}

/// Whether the document asks for the tables it asked for last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Same,
    Changed,
}

/// Whether a run changed a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ran {
    Still,
    Moved,
}

/// A source read to its end, or not.
enum Read {
    Done(Option<Shown>),
    More(Box<Pass>),
}

/// Read the source of `table`, `left` rows at most, from where `pass` stopped.
fn read(
    table: &Worked,
    ground: &Ground<'_>,
    pass: Option<Box<Pass>>,
    left: &mut Len<SourceRow>,
) -> Read {
    let source = table
        .asked
        .source
        .and_then(|source| Some((source, ground.indices.get(&source.sheet)?)));
    let Some((source, index)) = source.filter(|_| !table.asked.settings.is_empty()) else {
        return Read::Done(None);
    };
    let cells = Cells::new(
        ground.engine,
        index,
        source,
        table.last,
        &table.asked.settings,
    );
    let mut pass = pass.unwrap_or_else(|| Box::new(Pass::new(table.asked.settings.clone())));
    let at = pass.next_row();
    let progress = pass.step(&cells, *left);
    *left = left.saturating_sub(pass.next_row().len_from(at));
    if progress == Progress::More {
        return Read::More(pass);
    }
    let table: PivotTable = pass.finish();
    Read::Done(Some(Shown {
        table: Rc::new(table),
        titles: cells.titles().into(),
    }))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settle_tests.rs"]
mod tests;
