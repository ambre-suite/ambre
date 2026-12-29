//! The context of the walk and the blocks it writes: bands, notes, comments,
//! paragraphs, lists and tables.

use std::collections::{BTreeMap, BTreeSet};

use ambre_core::Payload;

use crate::model::{
    Block, Comment, CommentState, ListInstance, ListKind, ListMembership, Note, NoteKind,
    Paragraph, ParagraphRole, RowRole, Table, VerticalMerge, WordId,
};
use crate::opc::{PackageWriter, PartBytes, PartName, RelId, RelKind, RelTarget};
use crate::rel;
use crate::write::inlines::date_attrs;
use crate::write::package::{namespaces, part};
use crate::write::styles::{fallback_style, role_id};
use crate::write::values::{hex, initials, paragraph_id, twips};
use crate::xml::XmlWriter;

/// The writer's state across the parts of one package.
pub(super) struct Context {
    pub(super) package: PackageWriter,
    /// The part whose relationships a hyperlink or a picture joins.
    pub(super) source: PartName,
    pub(super) images: u32,
    /// The paragraph ids handed out, for `w14:paraId`.
    pub(super) paragraphs: u32,
    /// The kind of each level of each list, as its paragraphs first gave it.
    pub(super) lists: BTreeMap<WordId<ListInstance>, ListLevels>,
    /// The settings of the section the next paragraph ends.
    pub(super) closing: Option<crate::write::sections::Settings>,
    /// The ids the styles of the document hold, which a role style yields.
    pub(super) taken: BTreeSet<String>,
}

/// The kind and the marker of each of the nine levels of a list, as its
/// paragraphs first gave them.
pub(super) type ListLevels = [Option<(ListKind, Option<crate::model::MarkerText>)>; 9];

impl Context {
    pub(super) fn relate_part(
        &mut self,
        kind: RelKind,
        name: &str,
        content_type: &str,
        bytes: Payload<PartBytes>,
    ) {
        let name = part(name);
        let main = part("word/document.xml");
        self.package
            .relate(&main, kind, RelTarget::Part(name.clone()));
        self.package.part(name, Some(content_type), bytes);
    }

    pub(super) fn band(
        &mut self,
        kind: RelKind,
        file: &str,
        content_type: &str,
        blocks: &[Block],
    ) -> RelId {
        let name = part(&format!("word/{file}"));
        let outer = std::mem::replace(&mut self.source, name.clone());
        let mut xml = XmlWriter::new();
        let root = if kind == rel::HEADER {
            "w:hdr"
        } else {
            "w:ftr"
        };
        xml.open(root, &namespaces());
        self.blocks(&mut xml, blocks);
        xml.close(root);
        self.source = outer;
        let main = part("word/document.xml");
        let id = self
            .package
            .relate(&main, kind, RelTarget::Part(name.clone()));
        self.package.part(name, Some(content_type), xml.finish());
        id
    }

    pub(super) fn notes(&mut self, kind: NoteKind, notes: &[Note]) -> Payload<PartBytes> {
        let (root, element, file, reference) = match kind {
            NoteKind::Footnote => (
                "w:footnotes",
                "w:footnote",
                "word/footnotes.xml",
                "w:footnoteRef",
            ),
            NoteKind::Endnote => (
                "w:endnotes",
                "w:endnote",
                "word/endnotes.xml",
                "w:endnoteRef",
            ),
        };
        let outer = std::mem::replace(&mut self.source, part(file));
        let mut xml = XmlWriter::new();
        xml.open(root, &namespaces());
        // The two separator notes Word draws above the notes, which
        // `settings.xml` names.
        for (id, separator) in [("-1", "separator"), ("0", "continuationSeparator")] {
            xml.open(element, &[("w:type", separator), ("w:id", id)]);
            xml.open("w:p", &[]);
            xml.open("w:r", &[]);
            xml.empty(&format!("w:{separator}"), &[]);
            xml.close("w:r");
            xml.close("w:p");
            xml.close(element);
        }
        let style = match kind {
            NoteKind::Footnote => ("FootnoteReference", "FootnoteText"),
            NoteKind::Endnote => ("EndnoteReference", "EndnoteText"),
        };
        for note in notes {
            let id = note.id.get().to_string();
            xml.open(element, &[("w:id", &id)]);
            // The number of the note opens its first paragraph, as Word
            // writes it; the reader skips it.
            let mark = |xml: &mut XmlWriter| {
                xml.open("w:r", &[]);
                xml.open("w:rPr", &[]);
                xml.empty("w:rStyle", &[("w:val", style.0)]);
                xml.close("w:rPr");
                xml.empty(reference, &[]);
                xml.close("w:r");
            };
            self.blocks_with_mark(&mut xml, &note.blocks, Some(style.1), &mark);
            xml.close(element);
        }
        xml.close(root);
        self.source = outer;
        xml.finish()
    }

    pub(super) fn comments(
        &mut self,
        comments: &[Comment],
    ) -> (Payload<PartBytes>, Payload<PartBytes>) {
        let outer = std::mem::replace(&mut self.source, part("word/comments.xml"));
        let mut xml = XmlWriter::new();
        xml.open("w:comments", &namespaces());
        // The paragraph id of each comment's last paragraph, which the
        // extended part keys a reply's parent and a thread's state by.
        let mut last_paragraph = BTreeMap::new();
        for comment in comments {
            let id = comment.id.get().to_string();
            let dates = date_attrs(comment.date);
            let initials = initials(&comment.author);
            let mut attrs = vec![
                ("w:id", id.as_str()),
                ("w:author", comment.author.as_str()),
                ("w:initials", initials.as_str()),
            ];
            attrs.extend(dates.iter().map(|(k, v)| (*k, v.as_str())));
            xml.open("w:comment", &attrs);
            let paragraphs: Vec<Block> = if comment.paragraphs.is_empty() {
                vec![Block::Paragraph(Paragraph::default())]
            } else {
                comment
                    .paragraphs
                    .iter()
                    .cloned()
                    .map(Block::Paragraph)
                    .collect()
            };
            let mark = |xml: &mut XmlWriter| {
                xml.open("w:r", &[]);
                xml.open("w:rPr", &[]);
                xml.empty("w:rStyle", &[("w:val", "CommentReference")]);
                xml.close("w:rPr");
                xml.empty("w:annotationRef", &[]);
                xml.close("w:r");
            };
            self.blocks_with_mark(&mut xml, &paragraphs, Some("CommentText"), &mark);
            last_paragraph.insert(comment.id, self.paragraphs);
            xml.close("w:comment");
        }
        xml.close("w:comments");
        self.source = outer;

        let mut extended = XmlWriter::new();
        extended.open("w15:commentsEx", &namespaces());
        for comment in comments {
            let Some(paragraph) = last_paragraph.get(&comment.id) else {
                continue;
            };
            let paragraph = paragraph_id(*paragraph);
            let parent = comment
                .parent
                .and_then(|parent| last_paragraph.get(&parent))
                .map(|p| paragraph_id(*p));
            let done = match comment.state {
                CommentState::Open => "0",
                CommentState::Resolved => "1",
            };
            let mut attrs = vec![("w15:paraId", paragraph.as_str())];
            if let Some(parent) = &parent {
                attrs.push(("w15:paraIdParent", parent));
            }
            attrs.push(("w15:done", done));
            extended.empty("w15:commentEx", &attrs);
        }
        extended.close("w15:commentsEx");
        (xml.finish(), extended.finish())
    }

    pub(super) fn blocks(&mut self, xml: &mut XmlWriter, blocks: &[Block]) {
        self.blocks_with_mark(xml, blocks, None, &|_: &mut XmlWriter| {});
    }

    /// Write `blocks`, the first paragraph opening on `mark` and each
    /// paragraph of the default role taking `style`.
    fn blocks_with_mark(
        &mut self,
        xml: &mut XmlWriter,
        blocks: &[Block],
        style: Option<&str>,
        mark: &dyn Fn(&mut XmlWriter),
    ) {
        let mut first = true;
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    let opening: &dyn Fn(&mut XmlWriter) = if first { mark } else { &|_| {} };
                    self.paragraph(xml, paragraph, style, opening);
                }
                Block::Table(table) => self.table(xml, table),
            }
            first = false;
        }
    }

    fn paragraph(
        &mut self,
        xml: &mut XmlWriter,
        paragraph: &Paragraph,
        default_style: Option<&str>,
        mark: &dyn Fn(&mut XmlWriter),
    ) {
        // Word frames the letter of a drop cap in a paragraph of its own,
        // ahead of the paragraph of the rest.
        if let Some(framed) = crate::drop_cap::framed(paragraph) {
            // The paragraph of the rest ends the section, never the letter.
            let closing = self.closing.take();
            self.paragraph(xml, &framed.letter, default_style, mark);
            self.closing = closing;
            self.paragraph(xml, &framed.rest, default_style, &|_| {});
            return;
        }
        let closing = self.closing.take();
        self.paragraphs += 1;
        let id = paragraph_id(self.paragraphs);
        xml.open("w:p", &[("w14:paraId", &id), ("w14:textId", &id)]);
        // The style the file named wins over the style of the role, so a
        // style of the file reaches its paragraphs again.
        let named = paragraph
            .style
            .as_ref()
            .map(|style| style.as_str().to_owned());
        // A heading under a style of the file says its level itself. That
        // style may name no level, and the role would read back as body text.
        let outline = match paragraph.role {
            ParagraphRole::Heading(level) if named.is_some() => Some(level.get() - 1),
            _ => None,
        };
        let style = named.or_else(|| {
            fallback_style(paragraph.role, default_style).map(|id| role_id(&id, &self.taken))
        });
        // The paragraph's own spacing and indents. Its alignment is the
        // paragraph's own field, which the reader fills and `format` leaves
        // empty.
        let align = paragraph.align;
        let format = crate::word_style::ParagraphFormat {
            align: None,
            ..paragraph.format
        };
        let formatted = format != crate::word_style::ParagraphFormat::default();
        let marked = paragraph.mark != crate::model::RunFormat::default();
        if style.is_some()
            || paragraph.list.is_some()
            || align.is_some()
            || !paragraph.tabs.is_empty()
            || formatted
            || marked
            || paragraph.drop_cap.is_some()
            || closing.is_some()
        {
            xml.open("w:pPr", &[]);
            if let Some(style) = &style {
                xml.empty("w:pStyle", &[("w:val", style)]);
            }
            super::styles::keeps(xml, &format);
            // The schema orders `w:framePr` after the keeps and before the
            // widow control.
            if let Some(cap) = &paragraph.drop_cap {
                write_frame(xml, cap);
            }
            super::styles::widow_control(xml, &format);
            if let Some(list) = &paragraph.list {
                self.list(xml, list);
            }
            // The schema orders `w:tabs` after the numbering and before the
            // spacing, the indents and the alignment.
            write_tabs(xml, &paragraph.tabs);
            super::styles::spacing_and_indent(xml, &format);
            if let Some(align) = align {
                xml.empty("w:jc", &[("w:val", super::styles::alignment_value(align))]);
            }
            if let Some(outline) = outline {
                xml.empty("w:outlineLvl", &[("w:val", &outline.to_string())]);
            }
            // The look of the paragraph mark, which sizes an empty line
            // (`ambre-spec-prose-import-export.md section 3`). The schema orders it
            // last, with the settings of the section after it.
            if marked {
                super::inlines::run_properties(xml, &paragraph.mark, None);
            }
            if let Some(settings) = closing {
                settings.write(xml);
            }
            xml.close("w:pPr");
        }
        mark(xml);
        for inline in &paragraph.inlines {
            self.inline(xml, inline);
        }
        xml.close("w:p");
    }

    fn list(&mut self, xml: &mut XmlWriter, list: &ListMembership) {
        let levels = self.lists.entry(list.list).or_default();
        if let Some(slot) = levels.get_mut(usize::from(list.level.get())) {
            slot.get_or_insert((list.kind, list.marker));
        }
        xml.open("w:numPr", &[]);
        xml.empty("w:ilvl", &[("w:val", &list.level.get().to_string())]);
        xml.empty("w:numId", &[("w:val", &list.list.get().to_string())]);
        xml.close("w:numPr");
    }

    fn table(&mut self, xml: &mut XmlWriter, table: &Table) {
        xml.open("w:tbl", &[]);
        xml.open("w:tblPr", &[]);
        // A table of no lines names no style, which reads back as one.
        if table.rules == crate::model::TableRules::Drawn {
            xml.empty("w:tblStyle", &[("w:val", "TableGrid")]);
        }
        xml.empty("w:tblW", &[("w:w", "0"), ("w:type", "auto")]);
        match table.place {
            crate::model::TablePlace::Left => {}
            crate::model::TablePlace::Centre => xml.empty("w:jc", &[("w:val", "center")]),
            crate::model::TablePlace::Right => xml.empty("w:jc", &[("w:val", "right")]),
        }
        xml.close("w:tblPr");
        xml.open("w:tblGrid", &[]);
        for column in &table.columns {
            xml.empty("w:gridCol", &[("w:w", &twips(*column))]);
        }
        xml.close("w:tblGrid");
        for row in &table.rows {
            xml.open("w:tr", &[]);
            let whole = row.cant_split == crate::model::RowSplit::Whole;
            if row.role == RowRole::Header || row.min_height.is_some() || whole {
                xml.open("w:trPr", &[]);
                if whole {
                    xml.empty("w:cantSplit", &[]);
                }
                if let Some(height) = row.min_height {
                    xml.empty(
                        "w:trHeight",
                        &[("w:val", &twips(height)), ("w:hRule", "atLeast")],
                    );
                }
                if row.role == RowRole::Header {
                    xml.empty("w:tblHeader", &[]);
                }
                xml.close("w:trPr");
            }
            // A row holds at least one cell, as Word requires.
            let empty = [crate::model::TableCell::default()];
            let cells = if row.cells.is_empty() {
                &empty[..]
            } else {
                &row.cells[..]
            };
            for cell in cells {
                xml.open("w:tc", &[]);
                let span = cell.span.get();
                if span > 1
                    || cell.merge != VerticalMerge::None
                    || cell.fill.is_some()
                    || cell.border.is_some()
                {
                    xml.open("w:tcPr", &[]);
                    if span > 1 {
                        xml.empty("w:gridSpan", &[("w:val", &span.to_string())]);
                    }
                    match cell.merge {
                        VerticalMerge::None => {}
                        VerticalMerge::Restart => xml.empty("w:vMerge", &[("w:val", "restart")]),
                        VerticalMerge::Continue => xml.empty("w:vMerge", &[]),
                    }
                    if let Some(border) = cell.border {
                        xml.open("w:tcBorders", &[]);
                        for (name, edge) in ["w:top", "w:left", "w:bottom", "w:right"]
                            .into_iter()
                            .zip(border.edges())
                        {
                            edge_element(xml, name, edge);
                        }
                        xml.close("w:tcBorders");
                    }
                    if let Some(fill) = cell.fill {
                        xml.empty(
                            "w:shd",
                            &[
                                ("w:val", "clear"),
                                ("w:color", "auto"),
                                ("w:fill", &hex(fill)),
                            ],
                        );
                    }
                    xml.close("w:tcPr");
                }
                self.blocks(xml, &cell.blocks);
                // A cell ends on a paragraph, as Word requires.
                if !matches!(cell.blocks.last(), Some(Block::Paragraph(_))) {
                    self.paragraph(xml, &Paragraph::default(), None, &|_| {});
                }
                xml.close("w:tc");
            }
            xml.close("w:tr");
        }
        xml.close("w:tbl");
    }
}

/// The `w:tabs` of a paragraph's stops, none when it holds none
/// (`features/ambre-spec-prose-tabs.md section 3`).
fn write_tabs(xml: &mut XmlWriter, tabs: &[crate::model::TabStop]) {
    use crate::model::{TabAlignment, TabLeader};
    if tabs.is_empty() {
        return;
    }
    xml.open("w:tabs", &[]);
    for stop in tabs {
        let val = match stop.alignment {
            TabAlignment::Left => "left",
            TabAlignment::Center => "center",
            TabAlignment::Right => "right",
            TabAlignment::Decimal => "decimal",
        };
        let position = stop.key().to_string();
        let mut attrs = vec![("w:val", val), ("w:pos", position.as_str())];
        let leader = match stop.leader {
            TabLeader::None => None,
            TabLeader::Dotted => Some("dot"),
            TabLeader::Dashed => Some("hyphen"),
            TabLeader::Line => Some("underscore"),
        };
        attrs.extend(leader.map(|leader| ("w:leader", leader)));
        xml.empty("w:tab", &attrs);
    }
    xml.close("w:tabs");
}

/// One edge of `w:tcBorders`: its line, its width in eighths of a point and
/// its colour, or `nil` for an edge that draws nothing. Word draws a medium
/// and a thick line as a single line of their width.
fn edge_element(xml: &mut XmlWriter, name: &str, edge: Option<crate::model::CellEdge>) {
    let Some(edge) = edge else {
        xml.empty(name, &[("w:val", "nil")]);
        return;
    };
    let val = match edge.line {
        ambre_core::BorderLine::Solid
        | ambre_core::BorderLine::Medium
        | ambre_core::BorderLine::Thick => "single",
        ambre_core::BorderLine::Dashed => "dashed",
        ambre_core::BorderLine::Dotted => "dotted",
        ambre_core::BorderLine::Double => "double",
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a border width in eighths of a point fits"
    )]
    let eighths = (edge.width.get() * 8.0).round() as i64;
    let color = edge.color.map_or_else(|| "auto".to_owned(), hex);
    xml.empty(
        name,
        &[
            ("w:val", val),
            ("w:sz", &eighths.to_string()),
            ("w:space", "0"),
            ("w:color", &color),
        ],
    );
}

/// The `w:framePr` of the letter of a drop cap
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
fn write_frame(xml: &mut XmlWriter, cap: &crate::model::DropCap) {
    let place = match cap.position {
        crate::model::DropCapPosition::Dropped => "drop",
        crate::model::DropCapPosition::InMargin => "margin",
    };
    let lines = cap.lines.get().to_string();
    let space = twips(cap.distance);
    xml.empty(
        "w:framePr",
        &[
            ("w:dropCap", place),
            ("w:lines", &lines),
            ("w:hSpace", &space),
            ("w:wrap", "around"),
            ("w:vAnchor", "text"),
            ("w:hAnchor", "text"),
        ],
    );
}
