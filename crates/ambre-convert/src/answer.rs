//! What a module answers for a conversion.

use ambre_client_core::FileBytes;
use ambre_core::{Count, Payload, SnapshotBytes};
use ambre_prose_form::FormBytes;
use serde::{Deserialize, Serialize};

use crate::{
    CsvCut, CsvRecords, DeckBytes, UnreadableRecords, WorkbookBytes, boards, images, spelling,
};

/// What a conversion produced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Converted {
    /// The records of a CSV file that fit the room of the read, in order.
    Records {
        records: CsvRecords,
        /// The records the reader could not read and skipped.
        unreadable: Count<UnreadableRecords>,
        /// What the read left out past its room.
        cut: CsvCut,
    },
    /// The bytes of a written file.
    File(Payload<FileBytes>),
    /// The items the HTML half of a paste reads into: blocks in the shape
    /// this application's own copy writes, and the tables between them.
    Pasted(Vec<ambre_prose_form::clip::ClipItem>),
    /// The body the HTML half of a paste reads into, for a text of a board.
    Body(ambre_core::Body),
    /// The drawing of an SVG file.
    Svg(images::SvgTree),
    /// The bytes of the board of a Figma or a Miro export, a
    /// [`boards::BoardTree`]. Only the images module and Toile decode them,
    /// so no other module links the serde code of the board.
    Board(Payload<boards::BoardBytes>),
    /// The pixels of a decoded picture.
    Pixels(images::Pixels),
    /// The frames of a decoded animation, in order.
    Frames(images::Frames),
    /// The bytes of a `(ProseIr, FormReport)`: the form a Word package or a
    /// Markdown text mapped onto, and what the reader and the mapping lost.
    Form(Payload<FormBytes>),
    /// The bytes of a written file, and the bytes of the `FormReport` of
    /// what its format could not hold.
    Written {
        file: Payload<FileBytes>,
        report: Payload<FormBytes>,
    },
    /// The bytes of a `(Book, Report)`: Trame's form of the workbook an xlsx
    /// or an OpenDocument file read into, and what the reader carried and
    /// lost.
    Workbook(Payload<WorkbookBytes>),
    /// The bytes of a written xlsx or OpenDocument file, and the bytes of the
    /// `Report` of what it carried and approximated.
    WrittenWorkbook {
        file: Payload<FileBytes>,
        report: Payload<WorkbookBytes>,
    },
    /// The bytes of an `ambre_pptx::model::ImportedDeck`: the deck a
    /// presentation read into, and what the reader lost. `thumbs` holds one
    /// entry per picture of the deck, in slide order then item order. An
    /// entry is the thumbnail of a JPEG picture. It is `None` for a PNG
    /// picture, and for a JPEG the module could not decode.
    Deck {
        deck: Payload<DeckBytes>,
        thumbs: Vec<Option<images::Pixels>>,
    },
    /// The words of a check the dictionary does not know, by their position
    /// in the list asked, in order.
    Misspelled(Vec<ambre_core::index::Pos<spelling::CheckedWord>>),
    /// The corrections of a word, best first, at most five.
    Suggestions(Vec<ambre_core::Validated<spelling::SpellWord>>),
    /// The document as it was at an earlier version, with no history.
    Version(Payload<SnapshotBytes>),
}

/// The answer as it crosses back: the converted value, or the converter's
/// refusal as its kind.
pub type Answer = Result<Converted, ambre_core::FileRefusal>;
