//! The bounds a read holds a workbook to: its cells, its sheets and its text.

use ambre_core::{Cells, Count};

/// The most cells a read keeps across a workbook: about a million, Excel's
/// row count. A cell of the model costs about 80 bytes, so the cap holds a
/// read under the 100 MB of the client memory budget.
pub const MAX_CELLS: Count<Cells> = Count::new(1 << 20);

/// The sheets of one workbook, counted.
pub enum WorkbookSheets {}

impl ambre_core::NarrowCount for WorkbookSheets {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WorkbookSheetCount");
}

/// The most sheets a read keeps (`ambre-spec-budgets.md section 6`). A
/// workbook part lists a sheet in a few bytes, and an empty sheet costs a
/// record, a name and an import step. Past it the file is refused (`P51`).
pub const MAX_SHEETS: Count<WorkbookSheets> = Count::new(1024);

/// The most bytes of text a read keeps across a workbook: values and
/// formulas. A shared string is copied into every cell that names it, so the
/// cell cap alone leaves the model unbounded (`P53`).
pub const MAX_TEXT_BYTES: Count<ambre_core::Octets> = Count::new(64 * 1024 * 1024);
