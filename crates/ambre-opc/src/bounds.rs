//! The three bounds a hostile archive is held to, checked while the bytes
//! inflate, never read off a header the archive wrote.

use ambre_core::{Count, NarrowCount, Octets};

/// The parts of one package, counted.
pub enum PackageParts {}

impl NarrowCount for PackageParts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PackagePartCount");
}

/// The most parts a package may hold. Word writes some twenty for a plain
/// document, a workbook of a hundred sheets with their drawings a few
/// hundred, and each picture adds one.
pub const MAX_PARTS: Count<PackageParts> = Count::new(4096);

/// The most bytes one part may inflate to: 32 MiB. The largest real Word
/// body measured, 12 MB, and a sheet of 100 000 cells read under it.
pub const MAX_PART_SIZE: Count<Octets> = Count::new(32 * 1024 * 1024);

/// The most bytes the parts a reader reads may inflate to, together: 64 MiB,
/// about 67 MB. The client memory budget is 100 MB, and the model a codec
/// builds from the parts needs room beside them. A package past this bound is
/// no typical document (`ambre-spec-budgets.md section 6`).
pub const MAX_INFLATED: Count<Octets> = Count::new(64 * 1024 * 1024);
