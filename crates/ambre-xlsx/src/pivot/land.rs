//! The pivot tables a file holds, put on the sheets they stand on.

use super::own::read_own;
use crate::model::Sheet;
use crate::report::{Occurrences, Outcome, Report, XlsxConstruct};
use crate::xml::XmlError;
use ambre_core::Count;

/// The most tables one sheet keeps, as many as Trame reads.
const MAX_PIVOTS: usize = 100;

/// Put the tables of the part of Ambre `own` on `sheets`, in place of the ones
/// of the format: that part says all of them. With no such part the tables of
/// the format stay, and `unfollowed` counts the ones Ambre could not read. The
/// caller of the crate counts each one left on a sheet.
///
/// # Errors
///
/// A part that is no XML.
pub(crate) fn take_own(
    own: Option<&[u8]>,
    sheets: &mut [Sheet],
    unfollowed: Count<Occurrences>,
    report: &mut Report,
) -> Result<(), XmlError> {
    let mut left = 0;
    let mut unfollowed = unfollowed;
    if let Some(own) = own {
        for sheet in &mut *sheets {
            sheet.pivots.clear();
        }
        unfollowed = Count::ZERO;
        for table in read_own(own)? {
            let sheet = table.and_then(|(name, pivot)| {
                let sheet = sheets.iter_mut().find(|sheet| sheet.name.as_str() == name);
                Some((sheet?, pivot))
            });
            match sheet {
                Some((sheet, pivot)) => sheet.pivots.push(pivot),
                None => left += 1,
            }
        }
    }
    for sheet in sheets {
        left += sheet.pivots.len().saturating_sub(MAX_PIVOTS);
        sheet.pivots.truncate(MAX_PIVOTS);
    }
    report.record_count(
        XlsxConstruct::PivotTable,
        Outcome::Approximated,
        unfollowed.plus(Count::of(left)),
    );
    Ok(())
}
