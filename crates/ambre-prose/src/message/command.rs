//! The commands of the content plane, from the UI thread to the Logic
//! thread, and the import request one carries.

use super::annotation::CrossRefKind;
use super::axes::{DocChar, Page, TextChangeSeq};
use super::band::{BandState, EditMode, FirstPage, HeaderField, HfTarget};
use super::block::{BlockId, BlockInit, ListStyle, StyleId, TypedMarker};
use super::find::FindOptions;
use super::interop::ProseInterop;
use super::mark::MarkValue;
use super::paragraph::{Align, AspectLock, ParagraphStyle};
use super::picture::{DisplaySize, DropPlace, ImageAlign};
use super::presence::{CaretAudience, CursorPosition};
use super::suggestion::SuggestionVerdict;
use super::table::{
    CellBorder, CellFormat, ColSize, LineAxis, LineSide, MergeMode, TableBorders, TablePlace,
    VAlign,
};
use super::toc::TocNumbering;
use super::toolbar::{DefaultFont, IndentStep, MarkAction, ParagraphKind};
use super::typeset::Typeset;
use super::{CodeLang, HeadingLevel, MarkKey};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::id::{Comment, Footnote, Id, Reply};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Authored, Instant, PrintLength, Pt, Rgb, Validated};

// =============================================================================
// Commands -- the content plane, UI thread -> Logic thread
// =============================================================================

/// One thing to do to a Prose document.
///
/// Values move on a `conduit` channel between the two threads, which share one linear
/// memory, so no shape here derives `serde`. Every offset is a count of Unicode
/// code points into the body of the block the command names (`PROSE-045`).
#[derive(Clone, PartialEq)]
pub enum ProseCommand {
    /// The view has taken every text change up to `seen`, the number the
    /// last one it applied carried. The Logic thread answers with
    /// [`ProseEvent::Synced`](super::ProseEvent::Synced) once everything sent before has landed.
    Sync {
        seen: ambre_core::Seq<TextChangeSeq>,
    },

    // -- Text editing (`features/ambre-spec-prose-text-editing.md`) --
    /// One committed run of text, at one position in one block.
    InsertText {
        block_id: BlockId,
        pos: Pos<DocChar>,
        text: String,
    },
    /// A range inside one block.
    DeleteText {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// One arbitrary, possibly cross-block, selection deleted in one command.
    /// The endpoints arrive in either order and the handler normalizes them. It
    /// is also the single join primitive (`PROSE-037`, `PROSE-039`).
    DeleteRange {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// The inverse of the join case above (`PROSE-038`).
    SplitBlock {
        block_id: BlockId,
        pos: Pos<DocChar>,
    },

    /// Characters just typed, and the form that replaces them.
    Typeset(Typeset),

    // -- Inline marks (`features/ambre-spec-prose-inline-styles.md`) --
    /// `value` is the mark's payload, checked by the grammar of the
    /// registry of `ambre-spec-prose-schema.md section 3` (`PROSE-008`).
    /// `None` is the value of a key whose presence alone is meaningful. The
    /// Logic thread checks the value again under `key`, since a sender may
    /// have checked it under another key.
    ApplyMark {
        block_id: BlockId,
        range: Span<DocChar>,
        key: MarkKey,
        value: Option<MarkValue>,
    },
    RemoveMark {
        block_id: BlockId,
        range: Span<DocChar>,
        key: MarkKey,
    },

    // -- Block structure --
    /// `init` carries the attributes the block type needs at creation, so no
    /// handler invents a default a follow-up command must correct.
    InsertBlock {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        init: BlockInit,
        style_id: Option<StyleId>,
    },
    DeleteBlock {
        block_id: BlockId,
    },
    MoveBlock {
        block_id: BlockId,
        new_parent: Option<BlockId>,
        after_id: Option<BlockId>,
    },
    /// `features/ambre-spec-prose-headings.md`. `None` takes the level away,
    /// and the block becomes a paragraph (`PROSE-FEAT-092`). One command for the two directions of one control:
    /// the style picker offers the six levels and the paragraph beside them.
    SetHeadingLevel {
        block_id: BlockId,
        level: Option<HeadingLevel>,
    },
    /// `None` sets the block back to plain.
    SetCodeLang {
        block_id: BlockId,
        lang: Option<Validated<CodeLang>>,
    },

    // -- Lists (`features/ambre-spec-prose-lists.md`) --
    /// Change an item's marker, which may break one numbering run into two
    /// (`PROSE-FEAT-140`, `PROSE-FEAT-278`).
    SetListStyle {
        block_id: BlockId,
        style: ListStyle,
    },
    /// Make a list item of a plain paragraph that starts with `marker`, and
    /// take the marker out of its text, as one step (`PROSE-FEAT-450`).
    StartTypedList {
        block_id: BlockId,
        marker: TypedMarker,
    },
    /// Reparent the item under its previous neighbour. The first item of a run
    /// has none, and the command is refused rather than ignored
    /// (`PROSE-FEAT-028`).
    IndentList {
        block_id: BlockId,
    },
    /// Reparent the item under its grandparent, after its former parent's
    /// subtree. A top-level item leaves the list and becomes a paragraph
    /// (`PROSE-FEAT-027`).
    UnindentList {
        block_id: BlockId,
    },
    /// The command is coarse and the storage is per property: the handler
    /// writes only what the caller named (`PROSE-030`, `PROSE-092`).
    SetParagraphStyle {
        block_id: BlockId,
        style: ParagraphStyle,
    },
    /// Remove the stop at `from`, then set `to`, as one write and one undo
    /// step: a placement, a removal or a move (`PROSE-UI-373`).
    SetTabStop {
        block_id: BlockId,
        from: Option<ambre_core::PrintLength<ambre_core::Pt>>,
        to: Option<crate::message::TabStop>,
    },

    // -- Tables (`features/ambre-spec-prose-tables.md`) --
    /// A table of `rows` by `cols`, each cell holding one empty paragraph,
    /// every column at the document's default width. A table carries more
    /// than `BlockInit` holds, so it keeps a command of its own.
    InsertTable {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        rows: Len<Row>,
        cols: Len<Col>,
    },
    /// A row of one cell per column. `None` puts it first.
    InsertTableRow {
        table_id: BlockId,
        after_row: Option<BlockId>,
    },
    DeleteTableRow {
        row_id: BlockId,
    },
    /// `at_col` is the index the new column takes, from zero to the column
    /// count. `None` takes the document's default width (`PROSE-FEAT-232`).
    InsertTableCol {
        table_id: BlockId,
        at_col: Pos<Col>,
        width: Option<PrintLength<Pt>>,
    },
    DeleteTableCol {
        table_id: BlockId,
        col_index: Pos<Col>,
    },
    ResizeTableCol {
        table_id: BlockId,
        col_index: Pos<Col>,
        width: PrintLength<Pt>,
    },
    /// Two grid positions in either order. The handler resolves them to two
    /// block ids before it writes (`PROSE-FEAT-241`).
    /// `mode` picks one region over the rectangle, one per row or one per
    /// column (`PROSE-FEAT-408`, `PROSE-FEAT-409`).
    MergeTableCells {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
        mode: MergeMode,
    },
    UnmergeTableCell {
        cell_id: BlockId,
    },
    /// Each `None` leaves that property alone.
    SetCellStyle {
        cell_id: BlockId,
        bg: Option<Rgb>,
        valign: Option<VAlign>,
        border: Option<CellBorder>,
        padding: Option<PrintLength<Pt>>,
    },
    /// A border preset over the rectangle between two cells, drawn with
    /// `pen` on each edge the shared resolver names (`PROSE-FEAT-399`).
    DrawTableBorders(TableBorders),
    /// One format of the cell section over the rectangle between two cells
    /// (`PROSE-FEAT-395`, `PROSE-FEAT-396`).
    FormatTableCells {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
        format: CellFormat,
    },
    /// One row for each row the rectangle spans, above or below it, or one
    /// column for each column, left or right (`PROSE-FEAT-412`,
    /// `PROSE-FEAT-413`).
    InsertTableLines {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
        side: LineSide,
    },
    /// Every row or every column the rectangle spans, in one commit
    /// (`PROSE-FEAT-414`, `PROSE-FEAT-415`).
    DeleteTableLines {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
        axis: LineAxis,
    },
    /// A table of the size the picker hands, after a block: it fills the text
    /// column and takes the caret (`PROSE-FEAT-437` to `PROSE-FEAT-440`).
    PickTable {
        after_id: BlockId,
        rows: Len<Row>,
        cols: Len<Col>,
    },
    /// The table and every block under it (`PROSE-FEAT-424`).
    DeleteTable {
        table_id: BlockId,
    },
    /// One empty paragraph in each cell of the rectangle
    /// (`PROSE-FEAT-427`).
    ClearTableCells {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
    },
    /// The width of each column from `first` to `last` (`PROSE-FEAT-402`,
    /// `PROSE-FEAT-405`).
    SizeTableCols {
        table_id: BlockId,
        first: Pos<Col>,
        last: Pos<Col>,
        size: ColSize,
    },
    /// The height each row from `first` to `last` keeps at least
    /// (`PROSE-FEAT-403`, `PROSE-FEAT-404`).
    ResizeTableRows {
        table_id: BlockId,
        first: Pos<Row>,
        last: Pos<Row>,
        height: PrintLength<Pt>,
    },
    /// Scale every column so the table is `width` wide, each keeping its
    /// share. `None` fills the text column (`PROSE-FEAT-419`,
    /// `PROSE-FEAT-420`).
    SetTableWidth {
        table_id: BlockId,
        width: Option<PrintLength<Pt>>,
    },
    /// Where the table sits in the text column (`PROSE-FEAT-421`).
    SetTablePlace {
        table_id: BlockId,
        place: TablePlace,
    },
    /// Repeat header rows over a selection whose last row is `through`. It
    /// marks the rows from the first to it (`PROSE-FEAT-416`). Over a header
    /// row it marks none (`PROSE-FEAT-417`).
    RepeatHeaderRows {
        table_id: BlockId,
        through: Pos<Row>,
    },
    /// Tab and Shift-Tab: the next or the previous stop in reading order.
    /// Past the last cell, a row is appended (`PROSE-FEAT-251`).
    StepTableCell {
        cell_id: BlockId,
        direction: ambre_core::StepDirection,
    },

    // -- Table of contents (`features/ambre-spec-prose-table-of-contents.md`) --
    /// `max_level` is one of the six levels (`PROSE-FEAT-292`).
    InsertToc {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        max_level: HeadingLevel,
        numbered: TocNumbering,
    },
    UpdateTocConfig {
        block_id: BlockId,
        max_level: HeadingLevel,
        numbered: TocNumbering,
    },

    // -- Pictures (`features/ambre-spec-prose-images.md`) --
    /// A picture block holding an address the media flow already gave. The
    /// parent is the document root alone (`PROSE-FEAT-211`).
    InsertImage {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
        alt: ambre_core::Validated<ambre_core::AltText>,
        size: DisplaySize,
    },
    /// A picture from a file the reader chose, checked in the Logic thread.
    /// The media flow stores it before the block is written (`PROSE-FEAT-316`).
    InsertImageFile {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        data: ambre_core::Payload<ambre_client_core::FileBytes>,
        alt: ambre_core::Validated<ambre_core::AltText>,
    },
    /// The pictures of one drop, which land together in the order of the files
    /// (`PROSE-FEAT-494`). No `place` stands for the block of the caret.
    InsertPictures {
        place: Option<DropPlace>,
        files: Vec<ambre_core::Payload<ambre_client_core::FileBytes>>,
    },
    /// Validates, clamps, then writes the display size (`PROSE-FEAT-058`,
    /// `PROSE-FEAT-059`).
    ResizeImage {
        block_id: BlockId,
        size: DisplaySize,
        lock_aspect: AspectLock,
    },
    SetImageAlign {
        block_id: BlockId,
        align: ImageAlign,
    },
    /// The text a screen reader announces.
    SetImageAlt {
        block_id: BlockId,
        alt: ambre_core::Validated<ambre_core::AltText>,
    },
    /// The caption drawn under the picture.
    SetImageCaption {
        block_id: BlockId,
        caption: ambre_core::Validated<ambre_core::Caption>,
    },
    /// Put a failed picture back to the unasked state and ask again
    /// (`PROSE-FEAT-221`).
    RetryImageLoad {
        block_id: BlockId,
    },

    // -- Viewport (`features/ambre-spec-prose-viewport.md`) --
    /// Hand the view the zero-based pages `first` to `last`, both included.
    /// The view sends it when the canvas nears a page the layout in force
    /// does not carry (`PROSE-UI-211`); it writes nothing.
    ShowPages {
        first: Pos<Page>,
        last: Pos<Page>,
    },
    /// Hand the view the pages around the page `block_id` starts on. The view
    /// sends it to reveal a block the layout in force does not carry
    /// (`PROSE-UI-212`); it writes nothing.
    ShowBlock {
        block_id: BlockId,
    },
    /// Lay the view out as one flow `width` wide, or as the pages for
    /// `None` (`PROSE-UI-354`). The view sends it when its canvas crosses
    /// the width of the page, or when a narrow canvas changes width
    /// (`PROSE-UI-359`). `anchor` is the block at the top of the canvas,
    /// whose pages the next layout carries. It writes nothing
    /// (`PROSE-UI-357`).
    FlowWidth {
        width: Option<ambre_core::Px<ambre_core::Doc>>,
        anchor: Option<BlockId>,
    },

    // -- Word count (`features/ambre-spec-prose-word-count.md`) --
    /// Recount the four text counts. The view sends it once a run of changes
    /// has stopped (`PROSE-FEAT-124`); it writes nothing.
    CountWords,

    // -- Format bar (`features/ambre-spec-prose-toolbar.md`) --
    /// Read the marks a selection carries. The endpoints arrive in either
    /// order; it writes nothing (`PROSE-UI-099`).
    ReadMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Read the styles the document holds, for the Styles section a page
    /// shows with nothing in focus. It writes nothing (`PROSE-STYLE-084`).
    ListStyles,
    /// Read the kind of `block_id`, which the layout may show late. It writes
    /// nothing (`PROSE-UI-503`).
    ReadBlockKind {
        block_id: BlockId,
    },

    // -- Clipboard (`features/ambre-spec-prose-clipboard.md`) --
    /// Build the clipboard payload of a whole selection. The endpoints
    /// arrive in either order; it writes nothing (`PROSE-UI-040`,
    /// `PROSE-UI-109`). The answer echoes the ticket.
    CopyRange {
        ticket: ambre_bus::CopyTicket,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Build the payload of one picture, under the same rules.
    CopyPicture(ambre_bus::CopyTicket, BlockId),
    /// Insert what the clipboard held at one place, in one commit. The
    /// Logic thread takes the richest half it can read (`PROSE-UI-042`).
    /// This application's own bytes come first, marks and block structure
    /// kept (`PROSE-UI-107`). The HTML another application wrote comes next,
    /// then the plain text, one paragraph per line. The view only carries the halves
    /// (`PROSE-UI-105`).
    ///
    /// A paste over a selection carries the selection's end in `over`, and
    /// `at` is its start. The Logic thread takes the selection out and
    /// pastes in its place as one undo item (`CHROME-184`).
    Paste {
        at: (BlockId, Pos<DocChar>),
        over: Option<(BlockId, Pos<DocChar>)>,
        text: String,
        html: Option<String>,
        payload: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>,
    },
    /// Apply one presence mark over a whole selection, or remove it. Every
    /// block the selection covers changes in one commit, so one undo takes
    /// the whole gesture back.
    FormatSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: MarkKey,
        action: MarkAction,
    },

    // -- Headers and footers (`features/ambre-spec-prose-headers-footers.md`) --
    /// Show or hide the top band (`PROSE-FEAT-167`).
    SetHeaderEnabled {
        shown: BandState,
    },
    /// Show or hide the bottom band (`PROSE-FEAT-167`).
    SetFooterEnabled {
        shown: BandState,
    },
    /// Turn both bands of the first page on or off (`PROSE-FEAT-063`).
    SetDifferentFirstPage {
        first_page: FirstPage,
    },
    /// A field in the header block `target` names. A position past the end
    /// is clamped to it (`PROSE-FEAT-068`).
    InsertHeaderField {
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    InsertFooterField {
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    /// The page number at the end of a footer, shown (`PROSE-FEAT-498`).
    InsertPageNumber {
        target: HfTarget,
    },
    /// Align one band (`PROSE-FEAT-171`). Justified is refused.
    SetBandAlign {
        block_id: BlockId,
        align: Align,
    },
    /// The wall clock of a view whose user wrote: the last-modified stamp
    /// (`PROSE-FEAT-066`), once a day (`PROSE-FEAT-495`).
    StampModified {
        now: Instant<Authored>,
    },
    /// The name of the document, which the session holds (`PROSE-FEAT-487`).
    SetDocumentName {
        name: Option<ambre_core::Validated<ambre_core::Name>>,
    },
    /// Set the document's locale, the `meta` register the date field reads
    /// (`LOCALE-001`). No block moves with it (`LOCALE-009`). An edit, so a
    /// viewer's is dropped (`LOCALE-007`).
    SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },
    /// Set the page the document lays out on: its size, its orientation and
    /// its four margins, written together (`PROSE-032`, `PROSE-144`). The
    /// orientation follows the two dimensions. One undo takes it back
    /// (`PROSE-UI-252`).
    SetPageFormat {
        format: crate::logic::document::PageFormat,
    },
    /// Remove every formatting mark over every block a selection covers, in
    /// one commit, so one undo takes it back (`PROSE-UI-254`).
    ClearSelectionMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Write one value mark over every block a selection covers, or remove
    /// it with `None`, in one commit (`PROSE-UI-190`, `PROSE-UI-188`). The
    /// mark is a font, a size, a colour, a highlight or a link. The Logic
    /// thread checks the value under `key`.
    MarkSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: MarkKey,
        value: Option<MarkValue>,
    },
    /// Write the paragraph properties `style` names on every block a
    /// selection covers, in one commit (`PROSE-UI-259`).
    SetSelectionParagraph {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: ParagraphStyle,
    },
    /// Write the drop cap fields `edit` names on every block a selection
    /// covers, in one commit (`PROSE-FEAT-382`).
    SetSelectionDropCap {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        edit: crate::message::DropCapEdit,
    },
    /// Make every block a selection covers a body paragraph, a heading, a
    /// quote or a list item, in one commit (`PROSE-UI-189`).
    SetSelectionKind {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        kind: ParagraphKind,
    },
    /// Make every block a selection covers a heading of `level`, or a body
    /// paragraph when each one is that heading already, in one commit
    /// (`PROSE-UI-588`).
    ToggleSelectionHeading {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        level: HeadingLevel,
    },
    /// Make every block a selection covers a list item of `style`, drawing
    /// `marker`, in one commit.
    SetSelectionList {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: ListStyle,
        marker: super::ListMarker,
    },
    /// Give every block a selection covers the named style `style` of the
    /// document, in one commit (`PROSE-UI-398`).
    SetSelectionStyle {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: StyleId,
    },
    /// Make a style of what the first block of a selection sets over its own
    /// style. The selection then names it, in the same commit
    /// (`features/ambre-spec-prose-style-management.md section 1.3`).
    CreateStyleFromSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
        kind: crate::logic::document::sheet::StyleKind,
    },
    /// Write one field of a style, or take one back. A built-in name edits
    /// the style that takes its place (`PROSE-STYLE-053`).
    EditStyle {
        style: StyleId,
        edit: super::StyleEdit,
    },
    /// Take the format of a selection, or lay it on one (`PROSE-FEAT-461`).
    CopyFormat {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: super::FormatStep,
    },
    /// Move what the first block of a selection sets over its style into
    /// that style. The blocks of the selection then lose it
    /// (`features/ambre-spec-prose-style-management.md section 1.5`).
    UpdateStyleToMatch {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Write the name of a stored style, and nothing else (`PROSE-STYLE-061`).
    RenameStyle {
        style: StyleId,
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
    },
    /// Mark a stored style deleted, and write no block (`PROSE-STYLE-065`).
    DeleteStyle {
        style: StyleId,
    },
    /// The edit view closed: a remote change no longer reads its style
    /// again. It writes nothing and answers nothing.
    StopReadingStyle,
    /// Take the deletion marker off stored entry `style`, as the Undo of the
    /// notice of a deletion does (`PROSE-STYLE-066`, `PROSE-STYLE-067`).
    RestoreStyle {
        style: StyleId,
    },
    /// Remove one property that the text or the paragraphs of a selection
    /// set themselves. The clear of a direct row of the format source sends
    /// it (`PROSE-STYLE-075`).
    ClearSourceProperty {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        property: super::SourceProperty,
    },
    /// Read the values a style resolves to, as the edit view shows them. It
    /// writes nothing; the answer is [`ProseEvent::StyleValues`].
    ///
    /// [`ProseEvent::StyleValues`]: super::ProseEvent::StyleValues
    ReadStyle {
        style: StyleId,
    },
    /// Move every block a selection covers one step in or out, in one
    /// commit (`PROSE-UI-267`). A list item changes level, and any other
    /// block moves its left indent one step.
    IndentSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: IndentStep,
    },
    /// Set the body font or the heading font of the document,
    /// `meta/defaults` (`PROSE-UI-261`, `PROSE-UI-266`).
    SetDefaultFont {
        font: DefaultFont,
    },
    /// Write the defaults of a new document (`PROSE-UI-285`, `PROSE-UI-304`).
    /// Only the client that created the document sends it (`PROSE-UI-306`).
    /// The body takes Noto Serif with 12 CSS pixels after each paragraph, and
    /// the headings Noto Sans. The margins read 2.5 cm. An undo never
    /// retracts it.
    SeedNewDocument,

    // -- Find and replace (`features/ambre-spec-prose-find-replace.md`) --
    /// Open a search, or replace the one open. It writes nothing
    /// (`PROSE-FEAT-151`). `None` is the emptied field: it closes the open
    /// search and the highlight clears (`FIND-005`).
    FindStart {
        query: Option<ambre_bus::app::find::FindQuery<FindOptions>>,
    },
    FindNext,
    FindPrev,
    /// End the session: the query, the matches and the index are dropped
    /// (`PROSE-FEAT-158`).
    FindClose,
    /// Replace the current match with `replacement`.
    ReplaceOne {
        replacement: String,
    },
    /// Replace every match, as one write and one undo item (`FIND-013`).
    ReplaceAll {
        replacement: String,
    },

    // -- Spell checking (`features/ambre-spec-prose-spell-check.md`) --
    /// Ask for the corrections of the misspelled word at `range`. It writes
    /// nothing, and the answer is [`ProseEvent::SpellingSuggestions`].
    ///
    /// [`ProseEvent::SpellingSuggestions`]: super::ProseEvent::SpellingSuggestions
    SuggestSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// Replace the misspelled word at `range` with `replacement`, as an
    /// ordinary edit (`PROSE-FEAT-109`).
    CorrectSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
        replacement: ambre_core::Validated<ambre_convert::spelling::SpellWord>,
    },
    /// Stop underlining the word at `range` for this reader, for the session.
    /// It writes nothing (`PROSE-FEAT-108`).
    IgnoreSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// Add the misspelled word at `range` to the reader's personal
    /// dictionary. The Logic thread writes it into the reader's settings,
    /// and the document receives nothing (`PROSE-FEAT-043`,
    /// `PROSE-FEAT-108`).
    AddToDictionary {
        block_id: BlockId,
        range: Span<DocChar>,
    },

    // -- Footnotes (`features/ambre-spec-prose-footnotes.md`) --
    /// A note, and one call to it at `pos` in `block_id` (`PROSE-FEAT-099`).
    InsertFootnote {
        block_id: BlockId,
        pos: Pos<DocChar>,
        note_text: String,
    },
    /// Rewrite a note's body.
    EditFootnote {
        footnote_id: Id<Footnote>,
        new_text: String,
    },
    /// Remove a note and every call to it (`PROSE-FEAT-070`).
    DeleteFootnote {
        footnote_id: Id<Footnote>,
    },

    // -- Comments (`features/ambre-spec-prose-comments.md`) --
    /// A thread over `range` in `block_id`, opened by a reply holding `text`.
    /// `now` is the display stamp: the Logic thread reads no clock.
    AddComment {
        block_id: BlockId,
        range: Span<DocChar>,
        text: String,
        now: Instant<Authored>,
    },
    /// A reply at the end of the thread, which reopens it (`PROSE-FEAT-079`).
    ReplyToComment {
        comment_id: Id<Comment>,
        text: String,
        now: Instant<Authored>,
    },
    /// Close a thread.
    ResolveComment {
        comment_id: Id<Comment>,
    },
    /// Reopen a thread, with no reply added.
    ReopenComment {
        comment_id: Id<Comment>,
    },
    /// Remove a thread and its mark, and leave the text.
    DeleteComment {
        comment_id: Id<Comment>,
    },
    /// Remove one of the caller's replies, or the thread when it is the head
    /// (`PROSE-FEAT-081`).
    DeleteReply {
        comment_id: Id<Comment>,
        reply_id: Id<Reply>,
    },
    /// Rewrite one of the caller's replies (`PROSE-FEAT-080`).
    EditCommentReply {
        comment_id: Id<Comment>,
        reply_id: Id<Reply>,
        new_text: String,
    },

    // -- Track changes (`features/ambre-spec-prose-track-changes.md`) --
    /// Turn suggestion mode on or off for this session. Nothing pending is
    /// applied or cancelled (`PROSE-FEAT-089`).
    EnableTrackChanges {
        mode: EditMode,
    },
    /// Accept or reject the suggestions of the document.
    Suggestion(SuggestionVerdict),

    // -- Cross references (`features/ambre-spec-prose-cross-references.md`) --
    /// A reference at `pos` in `block_id`, naming `target_block_id`
    /// (`PROSE-FEAT-134`).
    InsertCrossRef {
        block_id: BlockId,
        pos: Pos<DocChar>,
        target_block_id: BlockId,
        kind: CrossRefKind,
    },
    /// Bring the target of the reference at `pos` in `block_id` into view. It
    /// writes nothing (`PROSE-UI-086`).
    FollowCrossRef {
        block_id: BlockId,
        pos: Pos<DocChar>,
    },

    // -- Presence (`1-Foundations/ambre-spec-presence.md`) --
    /// The handler builds the presence sample and returns it as the outcome's
    /// ephemeral half. No user id is ever put on the wire.
    UpdateCursor {
        pos: CursorPosition,
        told: CaretAudience,
    },

    // -- Local history (`features/ambre-spec-prose-undo.md`) --
    /// Applied to the document by the undo manager; the delta it produces is
    /// broadcast like any other mutation.
    Undo,
    Redo,

    // -- Import and export (`features/ambre-spec-prose-import-export.md`) --
    /// The shared import and export shape (`INTEROP-001`). An export writes
    /// the whole document out and emits no delta (`PROSE-IO-017`); the Logic
    /// dispatcher serves it, because the native header needs the identity its
    /// registry holds. An import brings a file in after the last block, as one
    /// batch (`PROSE-IO-027`, `PROSE-IO-051`). Each answers one
    /// [`ProseEvent::Interop`](super::ProseEvent::Interop).
    Interop(ProseInterop),
}
