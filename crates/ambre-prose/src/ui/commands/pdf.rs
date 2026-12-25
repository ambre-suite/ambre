//! What the PDF export asks: the language the file declares.

/// The language a PDF export declares, as its options dialog offers it
/// (`PROSE-IO-130`). The document's own comes first: it is the file the
/// export writes when the person changes nothing (`PROSE-IO-032`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfLanguage {
    /// The request names none, so the file takes the document's own.
    Document,
    English,
    French,
}

impl PdfLanguage {
    /// The locale the request carries. A tag that does not parse names
    /// none, so the file falls back to the document's own.
    #[must_use]
    pub fn locale(self) -> ambre_client_core::DocumentLocale {
        ambre_client_core::DocumentLocale::parse(match self {
            Self::Document => return ambre_client_core::DocumentLocale::NONE,
            Self::English => "en",
            Self::French => "fr",
        })
        .unwrap_or(ambre_client_core::DocumentLocale::NONE)
    }
}

/// The languages the options dialog of the PDF export offers, in order.
pub const PDF_LANGUAGES: &[ambre_commands::options::Choice<PdfLanguage>] = &[
    ambre_commands::options::Choice {
        value: PdfLanguage::Document,
        words: ambre_commands::words!("The language of the document"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::English,
        words: ambre_commands::words!("English"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::French,
        words: ambre_commands::words!("French"),
    },
];

/// What the row `PDF (.pdf)...` asks before it writes the file
/// (`CHROME-303`, `PROSE-IO-130`): the language the file declares. The pages
/// are the ones the screen shows, so no question changes them
/// (`PROSE-IO-037`).
#[must_use]
pub fn pdf_options() -> ambre_commands::options::OptionsAsk<crate::message::ProseCommand> {
    use ambre_commands::options::{Choice, OptionsAsk, Question, Questions};
    OptionsAsk {
        title: ambre_commands::words!("Export as PDF"),
        notes: vec![ambre_commands::words!(
            "The file holds the pages the screen shows, on the paper of the document."
        )],
        questions: [Question::of(
            ambre_commands::words!("Language of the file"),
            PDF_LANGUAGES,
        )]
        .into_iter()
        .collect(),
        build: Box::new(|answers| {
            let language = Choice::chosen(
                PDF_LANGUAGES,
                answers.pick(ambre_core::index::Pos::<Questions>::ZERO),
            )?;
            Some(crate::message::ProseCommand::Interop(
                ambre_bus::interop::InteropRequest::Export(crate::message::ExportFormat::Pdf(
                    crate::message::PdfExport {
                        language: language.locale(),
                    },
                )),
            ))
        }),
    }
}
