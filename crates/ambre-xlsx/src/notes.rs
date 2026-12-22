//! The notes of a sheet: the comments part Excel relates to a worksheet, and
//! the VML drawing that gives each note its box.
//!
//! A legacy comment is what Excel calls a note. A threaded comment of recent
//! Excel writes a note beside itself, so reading the notes reads both.

use std::fmt::Write as _;

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::cellref::CellRef;
use crate::model::Note;
use crate::xml::{self, XmlError};

/// Where the reader of a comments part stands.
#[derive(Debug, Default)]
struct Cursor {
    /// Inside the `authors` list.
    in_authors: bool,
    /// The text of the `author` element open now.
    author: Option<String>,
    /// The cell and the author index of the `comment` open now.
    comment: Option<(Option<CellRef>, Option<usize>)>,
    /// Inside the `text` element of the open comment.
    in_text: bool,
    /// Inside a phonetic run, whose `t` is no text of the note.
    in_phonetic: usize,
    /// Inside a `t` element.
    in_t: usize,
    text: String,
}

impl Cursor {
    fn reads_text(&self) -> bool {
        (self.author.is_some() || (self.in_text && self.in_t > 0)) && self.in_phonetic == 0
    }
}

/// The notes of a comments part, in the order it lists them. A comment whose
/// cell reference does not parse is skipped. Each note is charged to a tree
/// budget as one node.
pub(crate) fn read_notes(data: &[u8]) -> Result<Vec<Note>, XmlError> {
    let mut reader = Reader::from_str(xml::utf8(data)?);
    let mut budget = ambre_opc::TreeBudget::default();
    let mut authors: Vec<String> = Vec::new();
    let mut notes = Vec::new();
    let mut at = Cursor::default();
    loop {
        match reader.read_event()? {
            Event::Start(e) => match e.local_name().as_ref() {
                "authors" => at.in_authors = true,
                "author" if at.in_authors => at.author = Some(String::new()),
                "comment" => {
                    let cell = xml::attr(&e, "ref")?.as_deref().and_then(CellRef::parse);
                    let author = xml::attr(&e, "authorId")?.and_then(|id| id.parse().ok());
                    at.comment = Some((cell, author));
                    at.text.clear();
                }
                "text" if at.comment.is_some() => at.in_text = true,
                "rPh" => at.in_phonetic += 1,
                "t" => at.in_t += 1,
                _ => {}
            },
            Event::Empty(e) if e.local_name().as_ref() == "author" && at.in_authors => {
                budget.node()?;
                authors.push(String::new());
            }
            Event::End(e) => match e.local_name().as_ref() {
                "authors" => at.in_authors = false,
                "author" => {
                    if let Some(name) = at.author.take() {
                        budget.node()?;
                        authors.push(xml::decode_ooxml_escapes(&name).into_owned());
                    }
                }
                "text" => at.in_text = false,
                "rPh" => at.in_phonetic = at.in_phonetic.saturating_sub(1),
                "t" => at.in_t = at.in_t.saturating_sub(1),
                "comment" => {
                    budget.node()?;
                    if let Some((Some(cell), author)) = at.comment.take() {
                        let author = author
                            .and_then(|n| authors.get(n))
                            .cloned()
                            .unwrap_or_default();
                        let text = xml::decode_ooxml_escapes(&at.text);
                        let text = without_author_line(&text, &author).to_owned();
                        notes.push(Note {
                            at: cell,
                            author,
                            text,
                        });
                    }
                }
                _ => {}
            },
            Event::Text(t) if at.reads_text() => push(&mut at, &t.xml10_content()),
            Event::CData(t) if at.reads_text() => push(&mut at, &t.xml10_content()),
            Event::GeneralRef(r) if at.reads_text() => {
                let mut one = String::new();
                xml::push_reference(&mut one, &r)?;
                push(&mut at, &one);
            }
            Event::DocType(_) => return Err(xml::document_type()),
            Event::Eof => return Ok(notes),
            _ => {}
        }
    }
}

/// Append `text` to the author or the note the reader stands in.
fn push(at: &mut Cursor, text: &str) {
    match &mut at.author {
        Some(name) => name.push_str(text),
        None => at.text.push_str(text),
    }
}

/// The note without the line Excel opens it with: the author's name, a
/// colon and a line break. The name is already the note's author.
fn without_author_line<'a>(text: &'a str, author: &str) -> &'a str {
    if author.is_empty() {
        return text;
    }
    text.strip_prefix(author)
        .and_then(|rest| rest.strip_prefix(':'))
        .map_or(text, |rest| {
            rest.strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))
                .unwrap_or(rest)
        })
}

/// The comments part of `notes`: each distinct author once, and each note in
/// order, its text one run.
pub(crate) fn comments_xml(notes: &[Note]) -> String {
    let mut authors: Vec<&str> = Vec::new();
    for note in notes {
        if !authors.contains(&note.author.as_str()) {
            authors.push(&note.author);
        }
    }
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <comments xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><authors>",
    );
    for author in &authors {
        let _ = write!(out, "<author>{}</author>", xml::escape(author));
    }
    out.push_str("</authors><commentList>");
    for note in notes {
        let id = authors
            .iter()
            .position(|a| *a == note.author)
            .unwrap_or_default();
        let _ = write!(
            out,
            "<comment ref=\"{}\" authorId=\"{id}\"><text><t xml:space=\"preserve\">{}</t></text></comment>",
            note.at,
            xml::escape(&note.text)
        );
    }
    out.push_str("</commentList></comments>");
    out
}

/// The VML drawing that gives each note of the sheet numbered `sheet` its
/// box, hidden until the pointer rests on the cell. Excel draws a note from
/// this part, and reads its text from the comments part.
pub(crate) fn vml_xml(notes: &[Note], sheet: usize) -> String {
    let mut out = format!(
        "<xml xmlns:v=\"urn:schemas-microsoft-com:vml\" \
         xmlns:o=\"urn:schemas-microsoft-com:office:office\" \
         xmlns:x=\"urn:schemas-microsoft-com:office:excel\">\
         <o:shapelayout v:ext=\"edit\"><o:idmap v:ext=\"edit\" data=\"{sheet}\"/></o:shapelayout>\
         <v:shapetype id=\"_x0000_t202\" coordsize=\"21600,21600\" o:spt=\"202\" \
         path=\"m,l,21600r21600,l21600,xe\"><v:stroke joinstyle=\"miter\"/>\
         <v:path gradientshapeok=\"t\" o:connecttype=\"rect\"/></v:shapetype>"
    );
    for (n, note) in notes.iter().enumerate() {
        let (row, col) = (note.at.row.get(), note.at.col.get());
        // Excel numbers the shapes of a drawing from 1024 times its idmap.
        let id = sheet
            .saturating_mul(1024)
            .saturating_add(n)
            .saturating_add(1);
        let _ = write!(
            out,
            "<v:shape id=\"_x0000_s{id}\" type=\"#_x0000_t202\" \
             style=\"position:absolute;margin-left:59.25pt;margin-top:1.5pt;width:108pt;\
             height:59.25pt;z-index:{z};visibility:hidden\" fillcolor=\"#ffffe1\" o:insetmode=\"auto\">\
             <v:fill color2=\"#ffffe1\"/><v:shadow on=\"t\" color=\"black\" obscured=\"t\"/>\
             <v:path o:connecttype=\"none\"/><v:textbox style=\"mso-direction-alt:auto\">\
             <div style=\"text-align:left\"></div></v:textbox>\
             <x:ClientData ObjectType=\"Note\"><x:MoveWithCells/><x:SizeWithCells/>\
             <x:Anchor>{c1}, 15, {r0}, 2, {c3}, 15, {r4}, 16</x:Anchor><x:AutoFill>False</x:AutoFill>\
             <x:Row>{row}</x:Row><x:Column>{col}</x:Column></x:ClientData></v:shape>",
            z = n.saturating_add(1),
            c1 = u64::from(col) + 1,
            r0 = row,
            c3 = u64::from(col) + 3,
            r4 = u64::from(row) + 4,
        );
    }
    out.push_str("</xml>");
    out
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
