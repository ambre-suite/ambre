//! The papers and the orientations the page section offers, and the words that
//! name a page format (`features/ambre-spec-prose-toolbar.md section 3`).

use ambre_core::{Mm, PrintLength};

use crate::logic::document::PageFormat;

/// A paper the page section offers, in its portrait dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paper {
    A4,
    A5,
    Letter,
    Legal,
    /// Dimensions no named paper has.
    Other,
}

impl Paper {
    /// The named papers, in the order the select offers them.
    pub const NAMED: [Self; 4] = [Self::A4, Self::A5, Self::Letter, Self::Legal];

    /// The portrait width and height, or `None` for another paper.
    #[must_use]
    pub fn portrait(self) -> Option<(PrintLength<Mm>, PrintLength<Mm>)> {
        let mm = PrintLength::<Mm>::new;
        match self {
            Self::A4 => Some((mm(210.0), mm(297.0))),
            Self::A5 => Some((mm(148.0), mm(210.0))),
            Self::Letter => Some((mm(215.9), mm(279.4))),
            Self::Legal => Some((mm(215.9), mm(355.6))),
            Self::Other => None,
        }
    }

    /// The label a person reads.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::Letter => ambre_commands::tr!("Letter"),
            Self::Legal => ambre_commands::tr!("Legal"),
            Self::Other => ambre_commands::tr!("Custom"),
        }
    }

    /// The label of the format list: the paper and its portrait size in
    /// centimetres, as `A4 . 21 x 29.7 cm` with a middle dot and a times
    /// sign (`PROSE-UI-291`).
    #[must_use]
    pub fn format_label(self) -> &'static str {
        match self {
            Self::A4 => "A4 \u{b7} 21 \u{d7} 29.7 cm",
            Self::A5 => "A5 \u{b7} 14.8 \u{d7} 21 cm",
            Self::Letter => ambre_commands::tr!("Letter \u{b7} 21.59 \u{d7} 27.94 cm"),
            Self::Legal => ambre_commands::tr!("Legal \u{b7} 21.59 \u{d7} 35.56 cm"),
            Self::Other => self.label(),
        }
    }

    /// The paper of a page, whatever its orientation.
    #[must_use]
    pub fn of(format: &PageFormat) -> Self {
        let (short, long) = (
            format.width.min(format.height),
            format.width.max(format.height),
        );
        let near =
            |a: PrintLength<Mm>, b: PrintLength<Mm>| (a - b).abs() < PrintLength::<Mm>::new(0.5);
        Self::NAMED
            .into_iter()
            .find(|paper| {
                paper
                    .portrait()
                    .is_some_and(|(w, h)| near(w, short) && near(h, long))
            })
            .unwrap_or(Self::Other)
    }
}

/// The orientation the panel shows: landscape when the page is wider than
/// tall.
#[must_use]
pub fn orientation_of(format: &PageFormat) -> crate::logic::document::Orientation {
    if format.width > format.height {
        crate::logic::document::Orientation::Landscape
    } else {
        crate::logic::document::Orientation::Portrait
    }
}

/// The orientation of a page, inside a sentence.
pub(super) fn orientation_words(format: &PageFormat) -> &'static str {
    use crate::logic::document::Orientation;
    match orientation_of(format) {
        Orientation::Portrait => ambre_commands::tr!("portrait"),
        Orientation::Landscape => ambre_commands::tr!("landscape"),
    }
}

/// The page in words, for a reader who gets no control: its paper, its
/// orientation and its margins (`CHROME-698`). Four margins of one length
/// read once. Others read in the order top, bottom, left, right.
#[must_use]
pub fn page_words(format: &PageFormat, measure: ambre_client_core::MeasureSystem) -> String {
    let paper = Paper::of(format).label();
    let orientation = orientation_words(format);
    let all = [
        format.margin_top,
        format.margin_bottom,
        format.margin_left,
        format.margin_right,
    ]
    .map(|margin| super::ruler::length_text(margin.in_unit::<ambre_core::Pt>(), measure));
    let one = all.iter().all(|margin| Some(margin) == all.first());
    let margins = if one {
        all.into_iter().next().unwrap_or_default()
    } else {
        all.join(" / ")
    };
    ambre_commands::trf!(
        "{paper}, {orientation}, margins of {margins}",
        paper = paper,
        orientation = orientation,
        margins = margins
    )
}

/// The page with `paper`, in the orientation the page has now. `None` for
/// [`Paper::Other`], which names no dimensions.
#[must_use]
pub fn with_paper(format: PageFormat, paper: Paper) -> Option<PageFormat> {
    let (w, h) = paper.portrait()?;
    let (width, height) = match orientation_of(&format) {
        crate::logic::document::Orientation::Portrait => (w, h),
        crate::logic::document::Orientation::Landscape => (h, w),
    };
    Some(PageFormat {
        width,
        height,
        ..format
    })
}

/// The page turned to `orientation`: the two dimensions swap when it
/// differs from the page's own.
#[must_use]
pub fn with_orientation(
    format: PageFormat,
    orientation: crate::logic::document::Orientation,
) -> PageFormat {
    if orientation_of(&format) == orientation {
        return format;
    }
    PageFormat {
        width: format.height,
        height: format.width,
        ..format
    }
}
