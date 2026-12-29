//! The commands of the content plane, from the UI thread to the Logic
//! thread, and the import request one carries.

use super::annotation::{CrossRefKind, CrossRefTarget};
use super::axes::{DocChar, Page, TextChangeSeq};
use super::band::{BandState, EditMode, FirstPage, HeaderField, HfTarget};
use super::block::{BlockId, BlockInit, ListStyle, StyleId, TypedMarker};
use super::find::FindCommand;
use super::interop::ProseInterop;
use super::mark::MarkValue;
use super::paragraph::{Align, AspectLock, ParagraphStyle};
use super::picture::{DisplaySize, DropPlace, ImageAlign, ImageWrap};
use super::presence::{CaretAudience, CursorPosition};
use super::spelling::SpellingCommand;
use super::style::StyleCommand;
use super::suggestion::SuggestionVerdict;
use super::table::{CellFormat, ColSize, LineAxis, LineSide, MergeMode, TableBorders, TablePlace};
use super::toc::TocNumbering;
use super::toolbar::{DefaultFont, IndentStep, MoveStep, ParagraphKind};
use super::typeset::Typeset;
use super::{CodeLang, HeadingLevel, HeldMarks, MarkKey};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::id::{Comment, Footnote, Id, Reply};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Authored, Instant, PrintLength, Pt, Validated};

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
    /// The view took every text change up to `seen`. The Logic thread answers
    /// [`ProseEvent::Synced`](super::ProseEvent::Synced) once all sent before has landed.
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
    /// The same run, written with the marks pressed at the caret, as one step
    /// of the history (`PROSE-FEAT-522`).
    InsertHeld {
        block_id: BlockId,
        pos: Pos<DocChar>,
        text: String,
        held: HeldMarks,
    },
    /// A range inside one block.
    DeleteText {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// One arbitrary, possibly cross-block, selection deleted in one command.
    /// The endpoints arrive in either order and the handler normalizes them
    /// (`PROSE-037`). A view sends it for a selection alone.
    DeleteRange {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Backspace or Delete at the edge of a block. It names the block the
    /// caret leaves and never the other one, so a view cannot ask for the
    /// deletion of what stands between (`PROSE-190`).
    JoinBlock {
        block_id: BlockId,
        pos: Pos<DocChar>,
        side: ambre_core::StepDirection,
    },
    /// The inverse of the join above (`PROSE-038`).
    SplitBlock {
        block_id: BlockId,
        pos: Pos<DocChar>,
    },

    /// Characters just typed, and the form that replaces them.
    Typeset(Typeset),

    // -- Inline marks (`features/ambre-spec-prose-inline-styles.md`) --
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
    /// After `after_id`, or first when none is named (`PROSE-178`).
    MoveBlock {
        block_id: BlockId,
        new_parent: Option<BlockId>,
        after_id: Option<BlockId>,
    },
    /// Set the level, or make a paragraph with `None` (`PROSE-FEAT-092`).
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
    /// A table of `rows` by `cols`, one empty paragraph in each cell, every
    /// column at the document's default width.
    InsertTable {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        rows: Len<Row>,
        cols: Len<Col>,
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
    /// Each `None` leaves that setting alone (`PROSE-FEAT-501`).
    UpdateTocConfig {
        block_id: BlockId,
        max_level: Option<HeadingLevel>,
        numbered: Option<TocNumbering>,
    },

    // -- Pictures (`features/ambre-spec-prose-images.md`) --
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
    /// Store where the text runs around the picture (`PROSE-186`).
    SetImageWrap {
        block_id: BlockId,
        wrap: ImageWrap,
    },
    /// Store the distance between the picture and the text beside it, 0 to 72
    /// points (`PROSE-187`).
    SetImageDistance {
        block_id: BlockId,
        distance: ambre_core::PrintLength<ambre_core::Pt>,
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
    /// Count the words and the characters of the selection, once it rests
    /// (`PROSE-FEAT-516`). It writes nothing.
    CountSelection {
        selection: super::CountedSelection,
    },

    // -- Format bar (`features/ambre-spec-prose-toolbar.md`) --
    /// Read the marks a selection carries. The endpoints arrive in either
    /// order; it writes nothing (`PROSE-UI-099`).
    ReadMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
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
    /// This application's own bytes come first (`PROSE-UI-107`), then HTML,
    /// then plain text, one paragraph per line (`PROSE-UI-105`).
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
        /// The marks pressed at the caret, which plain text takes.
        held: HeldMarks,
    },
    /// Turn one presence mark over a whole selection. The Logic thread reads
    /// the document as the command runs: a mark the whole selection shows goes
    /// away, and any other is applied (`PROSE-UI-760`). Every block the
    /// selection covers changes in one commit, so one undo takes the whole
    /// gesture back.
    ToggleSelectionMark {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: MarkKey,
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
    /// is clamped to it (`PROSE-FEAT-068`). `part` is the section break whose
    /// own bands take it, and `None` for those of the document.
    InsertHeaderField {
        part: Option<BlockId>,
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    InsertFooterField {
        part: Option<BlockId>,
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    /// The page number at the end of a footer, shown (`PROSE-FEAT-498`).
    InsertPageNumber {
        part: Option<BlockId>,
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
    /// Write the locale a new document takes from its creator (`LOCALE-019`).
    /// It opens the document, so no undo takes it back (`UNDO-032`).
    SeedDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },
    /// Set the page the document lays out on: its size, its orientation and
    /// its four margins, written together (`PROSE-032`, `PROSE-144`). The
    /// orientation follows the two dimensions. One undo takes it back
    /// (`PROSE-UI-252`).
    SetPageFormat {
        format: crate::logic::document::PageFormat,
    },
    /// Write one change of the page into every part of the document, in one
    /// commit (`PROSE-UI-764`).
    SetEveryPage {
        edit: super::section::PageEdit,
    },
    /// Start a new page or a new part at the caret, which goes to the text
    /// after the break (`PROSE-FEAT-554`).
    InsertBreak {
        block_id: BlockId,
        pos: Pos<DocChar>,
        kind: super::section::BreakKind,
    },
    /// Write one setting of the part the section break `block_id` opens
    /// (`PROSE-183`).
    SetSection {
        block_id: BlockId,
        edit: super::section::SectionEdit,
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
    /// Write the letters a selection covers in another case, in one commit
    /// (`PROSE-FEAT-527`). With no selection, the word around the caret.
    SetSelectionCase {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: crate::message::CaseStep,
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
    /// Put every block a selection covers in a list, or take it out, in one
    /// commit. The named style of each stays (`PROSE-STYLE-087`).
    SetSelectionList {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        edit: super::ListEdit,
    },
    /// Give every block a selection covers the named style `style` of the
    /// document, in one commit (`PROSE-UI-398`).
    SetSelectionStyle {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: StyleId,
    },
    /// Take the format of a selection, or lay it on one (`PROSE-FEAT-461`).
    CopyFormat {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: super::FormatStep,
    },
    // -- Named styles (`features/ambre-spec-prose-style-management.md`) --
    Style(StyleCommand),
    /// Move every block a selection covers one step in or out, in one
    /// commit (`PROSE-UI-267`). A list item changes level, and any other
    /// block moves its left indent one step.
    IndentSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: IndentStep,
    },
    /// Move every block a selection touches past the block above or below, in
    /// one commit (`PROSE-192`).
    MoveSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: MoveStep,
    },
    /// Delete every block a selection touches, with the blocks under it, in
    /// one commit (`PROSE-198`).
    DeleteBlocks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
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
    Find(FindCommand),

    // -- Spell checking (`features/ambre-spec-prose-spell-check.md`) --
    Spelling(SpellingCommand),

    // -- Footnotes (`features/ambre-spec-prose-footnotes.md`) --
    /// A note, and one call to it at `pos` in `block_id` (`PROSE-FEAT-099`).
    InsertFootnote {
        block_id: BlockId,
        pos: Pos<DocChar>,
        note_text: String,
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
        now: Instant<Authored>,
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
    /// A reference at `pos` in `block_id`, naming `target`
    /// (`PROSE-FEAT-134`).
    InsertCrossRef {
        block_id: BlockId,
        pos: Pos<DocChar>,
        target: CrossRefTarget,
        kind: CrossRefKind,
    },
    /// List what a reference can name, for the picker (`PROSE-UI-583`). It
    /// writes nothing, and [`ProseEvent::RefTargets`] answers it.
    ///
    /// [`ProseEvent::RefTargets`]: super::ProseEvent::RefTargets
    ListRefTargets,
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
