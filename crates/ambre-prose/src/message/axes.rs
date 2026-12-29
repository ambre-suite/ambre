//! The axes and the sequence kinds of the plane: the offset of a document
//! character and the page. It also holds the sequence of a text change and of
//! its acknowledgement (`features/ambre-spec-prose-viewport.md`).
//!
//! **The offset unit is the Unicode code point**, everywhere in the plane
//! (`PROSE-FEAT-006`). It is what the CRDT indexes a body text and a cursor
//! with, so a command needs no conversion on the write path. A caret moves by
//! grapheme cluster, which is a rule of the view and not of this plane.

use ambre_core::index::{Axis, MapsTo, MeasuresAs, Numbered, Pos, Shown};
use ambre_core::{Ordinal, OrdinalKind, RankKind};

/// A code-point offset into the body of one block, as the CRDT counts it
/// (`PROSE-FEAT-006`). Every offset this plane carries is one. The view
/// lays a pending draft out in its own space, and converts at its edge.
#[derive(PartialEq, Eq)]
pub enum DocChar {}

impl Axis for DocChar {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Doc");
}

/// A block's body counts code points, so an offset of it is a code-point
/// offset of the block's text.
impl MeasuresAs<ambre_core::Char> for DocChar {}

/// A position crosses too: both axes start at the same place.
impl MapsTo<ambre_core::Char> for DocChar {}

/// The code points of a block's text are the code points its body counts.
impl MeasuresAs<DocChar> for ambre_core::Char {}

/// The number of a text change the view did not draw: a remote one, or a
/// local one the Logic thread rewrote. The view hands back the last it
/// applied in [`ProseCommand::Sync`](super::ProseCommand::Sync).
/// It crosses the bus, so the family is a [`Wire`](ambre_core::seq::Wire)
/// one: its serde form is the bare number.
pub enum TextChangeSeq {}

impl ambre_core::SeqKind for TextChangeSeq {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TextChangeSeq");
}

impl ambre_core::seq::Wire for TextChangeSeq {}

/// How many text commands of the view the Logic thread has taken: the number
/// a draft entry waits on. Apart from [`TextChangeSeq`], which counts the
/// other direction. The view and the Logic thread each count it on, so the
/// family is open, and it crosses the bus as a bare `u64`.
pub enum TextAck {}

impl ambre_core::SeqKind for TextAck {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TextAck");
}

impl ambre_core::seq::Wire for TextAck {}

// =============================================================================
// Pages (`features/ambre-spec-prose-viewport.md`)
// =============================================================================

/// A page of one layout, counted from zero. The layout, the window and
/// the view count pages this way. A reader sees a
/// [`Rank<Page>`](ambre_core::Rank).
#[derive(PartialEq, Eq)]
pub enum Page {}

impl Axis for Page {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Page");
}

/// A section of the document, counted from zero in the order of the text.
#[derive(PartialEq, Eq)]
pub enum Part {}

impl Axis for Part {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Part");
}

/// A section counted from one, as the panel and the page name it.
impl OrdinalKind for Part {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SectionNumber");
}

impl Numbered for Part {
    type Number = Ordinal<Part>;

    fn number_of(pos: Pos<Part>) -> Ordinal<Part> {
        Ordinal::<Part>::of_index(pos)
    }
}

/// A PDF export writes one page of the file for each page of the layout, in
/// order, from the first (`PROSE-IO-029`).
impl MeasuresAs<ambre_draw::list::PrintedPages> for Page {}
impl MapsTo<ambre_draw::list::PrintedPages> for Page {}

/// A page of the document counted from one, as the status bar names it.
impl OrdinalKind for Page {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PageNumber");
}

/// The number a reader sees on a page (`PROSE-FEAT-060`, `PROSE-FEAT-548`).
///
/// A table of contents, a reference and a page-number field show it. A part
/// may start its numbers where it likes, zero included, so two pages may
/// carry one number. The layout alone answers it.
impl RankKind for Page {
    type Repr = u32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ShownPageNumber");
}

/// The place of a page in the document: its index plus one. It saturates at the last
/// number the axis holds.
impl Numbered for Page {
    type Number = Ordinal<Page>;

    fn number_of(pos: Pos<Page>) -> Ordinal<Page> {
        Ordinal::<Page>::of_index(pos)
    }
}

/// A layout shows its number of pages to a reader.
impl Shown for Page {}
