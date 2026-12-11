//! The shared strings part: each string with its rich text flattened.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::{self, XmlError};

/// The strings of the shared-string part. A string item whose runs carry
/// formatting is read as its text, and reported. Each item is charged to a
/// tree budget as one node: an empty item costs four bytes of XML and a
/// string record (`W72`).
pub(super) fn read_shared_strings(
    data: &[u8],
    report: &mut Report,
) -> Result<Vec<String>, XmlError> {
    let mut reader = Reader::from_str(xml::utf8(data)?);
    let mut budget = ambre_opc::TreeBudget::default();
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut state = TextState::default();
    let mut rich = false;
    loop {
        match reader.read_event()? {
            Event::Start(e) => match e.local_name().as_ref() {
                "si" => {
                    current.clear();
                    rich = false;
                }
                "rPr" => rich = true,
                name => state.open(name),
            },
            Event::Empty(e) if e.local_name().as_ref() == "si" => {
                budget.node()?;
                strings.push(String::new());
            }
            Event::Empty(e) if e.local_name().as_ref() == "rPr" => rich = true,
            Event::End(e) => match e.local_name().as_ref() {
                "si" => {
                    if rich {
                        report.record(XlsxConstruct::RichText, Outcome::Dropped);
                    }
                    budget.node()?;
                    strings.push(xml::decode_ooxml_escapes(&current).into_owned());
                }
                name => state.close(name),
            },
            Event::Text(t) if state.is_text() => {
                current.push_str(&t.xml10_content());
            }
            Event::CData(t) if state.is_text() => {
                current.push_str(&t.xml10_content());
            }
            Event::GeneralRef(r) if state.is_text() => xml::push_reference(&mut current, &r)?,
            Event::DocType(_) => return Err(xml::document_type()),
            Event::Eof => return Ok(strings),
            _ => {}
        }
    }
}

/// Where a reader stands in a string item: inside a `t` element that is the
/// text, or inside a phonetic run whose `t` is not.
#[derive(Debug, Default)]
pub(super) struct TextState {
    in_t: usize,
    in_phonetic: usize,
}

impl TextState {
    pub(super) fn open(&mut self, name: &str) {
        match name {
            "t" => self.in_t += 1,
            "rPh" => self.in_phonetic += 1,
            _ => {}
        }
    }

    pub(super) fn close(&mut self, name: &str) {
        match name {
            "t" => self.in_t = self.in_t.saturating_sub(1),
            "rPh" => self.in_phonetic = self.in_phonetic.saturating_sub(1),
            _ => {}
        }
    }

    pub(super) fn is_text(&self) -> bool {
        self.in_t > 0 && self.in_phonetic == 0
    }
}
