//! The blocks of a part: paragraphs, their roles and styles, lists and
//! tables.

use ambre_core::{Bounded, PrintLength};

use crate::DocxError;
use crate::construct::WordConstruct;
use crate::model::{
    Alignment, Block, GridSpan, Inline, ListDepth, ListKind, ListMembership, Paragraph,
    ParagraphRole, RowRole, Table, TableCell, TableRow, VerticalMerge, WordId,
};
use crate::opc::Package;
use crate::read::package::PartContext;
use crate::read::state::{Exactness, InlineState, ListLevel, Reader, StyleDef};
use crate::read::values::{
    alignment, alternate, decimal_id, heading_from_outline, hex_color, on_off, twips,
    unwrap_content,
};
use crate::report::Outcome;
use crate::xml::{Element, Ns};

impl Reader {
    /// The blocks under `parent`: a body, a cell, a note, a band or a
    /// comment.
    pub(super) fn blocks(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        parent: &Element,
    ) -> Result<Vec<Block>, DocxError> {
        let mut out = Vec::new();
        self.blocks_into(package, context, parent, &mut out)?;
        Ok(out)
    }

    fn blocks_into(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        parent: &Element,
        out: &mut Vec<Block>,
    ) -> Result<(), DocxError> {
        for element in parent.elements() {
            if element.ns != Ns::W {
                if element.is(Ns::Mc, "AlternateContent") {
                    if let Some(branch) = alternate(element) {
                        self.blocks_into(package, context, branch, out)?;
                    }
                } else if element.ns == Ns::Math {
                    self.report
                        .record(WordConstruct::Equation, Outcome::Dropped);
                }
                continue;
            }
            match element.name() {
                "p" => {
                    let paragraph = self.paragraph(package, context, element)?;
                    out.push(Block::Paragraph(paragraph));
                }
                "tbl" => {
                    let table = self.table(package, context, element)?;
                    out.push(Block::Table(table));
                }
                "sdt" => {
                    self.report
                        .record(WordConstruct::ContentControl, Outcome::Approximated);
                    if let Some(content) = element.child(Ns::W, "sdtContent") {
                        self.blocks_into(package, context, content, out)?;
                    }
                }
                "customXml" => self.blocks_into(package, context, element, out)?,
                "altChunk" => self
                    .report
                    .record(WordConstruct::ImportedChunk, Outcome::Dropped),
                "bookmarkStart" => self.bookmark(element),
                "commentRangeStart" => {
                    if let Some(id) = element.w_attr("id").and_then(decimal_id) {
                        let id = WordId::new(id);
                        self.comments_started.insert(id);
                        self.pending_starts.push(Inline::CommentStart(id));
                    }
                }
                "commentRangeEnd" => {
                    if let Some(id) = element.w_attr("id").and_then(decimal_id) {
                        let end = Inline::CommentEnd(WordId::new(id));
                        match out.last_mut() {
                            Some(Block::Paragraph(paragraph)) => paragraph.inlines.push(end),
                            _ => self.pending_starts.push(end),
                        }
                    }
                }
                "sectPr" | "bookmarkEnd" | "proofErr" | "permStart" | "permEnd"
                | "moveFromRangeStart" | "moveFromRangeEnd" | "moveToRangeStart"
                | "moveToRangeEnd" | "tblPr" | "tblGrid" | "tcPr" | "trPr" | "footnoteRef" => {}
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                    self.blocks_into(package, context, element, out)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn bookmark(&mut self, element: &Element) {
        // Word writes hidden bookmarks, `_GoBack` and `_Toc...`, which no
        // user named.
        if !element
            .w_attr("name")
            .is_some_and(|name| name.starts_with('_'))
        {
            self.report
                .record(WordConstruct::Bookmark, Outcome::Dropped);
        }
    }

    fn paragraph(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        element: &Element,
    ) -> Result<Paragraph, DocxError> {
        let mut paragraph = Paragraph {
            inlines: std::mem::take(&mut self.pending_starts),
            ..Paragraph::default()
        };
        let properties = element.child(Ns::W, "pPr");
        let style = properties
            .and_then(|p| p.child(Ns::W, "pStyle"))
            .and_then(|s| s.w_attr("val"));
        paragraph.role = self.role(style, properties);
        paragraph.style = style
            .filter(|id| !self.own.contains(*id))
            .map(|id| ambre_core::Redacted::new(id.to_owned()));
        let numbering = properties
            .and_then(|p| p.child(Ns::W, "numPr"))
            .map(|n| {
                (
                    n.child(Ns::W, "numId")
                        .and_then(|e| e.w_attr("val"))
                        .map(str::to_owned),
                    n.child(Ns::W, "ilvl")
                        .and_then(|e| e.w_attr("val"))
                        .map(str::to_owned),
                )
            })
            .or_else(|| self.style_numbering(style));
        paragraph.list = numbering.and_then(|(id, level)| self.list(id, level));
        paragraph.align = properties
            .and_then(|p| p.child(Ns::W, "jc"))
            .and_then(|jc| jc.w_attr("val"))
            .and_then(alignment)
            .or_else(|| self.style_alignment(style));
        let own = crate::read::tabs::read_tabs(properties);
        let chain = self.style_chain(style);
        paragraph.tabs = crate::read::tabs::merged(
            chain
                .iter()
                .rev()
                .map(|def| def.tabs.as_slice())
                .chain(std::iter::once(own.as_slice())),
        );
        if let Some(properties) = properties {
            if properties.child(Ns::W, "sectPr").is_some() {
                self.report
                    .record(WordConstruct::Section, Outcome::Approximated);
            }
            if properties.child(Ns::W, "pPrChange").is_some() {
                self.report
                    .record(WordConstruct::FormatChange, Outcome::Dropped);
            }
            let mark = properties.child(Ns::W, "rPr");
            if mark
                .is_some_and(|m| m.child(Ns::W, "ins").is_some() || m.child(Ns::W, "del").is_some())
            {
                self.report
                    .record(WordConstruct::ParagraphMarkChange, Outcome::Approximated);
            }
        }
        let mut state = InlineState { revision: None };
        self.inlines(
            package,
            context,
            element,
            &mut state,
            &mut paragraph.inlines,
        )?;
        Ok(paragraph)
    }

    fn role(&self, style: Option<&str>, properties: Option<&Element>) -> ParagraphRole {
        let direct = properties
            .and_then(|p| p.child(Ns::W, "outlineLvl"))
            .and_then(|o| o.w_attr("val"))
            .and_then(|v| v.parse::<u8>().ok());
        if let Some(level) = direct.and_then(heading_from_outline) {
            return level;
        }
        let mut seen = 0;
        let mut next = style.map(str::to_owned);
        while let Some(id) = next.take() {
            seen += 1;
            if seen > 16 {
                break;
            }
            let def = self.styles.get(&id);
            let name = def.map_or_else(|| id.to_ascii_lowercase(), |def| def.name.clone());
            if let Some(role) = ParagraphRole::from_style_name(&name) {
                return role;
            }
            if let Some(level) = def
                .and_then(|def| def.outline)
                .and_then(heading_from_outline)
            {
                return level;
            }
            next = def.and_then(|def| def.based_on.clone());
        }
        ParagraphRole::Body
    }

    pub(super) fn style_chain(&self, style: Option<&str>) -> Vec<&StyleDef> {
        let mut chain = Vec::new();
        let mut next = style;
        while let Some(def) = next.and_then(|id| self.styles.get(id)) {
            if chain.len() > 16 {
                break;
            }
            chain.push(def);
            next = def.based_on.as_deref();
        }
        chain
    }

    fn style_numbering(&self, style: Option<&str>) -> Option<(Option<String>, Option<String>)> {
        self.style_chain(style)
            .into_iter()
            .find_map(|def| def.numbering.clone())
    }

    fn style_alignment(&self, style: Option<&str>) -> Option<Alignment> {
        self.style_chain(style)
            .into_iter()
            .find_map(|def| def.align)
    }

    fn list(&mut self, id: Option<String>, level: Option<String>) -> Option<ListMembership> {
        let id = id?;
        let number: u32 = id.parse().ok()?;
        // `numId` 0 removes the numbering a style gives.
        if number == 0 {
            return None;
        }
        let depth = level.and_then(|l| l.parse::<i64>().ok()).unwrap_or(0);
        let level = Bounded::<ListDepth>::saturating_from(depth);
        let defined = self
            .numbering
            .get(&id)
            .and_then(|levels| levels.get(usize::from(level.get())).copied().flatten());
        let kind = match defined {
            // A level that shows nothing makes no list.
            Some(ListLevel { kind: None, .. }) => return None,
            Some(ListLevel {
                kind: Some(kind),
                exact,
            }) => {
                if exact == Exactness::Approximated {
                    self.report
                        .record(WordConstruct::ListFormat, Outcome::Approximated);
                }
                kind
            }
            None => {
                self.report
                    .record(WordConstruct::ListFormat, Outcome::Approximated);
                ListKind::Bullet
            }
        };
        Some(ListMembership {
            list: WordId::new(number),
            level,
            kind,
        })
    }

    fn table(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        element: &Element,
    ) -> Result<Table, DocxError> {
        self.report.record(WordConstruct::Table, Outcome::Carried);
        let columns = element
            .child(Ns::W, "tblGrid")
            .into_iter()
            .flat_map(Element::elements)
            .filter(|e| e.is(Ns::W, "gridCol"))
            .map(|col| twips(col.w_attr("w")).unwrap_or(PrintLength::ZERO))
            .collect();
        let mut rows = Vec::new();
        for row in unwrap_content(element, "tr") {
            let role = match row
                .child(Ns::W, "trPr")
                .and_then(|p| p.child(Ns::W, "tblHeader"))
            {
                Some(header) if on_off(header.w_attr("val")) => RowRole::Header,
                _ => RowRole::Body,
            };
            let mut cells = Vec::new();
            for cell in unwrap_content(row, "tc") {
                let properties = cell.child(Ns::W, "tcPr");
                let span = properties
                    .and_then(|p| p.child(Ns::W, "gridSpan"))
                    .and_then(|s| s.w_attr("val"))
                    .and_then(|v| v.parse::<i64>().ok())
                    .map_or(
                        Bounded::<GridSpan>::MIN,
                        Bounded::<GridSpan>::saturating_from,
                    );
                let merge = match properties.and_then(|p| p.child(Ns::W, "vMerge")) {
                    None => VerticalMerge::None,
                    Some(merge) if merge.w_attr("val") == Some("restart") => VerticalMerge::Restart,
                    Some(_) => VerticalMerge::Continue,
                };
                let fill = properties
                    .and_then(|p| p.child(Ns::W, "shd"))
                    .and_then(|s| s.w_attr("fill"))
                    .and_then(hex_color);
                let blocks = self.blocks(package, context, cell)?;
                cells.push(TableCell {
                    span,
                    merge,
                    fill,
                    blocks,
                });
            }
            rows.push(TableRow { role, cells });
        }
        Ok(Table { columns, rows })
    }
}
