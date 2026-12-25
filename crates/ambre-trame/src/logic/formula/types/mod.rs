pub use anchored::{AxisId, CellId, RangeEndpoint, RangeId};
pub use positional::{
    ACTIVE_SHEET, Anchor, Anchors, AxisSpan, CellRef, EngineSheet, RangeDep, SpanLines,
};
// Column-label conversions moved to the crate-level `columns` module (single
// source of truth); re-exported here so existing `types::col_to_alpha` /
// `types::alpha_to_col` call sites keep compiling.
pub(crate) use crate::logic::document::columns::{alpha_to_col, col_to_alpha};

/// The uid-anchored identities a compiled reference binds to.
mod anchored;
/// The positional references the parser produces.
mod positional;
/// The values, the errors and the operators of a formula.
mod values;

pub(crate) use values::finite_number;
pub use values::{
    Arg, BinOpKind, CellBytecode, CellValue, Expr, FormulaCtx, FormulaError, FunctionName,
    NameTarget, NotAFunctionName, Op, ParseError, RangeValue, SheetQualifier, SingleSheetCtx,
    StoredAxis, StoredCell, UnaryOpKind, Value, nearly_equal,
};
