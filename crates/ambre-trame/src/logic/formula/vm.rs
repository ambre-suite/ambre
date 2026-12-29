//! Stack VM for evaluating formula bytecode.
//!
//! The VM executes a [`CellBytecode`](super::types::CellBytecode) sequence on a value stack. It
//! finds each loop as it walks the reads, whether it runs through a cell, a
//! range or another sheet (`TRAME-281`). It memoizes results in `resolved` to avoid redundant work within one recomputation pass.
//!
//! References are uid-anchored ([`CellId`] / [`RangeId`]). At evaluation each
//! reference is resolved against the current per-sheet [`SheetIndex`]. A bound
//! `Uid` that is missing yields `#REF!`; a virtual position beyond the used
//! range reads `Empty`. The lookup is normalized to the bound `(row_uid,
//! col_uid)` form so it matches the keys fed by the host.

use crate::logic::hash::{HashMap, HashSet};
use ambre_core::index::{Len, Pos};

use ambre_bus::{CellPos, Col, Row};

use super::cache::BytecodeCache;
use super::collation::text_order;
use super::functions::call_builtin;
use super::placed::Placed;
use super::text::fold_cmp;
use super::types::{
    CellId, CellValue, EngineSheet, FormulaError, Op, RangeId, RangeValue, nearly_equal,
};
use crate::logic::document::{SheetIndex, Uid};
use ambre_core::{Cells, Count, Instant, SheetDateTime};

/// Upper bound on the number of cells a single range reference may materialize
/// during evaluation. Protects the WASM Logic worker from a peer-supplied
/// formula (for example `=SUM(A1:ZZ100000)`) whose range would allocate gigabytes.
/// 1M cells covers any realistic used area while capping the blast radius.
const MAX_RANGE_CELLS: Count<Cells> = Count::<Cells>::new(1_000_000);

/// Ceiling on the range cells one recomputation pass may read, all ranges
/// together (`TRAME-210`). `MAX_RANGE_CELLS` bounds the memory of one range,
/// which is freed after its call. It leaves the time unbounded: a hundred
/// formulas each just under it cost a hundred million reads on every recompute.
/// The ceiling clears a running total over ten thousand rows (`SUM(A$1:An)`,
/// fifty million reads), the heaviest shape a real sheet takes.
pub(crate) const MAX_PASS_RANGE_CELLS: Count<Cells> = Count::<Cells>::new(64_000_000);

/// Leave to materialize one range: the count of member cells it may hold.
/// Only [`grant_range`] makes one, and the range buffer is sized by it alone.
/// So no range over the caps is ever allocated (`TRAME-209`).
#[derive(Debug, PartialEq, Eq)]
struct RangeGrant(Count<Cells>);

/// Grant a `rows` x `cols` range against the per-range cap and what the pass
/// has `left`. A grant debits `left`. A refusal leaves it whole and allocates
/// nothing (`TRAME-209`, `TRAME-210`).
fn grant_range(rows: Len<Row>, cols: Len<Col>, left: &mut Count<Cells>) -> Option<RangeGrant> {
    let cells = Count::<Cells>::new(u64::from(rows.get()) * u64::from(cols.get()));
    if cells > MAX_RANGE_CELLS || cells > *left {
        return None;
    }
    *left = left.minus(cells);
    Some(RangeGrant(cells))
}

/// The cells in progress past which an evaluation settles what it reads with
/// a stack of its own (`TRAME-314`). Each evaluation in progress holds a few
/// frames of the call stack. So a chain of any length takes some tens of
/// kilobytes of the call stack at most.
const SETTLE_DEPTH: Count<Cells> = Count::<Cells>::new(32);

/// The rows the shared filter hides, by sheet and row identity. The filter
/// is document state, so every peer holds the same set (`TRAME-360`).
pub type FilteredRows = HashMap<Pos<EngineSheet>, HashSet<Uid>>;

/// Which rows of a range an evaluation reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RangeRows {
    /// Every row, as any formula but a total of shown rows reads.
    All,
    /// The rows the shared filter shows, as `SUBTOTAL` reads (`TRAME-061`).
    Shown,
}

/// One step of [`EvalContext::settle`].
#[derive(Debug, Clone, Copy)]
enum Settle {
    /// Enter the cell, and settle the cells it reads before it.
    Open(CellId),
    /// Every cell it reads is settled or in progress: execute it.
    Close(CellId),
}

/// Holds the mutable evaluation state shared across all cell evaluations in a
/// single recomputation pass (`compute_all_dirty`).
pub struct EvalContext<'a> {
    /// Cells currently on the evaluation stack -- used for dynamic cycle
    /// detection.
    pub eval_stack: HashSet<CellId>,
    /// Results already computed during this pass, keyed by `CellId`.
    pub resolved: HashMap<CellId, CellValue>,
    /// Borrowed reference to the bytecode cache.
    pub bc: &'a BytecodeCache,
    /// Borrowed reference to the persistent formula result cache so recursive
    /// `eval_cell` calls for non-dirty cells can reuse prior results.
    pub formula_cache: &'a HashMap<CellId, CellValue>,
    /// Per-sheet position <-> uid indices, used to resolve references at eval.
    pub indices: &'a HashMap<Pos<EngineSheet>, SheetIndex>,
    /// Evaluation clock as an Excel serial number. Shared by every cell in the
    /// pass so `TODAY()`/`NOW()` are stable within one recomputation.
    pub now_serial: Instant<SheetDateTime>,
    /// Row of the cell currently being evaluated, used by the no-argument
    /// `ROW()`. `None` means "unknown" (for example a bare `execute` call in
    /// tests). Set by [`EvalContext::eval_cell`].
    pub current_row: Option<Pos<Row>>,
    /// Column of the cell currently being evaluated, for `COLUMN()`.
    pub current_col: Option<Pos<Col>>,
    /// The rows the shared filter hides on each sheet, which a total of shown
    /// rows skips (`TRAME-061`). `None` reads every row.
    pub filtered: Option<&'a FilteredRows>,
    /// The cells the tables work out, read where nothing is stored
    /// (`PIVOT-012`).
    pub(in crate::logic) placed: Option<&'a Placed>,
    /// Range cells this pass may still read (`MAX_PASS_RANGE_CELLS`). A range
    /// that would overdraw it reads as `#REF!`, like one over `MAX_RANGE_CELLS`.
    pub range_cells_left: Count<Cells>,
    /// The cells entered whose loop, if any, is not whole yet, each with the
    /// earliest entry its evaluation reached (`TRAME-281`).
    open: HashMap<CellId, Count<Cells>>,
    /// The cells of `open`, in the order the pass entered them.
    entered: Vec<CellId>,
    /// The earliest entry the evaluation in progress reached, through a cell
    /// still open. `None` while it read none, so the cell is on no loop.
    reached: Option<Count<Cells>>,
    /// The most frames one settle held at once, for the test of its bound.
    peak_frames: Count<SettleFrames>,
}

/// The frames of one settle walk.
pub enum SettleFrames {}

impl ambre_core::NarrowCount for SettleFrames {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SettleFrames");
}

/// Whether a cell is on a loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnLoop {
    No,
    Yes,
}

impl<'a> EvalContext<'a> {
    /// A pass is given its clock here, so no context exists without one
    /// (`TRAME-198`).
    pub fn new(
        bc: &'a BytecodeCache,
        formula_cache: &'a HashMap<CellId, CellValue>,
        indices: &'a HashMap<Pos<EngineSheet>, SheetIndex>,
        now_serial: Instant<SheetDateTime>,
    ) -> Self {
        Self {
            eval_stack: HashSet::default(),
            resolved: HashMap::default(),
            bc,
            formula_cache,
            indices,
            now_serial,
            current_row: None,
            current_col: None,
            filtered: None,
            placed: None,
            range_cells_left: MAX_PASS_RANGE_CELLS,
            open: HashMap::default(),
            entered: Vec::new(),
            reached: None,
            peak_frames: Count::ZERO,
        }
    }

    /// Resolve the row and column of a cell against its sheet index. A bound
    /// id that has been deleted, or a missing sheet, yields `None` on its axis.
    fn grid_pos_of(&self, cell: CellId) -> (Option<Pos<Row>>, Option<Pos<Col>>) {
        let Some(idx) = self.indices.get(&cell.sheet) else {
            return (None, None);
        };
        (cell.row.pos(idx), cell.col.pos(idx))
    }

    /// Evaluate a single cell (already in canonical bound form), finding the
    /// loops it is on and caching results.
    ///
    /// Each cell on a loop shows `#CIRCULAR!`, whatever its own formula
    /// computes. The pass is a depth-first walk of the reads, so it finds the
    /// strongly connected components as it goes, as Tarjan's algorithm does.
    /// A cell that reads one still open is on a loop with it. Which cells
    /// those are depends on the reads alone, never on the pass order
    /// (`TRAME-281`). A cell outside the loop reads `#CIRCULAR!` as any other
    /// error, and `IFERROR` may replace it there.
    ///
    /// A range edge sits outside the cell graph, so the pass order does not
    /// see it. A cell may then read a chain of cells no pass evaluated yet.
    /// Past `SETTLE_DEPTH` cells in progress, the cells this one reads are
    /// settled first by `Self::settle`, which walks with a stack of its own.
    /// The call stack then holds at most that many evaluations, whatever the
    /// length of the chain (`TRAME-314`).
    pub fn eval_cell(&mut self, cell: CellId) -> CellValue {
        if self.eval_stack.contains(&cell) {
            self.reach(cell);
            return CellValue::Error(FormulaError::CircularReference);
        }
        if self.resolved.contains_key(&cell) {
            return self.resolved_value(cell);
        }
        if Count::<Cells>::of(self.eval_stack.len()) >= SETTLE_DEPTH {
            // The cells a settle walks are not all read by this evaluation.
            let reached = self.reached;
            self.settle(cell);
            self.reached = reached;
            return self.resolved_value(cell);
        }
        self.eval_one(cell)
    }

    /// Note that the evaluation in progress reads `cell`. When `cell` is
    /// still open, the two are on one loop (`TRAME-281`).
    fn reach(&mut self, cell: CellId) {
        if let Some(&entry) = self.open.get(&cell) {
            self.reached = Some(self.reached.map_or(entry, |r| r.min(entry)));
        }
    }

    /// Put `cell` on the evaluation stack. Its entry is noted once.
    fn enter(&mut self, cell: CellId) {
        self.eval_stack.insert(cell);
        if !self.open.contains_key(&cell) {
            self.open.insert(cell, Count::of(self.entered.len()));
            self.entered.push(cell);
        }
    }

    /// Take `cell` off the evaluation stack, and say whether it is on a loop.
    /// `outer` is what the evaluation that reads it had reached.
    ///
    /// A cell that reached no earlier entry closes its component: each cell
    /// entered since is on no loop with a cell still in progress.
    fn leave(&mut self, cell: CellId, outer: Option<Count<Cells>>) -> OnLoop {
        self.eval_stack.remove(&cell);
        let reached = std::mem::replace(&mut self.reached, outer);
        let entry = self.open.get(&cell).copied().unwrap_or(Count::ZERO);
        match reached {
            Some(earliest) if earliest < entry => {
                self.open.insert(cell, earliest);
                self.reach(cell);
            }
            _ => {
                while let Some(last) = self.entered.pop() {
                    self.open.remove(&last);
                    if last == cell {
                        break;
                    }
                }
            }
        }
        if reached.is_some() {
            OnLoop::Yes
        } else {
            OnLoop::No
        }
    }

    /// The value this pass resolved for `cell`, read by the evaluation in
    /// progress.
    fn resolved_value(&mut self, cell: CellId) -> CellValue {
        self.reach(cell);
        self.resolved
            .get(&cell)
            .cloned()
            .unwrap_or(CellValue::Error(FormulaError::CircularReference))
    }

    /// Evaluate `cell` and every formula cell it reads, deepest first, with a
    /// stack of frames on the heap instead of the call stack.
    ///
    /// Each cell enters the evaluation stack as the recursion would enter it,
    /// and is executed once every cell it reads is resolved or in progress. A
    /// read of a cell in progress meets the loop as the recursion meets it.
    /// So this walk finds the values and the loops of [`Self::eval_one`]
    /// alone (`TRAME-281`, `TRAME-314`).
    fn settle(&mut self, cell: CellId) {
        let bc = self.bc;
        let mut frames = vec![Settle::Open(cell)];
        // A cell is pushed open once per settle. Formulas that each sum the
        // cells below them pushed each cell once per reader. The stack then
        // held n squared over two frames (`TRAME-341`, audit `W437`).
        let mut queued: HashSet<CellId> = HashSet::default();
        queued.insert(cell);
        while let Some(frame) = frames.pop() {
            self.peak_frames = self.peak_frames.max(Count::of(frames.len() + 1));
            match frame {
                Settle::Open(at) => {
                    if self.resolved.contains_key(&at) || self.eval_stack.contains(&at) {
                        continue;
                    }
                    let Some(code) = bc.get(&at) else {
                        // A plain cell reads nothing: it resolves at once.
                        self.eval_one(at);
                        continue;
                    };
                    self.enter(at);
                    frames.push(Settle::Close(at));
                    let mut reads = self.reads_of(code);
                    // Reversed, so the first read is the first executed, as
                    // the recursion takes them.
                    reads.reverse();
                    for read in reads {
                        let open =
                            !self.resolved.contains_key(&read) && !self.eval_stack.contains(&read);
                        if open && queued.insert(read) {
                            frames.push(Settle::Open(read));
                        }
                    }
                }
                Settle::Close(at) => {
                    // A read queued by another cell may still wait under this
                    // frame. It opens now, and this cell closes after it, so
                    // the execution recurses into no unsettled formula.
                    let pending = bc.get(&at).and_then(|code| {
                        self.reads_of(code).into_iter().find(|read| {
                            bc.get(read).is_some()
                                && !self.resolved.contains_key(read)
                                && !self.eval_stack.contains(read)
                        })
                    });
                    if let Some(read) = pending {
                        frames.push(Settle::Close(at));
                        frames.push(Settle::Open(read));
                        continue;
                    }
                    self.eval_stack.remove(&at);
                    self.eval_one(at);
                }
            }
        }
    }

    /// The formula cells `code` reads, in the order it reads them, in their
    /// bound form. A range over the caps reads no cell, as
    /// [`Self::eval_range`] reads none. A read this list misses still
    /// evaluates, through the recursion, so the list bounds the depth and not
    /// the answer.
    fn reads_of(&self, code: &super::types::CellBytecode) -> Vec<CellId> {
        let mut reads = Vec::new();
        for op in &code.ops {
            match op {
                Op::PushCell(r) => reads.extend(self.bound_cell(*r)),
                Op::EvalRange(dep) | Op::EvalShownRange(dep) => self.range_reads(dep, &mut reads),
                _ => {}
            }
        }
        reads
    }

    /// The bound form of the cell `r` names, `None` for a reference that
    /// reads `#REF!` or an empty cell past the used range.
    fn bound_cell(&self, r: CellId) -> Option<CellId> {
        let idx = self.indices.get(&r.sheet)?;
        let (row, col) = (r.row.pos(idx)?, r.col.pos(idx)?);
        Some(CellId::bound(r.sheet, idx.row_id(row)?, idx.col_id(col)?))
    }

    /// Push onto `out` each formula cell of the range `dep`, when the range
    /// fits the caps the pass still holds. Nothing is debited: the
    /// evaluation of the range debits it.
    fn range_reads(&self, dep: &RangeId, out: &mut Vec<CellId>) {
        let Some(idx) = self.indices.get(&dep.sheet) else {
            return;
        };
        let (Some((rs, re)), Some((cs, ce))) = (dep.row_range(idx), dep.col_range(idx)) else {
            return;
        };
        if re < rs || ce < cs {
            return;
        }
        let rows = re.len_from(rs) + Len::<Row>::ONE;
        let cols = ce.len_from(cs) + Len::<Col>::ONE;
        let mut left = self.range_cells_left;
        if grant_range(rows, cols, &mut left).is_none() {
            return;
        }
        for rp in rs.through(re) {
            for cp in cs.through(ce) {
                if let (Some(row), Some(col)) = (idx.row_id(rp), idx.col_id(cp)) {
                    let at = CellId::bound(dep.sheet, row, col);
                    if self.bc.get(&at).is_some() {
                        out.push(at);
                    }
                }
            }
        }
    }

    /// Evaluate `cell`, not yet resolved and not in progress, by recursion
    /// into the cells it reads.
    fn eval_one(&mut self, cell: CellId) -> CellValue {
        let bc = self.bc;
        let Some(code) = bc.get(&cell) else {
            // A plain cell reads nothing, so it is on no loop.
            let value = self.formula_cache.get(&cell).cloned().unwrap_or_else(|| {
                match self.grid_pos_of(cell) {
                    (Some(row), Some(col)) => self.worked_out(cell.sheet, CellPos::new(row, col)),
                    _ => CellValue::Empty,
                }
            });
            self.resolved.insert(cell, value.clone());
            return value;
        };
        self.enter(cell);
        let outer = self.reached.take();
        let prev = (self.current_row, self.current_col);
        (self.current_row, self.current_col) = self.grid_pos_of(cell);
        let mut result = self.execute(code);
        (self.current_row, self.current_col) = prev;
        if self.leave(cell, outer) == OnLoop::Yes {
            result = CellValue::Error(FormulaError::CircularReference);
        }
        self.resolved.insert(cell, result.clone());
        result
    }

    /// The value a table works out for a cell with nothing stored.
    fn worked_out(&self, sheet: Pos<EngineSheet>, at: CellPos) -> CellValue {
        self.placed
            .and_then(|placed| placed.at(sheet, at))
            .unwrap_or(CellValue::Empty)
    }

    /// Resolve a [`CellId`] to the value it points at. `#REF!` for a deleted
    /// bound id, `Empty` for a virtual position beyond the used range. Otherwise
    /// the evaluated value of the canonical bound cell at that position.
    fn read_cell(&mut self, r: CellId) -> CellValue {
        let Some(idx) = self.indices.get(&r.sheet) else {
            return CellValue::Error(FormulaError::BrokenRef);
        };
        // A bound id no longer in the index reads `#REF!`.
        let (Some(rp), Some(cp)) = (r.row.pos(idx), r.col.pos(idx)) else {
            return CellValue::Error(FormulaError::BrokenRef);
        };
        match (idx.row_id(rp), idx.col_id(cp)) {
            (Some(row), Some(col)) => self.eval_cell(CellId::bound(r.sheet, row, col)),
            // Virtual position beyond the materialized range: an empty cell,
            // or one a table works out.
            _ => self.worked_out(r.sheet, CellPos::new(rp, cp)),
        }
    }

    /// Execute a compiled bytecode sequence.
    pub fn execute(&mut self, bc: &super::types::CellBytecode) -> CellValue {
        let mut stack: Vec<CellValue> = Vec::with_capacity(8);

        for op in &bc.ops {
            match op {
                Op::PushNum(n) => stack.push(CellValue::Number(*n)),
                Op::PushStr(s) => stack.push(CellValue::Text(s.as_str().to_owned())),
                Op::PushBool(b) => stack.push(CellValue::Boolean(*b)),
                Op::PushEmpty => stack.push(CellValue::Empty),
                Op::PushError(e) => stack.push(CellValue::Error(e.clone())),

                Op::PushCell(r) => {
                    let v = self.read_cell(*r);
                    stack.push(v);
                }

                Op::EvalRange(dep) => {
                    stack.push(CellValue::Range(self.eval_range(dep, RangeRows::All)));
                }

                Op::EvalShownRange(dep) => {
                    stack.push(CellValue::Range(self.eval_range(dep, RangeRows::Shown)));
                }

                Op::Add => self.binop(&mut stack, |a, b| a + b),
                Op::Sub => self.binop(&mut stack, |a, b| a - b),
                Op::Mul => self.binop(&mut stack, |a, b| a * b),
                Op::Div => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    stack.push(match (a.as_number(), b.as_number()) {
                        // An operand's own error outranks the division rules:
                        // `=1/A1` on a `#REF!` cell is `#REF!`, not `#VALUE!`.
                        (Err(e), _) | (_, Err(e)) => CellValue::Error(e),
                        (Ok(_), Ok(0.0)) => CellValue::Error(FormulaError::DivisionByZero),
                        (Ok(x), Ok(y)) => finite(x / y),
                    });
                }
                Op::Pow => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    stack.push(match (a.as_number(), b.as_number()) {
                        (Err(e), _) | (_, Err(e)) => CellValue::Error(e),
                        // Guard NaN/inf (for example `(-1)^0.5`, `0^-1`): a bare
                        // `powf` result would propagate silently through later
                        // arithmetic. Excel surfaces these as `#NUM!`.
                        (Ok(x), Ok(y)) => finite(x.powf(y)),
                    });
                }
                Op::Eq => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    stack.push(match first_error(&a, &b) {
                        Some(e) => e,
                        None => CellValue::Boolean(values_equal(&a, &b)),
                    });
                }
                Op::Ne => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    stack.push(match first_error(&a, &b) {
                        Some(e) => e,
                        None => CellValue::Boolean(!values_equal(&a, &b)),
                    });
                }
                Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    if let Some(e) = first_error(&a, &b) {
                        stack.push(e);
                        continue;
                    }
                    stack.push(match compare_values(&a, &b) {
                        Some(ord) => {
                            let ok = match op {
                                Op::Lt => ord == std::cmp::Ordering::Less,
                                Op::Le => ord != std::cmp::Ordering::Greater,
                                Op::Gt => ord == std::cmp::Ordering::Greater,
                                Op::Ge => ord != std::cmp::Ordering::Less,
                                _ => false,
                            };
                            CellValue::Boolean(ok)
                        }
                        None => CellValue::Error(FormulaError::TypeError),
                    });
                }
                Op::Concat => {
                    let b = stack.pop().unwrap_or(CellValue::Empty);
                    let a = stack.pop().unwrap_or(CellValue::Empty);
                    // Without this an error operand would be stringified into the
                    // result ("x#REF!") instead of surfacing as the cell's error.
                    stack.push(match first_error(&a, &b) {
                        Some(e) => e,
                        None => concat_bounded(&a, &b),
                    });
                }
                Op::Neg => {
                    let v = stack.pop().unwrap_or(CellValue::Empty);
                    stack.push(match v.as_number() {
                        Ok(n) => finite(-n),
                        Err(e) => CellValue::Error(e),
                    });
                }
                Op::Not => {
                    let v = stack.pop().unwrap_or(CellValue::Empty);
                    if let CellValue::Error(_) = v {
                        stack.push(v);
                        continue;
                    }
                    let truthy = match &v {
                        CellValue::Boolean(false) => false,
                        CellValue::Number(n) if *n == 0.0 => false,
                        CellValue::Text(s) if s.is_empty() => false,
                        CellValue::Empty => false,
                        _ => true,
                    };
                    stack.push(CellValue::Boolean(!truthy));
                }
                Op::CallFn { name, n_args } => {
                    let split = stack.len().saturating_sub(n_args.to_usize());
                    let args: Vec<CellValue> = stack.drain(split..).collect();
                    let fnctx = super::functions::FnCtx {
                        now_serial: self.now_serial,
                        cell_row: self.current_row,
                        cell_col: self.current_col,
                    };
                    stack.push(call_builtin(name, &args, fnctx));
                }
            }
        }

        stack.pop().unwrap_or(CellValue::Empty)
    }

    /// Evaluate every cell in a range, returning a row-major [`RangeValue`] that
    /// preserves the 2D shape (needed by `VLOOKUP`/`INDEX`/`MATCH`). Endpoints
    /// resolve through the current index; cells beyond the used range read
    /// `Empty`. A deleted bound endpoint yields a single `#REF!` value.
    ///
    /// Under [`RangeRows::Shown`], a row the shared filter hides reads blank.
    /// A cell that totals shown rows itself reads blank too, so a nested
    /// total counts once (`TRAME-061`, `TRAME-359`). The shape stays whole.
    fn eval_range(&mut self, dep: &RangeId, rows_read: RangeRows) -> RangeValue {
        let Some(idx) = self.indices.get(&dep.sheet) else {
            return RangeValue::broken_ref();
        };
        let (rs, re) = match dep.row_range(idx) {
            Some(r) => r,
            None => return RangeValue::broken_ref(),
        };
        let (cs, ce) = match dep.col_range(idx) {
            Some(r) => r,
            None => return RangeValue::broken_ref(),
        };
        let (re, ce) = self.used_end(dep, re, ce);
        if re < rs || ce < cs {
            return RangeValue::new(Len::<Row>::ZERO, Len::<Col>::ZERO, Vec::new());
        }
        let rows = re.len_from(rs) + Len::<Row>::ONE;
        let cols = ce.len_from(cs) + Len::<Col>::ONE;
        // Bound the materialized range. A compiled range stores only its two
        // endpoints (O(1) to register), but evaluating it allocates one
        // `CellValue` per member cell. With remote apply live, a malicious peer
        // can push `=SUM(A1:ZZ100000)` and force every collaborator to allocate
        // ~70M values on each recompute. Cap the cell count and surface `#REF!`
        // rather than let a single formula OOM the WASM Logic worker. The
        // ceiling is generous relative to any real spreadsheet's used area.
        // The whole pass shares one budget (`TRAME-210`).
        let Some(RangeGrant(cells)) = grant_range(rows, cols, &mut self.range_cells_left) else {
            return RangeValue::broken_ref();
        };
        let mut values = Vec::with_capacity(usize::try_from(cells.get()).unwrap_or_default());
        let hidden = match rows_read {
            RangeRows::All => None,
            RangeRows::Shown => self.filtered.and_then(|rows| rows.get(&dep.sheet)),
        };
        for rp in rs.through(re) {
            let row = idx.row_id(rp);
            let row_hidden = matches!((hidden, row), (Some(set), Some(uid)) if set.contains(&uid));
            for cp in cs.through(ce) {
                let v = match (row, idx.col_id(cp)) {
                    _ if row_hidden => CellValue::Empty,
                    (Some(row), Some(col)) => {
                        let at = CellId::bound(dep.sheet, row, col);
                        let nested = rows_read == RangeRows::Shown
                            && self.bc.get(&at).is_some_and(|code| code.reads_shown_rows());
                        if nested {
                            CellValue::Empty
                        } else {
                            self.eval_cell(at)
                        }
                    }
                    _ => self.worked_out(dep.sheet, CellPos::new(rp, cp)),
                };
                values.push(v);
            }
        }
        RangeValue::new(rows, cols, values)
    }

    /// The last cell of a range. A range of whole lines reads the used part of
    /// the sheet, and a table past the last line is part of it.
    fn used_end(&self, dep: &RangeId, row: Pos<Row>, col: Pos<Col>) -> (Pos<Row>, Pos<Col>) {
        let Some(placed) = self.placed else {
            return (row, col);
        };
        let reach = placed.reach(dep.sheet, CellPos::new(row, col));
        (
            if dep.takes_every_row() {
                reach.row
            } else {
                row
            },
            if dep.takes_every_col() {
                reach.col
            } else {
                col
            },
        )
    }

    /// Pop two values, apply a numeric binary operation, push the result.
    fn binop<F>(&mut self, stack: &mut Vec<CellValue>, f: F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let b = stack.pop().unwrap_or(CellValue::Empty);
        let a = stack.pop().unwrap_or(CellValue::Empty);
        match (a.as_number(), b.as_number()) {
            (Ok(x), Ok(y)) => stack.push(finite(f(x, y))),
            (Err(e), _) | (_, Err(e)) => stack.push(CellValue::Error(e)),
        }
    }
}

/// `a & b`, or `#VALUE!` when the text would pass its bound. A chain of
/// cells that each double the text before them then stops at the bound,
/// and no cell allocates past it (`TRAME-313`).
fn concat_bounded(a: &CellValue, b: &CellValue) -> CellValue {
    let mut text = super::text::BoundedText::new();
    match text
        .push(&a.to_display())
        .and_then(|()| text.push(&b.to_display()))
    {
        Ok(()) => text.into_value(),
        Err(e) => CellValue::Error(e.into()),
    }
}

/// An operator's numeric result, or `#NUM!` when it is not finite
/// (`TRAME-244`).
fn finite(n: f64) -> CellValue {
    if n.is_finite() {
        CellValue::Number(n)
    } else {
        CellValue::Error(FormulaError::NumError)
    }
}

// -----------------------------------------------------------------------------
// Value comparison helpers
// -----------------------------------------------------------------------------

/// The leftmost error among two operands, if either carries one. Every operator
/// consults this before coercing. An error is a value that must reach the cell,
/// not one to coerce into a number, a boolean or text.
fn first_error(a: &CellValue, b: &CellValue) -> Option<CellValue> {
    match (a, b) {
        (CellValue::Error(_), _) => Some(a.clone()),
        (_, CellValue::Error(_)) => Some(b.clone()),
        _ => None,
    }
}

/// An empty operand takes the zero of whatever type it is weighed against: `0`
/// for a number, `""` for text, `false` for a boolean. [`CellValue::as_number`]
/// already reads `Empty` as `0`. Without this, the same blank cell answered `1`
/// in `=A1+1` and `#VALUE!` in `=A1>0`. That is the case a formula hits the moment
/// it is dragged one row past the end of its data. Excel coerces the same way.
fn values_equal(a: &CellValue, b: &CellValue) -> bool {
    match (a, b) {
        (CellValue::Number(x), CellValue::Number(y)) => nearly_equal(*x, *y),
        // Text meets text whatever its case, as Excel compares it (`TRAME-252`).
        (CellValue::Text(x), CellValue::Text(y)) => fold_cmp(x, y).is_eq(),
        (CellValue::Boolean(x), CellValue::Boolean(y)) => x == y,
        (CellValue::Empty, CellValue::Empty) => true,
        (CellValue::Empty, CellValue::Text(s)) | (CellValue::Text(s), CellValue::Empty) => {
            s.is_empty()
        }
        (CellValue::Empty, CellValue::Number(n)) | (CellValue::Number(n), CellValue::Empty) => {
            nearly_equal(0.0, *n)
        }
        (CellValue::Empty, CellValue::Boolean(b)) | (CellValue::Boolean(b), CellValue::Empty) => {
            !*b
        }
        _ => false,
    }
}

/// Order two operands, or `None` when the pair has no ordering (`#VALUE!`). Blanks
/// coerce as in [`values_equal`]; booleans order `false` before `true`. Mixed
/// number/text/boolean pairs stay unordered: Excel ranks them by type, we would
/// rather surface the mistake than answer a comparison nobody meant to write.
fn compare_values(a: &CellValue, b: &CellValue) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    match (a, b) {
        (CellValue::Number(x), CellValue::Number(y)) => x.partial_cmp(y),
        (CellValue::Text(x), CellValue::Text(y)) => Some(text_order(x, y)),
        (CellValue::Boolean(x), CellValue::Boolean(y)) => Some(x.cmp(y)),
        (CellValue::Empty, CellValue::Empty) => Some(Ordering::Equal),
        (CellValue::Empty, CellValue::Number(y)) => 0.0f64.partial_cmp(y),
        (CellValue::Number(x), CellValue::Empty) => x.partial_cmp(&0.0),
        (CellValue::Empty, CellValue::Text(y)) => Some("".cmp(y.as_str())),
        (CellValue::Text(x), CellValue::Empty) => Some(x.as_str().cmp("")),
        (CellValue::Empty, CellValue::Boolean(y)) => Some(false.cmp(y)),
        (CellValue::Boolean(x), CellValue::Empty) => Some(x.cmp(&false)),
        _ => None,
    }
}

/// The unit tests of the vm module.
#[cfg(test)]
#[path = "vm_tests.rs"]
mod tests;
