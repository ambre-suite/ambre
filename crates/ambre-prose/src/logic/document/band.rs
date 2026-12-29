//! The text a band shows on one page: its block's text, each field replaced by
//! its value (`features/ambre-spec-prose-headers-footers.md`).
//!
//! A field is resolved from the page it is drawn on (`PROSE-UI-047`), the
//! document's last-modified stamp and its language. A reader's clock is never
//! read, so every reader resolves one date (`PROSE-FEAT-066`). Nothing here
//! writes to the document.
//!
//! The header and footer configuration follows the field resolution: one band
//! per slot, read from the `meta` register.

use super::Fields;
use super::containers::{blocks_read, map_read, meta_read};
use super::keys::{BandKey, MetaKey, NodeKey};
use super::tree::node_of;
use super::values::{read_bool, read_string};
use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::mark::MarkRoot;
use crate::logic::layout::run::RunChar;
use crate::message::{Align, BandState, FirstPage};
use crate::message::{DateFieldFormat, HeaderField, Page};
use ambre_core::StepDirection;
use ambre_core::StoredAsI64;
use ambre_core::crdt::CrdtName;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{
    Authored, Bounded, Bounds, Instant, LangTag, Month, Ms, Name, Rank, Refusal, TimeSpan,
    Validated, Year, primary_subtag,
};
use loro::{LoroDoc, LoroTree, LoroValue, TextDelta, TreeID};

/// The span of one day.
const DAY: TimeSpan<Ms> = TimeSpan::<Ms>::new(86_400_000);

/// Where a band is drawn, and what the document does not hold for its fields.
#[derive(Clone, Copy, Debug)]
pub struct BandPage<'a> {
    /// The number of the page the band is drawn on.
    pub page: Rank<Page>,
    /// The pages of the document.
    pub count: Len<Page>,
    /// The name of the document, a state of the session (`PROSE-FEAT-487`).
    pub name: Option<&'a Validated<Name>>,
}

/// One field of a band: its place in the text of the block, and the
/// characters it shows on one page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandField {
    pub at: Pos<RunChar>,
    pub shown: Span<RunChar>,
}

/// The text a band shows on one page, and the fields in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BandText {
    pub text: String,
    pub fields: Vec<BandField>,
}

/// An offset of the text of the block, as the text of one page counts it. A
/// field is one character of the block, and shows none, one or several
/// (`PROSE-UI-618`).
#[must_use]
pub fn on_page(fields: &[BandField], laid: Pos<RunChar>) -> Pos<RunChar> {
    match fields.iter().rev().find(|field| field.at < laid) {
        Some(field) => field.shown.end + laid.len_from(field.at.next()),
        None => laid,
    }
}

/// An offset of the text of one page, as the text of the block counts it. A
/// place inside a field is the edge of it that is nearer.
#[must_use]
pub fn from_page(fields: &[BandField], shown: Pos<RunChar>) -> Pos<RunChar> {
    match fields.iter().rev().find(|field| field.shown.start < shown) {
        Some(field) if shown >= field.shown.end => {
            field.at.next() + shown.len_from(field.shown.end)
        }
        Some(field) if shown.len_from(field.shown.start) < field.shown.end.len_from(shown) => {
            field.at
        }
        Some(field) => field.at.next(),
        None => shown,
    }
}

/// A place of the text of one page, moved out of the field it is inside, to
/// the edge `direction` leads to.
#[must_use]
pub fn past_field(
    fields: &[BandField],
    at: Pos<RunChar>,
    direction: StepDirection,
) -> Pos<RunChar> {
    let inside = fields
        .iter()
        .find(|field| field.shown.start < at && at < field.shown.end);
    match (inside, direction) {
        (Some(field), StepDirection::Forward) => field.shown.end,
        (Some(field), StepDirection::Backward) => field.shown.start,
        (None, _) => at,
    }
}

/// The text of `block` as `on` draws it, each field replaced by its value.
#[must_use]
pub(crate) fn resolve(
    document: &LoroDoc,
    roots: &Roots,
    refs: &crate::logic::layout::ref_texts::RefTexts,
    block: &TreeID,
    on: BandPage,
) -> BandText {
    let text = document::get_block_text(document, block);
    let mut out = BandText::default();
    let end = |text: &str| ambre_core::char_len(text).as_axis::<RunChar>().as_end();
    let mut at = Pos::<RunChar>::ZERO;
    for span in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = span else {
            continue;
        };
        // A reference shows its text as a field shows its value
        // (`PROSE-UI-686`).
        let reference = attributes
            .as_ref()
            .and_then(|attributes| attributes.get(MarkRoot::CrossRef.as_str()))
            .and_then(|value| match value {
                loro::LoroValue::String(value) if insert.contains(document::CARRIER) => Some(
                    refs.shown(document, roots, *block, value)
                        .as_str()
                        .to_owned(),
                ),
                _ => None,
            });
        let field = attributes.as_ref().and_then(|attributes| {
            attributes
                .iter()
                .find(|(key, _)| key.starts_with("f:"))
                .map(|(key, value)| field_of(key, value))
        });
        // A field of a kind this build does not know shows nothing.
        let shown = field
            .map(|field| {
                field
                    .map(|field| field_value(document, roots, field, on))
                    .unwrap_or_default()
            })
            .or(reference);
        let Some(shown) = shown else {
            out.text.push_str(&insert);
            at += ambre_core::char_len(&insert).as_axis::<RunChar>();
            continue;
        };
        // One value per field character: a span may carry several fields that
        // share a key and a value.
        for _ in insert.chars() {
            let start = end(&out.text);
            out.text.push_str(&shown);
            out.fields.push(BandField {
                at,
                shown: Span::<RunChar>::new(start, end(&out.text)),
            });
            at = at.next();
        }
    }
    out
}

/// The mark a field stores: a key and a value. The date stores its format
/// and nothing else (`PROSE-FEAT-162`). [`field_of`] reads them back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldMark(HeaderField);

impl FieldMark {
    /// The mark that stores `field`.
    #[must_use]
    pub const fn of(field: HeaderField) -> Self {
        Self(field)
    }

    /// The mark key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self.0 {
            HeaderField::PageNumber => "f:pn",
            HeaderField::PageCount => "f:pc",
            HeaderField::Title => "f:ti",
            HeaderField::Date(_) => "f:dt",
        }
    }

    /// The stored value: the date format, or the empty text.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self.0 {
            HeaderField::PageNumber | HeaderField::PageCount | HeaderField::Title => "",
            HeaderField::Date(DateFieldFormat::Short) => "short",
            HeaderField::Date(DateFieldFormat::Long) => "long",
            HeaderField::Date(DateFieldFormat::Iso) => "iso",
        }
    }
}

/// The field a mark carries, or `None` for a mark that is not a field. A date
/// whose stored format is not one [`FieldMark`] writes draws the ISO date,
/// as an unknown format always has.
#[must_use]
pub fn field_of(key: &str, value: &LoroValue) -> Option<HeaderField> {
    match key {
        "f:pn" => Some(HeaderField::PageNumber),
        "f:pc" => Some(HeaderField::PageCount),
        "f:ti" => Some(HeaderField::Title),
        "f:dt" => Some(HeaderField::Date(match value {
            LoroValue::String(word) if word.as_str() == "short" => DateFieldFormat::Short,
            LoroValue::String(word) if word.as_str() == "long" => DateFieldFormat::Long,
            _ => DateFieldFormat::Iso,
        })),
        _ => None,
    }
}

/// What one field shows on one page.
fn field_value(document: &LoroDoc, roots: &Roots, field: HeaderField, on: BandPage) -> String {
    match field {
        HeaderField::PageNumber => on.page.to_string(),
        HeaderField::PageCount => on.count.to_string(),
        HeaderField::Title => on
            .name
            .map(|name| name.as_str().to_owned())
            .unwrap_or_default(),
        HeaderField::Date(format) => document::read_updated_at(document, roots)
            .map(|at| format_date(at, format, document::read_locale(document, roots).as_ref()))
            .unwrap_or_default(),
    }
}

/// A calendar date in UTC: a year, a month from one and a day from one.
///
/// Only [`civil_date`] builds one, so the month is in `1 ..= 12` and the day
/// in `1 ..= 31`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivilDate {
    year: Year,
    month: Bounded<Month>,
    day: Bounded<MonthDay>,
}

impl CivilDate {
    /// The year of the common era.
    #[must_use]
    pub const fn year(self) -> Year {
        self.year
    }

    /// The month, from one.
    #[must_use]
    pub const fn month(self) -> Bounded<Month> {
        self.month
    }

    /// The day of the month, from one.
    #[must_use]
    pub const fn day(self) -> Bounded<MonthDay> {
        self.day
    }
}

/// A day of the month, the first being one. No value past 31 builds one.
///
/// Apart from Trame's `DayOfMonth`, which runs past either end of its month
/// as `DATE` reads it.
pub enum MonthDay {}

impl Bounds for MonthDay {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 31;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Day");
    const REFUSAL: Refusal = Refusal::new("a day of the month lies in 1..=31, not ", "");
}

impl std::fmt::Display for CivilDate {
    /// The ISO 8601 calendar form: `2026-03-05`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The calendar date in UTC of the instant `at`.
///
/// UTC and not the reader's zone, so two readers in two zones draw one date
/// (`PROSE-FEAT-066`). The civil-from-days algorithm of H. Hinnant.
#[must_use]
pub fn civil_date(at: Instant<Authored>) -> CivilDate {
    let day_ms = i64::try_from(DAY.get()).unwrap_or(i64::MAX);
    let days = at.to_i64_saturating().div_euclid(day_ms) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    // The algorithm gives a month in 1 ..= 12 and a day in 1 ..= 31. The
    // fallbacks stand in for a value it never answers.
    CivilDate {
        year: Year::new(year),
        month: Bounded::<Month>::numbered(month).unwrap_or(Bounded::<Month>::JANUARY),
        day: u8::try_from(day)
            .ok()
            .and_then(Bounded::new)
            .unwrap_or(Bounded::MIN),
    }
}

/// The twelve month names of the languages that have a long and a short form
/// here. Any other language draws the calendar form for all three formats.
fn months(lang: &Validated<LangTag>) -> Option<[&'static str; 12]> {
    Some(match primary_subtag(lang).as_str() {
        "en" => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        "fr" => [
            "janvier",
            "f\u{e9}vrier",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "ao\u{fb}t",
            "septembre",
            "octobre",
            "novembre",
            "d\u{e9}cembre",
        ],
        "de" => [
            "Januar",
            "Februar",
            "M\u{e4}rz",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        "es" => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        "it" => [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
        "pt" => [
            "janeiro",
            "fevereiro",
            "mar\u{e7}o",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        "nl" => [
            "januari",
            "februari",
            "maart",
            "april",
            "mei",
            "juni",
            "juli",
            "augustus",
            "september",
            "oktober",
            "november",
            "december",
        ],
        _ => return None,
    })
}

/// A stamp drawn in one of the three formats, in the document's language
/// (`PROSE-FEAT-282`). The language is read from the tag's primary subtag; a
/// document with no language draws the calendar form.
#[must_use]
pub fn format_date(
    at: Instant<Authored>,
    format: DateFieldFormat,
    lang: Option<&Validated<LangTag>>,
) -> String {
    let date = civil_date(at);
    let (year, month, day) = (date.year, date.month, date.day);
    let iso = date.to_string();
    let Some((lang, names)) = lang.and_then(|lang| Some((lang, months(lang)?))) else {
        return iso;
    };
    let primary = primary_subtag(lang);
    // January sits at place zero of the twelve names.
    let place = usize::from(month.get()).saturating_sub(1);
    let name = names.get(place).copied().unwrap_or("");
    match (format, primary.as_str()) {
        (DateFieldFormat::Short, "en") => format!("{month}/{day}/{year}"),
        (DateFieldFormat::Short, "de") => format!("{day:02}.{month:02}.{year}"),
        (DateFieldFormat::Short, "nl") => format!("{day:02}-{month:02}-{year}"),
        (DateFieldFormat::Short, _) => format!("{day:02}/{month:02}/{year}"),
        (DateFieldFormat::Long, "en") => format!("{name} {day}, {year}"),
        (DateFieldFormat::Long, "de") => format!("{day}. {name} {year}"),
        (DateFieldFormat::Long, "es" | "pt") => format!("{day} de {name} de {year}"),
        (DateFieldFormat::Long, _) => format!("{day} {name} {year}"),
        (DateFieldFormat::Iso, _) => iso,
    }
}

// -----------------------------------------------------------------------------
// The bands (`features/ambre-spec-prose-headers-footers.md`)
// -----------------------------------------------------------------------------

/// One band: the block that holds its text and its alignment. Nothing of the
/// text is here (`PROSE-FEAT-281`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub block: Option<TreeID>,
    pub align: Align,
}

impl Default for Band {
    fn default() -> Self {
        Self {
            block: None,
            align: Align::Left,
        }
    }
}

/// The four bands and the three settings over them, as the document holds
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bands {
    pub header: Band,
    pub footer: Band,
    pub header_first: Band,
    pub footer_first: Band,
    pub header_enabled: BandState,
    pub footer_enabled: BandState,
    pub different_first_page: FirstPage,
}

impl Bands {
    /// Whether `block` is the text of one of the four bands.
    #[must_use]
    pub fn holds(&self, block: &TreeID) -> bool {
        self.band_of(block).is_some()
    }

    /// The band whose text `block` is, if one names it.
    #[must_use]
    pub fn band_of(&self, block: &TreeID) -> Option<Band> {
        [
            self.header,
            self.footer,
            self.header_first,
            self.footer_first,
        ]
        .into_iter()
        .find(|band| band.block.as_ref() == Some(block))
    }

    /// The header and the footer drawn on one page, counted from the first of
    /// its part. The first
    /// page's own pair while the setting is on, the regular pair otherwise
    /// (`PROSE-FEAT-169`, `PROSE-UI-133`). A hidden side draws nothing.
    #[must_use]
    pub fn on_page(&self, page: Pos<crate::message::Page>) -> (Option<Band>, Option<Band>) {
        let first =
            page == Pos::<crate::message::Page>::ZERO && self.different_first_page.has_own();
        let (header, footer) = if first {
            (self.header_first, self.footer_first)
        } else {
            (self.header, self.footer)
        };
        let drawn =
            |band: Band, shown: BandState| (shown.is_on() && band.block.is_some()).then_some(band);
        (
            drawn(header, self.header_enabled),
            drawn(footer, self.footer_enabled),
        )
    }

    /// The register key of the band whose block is `id`, if one names it.
    #[must_use]
    pub(crate) fn register_of(&self, id: &TreeID) -> Option<MetaKey> {
        [
            (self.header, MetaKey::Header),
            (self.footer, MetaKey::Footer),
            (self.header_first, MetaKey::HeaderFirst),
            (self.footer_first, MetaKey::FooterFirst),
        ]
        .into_iter()
        .find(|(band, _)| band.block == Some(*id))
        .map(|(_, key)| key)
    }
}

ambre_core::crdt_names! {
    /// The alignments a band takes, by the name its register stores. A band
    /// is never justified (`PROSE-FEAT-171`).
    pub(crate) enum BandAlign {
        Left = "left",
        Center = "center",
        Right = "right",
    }
}

impl BandAlign {
    /// The band alignment `align` asks for, or `None` for justify.
    #[must_use]
    pub(crate) const fn of(align: Align) -> Option<Self> {
        match align {
            Align::Left => Some(Self::Left),
            Align::Center => Some(Self::Center),
            Align::Right => Some(Self::Right),
            Align::Justify => None,
        }
    }

    /// The paragraph alignment the band draws with.
    #[must_use]
    pub(crate) const fn align(self) -> Align {
        match self {
            Self::Left => Align::Left,
            Self::Center => Align::Center,
            Self::Right => Align::Right,
        }
    }
}

fn read_band<K: ambre_core::crdt::FieldKey>(holder: &Fields<K>, key: K) -> Band {
    let Some(map) = map_read(holder, key).map(Fields::<BandKey>::new) else {
        return Band::default();
    };
    let block = read_string(&map, BandKey::Block).and_then(|s| TreeID::try_from(s.as_str()).ok());
    // A name this build does not know draws on the left, as before.
    let align = read_string(&map, BandKey::Align)
        .and_then(|name| BandAlign::parse(&name))
        .map_or(Align::Left, BandAlign::align);
    Band { block, align }
}

/// The bands as the document holds them. A document written before them
/// reads as two hidden sides and no block (`PROSE-FEAT-064`).
#[must_use]
pub fn read_bands(doc: &LoroDoc, roots: &Roots) -> Bands {
    let Some(meta) = meta_read(doc, roots) else {
        return Bands::default();
    };
    bands_in(
        &meta,
        [
            MetaKey::Header,
            MetaKey::Footer,
            MetaKey::HeaderFirst,
            MetaKey::FooterFirst,
        ],
        MetaKey::DifferentFirstPage,
        blocks_read(doc, roots).as_ref(),
    )
}

/// The bands `holder` stores under four keys: the header, the footer, and the
/// same two of the first page. `first_page` is the switch of the last two.
pub(super) fn bands_in<K: ambre_core::crdt::FieldKey>(
    holder: &Fields<K>,
    [header, footer, header_first, footer_first]: [K; 4],
    first_page: K,
    tree: Option<&LoroTree>,
) -> Bands {
    let enabled = |key: K| {
        BandState::on_if(
            map_read(holder, key)
                .is_some_and(|map| read_bool(&Fields::new(map), BandKey::Enabled) == Some(true)),
        )
    };
    let live = |band: Band| Band {
        block: band.block.filter(|id| {
            tree.is_some_and(|tree| tree.contains(*id) && node_of(tree, id).is_some())
        }),
        ..band
    };
    Bands {
        header: live(read_band(holder, header)),
        footer: live(read_band(holder, footer)),
        header_first: live(read_band(holder, header_first)),
        footer_first: live(read_band(holder, footer_first)),
        header_enabled: enabled(header),
        footer_enabled: enabled(footer),
        different_first_page: FirstPage::own_if(read_bool(holder, first_page) == Some(true)),
    }
}

/// Whether a block holds a band rather than body text.
#[must_use]
pub(crate) fn is_band(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| read_bool(&node, NodeKey::Band) == Some(true))
}

/// Whether a block holds a footnote's text rather than body text.
#[must_use]
pub(crate) fn is_note(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| read_bool(&node, NodeKey::Note) == Some(true))
}

/// Whether a block stands outside the body flow: a band or a note. Such a
/// block is one paragraph a register or an entry names, so no structural
/// command may split, move or delete it.
#[must_use]
pub(crate) fn is_aside(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| {
        read_bool(&node, NodeKey::Band) == Some(true)
            || read_bool(&node, NodeKey::Note) == Some(true)
    })
}

/// The unit tests of the `band` module.
#[cfg(test)]
#[path = "band_tests.rs"]
mod tests;

/// The line of a band as the form carries it: its text, its page fields,
/// and its alignment (`PROSE-IO-165`). A date or a title field leaves as
/// what it shows on the first page, which no file holds as a field.
#[must_use]
pub fn ir_band(
    document: &LoroDoc,
    roots: &Roots,
    band: &Band,
    name: Option<&Validated<Name>>,
) -> Option<ambre_prose_form::IrBand> {
    let block = band.block.as_ref()?;
    let text = document::get_block_text(document, block);
    let mut parts: Vec<ambre_prose_form::IrBandPart> = Vec::new();
    let push_text =
        |parts: &mut Vec<ambre_prose_form::IrBandPart>, text: &str| match parts.last_mut() {
            Some(ambre_prose_form::IrBandPart::Text(held)) => held.push_str(text),
            _ => parts.push(ambre_prose_form::IrBandPart::Text(text.to_owned())),
        };
    for span in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = span else {
            continue;
        };
        let field = attributes.as_ref().and_then(|attributes| {
            attributes
                .iter()
                .find(|(key, _)| key.starts_with("f:"))
                .map(|(key, value)| field_of(key, value))
        });
        match field {
            None => push_text(&mut parts, &insert),
            Some(Some(HeaderField::PageNumber)) => {
                for _ in insert.chars() {
                    parts.push(ambre_prose_form::IrBandPart::Field(
                        ambre_prose_form::FieldKind::Page,
                    ));
                }
            }
            Some(Some(HeaderField::PageCount)) => {
                for _ in insert.chars() {
                    parts.push(ambre_prose_form::IrBandPart::Field(
                        ambre_prose_form::FieldKind::Pages,
                    ));
                }
            }
            Some(Some(field)) => {
                let shown = field_value(
                    document,
                    roots,
                    field,
                    BandPage {
                        page: Rank::<Page>::FIRST.next(),
                        count: Len::<Page>::ONE,
                        name,
                    },
                );
                for _ in insert.chars() {
                    push_text(&mut parts, &shown);
                }
            }
            Some(None) => {}
        }
    }
    let align = match band.align {
        Align::Center => Some(ambre_prose_form::style_model::Alignment::Center),
        Align::Right => Some(ambre_prose_form::style_model::Alignment::End),
        Align::Left | Align::Justify => None,
    };
    // The height is the Word writer's to measure, on the line it writes.
    Some(ambre_prose_form::IrBand {
        align,
        parts,
        height: ambre_core::PrintLength::ZERO,
    })
}
