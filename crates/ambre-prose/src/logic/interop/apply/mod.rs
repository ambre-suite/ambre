//! The two halves of a conversion that see the document
//! (`features/ambre-spec-prose-import-export.md section 3`). Everything runs on
//! the Logic thread, which holds the document (`PROSE-IO-001`), and nothing
//! reaches the relay but the encrypted deltas its commits produce
//! (`PROSE-IO-043`).

/// The builder that turns a form into block operations in tree order.
mod build;
/// The named styles an export writes.
mod export_styles;
/// The sections of a document, through a file and back.
mod sections;
/// The named styles of a file, as the style store takes them.
mod styles;
/// The walk that reads the document into the form.
mod walk;
/// The writes of an import, checked first and taken back as one step.
mod write;
/// The write of one operation of an import, and the properties of its block.
mod write_op;

pub(in crate::logic) use build::ImportOp;
pub(in crate::logic) use styles::ImportStyles;
pub(in crate::logic) use walk::{Walk, form_align, form_wrap, image_align};
pub(in crate::logic) use write::{ImportAnnotations, ImportWriter};

/// The import and export tests, through the engine.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests;

/// The styles a user made, through a file and back.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "style_files_tests.rs"]
mod style_files_tests;

/// The sections of a document, through a file and back.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "section_files_tests.rs"]
mod section_files_tests;
