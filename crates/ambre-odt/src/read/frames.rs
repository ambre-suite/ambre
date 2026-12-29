//! The frames, tables and master pages of the document.

use ambre_core::{Bounded, PrintLength};
use ambre_docx::WordConstruct;
use ambre_docx::floating::Fit;
use ambre_docx::model::{
    GridSpan, Image, ImageFormat, Inline, RowRole, Table, TableCell, TableRow, TableRules,
    VerticalMerge, WordDocument,
};
use ambre_docx::report::Outcome;

use crate::OdtError;
use crate::read::parts::MAX_REPEAT;
use crate::read::state::{Family, Grid, Reader, Scope};
use crate::read::values::{page_setup, repeat};
use crate::read::{Pictures, points};

use crate::xml::{Element, Ns};

/// A width past any page: 200 inches.
const WIDER_THAN_A_PAGE: PrintLength<ambre_core::Pt> = PrintLength::new(14_400.0);

/// The page layout `master` names.
fn page_layout<'a>(styles: &'a Element, master: &Element) -> Option<&'a Element> {
    let name = master.attr(Ns::Style, "page-layout-name")?;
    styles
        .child(Ns::Office, "automatic-styles")
        .into_iter()
        .chain(styles.child(Ns::Office, "styles"))
        .flat_map(Element::elements)
        .find(|e| e.is(Ns::Style, "page-layout") && e.attr(Ns::Style, "name") == Some(name))
}

/// The width of the text of the first master page of `styles`.
pub(super) fn text_width(styles: &Element) -> Option<PrintLength<ambre_core::Pt>> {
    let master = styles
        .child(Ns::Office, "master-styles")
        .and_then(|m| m.child(Ns::Style, "master-page"))?;
    let page = page_layout(styles, master)?
        .child(Ns::Style, "page-layout-properties")
        .and_then(page_setup)?;
    Some(page.text_width())
}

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
        let floats = element.attr(Ns::Text, "anchor-type") != Some("as-char");
        let chain = self.chain(Family::Graphic, element.attr(Ns::Draw, "style-name"));
        let place = chain
            .iter()
            .filter(|_| floats)
            .find_map(|def| def.place)
            .and_then(crate::read::state::FramePlace::side);
        let (beside, fit) = if floats {
            let styles = chain.iter().map(|def| &def.floating);
            crate::read::floating::frame(element, styles, place, self.column).beside()
        } else {
            (None, Fit::Exact)
        };
        if fit == Fit::Nearest {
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
            place: place.or_else(|| beside.map(|beside| beside.side.alignment())),
            beside,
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
        // Columns of shares alone split the width of the table. For a table
        // of no width, they split a width past any page. The form fits that
        // width to the text width, as LibreOffice spans a table over the
        // margins. Columns
        // of no share at all take equal ones, as LibreOffice lays them.
        let shares: Option<Vec<f32>> = if grid.shares.iter().all(Option::is_none) {
            Some(vec![1.0; grid.shares.len()])
        } else {
            grid.shares.iter().copied().collect()
        };
        if let Some(shares) = shares
            && !shares.is_empty()
            && table
                .columns
                .iter()
                .all(|width| *width == PrintLength::ZERO)
        {
            let total: f32 = shares.iter().sum();
            let width = self
                .chain(Family::Table, element.attr(Ns::Table, "style-name"))
                .iter()
                .find_map(|def| def.table_width)
                .unwrap_or(WIDER_THAN_A_PAGE);
            table.columns = shares.iter().map(|share| width * (share / total)).collect();
        }
        table.rules = grid.rules.unwrap_or(TableRules::Hidden);
        // A table of no width spans the margins, so it sits nowhere of its
        // own, whatever its align says.
        let chain = self.chain(Family::Table, element.attr(Ns::Table, "style-name"));
        if chain.iter().any(|def| def.table_width.is_some()) {
            table.place = chain
                .iter()
                .find_map(|def| def.table_place)
                .unwrap_or_default();
        }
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
                    let chain = self.chain(Family::TableColumn, part.attr(Ns::Table, "style-name"));
                    let width = chain
                        .iter()
                        .find_map(|def| def.column_width)
                        .unwrap_or(PrintLength::ZERO);
                    let share = chain.iter().find_map(|def| def.column_share);
                    for _ in 0..repeat(part.attr(Ns::Table, "number-columns-repeated")) {
                        if table.columns.len() < usize::try_from(MAX_REPEAT).unwrap_or(0) {
                            table.columns.push(width);
                            grid.shares.push(share);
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
            min_height: self
                .chain(Family::TableRow, element.attr(Ns::Table, "style-name"))
                .iter()
                .find_map(|def| def.row_height),
            ..TableRow::default()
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
                let chain = self.chain(Family::TableCell, cell.attr(Ns::Table, "style-name"));
                let fill = chain.iter().find_map(|def| def.fill);
                // A table draws its lines when one of its cells does, as a
                // Word table of one bordered cell does (`ambre-spec-prose-import-export.md section 3`).
                let drawn = Some(TableRules::Drawn);
                if chain.iter().find_map(|def| def.rules) == drawn {
                    grid.rules = drawn;
                }
                // Each cell lands with its four edges, as a Word cell does.
                // An edge no style names draws nothing
                // (`ambre-spec-prose-table-configuration.md section 3`).
                let edge = |side: usize| {
                    chain
                        .iter()
                        .find_map(|def| def.edges.get(side).copied().flatten())
                        .flatten()
                };
                let border = Some(ambre_docx::model::CellBorder {
                    top: edge(0),
                    left: edge(1),
                    bottom: edge(2),
                    right: edge(3),
                });
                let blocks = self.blocks(cell, &mut Scope::default(), pictures)?;
                row.cells.push(TableCell {
                    span: Bounded::<GridSpan>::saturating_from(i64::from(span)),
                    merge,
                    fill,
                    border,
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
        let layout = page_layout(styles, master);
        document.page = layout
            .and_then(|l| l.child(Ns::Style, "page-layout-properties"))
            .and_then(page_setup);
        // The body stands inside the header and the footer: Word counts them
        // in the page margin, OpenDocument beside it. A band the master page
        // shows adds its height to its margin, so a page reads as its Word
        // twin does.
        let shown = |name: &str| {
            master.elements().any(|band| {
                band.is(Ns::Style, name) && band.attr(Ns::Style, "display") != Some("false")
            })
        };
        let band_height = |name: &str| {
            layout
                .and_then(|l| l.child(Ns::Style, name))
                .and_then(|band| band.child(Ns::Style, "header-footer-properties"))
                .and_then(|p| {
                    p.attr(Ns::Fo, "min-height")
                        .or_else(|| p.attr(Ns::Svg, "height"))
                })
                .and_then(points)
                .map(|height| PrintLength::new((height.get() * 20.0).round() / 20.0))
        };
        if let Some(page) = document.page.as_mut() {
            if shown("header")
                && let Some(height) = band_height("header-style")
            {
                page.margins.top += height;
            }
            if shown("footer")
                && let Some(height) = band_height("footer-style")
            {
                page.margins.bottom += height;
            }
        }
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
