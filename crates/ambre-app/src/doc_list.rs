// ambre-app/src/doc_list.rs
// ============================================================================
// The order, the groups and the search of the launcher's document list
// (`ambre-spec-launcher.md` section 1.8).
//
// Pure functions over the rows the Sync thread already decrypted. Nothing here
// opens a document, decrypts a byte or sends a request, so a search tells the
// relay nothing and costs no document read (`CHROME-122`). The view in
// `landing.rs` renders what `arrange` returns, and the host tests below hold
// the rules without a browser.
// ============================================================================

use std::cmp::Ordering;

use ambre_bus::DocType;
use ambre_core::id::{Document, Id};
use ambre_core::{Instant, Relayed, Sec, TimeSpan, UnixMs};

/// One row in the document list, already reduced to display-ready fields.
/// `name` is the plaintext title decrypted by the Sync thread (`None` = never
/// named -> "Untitled" placeholder, `ambre-spec-launcher.md`, CHROME-036).
#[derive(Clone)]
pub struct DocItem {
    pub document_id: Id<Document>,
    pub doc_type: DocType,
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The relay's clock at the last modification (routing metadata,
    /// plaintext). `None` when no relay listed the document.
    pub updated_at: Option<Instant<Relayed>>,
    /// Total member count; `> 1` => shared.
    pub member_count: ambre_core::Count<ambre_core::Members>,
}

/// One day, the width of the first band.
const DAY: TimeSpan<Sec> = TimeSpan::new(86_400);

/// The band a document's last write falls in, measured from the reader's
/// clock (`CHROME-119`). The declaration order is the display order: the most
/// recent band first, and the documents no relay listed last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recency {
    /// Written less than one day ago.
    PastDay,
    /// Written less than seven days ago.
    PastWeek,
    /// Written less than thirty days ago.
    PastMonth,
    /// Written thirty days ago or more.
    Older,
    /// No relay listed the document: it is known to this session alone.
    Unlisted,
}

impl Recency {
    /// The band of a last write `updated_at`, read at `now`.
    ///
    /// The bands measure elapsed time, never calendar days, so they need no
    /// time zone and agree with the relative time on the card. A reader whose
    /// clock runs behind the relay's sees a write in the first band.
    pub fn of(updated_at: Option<Instant<Relayed>>, now: Instant<UnixMs>) -> Self {
        let Some(updated_at) = updated_at else {
            return Self::Unlisted;
        };
        let age = updated_at.age_at(now).to_floor::<Sec>();
        if age < DAY {
            Self::PastDay
        } else if age < DAY.times(7) {
            Self::PastWeek
        } else if age < DAY.times(30) {
            Self::PastMonth
        } else {
            Self::Older
        }
    }

    /// The heading the list shows above the band.
    pub fn heading(self) -> &'static str {
        match self {
            Self::PastDay => ambre_chrome::commands::tr!("Past day", "Dernier jour"),
            Self::PastWeek => ambre_chrome::commands::tr!("Past week", "Derni\u{e8}re semaine"),
            Self::PastMonth => ambre_chrome::commands::tr!("Past month", "Dernier mois"),
            Self::Older => ambre_chrome::commands::tr!("Older", "Plus ancien"),
            Self::Unlisted => ambre_chrome::commands::tr!("On this device", "Sur cet appareil"),
        }
    }
}

/// One row of the arranged list: a document, and the band it opens when it is
/// the first of its band.
#[derive(Clone)]
pub struct Row {
    /// The band whose heading the list shows above this row, if any.
    pub opens: Option<Recency>,
    pub doc: DocItem,
}

/// The list order of two documents: the most recent write first, then the
/// name, then the identifier. A UUID orders as its bytes; the identifier keeps
/// no `Ord` of its own.
fn list_order(a: &DocItem, b: &DocItem) -> Ordering {
    b.updated_at
        .cmp(&a.updated_at)
        .then_with(|| name_order(a, b))
        .then_with(|| a.document_id.as_bytes().cmp(b.document_id.as_bytes()))
}

/// The order of two names: a named document first, then the names folded to
/// lower case.
fn name_order(a: &DocItem, b: &DocItem) -> Ordering {
    let named = |n: &&ambre_core::Validated<ambre_core::Name>| !n.as_str().trim().is_empty();
    match (a.name.as_ref().filter(named), b.name.as_ref().filter(named)) {
        (Some(a), Some(b)) => a
            .as_str()
            .trim()
            .to_lowercase()
            .cmp(&b.as_str().trim().to_lowercase()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The documents of `docs` that answer `query`, in list order, each band
/// opened on its first row.
///
/// The order is the relay's last write, the most recent first. A tie is broken
/// by the folded name, a named document before an unnamed one, then by the
/// identifier (`CHROME-118`). So two listings of one set read the same,
/// whatever order the relay or the local store handed them in.
///
/// A query keeps the documents whose name contains it in any case, with the
/// rule of the command palette (`CHROME-120`). A blank query keeps every
/// document, and an unnamed one answers no other (`CHROME-121`). A band opens
/// on a row alone, so a band no document falls in has no heading
/// (`CHROME-126`).
pub fn arrange(docs: &[DocItem], query: &str, now: Instant<UnixMs>) -> Vec<Row> {
    let blank = query.trim().is_empty();
    let mut kept: Vec<&DocItem> = docs
        .iter()
        .filter(|d| {
            blank
                || d.name
                    .as_ref()
                    .is_some_and(|n| ambre_chrome::command_matches(n.as_str(), query))
        })
        .collect();
    // An insertion sort, not the slice sort. The relay already lists by its
    // last write, so the rows arrive nearly in order and the pass is close to
    // linear. The slice sort would add its machinery to the first download.
    for next in 1..kept.len() {
        let mut at = next;
        while at > 0 {
            let (Some(before), Some(here)) = (kept.get(at - 1), kept.get(at)) else {
                break;
            };
            if list_order(before, here) != Ordering::Greater {
                break;
            }
            kept.swap(at - 1, at);
            at -= 1;
        }
    }
    // The order is by recency, so each band is one run of the sorted rows.
    let mut current = None;
    kept.into_iter()
        .map(|doc| {
            let band = Recency::of(doc.updated_at, now);
            let opens = (current != Some(band)).then_some(band);
            current = Some(band);
            Row {
                opens,
                doc: doc.clone(),
            }
        })
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "doc_list_tests.rs"]
mod tests;
