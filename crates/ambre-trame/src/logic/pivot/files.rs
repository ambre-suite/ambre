//! The cells of a pivot table as a file holds them.
//!
//! A file names no reader, so its words are in the language of the workbook,
//! as its numbers are (`LOCALE-020`).

use ambre_commands::Locale;
use ambre_core::index::Pos;

use crate::logic::TrameState;
use crate::logic::document::SheetIndex;
use crate::logic::formula::types::{CellId, CellValue, EngineSheet};
use crate::logic::print::light_header;
use crate::logic::styles::StyleRecord;
use crate::message::{CellGround, CellPos};

/// A cell of a table as a workbook file writes it.
#[derive(Debug)]
pub(in crate::logic) struct FileCell {
    pub(in crate::logic) at: CellPos,
    pub(in crate::logic) value: CellValue,
    pub(in crate::logic) style: StyleRecord,
}

impl TrameState {
    /// The language of the words of a file.
    pub(in crate::logic) fn file_language(&self) -> Locale {
        match self.document_locale().as_str() {
            Some(tag) if tag.split('-').next() == Some("fr") => Locale::Fr,
            _ => Locale::En,
        }
    }

    /// Every cell the tables of `sheet` show, over the style `held` stores.
    /// A stopped table shows the error of its corner alone.
    pub(in crate::logic) fn pivot_file_cells(
        &self,
        sheet: Pos<EngineSheet>,
        index: &SheetIndex,
        held: impl Fn(CellPos) -> StyleRecord,
    ) -> Vec<FileCell> {
        let language = self.file_language();
        let header = light_header();
        let is_stored = |at: CellPos| {
            index
                .resolve(at)
                .is_some_and(|(row, col)| self.engine.is_filled(CellId::bound(sheet, row, col)))
        };
        self.engine
            .placed
            .rects(sheet)
            .flat_map(|rect| rect.cells())
            .filter(|at| !is_stored(*at))
            .filter_map(|at| {
                let value = self.engine.placed.at(sheet, at)?;
                let mut style = held(at);
                let Some(face) = self.pivot_face(sheet, at, &style.style, language) else {
                    return Some(FileCell { at, value, style });
                };
                style.bold = style.bold.max(face.weight);
                style.style = face.style;
                if face.ground == CellGround::Header && style.style.bg.is_none() {
                    style.style.bg = Some(header);
                }
                let value = face.word.map_or(value, CellValue::Text);
                Some(FileCell { at, value, style })
            })
            .collect()
    }
}

/// The unit tests of the cells of a file.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "files_tests.rs"]
mod tests;
