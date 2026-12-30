//! How long the converter thread may work without an answer, by the family of
//! its job (`ambre-spec-budgets.md section 8`).

use ambre_core::{ConverterFamily, FracMs, TimeSpan};

/// How long the converter thread may work on a job of `family` without
/// answering before the Logic thread holds it lost (`ARCH-108`, `ARCH-127`).
/// A measured figure is three times the dearest module call of the family
/// on the largest input it admits, at the phone rate of
/// `ambre-spec-budgets.md section 8`. No figure falls under
/// `FLOOR_DEADLINE`. The deadline runs from the latest answer, so a queue
/// of slow jobs that each answer never trips it.
#[must_use]
pub const fn answer_deadline(family: ConverterFamily) -> TimeSpan<FracMs> {
    match family {
        ConverterFamily::Images => IMAGES_DEADLINE,
        ConverterFamily::Office => OFFICE_DEADLINE,
        ConverterFamily::Pdf => PDF_DEADLINE,
        ConverterFamily::Tables => TABLES_DEADLINE,
        // The markup family measures far under the floor. The boards family
        // keeps the floor unmeasured, since no bench drives it. A spelling
        // job reads at most 1 s, a suggestion on a French word
        // (`ambre-spec-budgets.md`), far under the floor.
        ConverterFamily::Markup
        | ConverterFamily::Boards
        | ConverterFamily::SpellEn
        | ConverterFamily::SpellFr => FLOOR_DEADLINE,
        ConverterFamily::Versions => VERSIONS_DEADLINE,
    }
}

/// The answer deadline of the images family: a JPEG at the source bound.
const IMAGES_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(45_000.0);

/// The answer deadline of the Office family: a sheet written at the part
/// bound.
const OFFICE_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(40_000.0);

/// The answer deadline of the PDF family: a document and the pictures an
/// export admits.
const PDF_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(35_000.0);

/// The answer deadline of the tables family: a CSV file read at the import
/// bound, one short field a line (`ARCH-128`).
const TABLES_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(45_000.0);

/// The answer deadline of the versions family: a document of 240 000 edits,
/// read at its oldest version.
const VERSIONS_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(45_000.0);

/// The shortest answer deadline. A deadline catches a thread that stopped,
/// which is rare, so a shorter one buys little and risks failing a job that
/// still works.
pub(crate) const FLOOR_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(30_000.0);
