//! The runs of a paragraph: text, spaces, changed regions, notes,
//! annotations and pictures.

use ambre_core::{Authored, Instant, Payload};
use ambre_docx::model::{
    BreakKind, CommentMarker, CommentState, Image, Inline, LinkTarget, NoteKind, Revision,
    RevisionKind, Run, WordDate, WordId,
};

use crate::write::state::{Writer, same_deletion};
use crate::write::styles::length;
use crate::xml::XmlWriter;

impl<'a> Writer<'a> {
    pub(super) fn inlines(&mut self, inlines: &[Inline], text: &mut TextState) {
        let mut at = 0;
        while let Some(inline) = inlines.get(at) {
            match inline {
                Inline::Run(run) => {
                    if run
                        .revision
                        .as_ref()
                        .is_some_and(|r| r.kind == RevisionKind::Deletion)
                    {
                        let end = inlines
                            .get(at..)
                            .unwrap_or_default()
                            .iter()
                            .position(|i| !same_deletion(i, run.revision.as_ref()))
                            .map_or(inlines.len(), |n| at + n);
                        self.deletion(inlines.get(at..end).unwrap_or_default());
                        at = end;
                        continue;
                    }
                    self.revision_mark(run.revision.as_ref());
                    self.run(run, text);
                }
                // A page field, with the value it showed (`ambre-spec-prose-import-export.md section 3`).
                Inline::Field(field) => {
                    let style = self.styles.text(&field.format, None);
                    let mut xml = XmlWriter::fragment();
                    if let Some(style) = &style {
                        xml.open("text:span", &[("text:style-name", style)]);
                    }
                    let tag = match field.kind {
                        ambre_docx::model::FieldKind::Page => "text:page-number",
                        ambre_docx::model::FieldKind::Pages => "text:page-count",
                    };
                    xml.open(tag, &[]);
                    xml.text(if field.shown.is_empty() {
                        "1"
                    } else {
                        &field.shown
                    });
                    xml.close(tag);
                    if style.is_some() {
                        xml.close("text:span");
                    }
                    self.emit(xml);
                }
                Inline::Link(link) => {
                    let href = match &link.target {
                        LinkTarget::External(url) => url.as_str().to_owned(),
                        LinkTarget::Anchor(name) => format!("#{name}"),
                    };
                    if let Some(first) = link.runs.first() {
                        self.revision_mark(first.revision.as_ref());
                    }
                    let mut xml = XmlWriter::fragment();
                    xml.open("text:a", &[("xlink:type", "simple"), ("xlink:href", &href)]);
                    self.emit(xml);
                    for run in &link.runs {
                        self.run(run, text);
                    }
                    let mut xml = XmlWriter::fragment();
                    xml.close("text:a");
                    self.emit(xml);
                }
                Inline::Break(BreakKind::Line) => {
                    let mut xml = XmlWriter::fragment();
                    xml.empty("text:line-break", &[]);
                    self.emit(xml);
                    text.space = true;
                }
                Inline::Break(BreakKind::Page | BreakKind::Column) => {}
                Inline::Tab => {
                    let mut xml = XmlWriter::fragment();
                    xml.empty("text:tab", &[]);
                    self.emit(xml);
                    text.space = false;
                }
                Inline::NoteCall(kind, id) => self.note(*kind, *id),
                Inline::CommentStart(id) => self.annotation(*id),
                Inline::CommentEnd(id) => {
                    let name = comment_name(*id);
                    let mut xml = XmlWriter::fragment();
                    xml.empty("office:annotation-end", &[("office:name", &name)]);
                    self.emit(xml);
                }
                Inline::Image(image) => self.image(image),
            }
            at += 1;
        }
    }

    fn run(&mut self, run: &Run, text: &mut TextState) {
        let style = self
            .styles
            .text(&run.format, run.style.as_ref().map(|style| style.as_str()));
        let mut xml = XmlWriter::fragment();
        if let Some(style) = &style {
            xml.open("text:span", &[("text:style-name", style)]);
        }
        write_text(&mut xml, &run.text, text);
        if style.is_some() {
            xml.close("text:span");
        }
        self.emit(xml);
    }

    /// Open the insertion region `revision` names, or close the one open
    /// when the run belongs to none.
    fn revision_mark(&mut self, revision: Option<&Revision>) {
        let open = self.insertion.as_ref().map(|(id, _)| *id);
        let wanted = revision
            .filter(|r| r.kind == RevisionKind::Insertion)
            .map(|r| r.id);
        if open == wanted {
            return;
        }
        self.close_insertion();
        let Some(revision) = revision.filter(|r| r.kind == RevisionKind::Insertion) else {
            return;
        };
        let name = self.region(revision, &[]);
        let mut xml = XmlWriter::fragment();
        xml.empty("text:change-start", &[("text:change-id", &name)]);
        self.emit(xml);
        self.insertion = Some((revision.id, name));
    }

    pub(super) fn close_insertion(&mut self) {
        if let Some((_, name)) = self.insertion.take() {
            let mut xml = XmlWriter::fragment();
            xml.empty("text:change-end", &[("text:change-id", &name)]);
            self.emit(xml);
        }
    }

    /// A deletion: its runs go into its region, and a mark stays in the
    /// line.
    fn deletion(&mut self, runs: &[Inline]) {
        let Some(Inline::Run(first)) = runs.first() else {
            return;
        };
        let Some(revision) = first.revision.clone() else {
            return;
        };
        let name = self.region(&revision, runs);
        let mut xml = XmlWriter::fragment();
        xml.empty("text:change", &[("text:change-id", &name)]);
        self.emit(xml);
    }

    /// Write a changed region for `revision`, holding `removed` when it is a
    /// deletion, and answer its name.
    fn region(&mut self, revision: &Revision, removed: &[Inline]) -> String {
        self.next_region += 1;
        let name = format!("ct{}", self.next_region);
        let kind = match revision.kind {
            RevisionKind::Insertion => "text:insertion",
            RevisionKind::Deletion => "text:deletion",
        };
        // The removed runs are written as a paragraph of their own, in the
        // body's buffer, then moved into the region.
        let outer = std::mem::take(&mut self.out);
        if revision.kind == RevisionKind::Deletion {
            let mut xml = XmlWriter::fragment();
            xml.open("text:p", &[]);
            self.emit(xml);
            let mut text = TextState { space: true };
            for inline in removed {
                if let Inline::Run(run) = inline {
                    self.run(run, &mut text);
                }
            }
            let mut xml = XmlWriter::fragment();
            xml.close("text:p");
            self.emit(xml);
        }
        let removed = std::mem::replace(&mut self.out, outer);
        let mut xml = XmlWriter::fragment();
        xml.open("text:changed-region", &[("text:id", &name)]);
        xml.open(kind, &[]);
        change_info(&mut xml, &revision.author, revision.date);
        xml.raw(&removed);
        xml.close(kind);
        xml.close("text:changed-region");
        self.regions.push_str(&xml.into_string());
        name
    }

    fn note(&mut self, kind: NoteKind, id: WordId<ambre_docx::model::NoteMarker>) {
        let (notes, class) = match kind {
            NoteKind::Footnote => (&self.document.footnotes, "footnote"),
            NoteKind::Endnote => (&self.document.endnotes, "endnote"),
        };
        let Some(note) = notes.iter().find(|note| note.id == id) else {
            return;
        };
        let count = match kind {
            NoteKind::Footnote => {
                self.next_note.0 += 1;
                self.next_note.0
            }
            NoteKind::Endnote => {
                self.next_note.1 += 1;
                self.next_note.1
            }
        };
        let name = format!("{}{count}", if class == "footnote" { "ftn" } else { "edn" });
        let citation = count.to_string();
        let mut xml = XmlWriter::fragment();
        xml.open(
            "text:note",
            &[("text:id", &name), ("text:note-class", class)],
        );
        xml.leaf("text:note-citation", &[], &citation);
        xml.open("text:note-body", &[]);
        self.emit(xml);
        // A note is a story of its own: the region open in the line stays
        // outside it.
        let outer = self.insertion.take();
        let blocks = note.blocks.clone();
        self.blocks(&blocks);
        self.close_insertion();
        self.insertion = outer;
        let mut xml = XmlWriter::fragment();
        xml.close("text:note-body");
        xml.close("text:note");
        self.emit(xml);
    }

    fn annotation(&mut self, id: WordId<CommentMarker>) {
        let document = self.document;
        let comments = document
            .comments
            .iter()
            .filter(|c| c.id == id || c.parent == Some(id));
        // A comment's body is a story of its own, as a note's is.
        let outer = self.insertion.take();
        for comment in comments {
            let name = comment_name(comment.id);
            let parent = comment.parent.map(comment_name);
            let resolved = if comment.state == CommentState::Resolved {
                "true"
            } else {
                "false"
            };
            let mut attrs = vec![("office:name", name.as_str()), ("loext:resolved", resolved)];
            if let Some(parent) = &parent {
                attrs.push(("loext:parent-name", parent));
            }
            let mut xml = XmlWriter::fragment();
            xml.open("office:annotation", &attrs);
            xml.leaf("dc:creator", &[], &comment.author);
            if let Some(date) = comment.date {
                xml.leaf("dc:date", &[], &date_text(date));
            }
            self.emit(xml);
            for paragraph in &comment.paragraphs {
                self.paragraph(paragraph);
            }
            self.close_insertion();
            let mut xml = XmlWriter::fragment();
            xml.close("office:annotation");
            self.emit(xml);
        }
        self.insertion = outer;
    }

    fn image(&mut self, image: &Image) {
        let at = self.pictures.len() + 1;
        let path = format!("Pictures/image{at}.{}", image.format.extension());
        let name = format!("Image{at}");
        let width = length(image.width);
        let height = length(image.height);
        let mut xml = XmlWriter::fragment();
        let style = image.beside.map(|beside| self.styles.frame(beside));
        let mut attrs = vec![("draw:name", name.as_str())];
        match &style {
            // The text beside it is the paragraph that holds it.
            Some(style) => {
                attrs.push(("draw:style-name", style));
                attrs.push(("text:anchor-type", "paragraph"));
            }
            None => attrs.push(("text:anchor-type", "as-char")),
        }
        attrs.push(("svg:width", &width));
        attrs.push(("svg:height", &height));
        xml.open("draw:frame", &attrs);
        xml.empty(
            "draw:image",
            &[
                ("xlink:href", &path),
                ("xlink:type", "simple"),
                ("xlink:show", "embed"),
                ("xlink:actuate", "onLoad"),
            ],
        );
        if !image.description.as_str().is_empty() {
            xml.leaf("svg:desc", &[], image.description.as_str());
        }
        xml.close("draw:frame");
        self.emit(xml);
        self.pictures.push((
            path,
            image.format.media_type(),
            Payload::new(image.bytes.as_bytes().to_vec()),
        ));
    }
}

/// Where the text of a paragraph stands: ODF collapses white space, so a
/// space after a space, or at the start, is written as `text:s`.
pub(super) struct TextState {
    pub(super) space: bool,
}

fn write_text(xml: &mut XmlWriter, text: &str, state: &mut TextState) {
    let mut plain = String::new();
    let mut spaces = 0_usize;
    let flush_spaces = |xml: &mut XmlWriter, plain: &mut String, spaces: &mut usize| {
        if *spaces > 0 {
            xml.text(plain);
            plain.clear();
            let count = spaces.to_string();
            if *spaces == 1 {
                xml.empty("text:s", &[]);
            } else {
                xml.empty("text:s", &[("text:c", &count)]);
            }
            *spaces = 0;
        }
    };
    for ch in text.chars() {
        match ch {
            ' ' if !state.space && spaces == 0 => {
                plain.push(' ');
                state.space = true;
            }
            ' ' => spaces += 1,
            '\t' => {
                flush_spaces(xml, &mut plain, &mut spaces);
                xml.text(&plain);
                plain.clear();
                xml.empty("text:tab", &[]);
                state.space = false;
            }
            '\n' => {
                flush_spaces(xml, &mut plain, &mut spaces);
                xml.text(&plain);
                plain.clear();
                xml.empty("text:line-break", &[]);
                state.space = true;
            }
            ch => {
                flush_spaces(xml, &mut plain, &mut spaces);
                plain.push(ch);
                state.space = false;
            }
        }
    }
    flush_spaces(xml, &mut plain, &mut spaces);
    xml.text(&plain);
}

fn change_info(xml: &mut XmlWriter, author: &str, date: Option<WordDate>) {
    xml.open("office:change-info", &[]);
    xml.leaf("dc:creator", &[], author);
    if let Some(date) = date {
        xml.leaf("dc:date", &[], &date_text(date));
    }
    xml.close("office:change-info");
}

/// A date as `xsd:dateTime`: a wall time with no zone, or the wall time and
/// its offset from the instant when the model knows both.
fn date_text(date: WordDate) -> String {
    let wall_of = |instant: Instant<Authored>| {
        let text = ambre_docx::time::format(instant);
        text.trim_end_matches('Z').to_owned()
    };
    match date {
        WordDate::Floating(wall) => wall_of(wall),
        WordDate::Zoned { utc, wall } => {
            let offset = i128::from(wall.get()) - i128::from(utc.get());
            let minutes = offset / 60_000;
            // An offset of whole minutes within a day names the instant; any
            // other is no zone a clock keeps, so the instant is written.
            if offset % 60_000 != 0 || minutes.abs() >= 24 * 60 {
                return ambre_docx::time::format(utc);
            }
            let sign = if minutes < 0 { '-' } else { '+' };
            let minutes = minutes.abs();
            format!(
                "{}{sign}{:02}:{:02}",
                wall_of(wall),
                minutes / 60,
                minutes % 60
            )
        }
    }
}

fn comment_name(id: WordId<CommentMarker>) -> String {
    format!("__Annotation__{}", id.get())
}
