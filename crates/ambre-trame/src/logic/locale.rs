// ambre-trame/src/logic/locale.rs
// The workbook's locale and the reader's half (`ambre-spec-locale.md`).
//
// The register is one key of `meta`. A cell stores its number, its date and
// its formula in no locale (`LOCALE-014`). A view or an export applies the
// forms, and a typed text has them undone.

use super::{TrameOutcome, TrameState};
use crate::CellPos;
use crate::message::{
    CellFormat, CellStyle, CellText, DateParts, Decimals, DisplayForm, SourceForm, TrameEvent,
};
use ambre_client_core::decimal::DecimalPlace;
use ambre_client_core::{CurrencyCode, DocumentLocale, Entry, Grouping, NumberForms, ReaderLocale};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Len;
use ambre_core::schema::MetaKey;
use ambre_core::{Bounded, Validated};
use loro::LoroValue;

impl TrameState {
    /// The workbook's locale, [`DocumentLocale::NONE`] when the register is
    /// absent or holds no well-formed tag.
    #[must_use]
    pub fn document_locale(&self) -> DocumentLocale {
        let value = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .get(MetaKey::Locale.as_str())
            .and_then(|value| value.into_value().ok());
        match value {
            Some(LoroValue::String(text)) => DocumentLocale::from_register(Some(text.as_str())),
            _ => DocumentLocale::NONE,
        }
    }

    /// The reader's own locale and convention.
    #[must_use]
    pub fn reader_locale(&self) -> &ReaderLocale {
        &self.reader
    }

    /// The forms this reader sees numbers and dates in.
    pub(super) fn shown_forms(&self) -> NumberForms {
        self.reader.shown(&self.document_locale()).forms()
    }

    /// The forms this reader types numbers and dates in.
    pub(super) fn typed_forms(&self) -> NumberForms {
        self.reader.typed(&self.document_locale()).forms()
    }

    /// The forms an export writes in: the workbook's, whoever runs it
    /// (`LOCALE-020`). No export of this build names a locale of its own, so
    /// the request half of the order is none (`LOCALE-011`).
    pub(super) fn export_forms(&self) -> NumberForms {
        ambre_client_core::resolve(None, &self.document_locale()).forms()
    }

    /// The event that tells the view the workbook's locale and the reader's
    /// half it is read under.
    pub(super) fn locale_state_event(&self) -> TrameEvent {
        TrameEvent::LocaleState {
            document: self.document_locale(),
            reader: self.reader.clone(),
        }
    }

    /// Write `locale` into the register: one delta, and no cell moves
    /// (`LOCALE-009`). The same locale writes nothing.
    pub(super) fn set_document_locale(&mut self, locale: &DocumentLocale) -> TrameOutcome {
        if *locale == self.document_locale() {
            return TrameOutcome::display_only(vec![]);
        }
        let meta = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
        let _ = match locale.as_str() {
            Some(tag) => meta.insert(MetaKey::Locale.as_str(), tag),
            None => meta.delete(MetaKey::Locale.as_str()),
        };
        self.doc.commit();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![self.locale_state_event(), TrameEvent::DataReset],
            update,
            ephemeral: None,
        }
    }

    /// Write the locale a new document takes from its creator (`LOCALE-019`).
    /// The write opens the document, so no undo takes it back (`UNDO-032`).
    pub(super) fn seed_document_locale(&mut self, locale: &DocumentLocale) -> TrameOutcome {
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.set_document_locale(locale)
    }

    /// Hold the reader's half, with no event: a state built before any
    /// viewport is served. A live view takes
    /// [`TrameCommand::SetReaderLocale`](crate::TrameCommand::SetReaderLocale).
    pub fn adopt_reader_locale(&mut self, reader: ReaderLocale) {
        self.reader = reader;
    }

    /// Hold the language of the interface, and repaint the words of the pivot
    /// tables.
    pub(super) fn set_language(&mut self, language: ambre_commands::Locale) -> TrameOutcome {
        let moved = std::mem::replace(&mut self.language, language) != language;
        TrameOutcome::display_only(if moved && self.shows_pivots() {
            vec![TrameEvent::DataReset]
        } else {
            Vec::new()
        })
    }

    /// Hold the reader's half and repaint: nothing is written
    /// (`LOCALE-017`).
    pub(super) fn set_reader_locale(&mut self, reader: ReaderLocale) -> TrameOutcome {
        if reader == self.reader {
            return TrameOutcome::display_only(vec![]);
        }
        self.reader = reader;
        TrameOutcome::display_only(vec![self.locale_state_event(), TrameEvent::DataReset])
    }

    /// What `text`, typed or pasted over the cell at `at`, stores: read in the
    /// reader's forms, in whatever way it came in (`TRAME-445`).
    ///
    /// * A number becomes the canonical one (`TRAME-237`, `TRAME-238`), and a
    ///   date its day serial (`LOCALE-014`).
    /// * A formula takes the canonical separators (`LOCALE-018`).
    /// * A code such as `007` stays a text, behind the quote prefix
    ///   (`TRAME-454`).
    /// * Any other text is kept as typed, and so is each one a cell in the Text
    ///   format takes (`TRAME-453`).
    pub(super) fn typed_source(&self, at: CellPos, text: CellText<SourceForm>) -> Typed {
        if text.is_formula() {
            let forms = self.typed_forms();
            return Typed::plain(canonical_formula(text.as_str(), &forms));
        }
        if self.style_of(at).format == CellFormat::Text {
            return Typed::plain(text.into_string());
        }
        self.read_text(text.into_string())
    }

    /// What `text` stores in a cell with no format of its own.
    fn read_text(&self, text: String) -> Typed {
        let document = self.document_locale();
        let Some(entry) = self.typed_forms().read_entry(&text, &document) else {
            return Typed::plain(text);
        };
        let (text, format) = match entry {
            Entry::Number(value) => (value, None),
            Entry::Code => (format!("{}{text}", ambre_xlsx::book::QUOTE_PREFIX), None),
            Entry::Percent { value, places } => (value, Some(TypedFormat::Percent(places))),
            Entry::Amount {
                value,
                code,
                places,
            } => (value, Some(TypedFormat::Currency(code, places))),
            Entry::Date(date) => match day_serial(date) {
                Some(serial) => (serial.get().to_string(), Some(TypedFormat::Date)),
                None => (text, None),
            },
            Entry::Time(value) => (value, Some(TypedFormat::Time)),
        };
        Typed {
            text: CellText::new(text),
            format,
        }
    }

    fn style_of(&self, at: CellPos) -> &CellStyle {
        self.styles.get(&at).unwrap_or(&self.style_base)
    }

    /// Show what a reader typed at `at` as they typed it. A `General` cell
    /// takes the format, and a cell with a format of its own keeps it
    /// (`TRAME-453`). The caller commits.
    pub(super) fn format_typed(&mut self, at: CellPos, format: &TypedFormat) {
        let mut style = self.style_of(at).clone();
        if style.format != CellFormat::General {
            return;
        }
        let shown = |places: &Len<DecimalPlace>| {
            u8::try_from(places.get())
                .ok()
                .map(|places| Bounded::<Decimals>::new(places).unwrap_or(Bounded::MAX))
        };
        match format {
            TypedFormat::Date => style.format = CellFormat::Date,
            TypedFormat::Time => style.format = CellFormat::Time,
            TypedFormat::Percent(places) => {
                style.format = CellFormat::Percent;
                style.decimals = shown(places);
            }
            TypedFormat::Currency(code, places) => {
                style.format = CellFormat::Currency;
                style.decimals = shown(places);
                style.currency = Some(code.clone());
            }
        }
        self.styles.insert(at, style);
        let _ = self.write_cell_style(at);
    }

    /// The edit-bar text of a stored `source` at `at`, in the forms this reader
    /// types in (`LOCALE-023`). A date, a time and a percentage read as they are
    /// typed (`TRAME-455`). A commit of it back stores `source` again.
    pub(super) fn edit_bar_text(
        &self,
        at: CellPos,
        source: CellText<DisplayForm>,
    ) -> CellText<DisplayForm> {
        let forms = self.typed_forms();
        if let Some(shown) = self.typed_again(at, source.as_str(), &forms) {
            return CellText::new(shown);
        }
        // A cell in the Text format takes its text as typed, marks included.
        let is_formula = source.as_str().starts_with('=');
        if !is_formula && self.style_of(at).format == CellFormat::Text {
            return source;
        }
        if forms.is_neutral() {
            return source;
        }
        CellText::new(if is_formula {
            localized_formula(source.as_str(), &forms)
        } else {
            forms.localize(source.as_str(), Grouping::Ungrouped)
        })
    }

    /// The date, the time or the percentage that types the number `source`
    /// again. `None` when no text of the format of the cell gives that very
    /// number back, so an edit that changes nothing never rounds a value.
    fn typed_again(&self, at: CellPos, source: &str, forms: &NumberForms) -> Option<String> {
        let format = &self.style_of(at).format;
        if !matches!(
            format,
            CellFormat::Date | CellFormat::Time | CellFormat::Percent
        ) {
            return None;
        }
        let value = crate::logic::formula::types::finite_number(source)?;
        let serial = ambre_core::Instant::<ambre_core::SheetDateTime>::new(value);
        let shown = match format {
            CellFormat::Date => ambre_client_core::number_pattern::format_date(serial, forms),
            CellFormat::Time => ambre_client_core::number_pattern::format_time(serial),
            _ => forms.typed_percent(source)?,
        };
        (self.read_text(shown.clone()).text.as_str() == source).then_some(shown)
    }
}

/// What a typed text stores, and the format it was typed in.
pub(super) struct Typed {
    /// The text the cell stores.
    pub(super) text: CellText<SourceForm>,
    /// The format a `General` cell takes from it.
    pub(super) format: Option<TypedFormat>,
}

impl Typed {
    fn plain(text: String) -> Self {
        Self {
            text: CellText::new(text),
            format: None,
        }
    }
}

/// The format a typed text shows itself in.
pub(super) enum TypedFormat {
    Date,
    Time,
    Percent(Len<DecimalPlace>),
    Currency(Validated<CurrencyCode>, Len<DecimalPlace>),
}

/// The day serial of a typed date, `None` for a day its month lacks.
pub(super) fn day_serial(
    date: ambre_client_core::TypedDate,
) -> Option<ambre_core::Instant<ambre_core::SheetDay>> {
    DateParts::of_typed(date).map(DateParts::serial)
}

/// Whether `forms` writes a formula with a semicolon between arguments: the
/// forms whose decimal mark is the comma.
fn semicolon_arguments(forms: &NumberForms) -> bool {
    forms.localize("0.5", Grouping::Ungrouped) == "0,5"
}

/// The scan state of a formula text, outside or inside a quoted run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    /// Outside any quote.
    None,
    /// Inside a `"` string literal.
    Text,
    /// Inside a `'` quoted sheet name.
    Sheet,
}

/// The number literal being scanned, and whether its decimal mark is spent.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Literal {
    /// No number literal is open.
    Closed,
    /// A literal is open, before its decimal mark.
    Whole,
    /// A literal is open, past its decimal mark or its exponent.
    Spent,
}

/// `canonical` with the separators of `forms`: `=SUM(1.5,2)` reads
/// `=SUM(1,5;2)` in French. Text in quotes is kept verbatim.
fn localized_formula(canonical: &str, forms: &NumberForms) -> String {
    if !semicolon_arguments(forms) {
        return canonical.to_owned();
    }
    translate(canonical, |c, literal, next_is_digit| match c {
        '.' if literal == Literal::Whole && next_is_digit => (',', Literal::Spent),
        ',' => (';', Literal::Closed),
        _ => (c, Literal::Closed),
    })
}

/// `typed` in the canonical separators: the inverse of
/// [`localized_formula`]. A canonical text typed as it stands is kept,
/// since a comma after a decimal point ends the literal.
fn canonical_formula(typed: &str, forms: &NumberForms) -> String {
    if !semicolon_arguments(forms) {
        return typed.to_owned();
    }
    translate(typed, |c, literal, next_is_digit| match c {
        ',' if literal == Literal::Whole && next_is_digit => ('.', Literal::Spent),
        '.' if literal == Literal::Whole => ('.', Literal::Spent),
        ';' => (',', Literal::Closed),
        _ => (c, Literal::Closed),
    })
}

/// Rewrite each character of `formula` outside quotes through `swap`. It
/// sees the state of the number literal and whether a digit follows. It
/// answers the character and the state after it.
fn translate(formula: &str, swap: impl Fn(char, Literal, bool) -> (char, Literal)) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::with_capacity(formula.len());
    let mut quote = Quote::None;
    let mut literal = Literal::Closed;
    // A letter, a digit, `_` or `$` before a digit makes it part of a
    // reference or a name, `A1`, never a literal.
    let mut after_word = false;
    for (at, &c) in chars.iter().enumerate() {
        let next_is_digit = chars.get(at + 1).is_some_and(char::is_ascii_digit);
        match quote {
            Quote::Text => {
                if c == '"' {
                    quote = Quote::None;
                }
                out.push(c);
                continue;
            }
            Quote::Sheet => {
                if c == '\'' {
                    quote = Quote::None;
                }
                out.push(c);
                continue;
            }
            Quote::None => {}
        }
        match c {
            '"' => {
                quote = Quote::Text;
                literal = Literal::Closed;
                after_word = false;
                out.push(c);
            }
            '\'' => {
                quote = Quote::Sheet;
                literal = Literal::Closed;
                after_word = false;
                out.push(c);
            }
            d if d.is_ascii_digit() => {
                if literal == Literal::Closed && !after_word {
                    literal = Literal::Whole;
                }
                out.push(d);
            }
            'e' | 'E' if literal != Literal::Closed => {
                literal = Literal::Spent;
                out.push(c);
            }
            '+' | '-' if literal == Literal::Spent && out.ends_with(['e', 'E']) => {
                out.push(c);
            }
            _ => {
                let (swapped, next) = swap(c, literal, next_is_digit);
                out.push(swapped);
                after_word = c.is_alphanumeric() || matches!(c, '_' | '$');
                literal = if after_word { Literal::Closed } else { next };
            }
        }
    }
    out
}

/// The unit tests of the locale module.
#[cfg(test)]
#[path = "locale_tests.rs"]
mod tests;
