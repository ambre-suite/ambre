//! The runs of a paragraph: text, spaces, links, fields, changes, bookmarks,
//! notes and annotations.

use ambre_core::{Count, LinkUrl};
use ambre_docx::WordConstruct;
use ambre_docx::model::{
    BreakKind, Comment, CommentState, Inline, Link, LinkTarget, Note, NoteKind, Paragraph, Run,
    WordId,
};
use ambre_docx::report::Outcome;

use crate::OdtError;
use crate::read::Pictures;
use crate::read::parts::MAX_SPACES;
use crate::read::state::{ChangeKind, Expansion, Family, InlineState, Reader, RunProps, Scope};
use crate::read::values::odf_date;
use crate::xml::{Element, Node, Ns};

impl Reader {
    /// The inlines under `parent`, a paragraph or a container inside one.
    pub(super) fn inlines(
        &mut self,
        parent: &Element,
        state: &mut InlineState,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Inline>,
    ) -> Result<(), OdtError> {
        for node in &parent.children {
            self.built.step()?;
            let element = match node {
                Node::Text(text) => {
                    let text = state.collapse(text);
                    self.push_text(&text, state, out)?;
                    continue;
                }
                Node::Element(element) => element,
            };
            match (element.ns, element.name()) {
                (Ns::Text, "span") => {
                    let outer = state.format.clone();
                    let outer_style = state.style.clone();
                    let style = element.attr(Ns::Text, "style-name");
                    let named = self.named(Family::Text, style);
                    // A named style the list keeps carries its own format:
                    // only the automatic styles above it are the run's own.
                    let chain = self.chain(Family::Text, style);
                    let own = chain
                        .iter()
                        .take_while(|def| named.is_none() || def.automatic);
                    let mut props = RunProps::default();
                    for def in own.collect::<Vec<_>>().into_iter().rev() {
                        props.overlay(&def.run);
                    }
                    if let Some(named) = named {
                        state.style = Some(named);
                    }
                    state.format.overlay(&props);
                    self.inlines(element, state, pictures, out)?;
                    state.format = outer;
                    state.style = outer_style;
                }
                (Ns::Text, "a") => {
                    let target =
                        element
                            .attr(Ns::XLink, "href")
                            .map(|href| match href.strip_prefix('#') {
                                Some(anchor) => LinkTarget::Anchor(anchor.to_owned()),
                                None => LinkTarget::External(LinkUrl::new(href.to_owned())),
                            });
                    let outer = state.link.take();
                    state.link = target.map(|target| (target, Vec::new()));
                    self.inlines(element, state, pictures, out)?;
                    let link = std::mem::replace(&mut state.link, outer);
                    if let Some((target, runs)) = link
                        && !runs.is_empty()
                    {
                        out.push(Inline::Link(Link { target, runs }));
                    }
                }
                (Ns::Text, "s") => {
                    let count = element
                        .attr(Ns::Text, "c")
                        .and_then(|c| c.parse::<u32>().ok())
                        .unwrap_or(1)
                        .min(MAX_SPACES);
                    let spaces: String = " ".repeat(usize::try_from(count).unwrap_or(1));
                    self.push_text(&spaces, state, out)?;
                    state.space = false;
                }
                (Ns::Text, "tab") => {
                    self.flush_link(state, out);
                    out.push(Inline::Tab);
                    state.space = false;
                }
                (Ns::Text, "line-break") => {
                    self.flush_link(state, out);
                    out.push(Inline::Break(BreakKind::Line));
                    state.space = true;
                }
                (Ns::Text, "note") => {
                    self.flush_link(state, out);
                    self.note(element, pictures, out)?;
                }
                (Ns::Office, "annotation") => {
                    self.flush_link(state, out);
                    self.annotation(element, pictures, out)?;
                }
                (Ns::Office, "annotation-end") => {
                    if let Some(id) = element
                        .attr(Ns::Office, "name")
                        .and_then(|name| self.comment_ids.get(name))
                    {
                        self.flush_link(state, out);
                        out.push(Inline::CommentEnd(*id));
                    }
                }
                (Ns::Text, "change-start") => self.start_change(element),
                (Ns::Text, "change-end") => self.insertion = None,
                (Ns::Text, "change") => {
                    self.flush_link(state, out);
                    for paragraph in self.removed(element, pictures)? {
                        out.extend(paragraph.inlines);
                    }
                }
                (Ns::Text, "bookmark" | "bookmark-start") => self.bookmark(element),
                (
                    Ns::Text,
                    "bookmark-end"
                    | "soft-page-break"
                    | "reference-mark"
                    | "reference-mark-start"
                    | "reference-mark-end",
                ) => {}
                (Ns::Text, "meta") => self.inlines(element, state, pictures, out)?,
                (
                    Ns::Text,
                    "toc-mark"
                    | "toc-mark-start"
                    | "toc-mark-end"
                    | "alphabetical-index-mark"
                    | "alphabetical-index-mark-start"
                    | "alphabetical-index-mark-end"
                    | "user-index-mark"
                    | "user-index-mark-start"
                    | "user-index-mark-end",
                ) => {
                    self.report
                        .record(WordConstruct::Field, Outcome::Approximated);
                }
                (Ns::Text, "hidden-text" | "hidden-paragraph") => {
                    self.report
                        .record(WordConstruct::HiddenText, Outcome::Approximated);
                    self.inlines(element, state, pictures, out)?;
                }
                // The page number and the page count are fields the model
                // holds, which stand where their result stood
                // (`ambre-spec-prose-import-export.md section 3`).
                (Ns::Text, name @ ("page-number" | "page-count")) => {
                    self.flush_link(state, out);
                    out.push(Inline::Field(ambre_docx::model::Field {
                        kind: if name == "page-number" {
                            ambre_docx::model::FieldKind::Page
                        } else {
                            ambre_docx::model::FieldKind::Pages
                        },
                        format: state.format.format(),
                        shown: element.text(),
                    }));
                }
                (Ns::Text, name) if is_field(name) => {
                    self.report
                        .record(WordConstruct::Field, Outcome::Approximated);
                    self.inlines(element, state, pictures, out)?;
                }
                (Ns::Draw, _) => {
                    self.flush_link(state, out);
                    self.drawing(element, pictures, out)?;
                }
                (Ns::Office, "scripts" | "event-listeners") => {
                    self.report.record(WordConstruct::Macro, Outcome::Dropped);
                }
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                    self.inlines(element, state, pictures, out)?;
                }
            }
        }
        self.flush_link(state, out);
        Ok(())
    }

    /// Append `text` as a run in the format, the revision and the link in
    /// force. A run of the same format and revision grows instead.
    ///
    /// # Errors
    ///
    /// [`OdtError::TooLarge`] once the text of the document passes
    /// [`MAX_TEXT`](crate::read::parts::MAX_TEXT).
    fn push_text(
        &mut self,
        text: &str,
        state: &mut InlineState,
        out: &mut Vec<Inline>,
    ) -> Result<(), OdtError> {
        if text.is_empty() {
            return Ok(());
        }
        self.built.text(Count::of(text.len()))?;
        self.effects(&state.format);
        let run = Run {
            text: text.to_owned(),
            format: state.format.format(),
            style: state
                .style
                .as_deref()
                .map(super::values::model_id)
                .map(ambre_core::Redacted::new),
            revision: self.insertion.clone(),
        };
        let runs = match &mut state.link {
            Some((_, runs)) => runs,
            None => {
                if let Some(Inline::Run(last)) = out.last_mut()
                    && last.format == run.format
                    && last.style == run.style
                    && last.revision == run.revision
                {
                    last.text.push_str(&run.text);
                    return Ok(());
                }
                out.push(Inline::Run(run));
                return Ok(());
            }
        };
        match runs.last_mut() {
            Some(last) if last.format == run.format && last.revision == run.revision => {
                last.text.push_str(&run.text);
            }
            _ => runs.push(run),
        }
        Ok(())
    }

    /// Name each run effect the model has no form for, as the Word reader
    /// names it.
    fn effects(&mut self, props: &RunProps) {
        let effects = [
            (props.small_caps, WordConstruct::SmallCaps, Outcome::Dropped),
            (
                props.hidden,
                WordConstruct::HiddenText,
                Outcome::Approximated,
            ),
            (
                props.double_strike,
                WordConstruct::DoubleStrike,
                Outcome::Approximated,
            ),
        ];
        for (on, construct, outcome) in effects {
            if on == Some(true) {
                self.report.record(construct, outcome);
            }
        }
    }

    /// Close the link the walk stands in, if any, so a tab, a note or a
    /// comment mark lands after the runs it follows. Text after it in the
    /// same link opens a link of the same target.
    fn flush_link(&self, state: &mut InlineState, out: &mut Vec<Inline>) {
        if let Some((target, runs)) = &mut state.link
            && !runs.is_empty()
        {
            out.push(Inline::Link(Link {
                target: target.clone(),
                runs: std::mem::take(runs),
            }));
        }
    }

    pub(super) fn start_change(&mut self, element: &Element) {
        let Some(change) = element
            .attr(Ns::Text, "change-id")
            .and_then(|name| self.changes.get(name))
        else {
            return;
        };
        match change.kind {
            ChangeKind::Format => {
                self.report
                    .record(WordConstruct::FormatChange, Outcome::Dropped);
            }
            ChangeKind::Insertion | ChangeKind::Deletion => {
                self.report
                    .record(WordConstruct::TrackedChange, Outcome::Carried);
                self.insertion = Some(Self::revision(change));
            }
        }
    }

    /// The paragraphs a deletion mark removed, each run marked deleted.
    pub(super) fn removed(
        &mut self,
        element: &Element,
        pictures: &mut dyn Pictures,
    ) -> Result<Vec<Paragraph>, OdtError> {
        let Some(change) = element
            .attr(Ns::Text, "change-id")
            .and_then(|name| self.changes.get_mut(name))
        else {
            return Ok(Vec::new());
        };
        if change.kind != ChangeKind::Deletion {
            return Ok(Vec::new());
        }
        if change.expansion == Expansion::Done {
            self.report
                .record(WordConstruct::TrackedChange, Outcome::Dropped);
            return Ok(Vec::new());
        }
        change.expansion = Expansion::Done;
        let removed = std::mem::take(&mut change.removed);
        let revision = Self::revision(change);
        self.report
            .record(WordConstruct::TrackedChange, Outcome::Carried);
        if removed.len() > 1 {
            self.report
                .record(WordConstruct::ParagraphMarkChange, Outcome::Approximated);
        }
        let outer = self.insertion.replace(revision);
        let mut out = Vec::new();
        for block in &removed {
            if block.is(Ns::Text, "p") || block.is(Ns::Text, "h") {
                out.push(self.paragraph(block, &Scope::default(), pictures)?);
            } else {
                self.report
                    .record(WordConstruct::UnknownElement, Outcome::Dropped);
            }
        }
        self.insertion = outer;
        Ok(out)
    }

    pub(super) fn bookmark(&mut self, element: &Element) {
        // LibreOffice and Word write hidden bookmarks whose names start
        // with an underscore, which no user named.
        if !element
            .attr(Ns::Text, "name")
            .is_some_and(|name| name.starts_with('_'))
        {
            self.report
                .record(WordConstruct::Bookmark, Outcome::Dropped);
        }
    }

    fn note(
        &mut self,
        element: &Element,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Inline>,
    ) -> Result<(), OdtError> {
        let kind = match element.attr(Ns::Text, "note-class") {
            Some("endnote") => NoteKind::Endnote,
            _ => NoteKind::Footnote,
        };
        // A note's body is its own story: an insertion open around the call
        // does not cover it.
        let outer = self.insertion.take();
        let listed = self.unlisted.clone();
        self.unlisted.insert(Family::Paragraph);
        let blocks = match element.child(Ns::Text, "note-body") {
            Some(body) => self.blocks(body, &mut Scope::default(), pictures),
            None => Ok(Vec::new()),
        };
        self.unlisted = listed;
        let blocks = blocks?;
        self.insertion = outer;
        let notes = match kind {
            NoteKind::Footnote => &mut self.footnotes,
            NoteKind::Endnote => &mut self.endnotes,
        };
        let id = WordId::new(
            u32::try_from(notes.len())
                .unwrap_or(u32::MAX)
                .saturating_add(1),
        );
        notes.push(Note { id, blocks });
        out.push(Inline::NoteCall(kind, id));
        Ok(())
    }

    fn annotation(
        &mut self,
        element: &Element,
        pictures: &mut dyn Pictures,
        out: &mut Vec<Inline>,
    ) -> Result<(), OdtError> {
        let id = WordId::new(u32::try_from(self.comments.len()).unwrap_or(u32::MAX));
        let name = element.attr(Ns::Office, "name");
        if let Some(name) = name {
            self.comment_ids.insert(name.to_owned(), id);
        }
        let parent = element
            .attr(Ns::LoExt, "parent-name")
            .or_else(|| element.attr(Ns::Office, "parent-name"))
            .and_then(|parent| self.comment_ids.get(parent).copied());
        // A comment's body is its own story, as a note's is.
        let outer = self.insertion.take();
        let listed = self.unlisted.clone();
        self.unlisted.extend([Family::Paragraph, Family::Text]);
        let mut paragraphs = Vec::new();
        for p in element
            .elements()
            .filter(|e| e.is(Ns::Text, "p") || e.is(Ns::Text, "h"))
        {
            match self.paragraph(p, &Scope::default(), pictures) {
                Ok(paragraph) => paragraphs.push(paragraph),
                Err(error) => {
                    self.unlisted = listed;
                    return Err(error);
                }
            }
        }
        self.unlisted = listed;
        self.insertion = outer;
        let resolved = element.attr(Ns::LoExt, "resolved") == Some("true");
        self.comments.push(Comment {
            id,
            author: element
                .child(Ns::DublinCore, "creator")
                .map(Element::text)
                .unwrap_or_default(),
            date: element
                .child(Ns::DublinCore, "date")
                .and_then(|d| odf_date(&d.text())),
            paragraphs,
            parent,
            state: if resolved {
                CommentState::Resolved
            } else {
                CommentState::Open
            },
        });
        // A reply anchors on its thread's range, so it marks nothing.
        if parent.is_some() {
            return Ok(());
        }
        out.push(Inline::CommentStart(id));
        // A comment with no end mark covers no text.
        if name.is_none() {
            out.push(Inline::CommentEnd(id));
        }
        Ok(())
    }
}

/// Whether a text element of this name is a computed field: its content is
/// the result it last showed.
fn is_field(name: &str) -> bool {
    matches!(
        name,
        "date"
            | "time"
            | "page-number"
            | "page-count"
            | "page-continuation"
            | "sender-firstname"
            | "sender-lastname"
            | "sender-initials"
            | "sender-title"
            | "sender-position"
            | "sender-email"
            | "sender-phone-private"
            | "sender-fax"
            | "sender-company"
            | "sender-phone-work"
            | "sender-street"
            | "sender-city"
            | "sender-postal-code"
            | "sender-country"
            | "sender-state-or-province"
            | "author-name"
            | "author-initials"
            | "chapter"
            | "file-name"
            | "template-name"
            | "sheet-name"
            | "variable-set"
            | "variable-get"
            | "variable-input"
            | "user-field-get"
            | "user-field-input"
            | "sequence"
            | "expression"
            | "text-input"
            | "initial-creator"
            | "creation-date"
            | "creation-time"
            | "description"
            | "user-defined"
            | "print-time"
            | "print-date"
            | "printed-by"
            | "title"
            | "subject"
            | "keywords"
            | "editing-cycles"
            | "editing-duration"
            | "modification-time"
            | "modification-date"
            | "creator"
            | "page-count-range"
            | "word-count"
            | "character-count"
            | "paragraph-count"
            | "table-count"
            | "image-count"
            | "object-count"
            | "bookmark-ref"
            | "reference-ref"
            | "sequence-ref"
            | "note-ref"
            | "script"
            | "execute-macro"
            | "dde-connection"
            | "measure"
            | "placeholder"
            | "conditional-text"
            | "page-variable-set"
            | "page-variable-get"
            | "database-display"
            | "database-next"
            | "database-row-select"
            | "database-row-number"
            | "database-name"
            | "drop-down"
            | "template"
    )
}
