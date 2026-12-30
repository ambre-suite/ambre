//! The container names and the keys of every register
//! (`ambre-spec-prose-schema.md section 3`).

use super::Fields;
use super::values::read_string;
use ambre_core::crdt::CrdtName;

ambre_core::crdt_names! {
    /// The root containers a Prose document opens by name. A body is a root as
    /// well, and [`BodyKey`] names it, since its name carries a tree id.
    pub(crate) enum Root: ContainerName {
        /// The document register: the schema version, the title, the stamps,
        /// the language, the page sub-map and the band registers.
        Meta = ambre_core::crdt::FoundationRoot::Meta.as_str(),
        /// The block hierarchy.
        Blocks = "blocks",
        /// The user's own paragraph styles. The ten built-in names are
        /// compiled in and never stored (`PROSE-093`).
        Styles = "styles",
        /// The comments, the suggestions and the footnotes, one entry each,
        /// keyed by the annotation's id.
        Annots = "annots",
    }
}

ambre_core::crdt_names! {
    /// The keys of one entry of `styles` that are no paragraph field. The
    /// paragraph fields sit flat in the entry, under the names of the block
    /// node map. Each field takes one key, so two peers setting two fields
    /// keep both (`PROSE-FEAT-360`).
    pub(crate) enum StyleKey: FieldKey {
        /// The name the file or the user gave the style.
        Name = "n",
        /// 0 for a paragraph style, 1 for a character style.
        Kind = "k",
        /// The style this one is based on: a key of `styles` or a built-in name.
        BasedOn = "p",
        /// The built-in name this style takes the place of (`PROSE-FEAT-361`).
        Overrides = "o",
        /// The character defaults: a map keyed by mark key, each value in the
        /// grammar of its mark (`ambre-spec-prose-schema.md section 3`).
        Run = "r",
        /// The Loro peer id of the session that deleted the style, in decimal;
        /// absent on a live style (`PROSE-STYLE-002`).
        Gone = "gn",
        /// The style of the paragraph a split at the end opens
        /// (`PROSE-STYLE-057`).
        Next = "nx",
        /// The list kind a paragraph of the style takes: 0 bullet, 1 ordered,
        /// 2 todo, as the list item attribute (`PROSE-STYLE-008`).
        ListKind = "ls",
        /// The numbering of an ordered list kind, as the list item attribute.
        ListOrder = "lo",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `meta` register.
    pub(crate) enum MetaKey: FieldKey {
        /// The document locale, a BCP 47 tag: the key Trame and Toile share.
        Locale = "locale",
        Pageless = "pageless",
        /// The page sub-map, keyed by [`PageKey`].
        Page = "page",
        /// The typographic defaults sub-map, keyed by [`DefaultsKey`].
        Defaults = "defaults",
        /// The four band registers, each keyed by [`BandKey`].
        Header = "header",
        Footer = "footer",
        HeaderFirst = "header_first",
        FooterFirst = "footer_first",
        /// The one setting that turns both first-page bands on
        /// (`PROSE-FEAT-063`).
        DifferentFirstPage = "different_first_page",
        /// The last-modified stamp, Unix milliseconds by the clock of the peer
        /// that wrote last (`PROSE-FEAT-066`).
        UpdatedAt = "updated_at",
    }
}

ambre_core::crdt_names! {
    /// The keys of the page sub-map, every length in millimetres.
    pub(crate) enum PageKey: FieldKey {
        Orientation = "orientation",
        WidthMm = "width_mm",
        HeightMm = "height_mm",
        MarginTopMm = "margin_top_mm",
        MarginBottomMm = "margin_bottom_mm",
        MarginLeftMm = "margin_left_mm",
        MarginRightMm = "margin_right_mm",
    }
}

ambre_core::crdt_names! {
    /// The keys of the typographic defaults sub-map.
    pub(crate) enum DefaultsKey: FieldKey {
        FontFamily = "font_family",
        FontSizePt = "font_size_pt",
        /// A multiple of the font size.
        LineHeight = "line_height",
        /// The font of every heading. Absent means the headings follow the
        /// body font, the version 1 rule (`PROSE-UI-266`).
        HeadingFontFamily = "heading_font_family",
    }
}

ambre_core::crdt_names! {
    /// The keys of one band register.
    pub(crate) enum BandKey: FieldKey {
        /// Whether a side is shown, in the header and footer registers alone.
        Enabled = "enabled",
        /// The band block's `TreeID`, as the string Loro prints it.
        Block = "block_id",
        /// The band's alignment, by name.
        Align = "align",
    }
}

ambre_core::crdt_names! {
    /// The keys of a block's node map.
    pub(crate) enum NodeKey: FieldKey {
        /// The block type discriminant.
        Type = "t",
        /// The style id: a key in `styles`, or one of the ten built-in names.
        Style = "s",
        /// The type-specific attribute map, keyed by [`AttrKey`].
        Attrs = "a",
        /// The scaffolding marker. `true` on a root paragraph a peer grew
        /// because the tree held none, and on no other block (`PROSE-094`).
        ///
        /// Loro refuses to raise a tombstone, so a tree that empties cannot
        /// re-grow the block it lost. Each peer grows one of its own, and the
        /// merge keeps one. The marker tells a grown block from one the user
        /// asked for, so every peer drops the surplus alike.
        Regrown = "rg",
        /// The hiding marker, holding the Loro peer id of the session that
        /// deleted the block, in decimal (`PROSE-122`). A user's deletion
        /// writes it rather than removing the node (`PROSE-118`). An undo
        /// removes the key, and the block comes back under its own `TreeID`
        /// with its body (`PROSE-120`).
        Hidden = "gn",
        /// The identity of the block this one was written in the place of, as
        /// the string Loro prints a `TreeID` (`PROSE-201`). A restore writes it
        /// on a block it makes for one that is gone for good. Two members who
        /// restore one block so make two, and every reader keeps one.
        Replaces = "rp",
        /// The band marker, `true` on a block that holds a header or a
        /// footer. Such a block is a root of the block tree kept out of the
        /// body flow (`PROSE-006`).
        Band = "hb",
        /// The note marker, `true` on a block that holds a footnote's text.
        /// Such a block is a root of the block tree kept out of the body
        /// flow, and the note's entry names it (`PROSE-FEAT-305`).
        Note = "nb",
        /// The paragraph-style keys, flat in the node map, one key per
        /// property (`PROSE-030`).
        Align = "align",
        IndentFirst = "indent_first",
        IndentLeft = "indent_left",
        IndentRight = "indent_right",
        SpaceBefore = "space_before",
        SpaceAfter = "space_after",
        /// The line height sub-map, keyed by [`LineHeightKey`].
        LineHeight = "line_height",
        KeepTogether = "keep_together",
        KeepWithNext = "keep_with_next",
        LoneLines = "lone_lines",
        /// `true` adds no space toward a neighbour of the same style, the
        /// contextual spacing of Word (`PROSE-UI-752`).
        CloseGap = "close_gap",
        /// The text a list item draws around its number, or its bullet:
        /// `%` stands for the number, as `(%)` or `%-`.
        ListMarker = "list_marker",
        /// The tab stop map, a mergeable child keyed by the position of each
        /// stop in twentieths of a point (`PROSE-150`).
        TabStops = "tb",
        /// The place of the drop cap: 1 dropped, 2 in the margin; absent
        /// for none (`PROSE-172`).
        DropCap = "dc",
        /// The lines the drop cap spans, 2 to 5.
        DropCapLines = "dcl",
        /// The family of the letter of the drop cap.
        DropCapFont = "dcf",
        /// The distance of the drop cap from its text, in points.
        DropCapDistance = "dcd",
        /// The marks of the paragraph mark of an empty paragraph, as a run
        /// stores them: the look its empty line shows and the panel names.
        MarkLook = "pm",
    }
}

ambre_core::crdt_names! {
    /// The two keys of the `line_height` sub-map.
    pub(crate) enum LineHeightKey: FieldKey {
        Mode = "mode",
        Value = "value",
    }
}

ambre_core::crdt_names! {
    /// The keys of a block's attribute map. Each applies to some block types
    /// alone.
    pub(crate) enum AttrKey: FieldKey {
        /// The heading level attribute, `1..=6`.
        Level = "level",
        /// The code block's language. An empty value reads as plain.
        Lang = "lang",
        /// A list item's marker kind: 0 bullet, 1 ordered, 2 checkbox.
        Marker = "ls",
        /// How an ordered item's ordinal is spelled, on an ordered item alone.
        Spelling = "lo",
        /// Whether a checkbox item is ticked, on a checkbox item alone.
        Ticked = "tc",
        /// A table's column widths in points: a movable list, one entry per
        /// column (`PROSE-FEAT-044`). A list container rather than a value,
        /// so a column inserted and a column resized at the same moment both
        /// survive the merge.
        ColWidths = "col_widths",
        /// A table's merged regions: a map from the anchor cell's id to a
        /// region record keyed by [`RegionKey`] (`PROSE-009`). A map
        /// container, so two regions written at once are two keys rather than
        /// one value overwritten.
        Merged = "merged",
        /// Where a table sits in the text column: 0 left, 1 centre, 2 right
        /// (`PROSE-FEAT-421`). Absent reads left.
        TablePlace = "ta",
        /// How many rows at the top of a table repeat on each page
        /// (`PROSE-FEAT-416`). Absent reads none.
        HeaderRows = "hr",
        /// A cell's background, as `"#rrggbb"`.
        CellBg = "bg",
        /// The four border widths of a cell, in points.
        EdgeTop = "bt",
        EdgeBottom = "bb",
        EdgeLeft = "bl",
        EdgeRight = "br",
        /// The border colour of a cell, as `"#rrggbb"`.
        EdgeColor = "bc",
        /// One edge of a cell each: its width in points, its line and its
        /// colour, in one string value, as `0.5 dashed #1f4e79`
        /// (`PROSE-FEAT-435`). A peer reads it before the four widths above,
        /// which stay written for an older peer (`PROSE-FEAT-436`).
        EdgePenTop = "et",
        EdgePenBottom = "eb",
        EdgePenLeft = "el",
        EdgePenRight = "er",
        /// A cell's padding, in points.
        Padding = "pad",
        /// A cell's vertical alignment: 0 top, 1 middle, 2 bottom.
        VAlign = "va",
        /// The height a table row keeps at least, in points: an imported
        /// Word row's `w:trHeight` (`PROSE-IO-171`), or a typed height
        /// (`PROSE-FEAT-404`).
        RowHeight = "rh",
        /// Whether a table row moves to the next page whole rather than
        /// break across two: an imported Word row's `w:cantSplit`
        /// (`PROSE-IO-172`).
        RowWhole = "rw",
        /// The deepest heading level a table of contents lists, one to six.
        MaxLevel = "max_level",
        /// Whether a table of contents numbers its entries.
        Numbered = "numbered",
        /// An image's display width, in page pixels at zoom one: never the
        /// native width of the file.
        ImageWidth = "w",
        /// An image's display height, as its width.
        ImageHeight = "h",
        /// An image's caption.
        ImageCaption = "caption",
        /// An image's alternative text.
        ImageAlt = "alt",
        /// An image's alignment, the byte of `ImageAlign`.
        ImageAlign = "align",
        /// The address the media flow gave an image's bytes.
        ContentHash = "content_hash",
        /// Where the text runs around an image: `side`, beside it. Absent, or a
        /// word no build knows, reads as alone on its lines (`PROSE-186`).
        ImageWrap = "wr",
        /// The distance between an image and the text beside it, in points.
        ImageDistance = "wd",
        /// The sheet of the part a section break opens: its two sides in
        /// millimetres, as `297x210`.
        Sheet = "sheet",
        /// The margins of the part, in millimetres.
        MarginTop = "mt",
        MarginBottom = "mb",
        MarginLeft = "ml",
        MarginRight = "mr",
        /// Whether the part draws its own bands, not those of the part before.
        OwnBands = "ob",
        /// Whether the first page of the part has bands of its own.
        OwnFirstPage = "fp",
        /// The number of the first page of the part.
        NumStart = "ns",
        /// The four band registers of the part, each keyed by [`BandKey`].
        Header = "header",
        Footer = "footer",
        HeaderFirst = "header_first",
        FooterFirst = "footer_first",
    }
}

/// The attributes the schema declares and the schema scenario does not write.
/// Whether a row splits comes from an import alone: no command sets it yet.
#[cfg(test)]
pub(crate) const UNWRITTEN_ATTRS: [AttrKey; 1] = [AttrKey::RowWhole];

ambre_core::crdt_names! {
    /// The keys of a merged region's record.
    pub(crate) enum RegionKey: FieldKey {
        /// The bottom-right cell's id.
        Extent = "e",
        /// The Lamport time the region was written at, which is what "the
        /// later of two regions" reads (`PROSE-FEAT-254`).
        Stamp = "n",
    }
}

ambre_core::crdt_names! {
    /// The keys of an annotation entry. A comment, a suggestion and a
    /// footnote each write a part of the set.
    pub(crate) enum AnnotKey: FieldKey {
        /// An annotation's kind, in one field of one type (`PROSE-031`).
        Kind = "kind",
        /// The block of a footnote's text, as the string Loro prints a
        /// `TreeID`.
        NoteBlock = "block_id",
        /// The cached anchor of a comment: the block, and the span in its
        /// offsets.
        AnchorBlock = "anchor_block",
        AnchorStart = "anchor_start",
        AnchorEnd = "anchor_end",
        /// Whether a comment thread is closed.
        Resolved = "resolved",
        /// A comment's list of replies, the opening one first, each keyed by
        /// [`ReplyKey`].
        Replies = "replies",
        /// A suggestion's author, by display name and by id.
        Author = "author",
        User = "user_id",
    }
}

ambre_core::crdt_names! {
    /// The kinds an annotation entry declares under [`AnnotKey::Kind`], in one
    /// field of one type (`PROSE-031`).
    pub(crate) enum AnnotKind {
        Comment = "comment",
        Footnote = "footnote",
        Suggestion = "suggestion",
    }
}

/// The kind `entry` declares, or `None` for a word this build does not know.
#[must_use]
pub(crate) fn kind_of(entry: &Fields<AnnotKey>) -> Option<AnnotKind> {
    AnnotKind::parse(&read_string(entry, AnnotKey::Kind)?)
}

ambre_core::crdt_names! {
    /// The keys of one reply of a comment.
    pub(crate) enum ReplyKey: FieldKey {
        Id = "id",
        Author = "author",
        User = "user_id",
        Created = "created_at",
        /// When its author last corrected it, absent until then
        /// (`PROSE-FEAT-514`).
        Edited = "edited_at",
        /// The reply's body, a text container.
        Text = "text",
    }
}
