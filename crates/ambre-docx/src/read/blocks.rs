//! The blocks of a part: paragraphs, their roles and styles, lists and
//! tables.

use ambre_core::{Bounded, Flag as _, PrintLength};

use crate::DocxError;
use crate::construct::WordConstruct;
use crate::model::{
    Alignment, Block, DropCap, DropCapLines, DropCapPosition, GridSpan, Inline, ListDepth,
    ListKind, ListMembership, Paragraph, ParagraphRole, RowRole, Table, TableCell, TableRow,
    TableRules, VerticalMerge, WordId,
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
        // The style of the paragraph last pushed, and its contextual spacing.
        let mut last_spacing: Option<(String, bool)> = None;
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
                    let mut paragraph = self.paragraph(package, context, element)?;
                    let spacing = Some(self.spacing_of(element));
                    // Contextual spacing: no space between two neighbours of
                    // one style, each on its own side (`ambre-spec-prose-import-export.md section 3`).
                    if let (Some(Block::Paragraph(previous)), Some((style, before)), Some(spaced)) =
                        (out.last_mut(), spacing.as_ref(), last_spacing.as_ref())
                        && spaced.0 == *style
                    {
                        if spaced.1 {
                            previous.format.space_after = Some(PrintLength::ZERO);
                        }
                        if *before {
                            paragraph.format.space_before = Some(PrintLength::ZERO);
                        }
                    }
                    last_spacing = spacing;
                    out.push(Block::Paragraph(paragraph));
                    continue;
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
        let listed = numbering.and_then(|(id, level)| self.list(id, level));
        paragraph.list = listed.map(|(membership, _)| membership);
        paragraph.align = properties
            .and_then(|p| p.child(Ns::W, "jc"))
            .and_then(|jc| jc.w_attr("val"))
            .and_then(alignment)
            .or_else(|| self.style_alignment(style));
        // The alignment is the paragraph's own field: `format` carries the
        // rest, so a written file reads back with one copy of it.
        paragraph.format = crate::word_style::ParagraphFormat {
            align: None,
            ..crate::read::styles::paragraph_format(properties)
        };
        // The list level's indents stand under the paragraph's own. Those
        // the writer gives a level of no indent of its own read as none, so a
        // written list reads back as it left.
        let depth = paragraph
            .list
            .map_or(0.0, |list| f32::from(list.level.get()));
        let written = |level: &ListLevel| {
            level.indent_left == Some(PrintLength::new(36.0 * (depth + 1.0)))
                && level.indent_first == Some(PrintLength::new(-18.0))
        };
        if let Some((_, level)) = listed
            && !written(&level)
            && paragraph.format.indent_left.is_none()
            && paragraph.format.indent_first.is_none()
        {
            paragraph.format.indent_left = level.indent_left;
            paragraph.format.indent_first = level.indent_first;
        }
        paragraph.placement = <crate::model::Placement as ambre_core::Flag>::from_bool(
            properties.is_some_and(|p| p.child(Ns::W, "framePr").is_some()),
        );
        paragraph.mark = properties
            .and_then(|p| p.child(Ns::W, "rPr"))
            .map(|mark| crate::read::state::RunProps::read(mark).into_format())
            .unwrap_or_default();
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
        paragraph.drop_cap = properties
            .and_then(|p| p.child(Ns::W, "framePr"))
            .and_then(|frame| self.drop_cap(frame, &paragraph.inlines));
        Ok(paragraph)
    }

    /// The drop cap a frame draws, `w:dropCap` `drop` or `margin`, in the
    /// family of the first run of the letter. A span of lines outside 2 to 5
    /// and a distance outside 0 to 72 points are held to their range, and
    /// reported approximated (`features/ambre-spec-prose-drop-caps.md
    /// section 3`).
    fn drop_cap(&mut self, frame: &Element, inlines: &[Inline]) -> Option<DropCap> {
        let position = match frame.w_attr("dropCap")? {
            "drop" => DropCapPosition::Dropped,
            "margin" => DropCapPosition::InMargin,
            _ => return None,
        };
        let spanned: i64 = frame
            .w_attr("lines")
            .and_then(|lines| lines.trim().parse().ok())
            .unwrap_or(3);
        let lines = Bounded::<DropCapLines>::new(u8::try_from(spanned).unwrap_or(u8::MAX))
            .unwrap_or(if spanned < 2 {
                Bounded::<DropCapLines>::MIN
            } else {
                Bounded::<DropCapLines>::MAX
            });
        let spaced = twips(frame.w_attr("hSpace")).unwrap_or(PrintLength::ZERO);
        let distance = crate::drop_cap::held_distance(spaced);
        if i64::from(lines.get()) != spanned || distance != spaced {
            self.report
                .record(WordConstruct::DropCap, Outcome::Approximated);
        }
        let font = inlines.iter().find_map(|inline| match inline {
            Inline::Run(run) => Some(run.format.font.as_deref()),
            _ => None,
        });
        Some(DropCap {
            position,
            lines,
            font: font.flatten().map(ambre_core::FontFamily::from_label),
            distance,
        })
    }

    /// The style a paragraph names, and whether it asks for contextual
    /// spacing: its own `w:contextualSpacing`, or its style chain's.
    fn spacing_of(&self, element: &Element) -> (String, bool) {
        let properties = element.child(Ns::W, "pPr");
        let style = properties
            .and_then(|p| p.child(Ns::W, "pStyle"))
            .and_then(|s| s.w_attr("val"))
            .unwrap_or_default();
        let contextual = crate::read::styles::contextual(properties)
            .or_else(|| {
                self.style_chain(Some(style).filter(|s| !s.is_empty()))
                    .into_iter()
                    .find_map(|def| def.contextual)
            })
            .unwrap_or(false);
        (style.to_owned(), contextual)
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

    fn list(
        &mut self,
        id: Option<String>,
        level: Option<String>,
    ) -> Option<(ListMembership, ListLevel)> {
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
                ..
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
        let defined = defined.unwrap_or(ListLevel {
            kind: Some(kind),
            exact: Exactness::Approximated,
            marker: None,
            indent_left: None,
            indent_first: None,
        });
        Some((
            ListMembership {
                list: WordId::new(number),
                level,
                kind,
                // The marker the writer gives a list of no marker of its own
                // reads as none.
                marker: crate::model::MarkerText::own(defined.marker, kind),
            },
            defined,
        ))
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
            // A row's height, at least as tall, or exactly, which reads as
            // at least: a cell taller than it grows it (`ambre-spec-prose-import-export.md section 3`).
            let min_height = row
                .child(Ns::W, "trPr")
                .and_then(|p| p.child(Ns::W, "trHeight"))
                .filter(|h| h.w_attr("hRule") != Some("auto"))
                .and_then(|h| twips(h.w_attr("val")))
                .filter(|h| h.get() > 0.0);
            let cant_split = crate::model::RowSplit::from_bool(
                row.child(Ns::W, "trPr")
                    .and_then(|p| p.child(Ns::W, "cantSplit"))
                    .is_some_and(|c| on_off(c.w_attr("val"))),
            );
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
                    border: cell_border(properties),
                    blocks,
                });
            }
            rows.push(TableRow {
                role,
                min_height,
                cant_split,
                cells,
            });
        }
        Ok(Table {
            columns,
            rows,
            rules: rules_of(element),
        })
    }
}

/// The border a cell's `w:tcBorders` draws: its widest edge, in eighths of
/// a point, and the colour of the first edge that names one. An edge of
/// `nil` or `none` draws nothing (`ambre-spec-prose-import-export.md section 3`).
fn cell_border(properties: Option<&Element>) -> Option<crate::model::CellBorder> {
    let borders = properties?.child(Ns::W, "tcBorders")?;
    let edges: Vec<&Element> = borders
        .elements()
        .filter(|edge| !matches!(edge.w_attr("val"), Some("nil" | "none") | None))
        .collect();
    let eighths = edges
        .iter()
        .filter_map(|edge| edge.w_attr("sz")?.parse::<u16>().ok())
        .max()?;
    let color = edges
        .iter()
        .filter_map(|edge| edge.w_attr("color"))
        .find_map(hex_color);
    Some(crate::model::CellBorder {
        width: PrintLength::new(f32::from(eighths) / 8.0),
        color,
    })
}

/// Whether a table draws lines between its cells. It does when it names a
/// style, which may draw them. It also does when it names a border of its own
/// or of a cell that is not `nil` or `none`. Word draws none otherwise (`ambre-spec-prose-import-export.md section 3`).
fn rules_of(table: &Element) -> TableRules {
    let properties = table.child(Ns::W, "tblPr");
    if properties
        .and_then(|p| p.child(Ns::W, "tblStyle"))
        .is_some()
    {
        return TableRules::Drawn;
    }
    let drawn = |borders: Option<&Element>| {
        borders.is_some_and(|borders| {
            borders
                .elements()
                .any(|edge| !matches!(edge.w_attr("val"), Some("nil" | "none")))
        })
    };
    let cells = unwrap_content(table, "tr")
        .into_iter()
        .flat_map(|row| unwrap_content(row, "tc"))
        .filter_map(|cell| cell.child(Ns::W, "tcPr"));
    let mut cell_borders = cells.map(|properties| properties.child(Ns::W, "tcBorders"));
    if drawn(properties.and_then(|p| p.child(Ns::W, "tblBorders"))) || cell_borders.any(drawn) {
        TableRules::Drawn
    } else {
        TableRules::Hidden
    }
}
