//! The values, the errors and the operators of a formula.

use super::anchored::{CellId, RangeId};
use super::positional::{Anchors, AxisSpan, CellRef, EngineSheet, RangeDep};
use crate::logic::document::Element;
use crate::message::{DefinedName, SheetName};
use ambre_bus::{Col, Row};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Axis, Len, Pos, Span};
use ambre_core::{Displayed, Rule, Validated};
use std::fmt;

// -----------------------------------------------------------------------------
// CellValue -- runtime value in the stack VM
// -----------------------------------------------------------------------------

/// Whether two floats are equal to within a few units in the last place.
///
/// A fixed absolute tolerance such as `f64::EPSILON` (~2.2e-16) is meaningless
/// once the operands leave the neighbourhood of 1.0. Below it, `1e-16` and
/// `2e-16` are two distinct numbers it declares equal. Scaling the tolerance by
/// the operands' magnitude keeps the test at "equal to a few ulps" everywhere.
/// That is also what Excel's 15-significant-digit comparison amounts to.
pub fn nearly_equal(x: f64, y: f64) -> bool {
    // Exact hit first: covers both zeros and same-sign infinities, where the
    // relative test below would compute `inf - inf`.
    if x == y {
        return true;
    }
    let scale = x.abs().max(y.abs());
    (x - y).abs() <= scale * 1e-15
}

/// A rectangular block of values produced by evaluating a range reference.
///
/// Values are stored row-major (`values[row * cols + col]`). The 2D shape is
/// kept (unlike a flat `Vec`) so functions such as `VLOOKUP`, `INDEX` and
/// `MATCH` can address cells by row/column. Aggregation functions that only
/// need a flat stream iterate `values` directly.
#[derive(Debug, Clone)]
pub struct RangeValue {
    pub rows: Len<Row>,
    pub cols: Len<Col>,
    /// Row-major, `len == rows * cols`.
    pub values: Vec<CellValue>,
}

impl RangeValue {
    pub fn new(rows: Len<Row>, cols: Len<Col>, values: Vec<CellValue>) -> Self {
        debug_assert_eq!(values.len(), rows.to_usize() * cols.to_usize());
        Self { rows, cols, values }
    }

    /// The single `#REF!` a range collapses to when it cannot be read.
    pub fn broken_ref() -> Self {
        Self::new(
            Len::<Row>::ONE,
            Len::<Col>::ONE,
            vec![CellValue::Error(FormulaError::BrokenRef)],
        )
    }

    /// The rows of the block, counted from its own top row.
    pub fn row_offsets(&self) -> Span<Row> {
        Span::<Row>::from_len(Pos::<Row>::ZERO, self.rows)
    }

    /// The columns of the block, counted from its own left column.
    pub fn col_offsets(&self) -> Span<Col> {
        Span::<Col>::from_len(Pos::<Col>::ZERO, self.cols)
    }

    /// Value at `(row, col)` from the block's top-left cell, or `None` if out
    /// of bounds. The offsets are relative to the block, not to the sheet.
    pub fn get(&self, row: Pos<Row>, col: Pos<Col>) -> Option<&CellValue> {
        if row >= self.rows.as_end() || col >= self.cols.as_end() {
            return None;
        }
        self.values
            .get(row.to_index()? * self.cols.to_usize() + col.to_index()?)
    }
}

/// The result of evaluating a cell: a literal value, an error, or an internal
/// range (used only on the VM stack, never persisted in `formula_cache`).
#[derive(Clone)]
pub enum CellValue {
    Number(f64),
    Text(String),
    Boolean(bool),
    Empty,
    /// Only on the VM stack during evaluation; never stored in `formula_cache`.
    Range(RangeValue),
    Error(FormulaError),
}

/// The length of a text alone: a cell's text is document content.
impl fmt::Debug for CellValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => f.debug_tuple("Number").field(n).finish(),
            Self::Text(text) => write!(f, "Text({} chars)", text.chars().count()),
            Self::Boolean(b) => f.debug_tuple("Boolean").field(b).finish(),
            Self::Empty => write!(f, "Empty"),
            Self::Range(range) => f.debug_tuple("Range").field(range).finish(),
            Self::Error(error) => f.debug_tuple("Error").field(error).finish(),
        }
    }
}

/// The number `text` spells, when it is a finite one (`TRAME-245`).
///
/// Rust's parse also reads `NaN`, `inf` and `infinity` in any case, and an
/// overflowing literal such as `1e999` as an infinity. None of them is a
/// number a cell holds, so each stays text, as in Excel.
pub(crate) fn finite_number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

impl CellValue {
    /// Coerce this value to a numeric `f64`, or return an error.
    ///
    /// # Errors
    ///
    /// [`FormulaError::TypeError`] on text that does not parse as a number, and
    /// on a range. An error value returns itself.
    pub fn as_number(&self) -> Result<f64, FormulaError> {
        match self {
            CellValue::Number(n) => Ok(*n),
            CellValue::Text(s) => finite_number(s).ok_or(FormulaError::TypeError),
            CellValue::Boolean(b) => Ok(if *b { 1.0 } else { 0.0 }),
            CellValue::Empty => Ok(0.0),
            CellValue::Range(_) => Err(FormulaError::TypeError),
            CellValue::Error(e) => Err(e.clone()),
        }
    }

    /// Whether the two show one value: the bits of a number, or the text of
    /// anything else.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.to_bits() == b.to_bits(),
            (Self::Number(_), _) | (_, Self::Number(_)) => false,
            (a, b) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.to_display() == b.to_display()
            }
        }
    }

    /// String representation suitable for display in a spreadsheet cell.
    pub fn to_display(&self) -> String {
        match self {
            CellValue::Number(n) => {
                // Strip trailing zeros for cleaner display.
                if *n == n.trunc() && n.is_finite() {
                    format!("{:.0}", n)
                } else {
                    format!("{n}")
                }
            }
            CellValue::Text(s) => s.clone(),
            CellValue::Boolean(b) => format!("{b}"),
            CellValue::Empty => String::new(),
            CellValue::Range(r) => {
                // A range on the stack is only consumed by functions;
                // if it surfaces as a display value, show the count.
                format!("[{} values]", r.values.len())
            }
            CellValue::Error(e) => format!("{e}"),
        }
    }
}

// -----------------------------------------------------------------------------
// ParseError
// -----------------------------------------------------------------------------

/// Why a formula's text did not parse, or named a sheet no tab carries. Its
/// display is the message `#PARSE!(...)` shows.
#[derive(Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Nothing but blanks after the `=`.
    Empty,
    /// More characters than the parser reads (`TRAME-013`).
    TooLong,
    /// Nested deeper than the parser reads (`TRAME-013`).
    TooDeep,
    /// More operators than the parser reads (`TRAME-013`).
    TooManyOperators,
    /// Text the grammar does not take after a whole expression.
    TrailingInput(String),
    /// The grammar stopped here: the first characters of what it left.
    Near(String),
    /// The text ended inside an expression.
    Incomplete,
    /// A sheet display name no tab carries, as the formula spells it.
    UnknownSheet(SheetName),
}

/// The length alone of the formula text a variant quotes: that text is
/// document content. The sheet name prints through its own type.
impl fmt::Debug for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "Empty"),
            Self::TooLong => write!(f, "TooLong"),
            Self::TooDeep => write!(f, "TooDeep"),
            Self::TooManyOperators => write!(f, "TooManyOperators"),
            Self::TrailingInput(text) => {
                write!(f, "TrailingInput({} chars)", text.chars().count())
            }
            Self::Near(text) => write!(f, "Near({} chars)", text.chars().count()),
            Self::Incomplete => write!(f, "Incomplete"),
            Self::UnknownSheet(name) => f.debug_tuple("UnknownSheet").field(name).finish(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use super::super::parser::{MAX_FORMULA_CHARS, MAX_FORMULA_NESTING, MAX_FORMULA_OPERATORS};
        match self {
            Self::Empty => write!(f, "empty formula"),
            Self::TooLong => write!(
                f,
                "formula longer than {} characters",
                MAX_FORMULA_CHARS.to_usize()
            ),
            Self::TooDeep => write!(
                f,
                "formula nested deeper than {} levels",
                MAX_FORMULA_NESTING
            ),
            Self::TooManyOperators => {
                write!(
                    f,
                    "formula with more than {} operators",
                    MAX_FORMULA_OPERATORS
                )
            }
            Self::TrailingInput(rest) => write!(f, "unexpected trailing input: '{rest}'"),
            Self::Near(near) => write!(f, "parse error near '{near}'"),
            Self::Incomplete => write!(f, "incomplete input"),
            Self::UnknownSheet(name) => write!(f, "unknown sheet: {name}"),
        }
    }
}

impl std::error::Error for ParseError {}

// -----------------------------------------------------------------------------
// FormulaError
// -----------------------------------------------------------------------------

/// Reasons a formula can fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormulaError {
    /// Two or more cells depend on each other (detected statically or
    /// dynamically).
    CircularReference,
    /// A formula failed to parse.
    ParseError(ParseError),
    /// A reference points at something that no longer exists (a deleted sheet,
    /// row, or column). Rendered as `#REF!`.
    BrokenRef,
    /// Division by zero.
    DivisionByZero,
    /// Operands have incompatible types.
    TypeError,
    /// A formula produced a numeric overflow or invalid math operation.
    NumError,
    /// No applicable value (for example VLOOKUP did not find a match).
    NaError,
    /// A name the workbook does not define (`TRAME-065`). Rendered as `#NAME?`.
    NameError,
    /// A table meets a cell it cannot have (`PIVOT-013`). Rendered as `#SPILL!`,
    /// the word of Excel for a block of values that is stopped.
    Blocked,
}

impl fmt::Display for FormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormulaError::CircularReference => write!(f, "#CIRCULAR!"),
            FormulaError::ParseError(msg) => write!(f, "#PARSE!({msg})"),
            FormulaError::BrokenRef => write!(f, "#REF!"),
            FormulaError::DivisionByZero => write!(f, "#DIV/0!"),
            FormulaError::TypeError => write!(f, "#VALUE!"),
            FormulaError::NumError => write!(f, "#NUM!"),
            FormulaError::NaError => write!(f, "#N/A"),
            FormulaError::NameError => write!(f, "#NAME?"),
            FormulaError::Blocked => write!(f, "#SPILL!"),
        }
    }
}

// -----------------------------------------------------------------------------
// Op -- bytecode instruction
// -----------------------------------------------------------------------------

/// A single instruction in the stack VM bytecode.
///
/// Compiled once per formula, executed on every recomputation
/// (`trame-formula-engine`).
#[derive(Debug, Clone)]
pub enum Op {
    // -- Stack literals --------------------------------------------------------
    PushNum(f64),
    PushStr(super::super::text::LiteralText),
    PushBool(bool),
    PushEmpty,
    /// Push a constant error onto the stack. Emitted for an error literal,
    /// for example a cross-sheet reference whose sheet was deleted (`#REF!`).
    PushError(FormulaError),

    // -- Cell / range references (resolved at eval time) -----------------------
    /// Push the evaluated value of another cell onto the stack.
    PushCell(CellId),
    /// Evaluate every cell in a range and push them as `CellValue::Range`.
    EvalRange(RangeId),
    /// As [`Op::EvalRange`], but a row the shared filter hides, and a cell
    /// that holds a total of shown rows itself, read as blank. Only a range
    /// argument of `SUBTOTAL` compiles to it (`TRAME-061`, `TRAME-359`).
    EvalShownRange(RangeId),

    // -- Binary arithmetic -----------------------------------------------------
    Add,
    Sub,
    Mul,
    Div,
    Pow,

    // -- Comparisons (push `CellValue::Boolean`) -------------------------------
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,

    // -- String ----------------------------------------------------------------
    /// Pop two values, push their string concatenation.
    Concat,

    // -- Unary -----------------------------------------------------------------
    Neg,
    Not,

    // -- Function call ---------------------------------------------------------
    /// `n_args` values are popped from the stack and passed to the named
    /// built-in function; the result is pushed back.
    CallFn {
        name: Validated<FunctionName>,
        n_args: Len<Arg>,
    },
}

/// The place of an argument in a formula call, from zero. Its own type,
/// so the place of a value inside a range argument cannot take it.
#[derive(PartialEq, Eq)]
pub enum Arg {}

impl Axis for Arg {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Arg");
}

/// The place of a value among the values of a range argument, from zero.
/// Its own type, so the place of an argument in the call cannot take it.
#[derive(PartialEq, Eq)]
pub enum Value {}

impl Axis for Value {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Value");
}

// -----------------------------------------------------------------------------
// CellBytecode -- compiled formula for one cell
// -----------------------------------------------------------------------------

/// The compiled bytecode for a formula cell, plus its extracted dependencies
/// (used to update the [`DependencyGraph`](super::super::dag::DependencyGraph)).
#[derive(Debug, Clone)]
pub struct CellBytecode {
    pub ops: Vec<Op>,
    /// Cell references extracted at compile time (uid-anchored).
    pub cell_deps: Vec<CellId>,
    /// Range dependencies extracted at compile time (uid-anchored).
    pub range_deps: Vec<RangeId>,
}

impl CellBytecode {
    /// Whether the formula totals shown rows alone, so the rows the shared
    /// filter hides change its value (`TRAME-061`).
    pub fn reads_shown_rows(&self) -> bool {
        self.ops
            .iter()
            .any(|op| matches!(op, Op::EvalShownRange(_)))
    }
}

// -----------------------------------------------------------------------------
// Stored references -- the identity form a formula is kept in
// -----------------------------------------------------------------------------

/// One axis of a stored reference (`TRAME-228`): the row or column it was typed
/// against, or a position when that line did not exist yet.
///
/// A position past the used range has no line to name, so it stays positional
/// and reads empty (`TRAME-006`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoredAxis<P> {
    /// The line of this element, wherever it now sits. `#REF!` once the
    /// element is gone, even when another element carries the uid again
    /// (`TRAME-278`).
    Line(Element),
    /// A zero-based position with no line behind it when the formula was stored.
    At(P),
    /// Every line of the axis, written `*`: the far axis of a whole-column or
    /// whole-row range (`TRAME-048`).
    Whole,
}

/// A cell reference in stored form: one [`StoredAxis`] per axis. Written
/// `{row|col}` in the stored text, each axis either a uid or a position. A `$`
/// in front of an axis anchors it, `{$row|$col}` (`TRAME-370`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StoredCell {
    pub row: StoredAxis<Pos<Row>>,
    pub col: StoredAxis<Pos<Col>>,
    pub anchors: Anchors,
}

impl StoredCell {
    /// The stored form of a positional cell, with no line behind either axis.
    pub const fn at(cell: CellRef) -> Self {
        Self {
            row: StoredAxis::At(cell.row),
            col: StoredAxis::At(cell.col),
            anchors: cell.anchors,
        }
    }

    /// The positional cell, when neither axis names a line.
    pub fn as_position(&self) -> Option<CellRef> {
        match (self.row, self.col) {
            (StoredAxis::At(row), StoredAxis::At(col)) => Some(CellRef {
                anchors: self.anchors,
                ..CellRef::new(row, col)
            }),
            _ => None,
        }
    }
}

/// The rule of the name of a function a formula calls, upper-cased. A
/// `Validated<FunctionName>` holds one. It reads as the parser reads it: a
/// letter or `_`, then letters, digits and `_`, all ASCII. The rule keeps the
/// name upper-cased.
///
/// A name no built-in answers is still a name: the call evaluates to `#N/A`,
/// and the formula renders it back as written.
pub enum FunctionName {}

/// A text that is no identifier, so it names no function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAFunctionName;

impl fmt::Display for NotAFunctionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a function name is an ASCII identifier")
    }
}

impl Rule for FunctionName {
    type Error = NotAFunctionName;

    fn admit(text: String) -> Result<String, NotAFunctionName> {
        let mut chars = text.chars();
        let head = chars.next().ok_or(NotAFunctionName)?;
        let ok = (head.is_ascii_alphabetic() || head == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if ok {
            Ok(text.to_ascii_uppercase())
        } else {
            Err(NotAFunctionName)
        }
    }
}

/// The renderer writes the call back into the formula text through `Display`.
/// `Debug` masks the name: an unknown one is text the user typed.
impl Displayed for FunctionName {}

// -----------------------------------------------------------------------------
// Expr -- AST produced by the parser
// -----------------------------------------------------------------------------

/// The abstract syntax tree of a parsed formula, fed into the compiler.
///
/// [`Expr::SheetRef`] and [`Expr::Name`] are produced by the (context-free)
/// parser and removed by [`resolve_refs`](super::super::parser::resolve_refs) before
/// compilation. The resolver rewrites them into [`Expr::CellRef`] /
/// [`Expr::Range`] carrying the resolved sheet index. The compiler therefore
/// never sees them. [`Expr::StoredCell`] and [`Expr::StoredRange`] are the
/// stored text's references; [`unbind`](super::super::identity::unbind) turns them
/// back into positions before resolution.
#[derive(Debug, Clone)]
pub enum Expr {
    Literal(CellValue),
    CellRef(CellRef),
    Range(RangeDep),
    /// A cell named by the lines it was typed against (`TRAME-228`).
    StoredCell(StoredCell),
    /// A range whose two corners are named by their lines. A corner may sit
    /// above or left of the other: the range is the rectangle between them.
    StoredRange(StoredCell, StoredCell),
    /// A range of whole columns or whole rows, `A:C` or `2:5` (`TRAME-048`).
    AxisSpan(AxisSpan),
    /// A sheet-qualified reference `Sheet2!A1` / `'My Sheet'!A1:B2` /
    /// `#s0_a1b2!A1`. `inner` is always a [`Expr::CellRef`] or [`Expr::Range`];
    /// the resolver stamps the resolved sheet index onto it.
    SheetRef {
        sheet: SheetQualifier,
        inner: Box<Expr>,
    },
    /// A bareword reference to a named range, resolved by the context.
    Name(Validated<DefinedName>),
    BinOp {
        kind: BinOpKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    UnaryOp {
        kind: UnaryOpKind,
        operand: Box<Expr>,
    },
    FnCall {
        name: Validated<FunctionName>,
        args: Vec<Expr>,
    },
}

// -----------------------------------------------------------------------------
// Name resolution context
// -----------------------------------------------------------------------------

/// What a named range resolves to: a single cell, a rectangular range or whole
/// lines. Each carries its own sheet index (a name is defined against a
/// specific sheet).
#[derive(Debug, Clone)]
pub enum NameTarget {
    Cell(CellRef),
    Range(RangeDep),
    /// Whole lines, the ones added later included (`TRAME-430`).
    Lines(AxisSpan),
    /// The paste of a cut wrote over the cells it named (`TRAME-384`). A
    /// formula that reads the name shows `#REF!`.
    Broken,
}

/// How a sheet-qualified reference names its sheet.
///
/// User input and named-range definitions carry a [`SheetQualifier::Name`]
/// (display name). The canonical form persisted in the CRDT `v` text carries a
/// [`SheetQualifier::Id`] (the stable `sheet_id`), so rename/reorder never
/// invalidate the reference (`trame-sheets`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetQualifier {
    /// A display name (`Sheet2`, `'My Sheet'`).
    Name(SheetName),
    /// A stable CRDT `sheet_id` (`s0`, `00..0_0000002a`), prefixed `#` in text.
    Id(Id<Sheet>),
}

/// Resolution services the formula crate needs from the host (`TrameState`).
/// It maps a sheet *display name* or stable *id* to its local index, and a
/// defined name to its target. Implemented by the host; [`SingleSheetCtx`] is
/// the no-op default for single-sheet code and unit tests.
pub trait FormulaCtx {
    /// Resolve a sheet display name (`Sheet2`) to its local index, or `None`
    /// if no such sheet exists (the reference becomes a parse error).
    fn resolve_sheet(&self, name: &SheetName) -> Option<Pos<EngineSheet>>;
    /// Resolve a stable sheet id (`#s0_a1b2` canonical form) to its local index,
    /// or `None` if the sheet was deleted (the reference becomes `#REF!`).
    fn resolve_sheet_id(&self, id: &Id<Sheet>) -> Option<Pos<EngineSheet>>;
    /// Resolve a defined name (`TOTAL`) to its target, or `None` if undefined.
    fn resolve_name(&self, name: &Validated<DefinedName>) -> Option<NameTarget>;
}

/// Default context: a single sheet (index 0), no cross-sheet references, no
/// defined names. Any `Sheet!ref` or bareword name fails to resolve.
pub struct SingleSheetCtx;

impl FormulaCtx for SingleSheetCtx {
    fn resolve_sheet(&self, _name: &SheetName) -> Option<Pos<EngineSheet>> {
        None
    }
    fn resolve_sheet_id(&self, _id: &Id<Sheet>) -> Option<Pos<EngineSheet>> {
        None
    }
    fn resolve_name(&self, _name: &Validated<DefinedName>) -> Option<NameTarget> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Concat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOpKind {
    Neg,
    Not,
}

impl BinOpKind {
    /// Maps a `BinOpKind` to its stack VM instruction.
    pub fn to_op(self) -> Op {
        match self {
            BinOpKind::Add => Op::Add,
            BinOpKind::Sub => Op::Sub,
            BinOpKind::Mul => Op::Mul,
            BinOpKind::Div => Op::Div,
            BinOpKind::Pow => Op::Pow,
            BinOpKind::Eq => Op::Eq,
            BinOpKind::Ne => Op::Ne,
            BinOpKind::Lt => Op::Lt,
            BinOpKind::Le => Op::Le,
            BinOpKind::Gt => Op::Gt,
            BinOpKind::Ge => Op::Ge,
            BinOpKind::Concat => Op::Concat,
        }
    }
}

/// The unit tests of the types module.
#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
