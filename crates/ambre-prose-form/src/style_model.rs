//! The model of a named style of a file, as the Word model holds it. The
//! form carries it in [`crate::IrStyles`], and Prose maps it onto its store.

pub use ambre_docx::model::{
    Alignment, ContextualSpacing, KeepLines, KeepNext, LineSpacing, ListKind, Margins,
    NumberFormat, Orientation, PageNumbering, PageSetup, PageStart, ParagraphFormat, RunFormat,
    VerticalPosition, WidowControl, WordStyle, WordStyleKind,
};
