//! The text of a shape: its paragraphs and runs, and the run style each
//! resolves.

use ambre_core::cell::CellVAlign;
use ambre_core::{
    Bounded, Count, ListItem, ListKind, ListLevel, Octets, OrderedStyle, PrintLength, Pt, Slant,
    Strikethrough, TextAlign, Underline, Weight,
};

use super::Doc;
use super::state::OdpReader;
use super::styles::{Family, Layer, Prop, Props};
use super::values::{colour, length};
use crate::PptxError;
use crate::model::TextBody;
use crate::read::body::{LINE_BREAK, Mark, TextBuilder};
use crate::read::bounds::MAX_TEXT_BYTES;
use crate::read::package::DEFAULT_INSET;
use crate::read::style::RunStyle;
use crate::read::xml::{Element, Ns};
use crate::report::{DeckConstruct, DeckOutcome};

impl OdpReader<'_, '_> {
    /// The text `holder` holds, each run and each paragraph in the look its
    /// chain gives it. `None` for a body with no character to show.
    ///
    /// # Errors
    ///
    /// [`PptxError::TooLarge`] once the text written passes the room the
    /// deck has left, before it is written whole (audit `W708`).
    pub(super) fn text<'e>(
        &mut self,
        holder: &'e Element,
        shape: &'e Element,
        layers: &[Layer<'e>],
        doc: Doc,
    ) -> Result<Option<TextBody>, PptxError> {
        let shape_text = shape
            .attr_in(Ns::Draw, "text-style-name")
            .map(|name| Layer {
                doc,
                family: Family::Paragraph,
                name,
            });
        let mut room = self.text_room();
        let mut text = TextBuilder::default();
        let mut states_more = false;
        for paragraph in paragraphs(holder) {
            let own = paragraph
                .element
                .attr_in(Ns::Text, "style-name")
                .map(|name| Layer {
                    doc,
                    family: Family::Paragraph,
                    name,
                });
            let under: Vec<Layer<'e>> = own
                .into_iter()
                .chain(shape_text)
                .chain(layers.iter().copied())
                .collect();
            let align = self
                .index
                .first(&under, Prop::new(Props::Paragraph, Ns::Fo, "text-align"));
            let align = match align {
                Some("center") => TextAlign::Center,
                Some("end" | "right") => TextAlign::Right,
                Some("justify") => TextAlign::Justify,
                _ => TextAlign::Left,
            };
            let list = paragraph.item.and_then(|item| {
                let level = Bounded::<ListLevel>::new(item.depth)?;
                let props = item
                    .style
                    .and_then(|name| self.index.list_level(doc, name, item.depth));
                states_more |= props
                    .and_then(|p| p.attr_in(Ns::Text, "start-value"))
                    .is_some_and(|at| at != "1");
                match mark(props) {
                    Mark::Item(kind) => Some(ListItem { kind, level }),
                    Mark::Plain => None,
                }
            });
            text.paragraph(align, list);
            for (span, letters) in trimmed_runs(paragraph.element, &mut room)? {
                let span = span.map(|name| Layer {
                    doc,
                    family: Family::Text,
                    name,
                });
                let all: Vec<Layer<'_>> = span.into_iter().chain(under.iter().copied()).collect();
                states_more |= self
                    .index
                    .first(&all, Prop::new(Props::Text, Ns::Style, "text-position"))
                    .is_some_and(|at| !at.starts_with("0%"));
                text.run(&letters, self.run_style(&all));
            }
            states_more |= paragraph.element.holds(Ns::Text, "a");
        }
        let graphic = |ns: Ns, name: &'static str| {
            self.index
                .first(layers, Prop::new(Props::Graphic, ns, name))
        };
        let anchor = match graphic(Ns::Draw, "textarea-vertical-align") {
            Some("middle") => CellVAlign::Middle,
            Some("bottom") => CellVAlign::Bottom,
            _ => CellVAlign::Top,
        };
        let inset = graphic(Ns::Fo, "padding-left")
            .or_else(|| graphic(Ns::Fo, "padding"))
            .and_then(length)
            .unwrap_or(DEFAULT_INSET);
        let text = text.finish(anchor, inset, 1.0);
        if text.is_some() && states_more {
            self.report
                .record(DeckConstruct::RichText, DeckOutcome::Approximated);
        }
        Ok(text)
    }

    /// The bytes of text the deck may still hold.
    pub(super) fn text_room(&self) -> Count<Octets> {
        MAX_TEXT_BYTES.minus(self.text_bytes)
    }

    /// The text of `paragraphs`, one line each, written within the room the
    /// deck has left.
    ///
    /// # Errors
    ///
    /// [`PptxError::TooLarge`] once the text passes that room.
    pub(super) fn paragraphs_text(
        &self,
        paragraphs: &[Paragraph<'_>],
    ) -> Result<String, PptxError> {
        let mut room = self.text_room();
        let mut lines = Vec::with_capacity(paragraphs.len());
        for p in paragraphs {
            let line: String = trimmed_runs(p.element, &mut room)?
                .into_iter()
                .map(|(_, t)| t)
                .collect();
            // A plain text has no break inside a paragraph.
            lines.push(line.replace(LINE_BREAK, "\n"));
        }
        Ok(lines.join("\n"))
    }

    /// The look of one run, each property from the first of `layers` that
    /// sets it.
    fn run_style(&self, layers: &[Layer<'_>]) -> RunStyle {
        let get =
            |ns: Ns, name: &'static str| self.index.first(layers, Prop::new(Props::Text, ns, name));
        let drawn = |v: &str| v != "none";
        RunStyle {
            // A size on the grid of a hundredth of a point, as a run of
            // PowerPoint spells it.
            size: get(Ns::Fo, "font-size")
                .and_then(length)
                .filter(|v| *v > PrintLength::<Pt>::ZERO)
                .map(|v| {
                    PrintLength::<Pt>::new((f64::from(v.get()) * 100.0).round() as f32 / 100.0)
                }),
            weight: get(Ns::Fo, "font-weight").map(|w| match w {
                "bold" | "600" | "700" | "800" | "900" => Weight::Bold,
                _ => Weight::Regular,
            }),
            slant: get(Ns::Fo, "font-style").map(|s| match s {
                "italic" | "oblique" => Slant::Italic,
                _ => Slant::Upright,
            }),
            underline: get(Ns::Style, "text-underline-style").map(|u| {
                if drawn(u) {
                    Underline::Underlined
                } else {
                    Underline::Plain
                }
            }),
            strikethrough: get(Ns::Style, "text-line-through-style").map(|s| {
                if drawn(s) {
                    Strikethrough::Struck
                } else {
                    Strikethrough::Plain
                }
            }),
            colour: get(Ns::Fo, "color").and_then(colour),
            typeface: self.index.face(layers),
        }
    }
}

/// A paragraph of a text, and the item it opens.
#[derive(Clone, Copy)]
pub(super) struct Paragraph<'a> {
    element: &'a Element,
    /// The item whose marker stands before the paragraph. The first paragraph
    /// of an item has one, and a header of a list has none.
    item: Option<Item<'a>>,
}

/// An item of a list, as its lists place it.
#[derive(Clone, Copy)]
struct Item<'a> {
    /// The lists around the list of the item.
    depth: u8,
    /// The list style of the nearest list that names one.
    style: Option<&'a str>,
}

/// The marker the level `props` of a list style draws. A bullet stands for a
/// style the file does not hold.
fn mark(props: Option<&Element>) -> Mark {
    let Some(props) = props else {
        return Mark::Item(ListKind::Bullet);
    };
    let blank = |v: Option<&str>| v.is_some_and(|v| v.trim().is_empty());
    match props.name() {
        "list-level-style-number" => match props.attr_in(Ns::Style, "num-format") {
            None | Some("") => Mark::Plain,
            Some("a") => Mark::Item(ListKind::Ordered(OrderedStyle::LowerAlpha)),
            Some("A") => Mark::Item(ListKind::Ordered(OrderedStyle::UpperAlpha)),
            Some("i") => Mark::Item(ListKind::Ordered(OrderedStyle::LowerRoman)),
            Some("I") => Mark::Item(ListKind::Ordered(OrderedStyle::UpperRoman)),
            Some(_) => Mark::Item(ListKind::Ordered(OrderedStyle::Decimal)),
        },
        _ if blank(props.attr_in(Ns::Text, "bullet-char")) => Mark::Plain,
        _ => Mark::Item(ListKind::Bullet),
    }
}

/// The paragraphs and headings `holder` holds, a list item's included, in
/// order.
pub(super) fn paragraphs(holder: &Element) -> Vec<Paragraph<'_>> {
    let mut out = Vec::new();
    // Each element with the list it sits in, and the item it would open.
    let mut stack: Vec<(&Element, Option<Item<'_>>, Option<Item<'_>>)> =
        holder.elements().map(|e| (e, None, None)).collect();
    stack.reverse();
    while let Some((element, list, item)) = stack.pop() {
        if element.ns != Ns::Text {
            continue;
        }
        let mut children: Vec<_> = match element.name() {
            "p" | "h" => {
                out.push(Paragraph { element, item });
                continue;
            }
            "list" => {
                let inner = Item {
                    depth: list.map_or(0, |l| l.depth.saturating_add(1)),
                    style: element
                        .attr_in(Ns::Text, "style-name")
                        .or(list.and_then(|l| l.style)),
                };
                element.elements().map(|e| (e, Some(inner), None)).collect()
            }
            "list-item" => {
                let first = element
                    .elements()
                    .position(|e| e.is(Ns::Text, "p") || e.is(Ns::Text, "h"));
                element
                    .elements()
                    .enumerate()
                    .map(|(i, e)| (e, list, list.filter(|_| Some(i) == first)))
                    .collect()
            }
            "list-header" => element.elements().map(|e| (e, list, None)).collect(),
            _ => continue,
        };
        children.reverse();
        stack.append(&mut children);
    }
    out
}

/// The runs of a paragraph, a space at either end dropped as ODF section
/// 6.1.2 states.
///
/// # Errors
///
/// [`PptxError::TooLarge`] once the text passes `room`.
fn trimmed_runs<'a>(
    paragraph: &'a Element,
    room: &mut Count<Octets>,
) -> Result<Vec<(Option<&'a str>, String)>, PptxError> {
    let mut runs = runs(paragraph, room)?;
    let lead = runs
        .iter()
        .take_while(|(_, t)| t.trim_start_matches(' ').is_empty())
        .count();
    runs.drain(..lead);
    if let Some((_, first)) = runs.first_mut() {
        *first = first.trim_start_matches(' ').to_owned();
    }
    while let Some((_, last)) = runs.last_mut() {
        last.truncate(last.trim_end_matches(' ').len());
        if !last.is_empty() {
            break;
        }
        runs.pop();
    }
    Ok(runs)
}

/// The runs of a paragraph: the style of the span each one sits in, and
/// its text, white space collapsed as ODF section 6.1.2 states.
///
/// Each piece is charged to `room` before it is written. A space mark of a
/// few bytes writes a thousand. So a paragraph of them meets the bound as a
/// long text does (audit `W708`).
///
/// # Errors
///
/// [`PptxError::TooLarge`] once the text passes `room`.
fn runs<'a>(
    paragraph: &'a Element,
    room: &mut Count<Octets>,
) -> Result<Vec<(Option<&'a str>, String)>, PptxError> {
    let mut out: Vec<(Option<&'a str>, String)> = Vec::new();
    // The open spans, each with the style it names and the index of the
    // child to read next.
    let mut stack: Vec<(&'a Element, Option<&'a str>, usize)> = vec![(paragraph, None, 0)];
    while let Some((element, style, index)) = stack.pop() {
        let Some(node) = element.children.get(index) else {
            continue;
        };
        stack.push((element, style, index + 1));
        let push =
            |text: &str, out: &mut Vec<(Option<&'a str>, String)>, room: &mut Count<Octets>| {
                let bytes = Count::<Octets>::of(text.len());
                if bytes > *room {
                    return Err(PptxError::TooLarge);
                }
                *room = room.minus(bytes);
                match out.last_mut() {
                    Some((held, run)) if *held == style => run.push_str(text),
                    _ => out.push((style, text.to_owned())),
                }
                Ok(())
            };
        match node {
            super::xml::Node::Text(text) => {
                let collapsed: String = text
                    .split([' ', '\t', '\n', '\r'])
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut squeezed = String::with_capacity(collapsed.len());
                for c in collapsed.chars() {
                    if !(c == ' ' && squeezed.ends_with(' ')) {
                        squeezed.push(c);
                    }
                }
                push(&squeezed, &mut out, room)?;
            }
            super::xml::Node::Element(child) if child.ns == Ns::Text => match child.name() {
                "span" => {
                    let own = child.attr_in(Ns::Text, "style-name").or(style);
                    stack.push((child, own, 0));
                }
                "a" | "meta" | "ruby" | "ruby-base" => stack.push((child, style, 0)),
                "s" => {
                    let spaces = child
                        .attr_in(Ns::Text, "c")
                        .and_then(|c| c.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(1_024);
                    push(&" ".repeat(spaces), &mut out, room)?;
                }
                "tab" => push("\t", &mut out, room)?,
                "line-break" => push(LINE_BREAK, &mut out, room)?,
                // A field, a date or a page number, shows the text it holds.
                "page-number" | "date" | "time" | "title" | "file-name" | "author-name"
                | "sender-name" | "page-count" => push(&child.text(), &mut out, room)?,
                _ => {}
            },
            super::xml::Node::Element(_) => {}
        }
    }
    Ok(out)
}
