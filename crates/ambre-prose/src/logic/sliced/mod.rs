//! A conversion applied one slice per pass of the Logic thread
//! (`features/ambre-spec-prose-import-export.md section 3`).
//!
//! A converter module reads a file, or writes one, in one call. What costs
//! the time is the part that sees the document: an import writes each block,
//! and an export walks each one. So that part runs in slices, and the Logic
//! thread serves the other documents and the view between two of them
//! (`PROSE-IO-048`, `ARCH-030`).
//!
//! An import first checks its whole list against the nesting rule, so a
//! refusal writes nothing (`PROSE-IO-011`). It then writes the list into the
//! document, one commit per slice, in one step of the history
//! (`PROSE-IO-051`). An export walks the top-level blocks, or draws the
//! pages of a PDF, then owes the module call to the converter thread
//! (`ARCH-122`, `ARCH-124`). Each slice short of the end reports its progress
//! (`PROSE-IO-021`, `PROSE-IO-057`).
//!
//! A command that writes the document lands the running conversion first
//! (`PROSE-IO-100`). An edit then never joins the import's undo step, and an
//! export holds the document as it stood when the user asked for it.

/// The test seam of `PROSE-IO-112`: an engine error struck at one step of the write.
#[cfg(test)]
pub(super) mod fault;
/// The import and the export jobs, applied one slice per pass.
mod jobs;

pub(super) use jobs::Job;
