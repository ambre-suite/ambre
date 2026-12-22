//! The catalogue of words: the reader of `locales/fr.po` and the Rust table
//! it becomes (`SETTINGS-068`, `SETTINGS-069`).
//!
//! The build script includes this file by path and writes the table into
//! `OUT_DIR`. The crate compiles it for its tests alone, so the page carries
//! no parser: each word reads its French at compile time.

use std::fmt::Write as _;

/// The `Plural-Forms` header the French catalogue MUST state. The rule
/// itself is [`crate::Locale::plural`]: the header only proves that the
/// file and the code agree.
pub const FRENCH_PLURAL_FORMS: &str = "nplurals=2; plural=(n > 1);";

/// The separator gettext writes between a context and its English words.
pub const CONTEXT_SEPARATOR: char = '\u{4}';

/// One entry of the catalogue, read from the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The context that tells two meanings of one English text apart.
    pub context: Option<String>,
    /// The English words, the key.
    pub english: String,
    /// The English plural, for a sentence that counts.
    pub english_plural: Option<String>,
    /// The French forms: one, or one per plural form.
    pub french: Vec<String>,
    /// Whether a translator marked the entry for review. A fuzzy entry
    /// reads as missing, as gettext reads it.
    pub fuzzy: bool,
}

impl Entry {
    /// The key the table sorts and looks up: the context, the separator,
    /// then the English words.
    #[must_use]
    pub fn key(&self) -> String {
        self.context.as_ref().map_or_else(
            || self.english.clone(),
            |context| format!("{context}{CONTEXT_SEPARATOR}{}", self.english),
        )
    }
}

/// A catalogue read from its file: its header and its entries.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Catalogue {
    /// The `Plural-Forms` value of the header, if it states one.
    pub plural_forms: Option<String>,
    /// Every entry but the header, in file order.
    pub entries: Vec<Entry>,
}

/// The field a quoted line continues.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Context,
    English,
    EnglishPlural,
    /// `msgstr`, or `msgstr[0]`: the French singular.
    FrenchOne,
    /// `msgstr[1]`: the French plural.
    FrenchOther,
}

/// An entry while its lines are read.
#[derive(Default)]
struct Pending {
    context: Option<String>,
    english: Option<String>,
    english_plural: Option<String>,
    french: Vec<String>,
    fuzzy: bool,
}

/// Read a catalogue in the gettext format: comments, flags, `msgctxt`,
/// `msgid`, `msgid_plural`, `msgstr` and `msgstr[n]`, each value one or more
/// quoted strings.
///
/// # Errors
///
/// A line the format does not know, a quoted string that does not close, a
/// third French form, or an entry with no `msgid`. The message names the
/// line of the file.
pub fn parse(text: &str) -> Result<Catalogue, String> {
    let mut catalogue = Catalogue::default();
    let mut pending: Option<Pending> = None;
    let mut field: Option<Field> = None;
    for (index, raw) in text.lines().enumerate() {
        let at = |what: String| format!("fr.po line {}: {what}", index + 1);
        let line = raw.trim();
        // A blank line, or a comment or a flag after a `msgid`, closes the
        // entry being read.
        let closes = line.is_empty()
            || (line.starts_with('#') && pending.as_ref().is_some_and(|p| p.english.is_some()))
            || (matches!(line.split_whitespace().next(), Some("msgctxt" | "msgid"))
                && pending.as_ref().is_some_and(|p| p.english.is_some()));
        if closes {
            finish(&mut catalogue, pending.take()).map_err(at)?;
            field = None;
        }
        if line.is_empty() {
            continue;
        }
        if let Some(flags) = line.strip_prefix("#,") {
            pending.get_or_insert_default().fuzzy |=
                flags.split(',').any(|flag| flag.trim() == "fuzzy");
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let value = || unquote(rest.trim()).map_err(at);
        let entry = pending.get_or_insert_default();
        match keyword {
            "msgctxt" => {
                entry.context = Some(value()?);
                field = Some(Field::Context);
            }
            "msgid" => {
                entry.english = Some(value()?);
                field = Some(Field::English);
            }
            "msgid_plural" => {
                entry.english_plural = Some(value()?);
                field = Some(Field::EnglishPlural);
            }
            "msgstr" | "msgstr[0]" if entry.french.is_empty() => {
                entry.french.push(value()?);
                field = Some(Field::FrenchOne);
            }
            "msgstr[1]" if entry.french.len() == 1 => {
                entry.french.push(value()?);
                field = Some(Field::FrenchOther);
            }
            _ if keyword.starts_with("msgstr") => {
                return Err(at(format!(
                    "{keyword} out of order: the French takes one form, or two"
                )));
            }
            _ if line.starts_with('"') => {
                let more = unquote(line).map_err(at)?;
                let target = match field {
                    Some(Field::Context) => entry.context.as_mut(),
                    Some(Field::English) => entry.english.as_mut(),
                    Some(Field::EnglishPlural) => entry.english_plural.as_mut(),
                    Some(Field::FrenchOne) => entry.french.first_mut(),
                    Some(Field::FrenchOther) => entry.french.get_mut(1),
                    None => None,
                };
                target
                    .ok_or_else(|| at("a string that continues nothing".to_owned()))?
                    .push_str(&more);
            }
            _ => return Err(at(format!("unknown keyword {keyword}"))),
        }
    }
    finish(&mut catalogue, pending)
        .map_err(|what| format!("fr.po line {}: {what}", text.lines().count() + 1))?;
    Ok(catalogue)
}

/// Close the entry being read: the header fills the plural rule, any other
/// entry joins the catalogue.
fn finish(catalogue: &mut Catalogue, pending: Option<Pending>) -> Result<(), String> {
    let Some(done) = pending else {
        return Ok(());
    };
    let english = done
        .english
        .ok_or_else(|| "an entry with no msgid".to_owned())?;
    if english.is_empty() && done.context.is_none() {
        let header = done.french.first().cloned().unwrap_or_default();
        catalogue.plural_forms = header
            .lines()
            .find_map(|l| l.strip_prefix("Plural-Forms:"))
            .map(|v| v.trim().to_owned());
        return Ok(());
    }
    catalogue.entries.push(Entry {
        context: done.context,
        english,
        english_plural: done.english_plural,
        french: done.french,
        fuzzy: done.fuzzy,
    });
    Ok(())
}

/// The text of one quoted string of the format, its escapes read.
fn unquote(quoted: &str) -> Result<String, String> {
    let inner = quoted
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or_else(|| format!("not a quoted string: {quoted}"))?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            other => return Err(format!("unknown escape \\{}", other.unwrap_or(' '))),
        }
    }
    Ok(out)
}

/// The holes of `text`, sorted: each `{...}`, a doubled brace aside. A
/// hole that holds a format spec reads as `:`, which no word may name, so
/// a value is formatted before a sentence names it.
fn holes(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        let tail = rest.get(at..).unwrap_or_default();
        if tail.starts_with("{{") || tail.starts_with("}}") {
            rest = tail.get(2..).unwrap_or_default();
            continue;
        }
        match tail.strip_prefix('{').and_then(|open| open.split_once('}')) {
            Some((name, after)) => {
                found.push(if name.contains(':') { ":" } else { name });
                rest = after;
            }
            None => rest = tail.get(1..).unwrap_or_default(),
        }
    }
    found.sort_unstable();
    found
}

/// Why a catalogue cannot become the table.
///
/// # Errors
///
/// A header with another plural rule, a key that two entries hold, or a
/// plural entry without its two French forms. Also a French that names
/// other values than its English. The two must hold each hole as often,
/// and no hole may hold a format spec.
pub fn check(catalogue: &Catalogue) -> Result<(), String> {
    if catalogue.plural_forms.as_deref() != Some(FRENCH_PLURAL_FORMS) {
        return Err(format!(
            "fr.po states Plural-Forms {:?}; the French rule of the code is {FRENCH_PLURAL_FORMS:?}",
            catalogue.plural_forms
        ));
    }
    let mut keys = std::collections::BTreeSet::new();
    for entry in &catalogue.entries {
        if !keys.insert(entry.key()) {
            return Err(format!("fr.po holds {:?} twice", entry.english));
        }
        let english = match (&entry.english_plural, entry.french.len()) {
            (None, 1) => vec![&entry.english],
            (Some(plural), 2) => vec![&entry.english, plural],
            (None, _) => return Err(format!("fr.po: {:?} needs one msgstr", entry.english)),
            (Some(_), _) => {
                return Err(format!(
                    "fr.po: {:?} needs msgstr[0] and msgstr[1]",
                    entry.english
                ));
            }
        };
        for (en, fr) in english.into_iter().zip(&entry.french) {
            let named = holes(en);
            if named.contains(&":") || (!fr.is_empty() && holes(fr) != named) {
                return Err(format!("fr.po: {fr:?} names other values than {en:?}"));
            }
        }
    }
    Ok(())
}

/// The two tables of a catalogue, as Rust expressions: the single words,
/// then the counted sentences. Each is sorted by key, and `crate::locale`
/// searches it at compile time. A fuzzy or empty translation stays out, so the
/// word that reads it does not compile.
#[must_use]
pub fn render(catalogue: &Catalogue) -> (String, String) {
    let mut singles: Vec<(String, &str)> = Vec::new();
    let mut plurals: Vec<(String, &str, &str, &str)> = Vec::new();
    for entry in catalogue.entries.iter().filter(|e| !e.fuzzy) {
        match (&entry.english_plural, entry.french.as_slice()) {
            (None, [french]) if !french.is_empty() => singles.push((entry.key(), french)),
            (Some(plural), [one, other]) if !one.is_empty() && !other.is_empty() => {
                plurals.push((entry.key(), plural, one, other));
            }
            _ => {}
        }
    }
    singles.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    plurals.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut single_rows = String::from("&[\n");
    for (key, french) in &singles {
        let _ = writeln!(single_rows, "    ({key:?}, {french:?}),");
    }
    single_rows.push_str("]\n");
    let mut plural_rows = String::from("&[\n");
    for (key, plural, one, other) in &plurals {
        let _ = writeln!(
            plural_rows,
            "    ({key:?}, ({plural:?}, {one:?}, {other:?})),"
        );
    }
    plural_rows.push_str("]\n");
    (single_rows, plural_rows)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "catalogue_tests.rs"]
mod tests;
