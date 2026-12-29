//! The writer and its walk of the blocks: paragraphs, lists and tables.

use ambre_core::Payload;
use ambre_docx::WordConstruct;
use ambre_docx::model::{
    Block, BreakKind, DropCap, DropCapPosition, Inline, ListKind, Paragraph, ParagraphRole,
    Revision, RowRole, Table, VerticalMerge, WordDocument, WordId,
};
use ambre_docx::report::{Outcome, WordReport};
use ambre_opc::PartBytes;

use crate::write::inlines::TextState;
use crate::write::parts::HEADINGS;
use crate::write::styles::{CellLook, ParagraphStyle, Styles, TableStyles};
use crate::xml::XmlWriter;

/// The walk of one part: its blocks into XML, its automatic styles beside.
pub(super) struct Writer<'a> {
    pub(super) document: &'a WordDocument,
    pub(super) out: String,
    /// The changed regions, written into `text:tracked-changes`.
    pub(super) regions: String,
    pub(super) styles: Styles,
    /// The insertion whose region is open: its Word id and its region name.
    pub(super) insertion: Option<(WordId<ambre_docx::model::RevisionMarker>, String)>,
    pub(super) next_region: usize,
    /// The notes written so far, for their citations.
    pub(super) next_note: (usize, usize),
    pub(super) pictures: Vec<(String, &'static str, Payload<PartBytes>)>,
    /// Each list written, with the Word list it holds and its `xml:id`.
    lists: Vec<(WordId<ambre_docx::model::ListInstance>, String)>,
    /// The section the next paragraph or table starts.
    pub(super) opening: Option<crate::write::sections::Opening>,
    /// What the format holds no place for, written as the nearest thing it
    /// holds.
    pub(super) report: WordReport,
}

impl<'a> Writer<'a> {
    pub(super) fn new(
        document: &'a WordDocument,
        paragraph_prefix: &'static str,
        text_prefix: &'static str,
    ) -> Self {
        Self {
            document,
            out: String::new(),
            regions: String::new(),
            styles: Styles {
                paragraph_prefix,
                text_prefix,
                paragraphs: Vec::new(),
                texts: Vec::new(),
                frames: Vec::new(),
                lists: Vec::new(),
                tables: Vec::new(),
            },
            insertion: None,
            next_region: 0,
            next_note: (0, 0),
            pictures: Vec::new(),
            lists: Vec::new(),
            opening: None,
            report: WordReport::default(),
        }
    }

    pub(super) fn emit(&mut self, xml: XmlWriter) {
        self.out.push_str(&xml.into_string());
    }

    pub(super) fn blocks(&mut self, blocks: &[Block]) {
        let mut at = 0;
        while let Some(block) = blocks.get(at) {
            match block {
                Block::Paragraph(paragraph) if paragraph.list.is_some() => {
                    let end = blocks
                        .get(at..)
                        .unwrap_or_default()
                        .iter()
                        .position(|b| match b {
                            Block::Paragraph(p) => {
                                p.list.map(|l| l.list) != paragraph.list.map(|l| l.list)
                            }
                            Block::Table(_) => true,
                        })
                        .map_or(blocks.len(), |n| at + n);
                    self.list(blocks.get(at..end).unwrap_or_default());
                    at = end;
                    continue;
                }
                Block::Paragraph(paragraph) => self.paragraph(paragraph),
                Block::Table(table) => self.table(table),
            }
            at += 1;
        }
    }

    /// One run of paragraphs of one list, nested by their levels.
    fn list(&mut self, items: &[Block]) {
        let paragraphs: Vec<&Paragraph> = items
            .iter()
            .filter_map(|b| match b {
                Block::Paragraph(p) => Some(p),
                Block::Table(_) => None,
            })
            .collect();
        let Some(first) = paragraphs.first().and_then(|p| p.list) else {
            return;
        };
        let mut levels: Vec<Option<(ListKind, Option<ambre_docx::model::MarkerText>)>> =
            vec![None; 9];
        for membership in paragraphs.iter().filter_map(|p| p.list) {
            if let Some(slot) = levels.get_mut(usize::from(membership.level.get())) {
                slot.get_or_insert((membership.kind, membership.marker));
            }
        }
        // Each list carries an id, so a later list of the same Word list
        // continues it by name, whatever came between.
        self.styles.lists.push(levels);
        let style = format!("L{}", self.styles.lists.len());
        let xml_id = format!("list{}", self.styles.lists.len());
        let continued = self
            .lists
            .iter()
            .rev()
            .find(|(list, _)| *list == first.list)
            .map(|(_, name)| name.clone());
        self.lists.push((first.list, xml_id.clone()));
        let mut depth = 0_usize;
        for paragraph in paragraphs {
            let target = paragraph.list.map_or(1, |l| usize::from(l.level.get()) + 1);
            let mut xml = XmlWriter::fragment();
            if depth == 0 {
                let mut attrs = vec![
                    ("text:style-name", style.as_str()),
                    ("xml:id", xml_id.as_str()),
                ];
                if let Some(name) = &continued {
                    attrs.push(("text:continue-list", name));
                }
                xml.open("text:list", &attrs);
                xml.open("text:list-item", &[]);
                depth = 1;
            } else if target <= depth {
                while depth > target {
                    xml.close("text:list-item");
                    xml.close("text:list");
                    depth -= 1;
                }
                xml.close("text:list-item");
                xml.open("text:list-item", &[]);
            }
            while depth < target {
                xml.open("text:list", &[]);
                xml.open("text:list-item", &[]);
                depth += 1;
            }
            self.emit(xml);
            self.paragraph(paragraph);
        }
        let mut xml = XmlWriter::fragment();
        while depth > 0 {
            xml.close("text:list-item");
            xml.close("text:list");
            depth -= 1;
        }
        self.emit(xml);
    }

    /// One paragraph. A page or a column break inside it splits it, and the
    /// paragraph after the break starts on the new page.
    pub(super) fn paragraph(&mut self, paragraph: &Paragraph) {
        let role = match paragraph.role {
            ParagraphRole::Body => "Standard",
            ParagraphRole::Heading(depth) => HEADINGS
                .get(usize::from(depth.get()).saturating_sub(1))
                .copied()
                .unwrap_or("Heading"),
            ParagraphRole::Title => "Title",
            ParagraphRole::Quote => "Quotations",
            ParagraphRole::Code => "Preformatted_20_Text",
        };
        // The file's own style wins over the style of the role, so a style
        // of the file reaches its paragraphs again.
        let parent = paragraph.style.as_ref().map_or_else(
            || role.to_owned(),
            |style| super::styles::odf_name(style.as_str()).into_owned(),
        );
        let mut pieces: Vec<(Option<BreakKind>, &[Inline])> = Vec::new();
        let mut before = None;
        let mut start = 0;
        for (at, inline) in paragraph.inlines.iter().enumerate() {
            if let Inline::Break(kind @ (BreakKind::Page | BreakKind::Column)) = inline {
                pieces.push((before, paragraph.inlines.get(start..at).unwrap_or_default()));
                before = Some(*kind);
                start = at + 1;
            }
        }
        pieces.push((before, paragraph.inlines.get(start..).unwrap_or_default()));
        // A break that opens the paragraph moves onto it, with no empty
        // paragraph before it.
        if pieces.len() > 1 && pieces.first().is_some_and(|(_, p)| p.is_empty()) {
            pieces.remove(0);
        }
        // OpenDocument draws a letter inside the text alone: a letter in the
        // margin leaves as a dropped one.
        let drop_cap = paragraph.drop_cap.clone().map(|cap| {
            if cap.position == DropCapPosition::InMargin {
                self.report
                    .record(WordConstruct::DropCap, Outcome::Approximated);
            }
            DropCap {
                position: DropCapPosition::Dropped,
                ..cap
            }
        });
        for (at, (before, inlines)) in pieces.into_iter().enumerate() {
            let style = self.styles.paragraph(ParagraphStyle {
                parent: parent.clone(),
                format: super::styles::with_spaces(
                    self.document,
                    Some(&parent),
                    &ambre_docx::model::ParagraphFormat {
                        align: paragraph.align,
                        ..paragraph.format
                    },
                ),
                tabs: paragraph.tabs.clone(),
                // The letter opens the first piece alone.
                drop_cap: drop_cap.clone().filter(|_| at == 0),
                before,
                opening: self.opening.take(),
            });
            let mut xml = XmlWriter::fragment();
            match paragraph.role {
                ParagraphRole::Heading(depth) => {
                    let level = depth.get().to_string();
                    xml.open(
                        "text:h",
                        &[("text:style-name", &style), ("text:outline-level", &level)],
                    );
                }
                _ => xml.open("text:p", &[("text:style-name", &style)]),
            }
            self.emit(xml);
            let mut text = TextState { space: true };
            self.inlines(inlines, &mut text);
            let mut xml = XmlWriter::fragment();
            xml.close(if matches!(paragraph.role, ParagraphRole::Heading(_)) {
                "text:h"
            } else {
                "text:p"
            });
            self.emit(xml);
        }
    }

    fn table(&mut self, table: &Table) {
        self.close_insertion();
        // A cell of no border of its own, in a table that draws its lines,
        // takes the thin line of a Word grid. It reads back as such.
        let ruled = table.rules == ambre_docx::model::TableRules::Drawn;
        let grid = ambre_docx::model::CellBorder::uniform(ambre_docx::model::CellEdge {
            width: ambre_core::PrintLength::new(0.5),
            line: ambre_core::BorderLine::Solid,
            color: None,
        });
        let look_of = |cell: &ambre_docx::model::TableCell| CellLook {
            fill: cell.fill,
            border: cell.border.or(ruled.then_some(grid)),
        };
        let mut looks: Vec<CellLook> = Vec::new();
        for look in table.rows.iter().flat_map(|r| &r.cells).map(look_of) {
            if look
                != (CellLook {
                    fill: None,
                    border: None,
                })
                && !looks.contains(&look)
            {
                looks.push(look);
            }
        }
        // Each height a row keeps at least is one row style
        // (`ambre-spec-prose-table-configuration.md section 3`).
        let mut heights = Vec::new();
        for height in table.rows.iter().filter_map(|row| row.min_height) {
            if !heights.contains(&height) {
                heights.push(height);
            }
        }
        let opening = self.opening.take();
        let opens = opening.is_some();
        self.styles.tables.push(TableStyles {
            opening,
            place: table.place,
            columns: table.columns.clone(),
            heights: heights.clone(),
            looks: looks.clone(),
        });
        let name = format!("Table{}", self.styles.tables.len());
        let mut xml = XmlWriter::fragment();
        let mut attrs = vec![("table:name", name.as_str())];
        let placed =
            table.place != ambre_docx::model::TablePlace::Left && !table.columns.is_empty();
        if placed || opens {
            attrs.push(("table:style-name", name.as_str()));
        }
        xml.open("table:table", &attrs);
        if table.columns.is_empty() {
            let count = table
                .rows
                .iter()
                .map(|row| {
                    row.cells
                        .iter()
                        .map(|c| usize::from(c.span.get()))
                        .sum::<usize>()
                })
                .max()
                .unwrap_or(1)
                .max(1)
                .to_string();
            xml.empty(
                "table:table-column",
                &[("table:number-columns-repeated", &count)],
            );
        }
        for column in 0..table.columns.len() {
            let style = format!("{name}.C{}", column + 1);
            xml.empty("table:table-column", &[("table:style-name", &style)]);
        }
        self.emit(xml);
        // The header rows lead the table, as ODF requires. A header row
        // below a body row is written as a body row.
        let headers = table
            .rows
            .iter()
            .take_while(|row| row.role == RowRole::Header)
            .count();
        for (at, row) in table.rows.iter().enumerate() {
            if at == 0 && headers > 0 {
                let mut xml = XmlWriter::fragment();
                xml.open("table:table-header-rows", &[]);
                self.emit(xml);
            }
            let mut xml = XmlWriter::fragment();
            let row_style = row
                .min_height
                .and_then(|height| heights.iter().position(|held| *held == height))
                .map(|at| format!("{name}.R{}", at + 1));
            match &row_style {
                Some(style) => xml.open("table:table-row", &[("table:style-name", style)]),
                None => xml.open("table:table-row", &[]),
            }
            self.emit(xml);
            let mut column = 0_usize;
            for cell in &row.cells {
                let span = usize::from(cell.span.get());
                let look = looks.iter().position(|held| *held == look_of(cell));
                let mut xml = XmlWriter::fragment();
                if cell.merge == VerticalMerge::Continue {
                    for _ in 0..span {
                        xml.empty("table:covered-table-cell", &[]);
                    }
                    self.emit(xml);
                    column += span;
                    continue;
                }
                let span_text = span.to_string();
                let rows = 1 + merged_below(table, at, column);
                let rows_text = rows.to_string();
                let look_name = look.map(|at| format!("{name}.S{}", at + 1));
                let mut attrs: Vec<(&str, &str)> = vec![("office:value-type", "string")];
                if let Some(look_name) = &look_name {
                    attrs.push(("table:style-name", look_name));
                }
                if span > 1 {
                    attrs.push(("table:number-columns-spanned", &span_text));
                }
                if rows > 1 {
                    attrs.push(("table:number-rows-spanned", &rows_text));
                }
                xml.open("table:table-cell", &attrs);
                self.emit(xml);
                self.blocks(&cell.blocks);
                self.close_insertion();
                let mut xml = XmlWriter::fragment();
                xml.close("table:table-cell");
                for _ in 1..span {
                    xml.empty("table:covered-table-cell", &[]);
                }
                self.emit(xml);
                column += span;
            }
            let mut xml = XmlWriter::fragment();
            xml.close("table:table-row");
            if at + 1 == headers {
                xml.close("table:table-header-rows");
            }
            self.emit(xml);
        }
        let mut xml = XmlWriter::fragment();
        xml.close("table:table");
        self.emit(xml);
    }
}

/// How many rows below `row` continue the merge the cell at grid column
/// `column` opens.
fn merged_below(table: &Table, row: usize, column: usize) -> usize {
    let mut count = 0;
    for below in table.rows.iter().skip(row + 1) {
        let mut at = 0_usize;
        let continues = below.cells.iter().any(|cell| {
            let here = at;
            at += usize::from(cell.span.get());
            here == column && cell.merge == VerticalMerge::Continue
        });
        if !continues {
            break;
        }
        count += 1;
    }
    count
}

pub(super) fn same_deletion(inline: &Inline, revision: Option<&Revision>) -> bool {
    match inline {
        Inline::Run(run) => run.revision.as_ref() == revision,
        _ => false,
    }
}
