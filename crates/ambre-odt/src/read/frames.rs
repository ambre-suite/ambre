//! The frames, tables and master pages of the document.

use ambre_core::{Bounded, PrintLength};
use ambre_docx::WordConstruct;
use ambre_docx::model::{
    GridSpan, Image, ImageFormat, Inline, RowRole, Table, TableCell, TableRow, VerticalMerge,
    WordDocument,
};
use ambre_docx::report::Outcome;

use crate::OdtError;
use crate::read::parts::MAX_REPEAT;
use crate::read::state::{Family, Grid, Reader, Scope};
use crate::read::values::{page_setup, repeat};
use crate::read::{Pictures, points};
use crate::xml::{Element, Ns};

impl Reader {
    /// A frame or a shape: a picture in the text, or a construct the model
    /// has no form for.
    pub(super) fn drawing(
        &mut self,
        element: &Element,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Inline>,
    ) -> Result<(), OdtError> {
        match element.name() {
            "frame" => {}
            "a" => {
                for inner in element.elements() {
                    self.drawing(inner, pictures, out)?;
                }
                return Ok(());
            }
            _ => {
                self.report.record(WordConstruct::Drawing, Outcome::Dropped);
                return Ok(());
            }
        }
        let Some(content) = element.elements().find(|e| e.ns == Ns::Draw) else {
            self.report.record(WordConstruct::Drawing, Outcome::Dropped);
            return Ok(());
        };
        match content.name() {
            "image" => {}
            "object" | "object-ole" | "plugin" | "applet" | "floating-frame" => {
                self.report
                    .record(WordConstruct::EmbeddedObject, Outcome::Dropped);
                return Ok(());
            }
            _ => {
                self.report.record(WordConstruct::Drawing, Outcome::Dropped);
                return Ok(());
            }
        }
        let href = content.attr(Ns::XLink, "href").unwrap_or_default();
        let inside = !href.is_empty()
            && !href.contains("://")
            && !href.starts_with('/')
            && !href.starts_with("..");
        if !inside {
            let construct = if content.child(Ns::Office, "binary-data").is_some() {
                WordConstruct::PictureFormat
            } else {
                WordConstruct::LinkedPicture
            };
            self.report.record(construct, Outcome::Dropped);
            return Ok(());
        }
        let path = href.trim_start_matches("./");
        let format = path
            .rsplit_once('.')
            .and_then(|(_, extension)| ImageFormat::from_extension(extension));
        let Some(format) = format else {
            self.report
                .record(WordConstruct::PictureFormat, Outcome::Dropped);
            return Ok(());
        };
        let Some(bytes) = pictures.picture(path)? else {
            self.report.record(WordConstruct::Drawing, Outcome::Dropped);
            return Ok(());
        };
        if element.attr(Ns::Text, "anchor-type") != Some("as-char") {
            self.report
                .record(WordConstruct::FloatingPicture, Outcome::Approximated);
        }
        let length = |name: &str| {
            element
                .attr(Ns::Svg, name)
                .and_then(points)
                .unwrap_or(PrintLength::ZERO)
        };
        let description = element
            .child(Ns::Svg, "desc")
            .or_else(|| element.child(Ns::Svg, "title"))
            .map(Element::text)
            .unwrap_or_default();
        self.report.record(WordConstruct::Picture, Outcome::Carried);
        out.push(Inline::Image(Image {
            description: ambre_core::Validated::new(description),
            width: length("width"),
            height: length("height"),
            format,
            bytes,
        }));
        Ok(())
    }

    pub(super) fn table(
        &mut self,
        element: &Element,
        pictures: &mut dyn Pictures,
    ) -> Result<Table, OdtError> {
        self.report.record(WordConstruct::Table, Outcome::Carried);
        let mut table = Table::default();
        let mut grid = Grid::default();
        self.table_parts(element, RowRole::Body, &mut table, &mut grid, pictures)?;
        Ok(table)
    }

    fn table_parts(
        &mut self,
        parent: &Element,
        role: RowRole,
        table: &mut Table,
        grid: &mut Grid,
        pictures: &mut dyn Pictures,
    ) -> Result<(), OdtError> {
        for part in parent.elements() {
            self.built.step()?;
            match (part.ns, part.name()) {
                (Ns::Table, "table-column") => {
                    let width = self
                        .chain(Family::TableColumn, part.attr(Ns::Table, "style-name"))
                        .into_iter()
                        .find_map(|def| def.column_width)
                        .unwrap_or(PrintLength::ZERO);
                    for _ in 0..repeat(part.attr(Ns::Table, "number-columns-repeated")) {
                        if table.columns.len() < usize::try_from(MAX_REPEAT).unwrap_or(0) {
                            table.columns.push(width);
                        }
                    }
                }
                (Ns::Table, "table-columns" | "table-column-group" | "table-header-columns") => {
                    self.table_parts(part, role, table, grid, pictures)?;
                }
                (Ns::Table, "table-header-rows") => {
                    self.table_parts(part, RowRole::Header, table, grid, pictures)?;
                }
                (Ns::Table, "table-rows" | "table-row-group") => {
                    self.table_parts(part, role, table, grid, pictures)?;
                }
                (Ns::Table, "table-row") => {
                    let times = repeat(part.attr(Ns::Table, "number-rows-repeated"));
                    for _ in 0..times {
                        if table.rows.len() >= usize::try_from(MAX_REPEAT).unwrap_or(0) {
                            break;
                        }
                        // Each copy is a walk of its own, charged as one.
                        self.built.step()?;
                        let row = self.row(part, role, grid, pictures)?;
                        table.rows.push(row);
                    }
                }
                (Ns::Table, "title" | "desc") | (Ns::Text, "soft-page-break") => {}
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                }
            }
        }
        Ok(())
    }

    fn row(
        &mut self,
        element: &Element,
        role: RowRole,
        grid: &mut Grid,
        pictures: &mut dyn Pictures,
    ) -> Result<TableRow, OdtError> {
        let mut row = TableRow {
            role,
            cells: Vec::new(),
        };
        // The grid column the walk stands at, and the columns left of a
        // horizontal span.
        let mut column = 0_usize;
        let mut skip = 0_u32;
        for cell in element.elements() {
            let covered = cell.is(Ns::Table, "covered-table-cell");
            if !covered && !cell.is(Ns::Table, "table-cell") {
                continue;
            }
            for _ in 0..repeat(cell.attr(Ns::Table, "number-columns-repeated")) {
                self.built.step()?;
                if covered {
                    if skip > 0 {
                        skip -= 1;
                        column += 1;
                        continue;
                    }
                    // A cell below a cell that spans rows continues it.
                    match grid.below.get_mut(&column) {
                        Some((left, span)) if *left > 0 => {
                            *left -= 1;
                            let span = *span;
                            row.cells.push(TableCell {
                                span: Bounded::<GridSpan>::saturating_from(i64::from(span)),
                                merge: VerticalMerge::Continue,
                                ..TableCell::default()
                            });
                            skip = span.saturating_sub(1);
                        }
                        _ => {}
                    }
                    column += 1;
                    continue;
                }
                let span = repeat(cell.attr(Ns::Table, "number-columns-spanned"));
                let rows = repeat(cell.attr(Ns::Table, "number-rows-spanned"));
                let merge = if rows > 1 {
                    grid.below.insert(column, (rows - 1, span));
                    VerticalMerge::Restart
                } else {
                    VerticalMerge::None
                };
                let fill = self
                    .chain(Family::TableCell, cell.attr(Ns::Table, "style-name"))
                    .into_iter()
                    .find_map(|def| def.fill);
                let blocks = self.blocks(cell, &mut Scope::default(), pictures)?;
                row.cells.push(TableCell {
                    span: Bounded::<GridSpan>::saturating_from(i64::from(span)),
                    merge,
                    fill,
                    blocks,
                });
                skip = span.saturating_sub(1);
                column += 1;
                if row.cells.len() >= usize::try_from(MAX_REPEAT).unwrap_or(0) {
                    return Ok(row);
                }
            }
        }
        Ok(row)
    }

    /// The page, the header and the footer of the first master page.
    pub(super) fn master_page(
        &mut self,
        styles: &Element,
        document: &mut WordDocument,
        pictures: &mut dyn Pictures,
    ) -> Result<(), OdtError> {
        let master = styles
            .child(Ns::Office, "master-styles")
            .and_then(|m| m.child(Ns::Style, "master-page"));
        let Some(master) = master else {
            return Ok(());
        };
        let layout = master.attr(Ns::Style, "page-layout-name").and_then(|name| {
            styles
                .child(Ns::Office, "automatic-styles")
                .into_iter()
                .chain(styles.child(Ns::Office, "styles"))
                .flat_map(Element::elements)
                .find(|e| e.is(Ns::Style, "page-layout") && e.attr(Ns::Style, "name") == Some(name))
        });
        document.page = layout
            .and_then(|l| l.child(Ns::Style, "page-layout-properties"))
            .and_then(page_setup);
        for band in master.elements() {
            let shown = band.attr(Ns::Style, "display") != Some("false");
            match band.name() {
                "header" | "footer" if shown => {
                    // The form holds no band, so a style named there alone
                    // stays out of the list.
                    let listed = self.unlisted.clone();
                    self.unlisted.extend([Family::Paragraph, Family::Text]);
                    let blocks = self.blocks(band, &mut Scope::default(), pictures);
                    self.unlisted = listed;
                    let blocks = blocks?;
                    if band.name() == "header" {
                        document.header = Some(blocks);
                    } else {
                        document.footer = Some(blocks);
                    }
                }
                "header-left" | "footer-left" | "header-first" | "footer-first" if shown => {
                    self.report
                        .record(WordConstruct::PageBand, Outcome::Dropped);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
