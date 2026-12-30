/// The compiled bytecode of each formula cell, and the cells to recompile.
pub mod cache;
/// The rows of a block that close over those that go.
pub mod closing;
/// The order of two texts: their letters, then their accents.
pub(crate) mod collation;
/// The compiler from a resolved tree to postfix bytecode.
pub mod compile;
/// The dependencies between formula cells, and the order to recompute them.
pub mod dag;
/// The engine that parses, compiles, tracks and evaluates every formula cell.
pub mod engine;
/// The built-in functions a formula calls.
pub mod functions;
/// The stored form of a reference, anchored on line identities (`TRAME-228`).
pub mod identity;
/// The parser from formula text to a tree.
pub mod parser;
/// The cells a table works out, beside the stored ones.
pub(in crate::logic) mod placed;
/// The references a moved block carries along.
pub mod relocate;
/// The rewrite of a formula once a defined name takes another.
pub mod rename;
/// The printer from a tree back to formula text, and the sheet-name rewrite.
pub mod render;
/// The shift of relative references when a formula is pasted elsewhere.
pub mod shift;
/// The engine path of the three text forms, and the case fold of a comparison.
pub mod text;
/// The rewrite of a formula whose block turns its rows into columns.
pub mod turn;
/// The value, reference, error and tree types the formula stack shares.
pub mod types;
/// The stack machine that evaluates bytecode.
pub mod vm;

/// The test helper that builds a line index without a CRDT document.
#[cfg(test)]
pub(crate) mod test_index;

// Host-only: built on `proptest` (a host-target dev-dependency; its
// `wait-timeout` transitive dep does not compile on wasm32). These properties
// cover the formula stack's algebraic contracts (parser/printer, compiler,
// VM, engine, functions).
/// The property tests of the formula stack.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod prop_tests;

pub use engine::FormulaEngine;
pub use types::{
    ACTIVE_SHEET, AxisId, CellId, CellRef, CellValue, EngineSheet, FormulaCtx, FormulaError,
    FunctionName, NameTarget, ParseError, RangeDep, RangeEndpoint, RangeId, SheetQualifier,
    SingleSheetCtx,
};
