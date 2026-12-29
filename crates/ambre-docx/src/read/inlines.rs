//! The runs of a paragraph: text, fields, changes, links, drawings and their
//! formats.

use ambre_core::{LinkUrl, PrintLength};

use crate::construct::WordConstruct;
use crate::floating::Fit;
use crate::model::{
    BreakKind, Image, ImageFormat, Inline, Link, LinkTarget, NoteKind, Revision, RevisionKind, Run,
    RunFormat, WordId,
};
use crate::opc::{Package, RelTarget};
use crate::read::package::PartContext;
use crate::read::state::{InlineState, Reader, RunProps};
use crate::read::values::{alignment, alternate, decimal_id, emu};
use crate::report::Outcome;
use crate::xml::{Element, Ns};
use crate::{DocxError, rel, time};

impl Reader {
    /// The inlines under `parent`, a paragraph or a container inside one.
    pub(super) fn inlines(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        parent: &Element,
        state: &mut InlineState,
        out: &mut Vec<Inline>,
    ) -> Result<(), DocxError> {
        for element in parent.elements() {
            if element.ns != Ns::W {
                if element.is(Ns::Mc, "AlternateContent") {
                    if let Some(branch) = alternate(element) {
                        self.inlines(package, context, branch, state, out)?;
                    }
                } else if element.ns == Ns::Math {
                    self.report
                        .record(WordConstruct::Equation, Outcome::Dropped);
                }
                continue;
            }
            match element.name() {
                "r" => self.run(package, context, element, state, out)?,
                "ins" | "del" | "moveTo" | "moveFrom" => {
                    let kind = match element.name() {
                        "ins" | "moveTo" => RevisionKind::Insertion,
                        _ => RevisionKind::Deletion,
                    };
                    let moved = element.name().starts_with("move");
                    self.report.record(
                        if moved {
                            WordConstruct::TrackedMove
                        } else {
                            WordConstruct::TrackedChange
                        },
                        if moved {
                            Outcome::Approximated
                        } else {
                            Outcome::Carried
                        },
                    );
                    let revision = Revision {
                        kind,
                        id: WordId::new(element.w_attr("id").and_then(decimal_id).unwrap_or(0)),
                        author: element.w_attr("author").unwrap_or_default().to_owned(),
                        date: time::word_date(
                            element.w_attr("date"),
                            element.attr(Ns::W16du, "dateUtc"),
                        ),
                    };
                    let outer = state.revision.replace(revision);
                    self.inlines(package, context, element, state, out)?;
                    state.revision = outer;
                }
                "hyperlink" => {
                    let mut inner = Vec::new();
                    self.inlines(package, context, element, state, &mut inner)?;
                    let target = element
                        .attr(Ns::R, "id")
                        .and_then(|id| context.rel(id))
                        .and_then(|rel| match &rel.target {
                            RelTarget::External(address) => {
                                Some(LinkTarget::External(LinkUrl::new(address.clone())))
                            }
                            RelTarget::Part(_) => None,
                        })
                        .or_else(|| {
                            element
                                .w_attr("anchor")
                                .map(|anchor| LinkTarget::Anchor(anchor.to_owned()))
                        });
                    match target {
                        Some(target) => {
                            let (runs, rest): (Vec<Inline>, Vec<Inline>) = inner
                                .into_iter()
                                .partition(|inline| matches!(inline, Inline::Run(_)));
                            let runs = runs
                                .into_iter()
                                .filter_map(|inline| match inline {
                                    Inline::Run(run) => Some(run),
                                    _ => None,
                                })
                                .collect::<Vec<_>>();
                            if !runs.is_empty() {
                                out.push(Inline::Link(Link { target, runs }));
                            }
                            out.extend(rest);
                        }
                        None => out.extend(inner),
                    }
                }
                "fldSimple" => {
                    match element
                        .w_attr("instr")
                        .and_then(crate::model::FieldKind::of_instruction)
                    {
                        // The field stands where its result stood, in the
                        // format of its first run (`ambre-spec-prose-import-export.md section 3`).
                        Some(kind) => {
                            let format = element
                                .child(Ns::W, "r")
                                .map(|run| self.run_format(run.child(Ns::W, "rPr")))
                                .unwrap_or_default();
                            out.push(Inline::Field(crate::model::Field {
                                kind,
                                format,
                                shown: element.text(),
                            }));
                        }
                        None => {
                            self.report
                                .record(WordConstruct::Field, Outcome::Approximated);
                            self.inlines(package, context, element, state, out)?;
                        }
                    }
                }
                "sdt" => {
                    self.report
                        .record(WordConstruct::ContentControl, Outcome::Approximated);
                    if let Some(content) = element.child(Ns::W, "sdtContent") {
                        self.inlines(package, context, content, state, out)?;
                    }
                }
                "smartTag" | "customXml" | "dir" | "bdo" => {
                    self.inlines(package, context, element, state, out)?;
                }
                "commentRangeStart" => {
                    if let Some(id) = element.w_attr("id").and_then(decimal_id) {
                        let id = WordId::new(id);
                        self.comments_started.insert(id);
                        out.push(Inline::CommentStart(id));
                    }
                }
                "commentRangeEnd" => {
                    if let Some(id) = element.w_attr("id").and_then(decimal_id) {
                        out.push(Inline::CommentEnd(WordId::new(id)));
                    }
                }
                "bookmarkStart" => self.bookmark(element),
                "pPr"
                | "bookmarkEnd"
                | "proofErr"
                | "permStart"
                | "permEnd"
                | "moveFromRangeStart"
                | "moveFromRangeEnd"
                | "moveToRangeStart"
                | "moveToRangeEnd"
                | "customXmlInsRangeStart"
                | "customXmlInsRangeEnd"
                | "customXmlDelRangeStart"
                | "customXmlDelRangeEnd" => {}
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                    self.inlines(package, context, element, state, out)?;
                }
            }
        }
        Ok(())
    }

    fn run(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        element: &Element,
        state: &InlineState,
        out: &mut Vec<Inline>,
    ) -> Result<(), DocxError> {
        let properties = element.child(Ns::W, "rPr");
        if properties.is_some_and(|p| p.child(Ns::W, "rPrChange").is_some()) {
            self.report
                .record(WordConstruct::FormatChange, Outcome::Dropped);
        }
        let format = self.run_format(properties);
        // The character style of the run, unless it draws a structure the
        // model holds already: a link, a note call, a comment mark.
        let style = properties
            .and_then(|p| p.child(Ns::W, "rStyle"))
            .and_then(|s| s.w_attr("val"))
            .filter(|id| self.styles.get(*id).is_none_or(|def| !def.structural))
            .filter(|id| !self.own.contains(*id))
            .map(|id| ambre_core::Redacted::new(id.to_owned()));
        let mut text = String::new();
        let flush = |text: &mut String, out: &mut Vec<Inline>| {
            if !text.is_empty() {
                out.push(Inline::Run(Run {
                    text: std::mem::take(text),
                    format: format.clone(),
                    style: style.clone(),
                    revision: state.revision.clone(),
                }));
            }
        };
        for child in element.elements() {
            if child.ns != Ns::W {
                if child.is(Ns::Mc, "AlternateContent") {
                    // A run's alternate content is a drawing or a symbol.
                    // LibreOffice writes a floating picture in one.
                    let drawing = child
                        .elements()
                        .find_map(|choice| choice.child(Ns::W, "drawing"));
                    match drawing {
                        Some(drawing) => {
                            if let Some(image) = self.drawing(package, context, drawing)? {
                                flush(&mut text, out);
                                out.push(Inline::Image(image));
                            }
                        }
                        None => self.report.record(WordConstruct::Drawing, Outcome::Dropped),
                    }
                }
                continue;
            }
            if child.name() == "fldChar" {
                match child.w_attr("fldCharType") {
                    Some("begin") => self.fields.begin(),
                    Some("separate") => self.fields.separate(),
                    // A field the model does not hold keeps the value it
                    // showed last, and is named approximated.
                    Some("end") => match self.fields.end() {
                        Some((kind, shown)) => {
                            flush(&mut text, out);
                            out.push(Inline::Field(crate::model::Field {
                                kind,
                                format: format.clone(),
                                shown,
                            }));
                        }
                        None => self
                            .report
                            .record(WordConstruct::Field, Outcome::Approximated),
                    },
                    _ => {}
                }
                continue;
            }
            // The instruction of a field is no text the user reads.
            if self.fields.in_instruction() {
                if child.name() == "instrText" {
                    self.fields.instruction(&child.text());
                }
                continue;
            }
            // The result of a field the model holds is the value it showed
            // last: the field replaces it.
            if self.fields.in_held_result() {
                if child.name() == "t" {
                    self.fields.shown(&child.text());
                }
                continue;
            }
            match child.name() {
                "t" | "delText" => text.push_str(&child.text()),
                "tab" | "ptab" => {
                    flush(&mut text, out);
                    out.push(Inline::Tab);
                }
                "br" => {
                    flush(&mut text, out);
                    out.push(Inline::Break(match child.w_attr("type") {
                        Some("page") => BreakKind::Page,
                        Some("column") => BreakKind::Column,
                        _ => BreakKind::Line,
                    }));
                }
                "cr" => {
                    flush(&mut text, out);
                    out.push(Inline::Break(BreakKind::Line));
                }
                "noBreakHyphen" => text.push('\u{2011}'),
                "softHyphen" => text.push('\u{AD}'),
                "footnoteReference" | "endnoteReference" => {
                    flush(&mut text, out);
                    let kind = if child.name() == "footnoteReference" {
                        NoteKind::Footnote
                    } else {
                        NoteKind::Endnote
                    };
                    if let Some(id) = child.w_attr("id").and_then(decimal_id) {
                        out.push(Inline::NoteCall(kind, WordId::new(id)));
                    }
                }
                "commentReference" => {
                    if let Some(id) = child.w_attr("id").and_then(decimal_id) {
                        let id = WordId::new(id);
                        if self.comments_started.insert(id) {
                            flush(&mut text, out);
                            out.push(Inline::CommentStart(id));
                            out.push(Inline::CommentEnd(id));
                        }
                    }
                }
                "drawing" => {
                    flush(&mut text, out);
                    if let Some(image) = self.drawing(package, context, child)? {
                        out.push(Inline::Image(image));
                    }
                }
                "pict" => self.report.record(WordConstruct::Drawing, Outcome::Dropped),
                "object" => self
                    .report
                    .record(WordConstruct::EmbeddedObject, Outcome::Dropped),
                "sym" => self
                    .report
                    .record(WordConstruct::UnknownElement, Outcome::Dropped),
                "rPr"
                | "instrText"
                | "delInstrText"
                | "lastRenderedPageBreak"
                | "footnoteRef"
                | "endnoteRef"
                | "annotationRef"
                | "separator"
                | "continuationSeparator" => {}
                _ => {
                    self.report
                        .record(WordConstruct::UnknownElement, Outcome::Dropped);
                    text.push_str(&child.text());
                }
            }
        }
        flush(&mut text, out);
        Ok(())
    }

    fn drawing(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        drawing: &Element,
    ) -> Result<Option<Image>, DocxError> {
        let Some(frame) = drawing
            .child(Ns::Wp, "inline")
            .or_else(|| drawing.child(Ns::Wp, "anchor"))
        else {
            self.report.record(WordConstruct::Drawing, Outcome::Dropped);
            return Ok(None);
        };
        let picture = frame
            .child(Ns::A, "graphic")
            .and_then(|g| g.child(Ns::A, "graphicData"))
            .and_then(|d| d.child(Ns::Pic, "pic"));
        let Some(picture) = picture else {
            self.report.record(WordConstruct::Drawing, Outcome::Dropped);
            return Ok(None);
        };
        let blip = picture
            .child(Ns::Pic, "blipFill")
            .and_then(|f| f.child(Ns::A, "blip"));
        let Some(part) = blip
            .and_then(|b| b.attr(Ns::R, "embed"))
            .and_then(|id| context.part(id, rel::IMAGE))
        else {
            let linked = blip.is_some_and(|b| b.attr(Ns::R, "link").is_some());
            self.report.record(
                if linked {
                    WordConstruct::LinkedPicture
                } else {
                    WordConstruct::Drawing
                },
                Outcome::Dropped,
            );
            return Ok(None);
        };
        let format = package
            .content_type(&part)
            .and_then(|t| t.strip_prefix("image/"))
            .and_then(|t| match t {
                "svg+xml" => Some(ImageFormat::Svg),
                other => ImageFormat::from_extension(other),
            })
            .or_else(|| part.extension().and_then(ImageFormat::from_extension));
        let Some(format) = format else {
            self.report
                .record(WordConstruct::PictureFormat, Outcome::Dropped);
            return Ok(None);
        };
        let Some(bytes) = package.part(&part)? else {
            self.report.record(WordConstruct::Drawing, Outcome::Dropped);
            return Ok(None);
        };
        let floats = frame.name() == "anchor";
        let (beside, fit) = if floats {
            crate::read::floating::frame(frame, self.column).beside()
        } else {
            (None, Fit::Exact)
        };
        if fit == Fit::Nearest {
            self.report
                .record(WordConstruct::FloatingPicture, Outcome::Approximated);
        }
        let extent = frame.child(Ns::Wp, "extent");
        let length = |name: &str| {
            extent
                .and_then(|e| e.attr(Ns::None, name))
                .and_then(|v| v.parse::<i64>().ok())
                .map_or(PrintLength::ZERO, emu)
        };
        let properties = frame.child(Ns::Wp, "docPr");
        let description = properties
            .and_then(|p| {
                p.attr(Ns::None, "descr")
                    .or_else(|| p.attr(Ns::None, "title"))
            })
            .unwrap_or_default()
            .to_owned();
        self.report.record(WordConstruct::Picture, Outcome::Carried);
        Ok(Some(Image {
            description: ambre_core::Validated::new(description),
            width: length("cx"),
            height: length("cy"),
            format,
            bytes: bytes.into_role(),
            // An inline frame holds no `positionH`.
            place: frame
                .child(Ns::Wp, "positionH")
                .and_then(|p| p.child(Ns::Wp, "align"))
                .and_then(|side| alignment(side.text().trim()))
                .or_else(|| beside.map(|beside| beside.side.alignment())),
            beside,
        }))
    }

    fn run_format(&mut self, properties: Option<&Element>) -> RunFormat {
        let mut props = RunProps::default();
        let style = properties
            .and_then(|p| p.child(Ns::W, "rStyle"))
            .and_then(|s| s.w_attr("val"));
        let chain = self.style_chain(style);
        // The base of the chain applies first, so a style overrides the
        // style it is based on.
        for def in chain.iter().rev() {
            if !def.structural {
                props.overlay(&def.run);
            }
        }
        if let Some(properties) = properties {
            props.overlay(&RunProps::read(properties));
        }
        let effects = [
            (props.small_caps, WordConstruct::SmallCaps, Outcome::Dropped),
            (
                props.vanish,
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
        props.into_format()
    }
}
