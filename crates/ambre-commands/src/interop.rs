//! The words of an import or an export, rendered once in the interface
//! language (`INTEROP-007`, `INTEROP-011`, `SETTINGS-054`).
//!
//! `ambre-client-core` carries the report, the answer and the error as typed
//! values. Each application names its constructs and gives each its words
//! through [`ConstructWords`]. This module writes the sentence.

use ambre_client_core::ExportFilename;
use ambre_client_core::interop::{
    Construct, ConversionReport, Direction, FileFormat, InteropAnswer, InteropError, Occurrences,
    Outcome,
};
use ambre_core::Count;

use crate::{TitleWords, shown, tr, trf, trn};

/// The words a person reads for one construct, and for several of it. A
/// report counts a lost construct as `label (n)`, so only a carried one reads
/// the plural.
pub trait ConstructWords: Construct {
    /// The words for one of it.
    fn words(self) -> TitleWords;

    /// The words for several of it.
    fn plural_words(self) -> TitleWords {
        self.words()
    }
}

/// How many lost constructs a sentence names per outcome before it counts the
/// rest. A list nobody reads at the corner of a screen says nothing.
const NAMED_PER_OUTCOME: usize = 3;

/// The words a person reads for a file format.
#[must_use]
pub fn format(format: FileFormat) -> &'static str {
    match format {
        FileFormat::Ambre => tr!("Ambre file"),
        FileFormat::Markdown => tr!("Markdown"),
        FileFormat::Docx => tr!("Word document"),
        FileFormat::Csv => tr!("CSV"),
        FileFormat::Svg => tr!("SVG"),
        FileFormat::Image => tr!("picture"),
        FileFormat::Pdf => tr!("PDF"),
        FileFormat::Pptx => tr!("PowerPoint"),
        FileFormat::Xlsx => tr!("Excel workbook"),
        FileFormat::Ods => tr!("OpenDocument spreadsheet"),
        FileFormat::Odt => tr!("OpenDocument text"),
        FileFormat::Html => tr!("HTML document"),
        FileFormat::Figma => tr!("Figma file"),
        FileFormat::Miro => tr!("Miro board"),
        FileFormat::Odp => tr!("OpenDocument presentation"),
    }
}

/// The verb a clause reads for an outcome that lost something.
fn verb(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Carried => tr!("carried"),
        Outcome::Moved => tr!("moved"),
        Outcome::Approximated => tr!("approximated"),
        Outcome::Dropped => tr!("dropped"),
    }
}

/// `a, b and c`, in the interface language.
fn listed(items: &[String]) -> Option<String> {
    let (last, rest) = items.split_last()?;
    Some(if rest.is_empty() {
        last.clone()
    } else {
        trf!("{head} and {last}", head = rest.join(", "), last = last)
    })
}

/// One entry of a report with its words. The sentence reads these, so its
/// code is written once in the Main instance and not once per application.
struct Line {
    outcome: Outcome,
    count: Count<Occurrences>,
    words: TitleWords,
    plural: TitleWords,
}

/// The entries of `report` with their words.
fn lines<C: ConstructWords>(report: &ConversionReport<C>) -> Vec<Line> {
    report
        .entries()
        .iter()
        .map(|entry| Line {
            outcome: entry.outcome,
            count: entry.count,
            words: entry.construct.words(),
            plural: entry.construct.plural_words(),
        })
        .collect()
}

/// The report as one sentence (`INTEROP-007`). An import opens on what it
/// carried. Each outcome that lost something follows, worst last, naming its
/// first constructs and counting the rest. A report with nothing to say
/// answers `None`.
#[must_use]
pub fn sentence<C: ConstructWords>(report: &ConversionReport<C>) -> Option<String> {
    sentence_of(report.direction(), &lines(report))
}

/// [`sentence`], once its entries carry their words.
fn sentence_of(direction: Direction, lines: &[Line]) -> Option<String> {
    let head = carried_clause(direction, lines);
    let losses = [Outcome::Moved, Outcome::Approximated, Outcome::Dropped]
        .into_iter()
        .filter_map(|outcome| loss_clause(lines, outcome));
    let mut parts: Vec<String> = head.into_iter().chain(losses).collect();
    let first = parts.first_mut()?;
    if let Some(initial) = first.chars().next() {
        let capital: String = initial.to_uppercase().collect();
        first.replace_range(..initial.len_utf8(), &capital);
    }
    Some(parts.join(tr!("; ")))
}

/// `imported 2 rows and 3 columns`, or nothing for an export or an import that
/// counts nothing it carried.
fn carried_clause(direction: Direction, lines: &[Line]) -> Option<String> {
    if direction == Direction::Export {
        return None;
    }
    let carried: Vec<String> = lines
        .iter()
        .filter(|line| line.outcome == Outcome::Carried)
        .map(|line| {
            let noun = if line.count.get() == 1 {
                &line.words
            } else {
                &line.plural
            };
            format!("{} {}", line.count, shown(noun))
        })
        .collect();
    let list = listed(&carried)?;
    Some(trf!("imported {list}", list = list))
}

/// `dropped: footnote (2), HTML, and 3 more`, or nothing when no entry met
/// `outcome`.
fn loss_clause(lines: &[Line], outcome: Outcome) -> Option<String> {
    let met: Vec<&Line> = lines.iter().filter(|l| l.outcome == outcome).collect();
    if met.is_empty() {
        return None;
    }
    let named: Vec<String> = met
        .iter()
        .take(NAMED_PER_OUTCOME)
        .map(|line| {
            let label = shown(&line.words);
            match line.count.get() {
                1 => label.to_owned(),
                _ => format!("{label} ({})", line.count),
            }
        })
        .collect();
    let rest = met.len().saturating_sub(named.len());
    let list = if rest == 0 {
        named.join(", ")
    } else {
        trn!(
            "{named}, and {count} more",
            "{named}, and {count} more",
            rest,
            named = named.join(", ")
        )
    };
    Some(trf!("{verb}: {list}", verb = verb(outcome), list = list))
}

/// The words of an error that left nothing converted (`INTEROP-004`). A
/// refusal detail of the converter stays in English, after its kind.
#[must_use]
pub fn error(error: &InteropError) -> String {
    match error {
        InteropError::ParseFailed(refusal) => {
            trf!("the file could not be read: {refusal}", refusal = refusal)
        }
        InteropError::TooLarge(size) => trf!(
            "the file is too large to import ({size} bytes)",
            size = size
        ),
        InteropError::Stopped(cause) => {
            trf!("the conversion stopped: {}", crate::failure::stop(cause))
        }
    }
}

/// What the user reads for an answer, if anything (`INTEROP-007`,
/// `INTEROP-011`). A progress reads nothing: the view draws a bar.
#[must_use]
pub fn message<C: ConstructWords>(answer: &InteropAnswer<C>) -> Option<String> {
    match answer {
        InteropAnswer::ImportCompleted { report } => {
            Some(imported(report.format(), sentence(report)))
        }
        InteropAnswer::ExportReady { file, report } => {
            Some(exported(&file.filename, sentence(report)))
        }
        InteropAnswer::Progress(_) => None,
        InteropAnswer::Failed(failure) => Some(failed(failure.direction, &failure.error)),
    }
}

/// The toast of a finished import.
fn imported(format_read: FileFormat, sentence: Option<String>) -> String {
    sentence.unwrap_or_else(|| trf!("Imported the {} file", format(format_read)))
}

/// The toast of a finished export.
fn exported(filename: &ExportFilename, sentence: Option<String>) -> String {
    match sentence {
        Some(sentence) => trf!(
            "Exported {filename}; {sentence}",
            filename = filename,
            sentence = sentence
        ),
        None => trf!("Exported {filename}", filename = filename),
    }
}

/// The toast of a conversion that produced nothing.
fn failed(direction: Direction, failure: &InteropError) -> String {
    match direction {
        Direction::Import => trf!("Import failed: {}", error(failure)),
        Direction::Export => trf!("Export failed: {}", error(failure)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Locale, show_locale, words};
    use ambre_core::{Count, StopCause};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Thing {
        Row,
        Column,
        Footnote,
        Html,
        Table,
        Gradient,
    }

    impl Construct for Thing {}

    impl ConstructWords for Thing {
        fn words(self) -> TitleWords {
            match self {
                Self::Row => words!("row"),
                Self::Column => words!("column"),
                Self::Footnote => words!("footnote"),
                Self::Html => words!("HTML"),
                Self::Table => words!("table"),
                Self::Gradient => words!("gradient"),
            }
        }

        fn plural_words(self) -> TitleWords {
            match self {
                Self::Row => words!("rows"),
                Self::Column => words!("columns"),
                other => other.words(),
            }
        }
    }

    fn import() -> ConversionReport<Thing> {
        ConversionReport::new(Direction::Import, FileFormat::Markdown)
    }

    /// `INTEROP-007`: a report reads as one sentence. It opens on what an
    /// import carried, then names each loss by outcome with its count.
    #[test]
    fn a_report_reads_as_one_sentence() {
        show_locale(Locale::En);
        assert_eq!(sentence(&import()), None);
        let mut report = import();
        report.record_count(Thing::Row, Outcome::Carried, Count::new(2));
        report.record(Thing::Column, Outcome::Carried);
        assert_eq!(
            sentence(&report).as_deref(),
            Some("Imported 2 rows and 1 column")
        );
        report.record(Thing::Footnote, Outcome::Dropped);
        report.record(Thing::Footnote, Outcome::Dropped);
        report.record(Thing::Html, Outcome::Dropped);
        report.record(Thing::Table, Outcome::Moved);
        assert_eq!(
            sentence(&report).as_deref(),
            Some("Imported 2 rows and 1 column; moved: table; dropped: footnote (2), HTML")
        );
    }

    /// An export carries no head, and a long list counts what it does not
    /// name.
    #[test]
    fn a_long_list_names_three_and_counts_the_rest() {
        show_locale(Locale::En);
        let mut report = ConversionReport::new(Direction::Export, FileFormat::Svg);
        report.record(Thing::Row, Outcome::Carried);
        for thing in [
            Thing::Footnote,
            Thing::Html,
            Thing::Table,
            Thing::Gradient,
            Thing::Column,
        ] {
            report.record(thing, Outcome::Dropped);
        }
        assert_eq!(
            sentence(&report).as_deref(),
            Some("Dropped: footnote, HTML, table, and 2 more")
        );
    }

    /// `INTEROP-011`: every answer but a progress reads as a message, a failure
    /// naming its direction and its reason, a clean import its format.
    #[test]
    fn every_answer_but_a_progress_reads_as_a_message() {
        show_locale(Locale::En);
        let failed: InteropAnswer<Thing> = InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(StopCause::NothingToConvert),
        );
        assert_eq!(
            message(&failed).as_deref(),
            Some("Export failed: the conversion stopped: there is nothing to convert")
        );
        let clean = InteropAnswer::ImportCompleted { report: import() };
        assert_eq!(
            message(&clean).as_deref(),
            Some("Imported the Markdown file")
        );
        let progress: InteropAnswer<Thing> =
            InteropAnswer::Progress(ambre_client_core::interop::ConversionProgress::new(
                Direction::Import,
                Count::new(1),
                Count::new(2),
            ));
        assert_eq!(message(&progress), None);
    }

    /// `SETTINGS-054`: a report and a failure read in the interface language
    /// of the page, with the French no-break space before a colon.
    #[test]
    fn a_report_and_a_failure_read_the_interface_language() {
        let mut report = import();
        report.record_count(Thing::Row, Outcome::Carried, Count::new(2));
        report.record(Thing::Footnote, Outcome::Dropped);
        let failed: InteropAnswer<Thing> = InteropAnswer::failed(
            Direction::Import,
            InteropError::Stopped(StopCause::NothingToConvert),
        );
        show_locale(Locale::Fr);
        let french = sentence(&report);
        let failure = message(&failed);
        show_locale(Locale::En);
        assert_eq!(
            french.as_deref(),
            Some("Import\u{e9}\u{a0}: 2 lignes\u{a0}; abandonn\u{e9}\u{a0}: note de bas de page")
        );
        assert_eq!(
            failure.as_deref(),
            Some(
                "\u{c9}chec de l'import\u{a0}: la conversion s'est arr\u{ea}t\u{e9}e\u{a0}: \
                 il n'y a rien \u{e0} convertir"
            )
        );
    }
}
