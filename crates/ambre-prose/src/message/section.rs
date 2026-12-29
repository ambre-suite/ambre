//! The part of a document a section break opens: its page, its bands and its
//! page numbers (`ambre-spec-prose-schema.md section 5`).

use super::band::{BandState, FirstPage};
use ambre_core::{Mm, PrintLength};

pub use ambre_prose_form::style_model::{PageNumbering, PageStart};

ambre_core::define_flag! {
    /// Whose header and footer a part draws.
    pub enum SectionBands {
        /// Those of the part before.
        AsBefore,
        /// Its own.
        Own,
    }
}

/// One margin of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageMargin {
    Top,
    Bottom,
    Left,
    Right,
}

/// One change of a page. The two sides of the sheet give its orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PageEdit {
    /// The sheet: its two sides.
    Sheet {
        width: PrintLength<Mm>,
        height: PrintLength<Mm>,
    },
    Margin {
        margin: PageMargin,
        to: PrintLength<Mm>,
    },
}

/// What a break of the text starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
    /// A new page of the same part.
    Page,
    /// A part with a page, bands and numbers of its own.
    Section,
}

/// One change of the part a section break opens. Each writes its own key, so
/// two members who change two settings at once keep both (`PROSE-183`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SectionEdit {
    /// The page of the part.
    Page(PageEdit),
    /// Whose bands the part draws. The first turn to bands of its own copies
    /// the text of those it drew (`PROSE-FEAT-555`).
    Bands(SectionBands),
    /// Whether the header of the part shows, under bands of its own.
    Header(BandState),
    /// Whether the footer of the part shows, under bands of its own.
    Footer(BandState),
    /// Whether the first page of the part has bands of its own.
    FirstPage(FirstPage),
    Numbers(PageNumbering),
}
