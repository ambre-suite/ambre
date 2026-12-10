//! The text of a shape: its paragraphs and runs, and the run style each
//! resolves.

use ambre_core::{PrintLength, Pt, Rgba, Slant, Strikethrough, Underline, Weight};

use super::Doc;
use super::state::OdpReader;
use super::styles::{Family, Layer, Prop, Props};
use super::values::{colour, length};
use crate::model::{TextAlign, TextAnchor, TextBody};
use crate::read::package::{DEFAULT_INSET, DEFAULT_TEXT_SIZE};
use crate::read::style::RunStyle;
use crate::read::values::same_look;
use crate::read::xml::{Element, Ns};
use crate::report::{DeckConstruct, DeckOutcome};

impl OdpReader<'_, '_> {
    /// The text `holder` holds, in the style its chain gives its first run.
    /// `None` for a body with no character to show.
    pub(super) fn text<'e>(
        &mut self,
        holder: &'e Element,
        shape: &'e Element,
        layers: &[Layer<'e>],
        doc: Doc,
    ) -> Option<TextBody> {
        let paragraphs = paragraphs(holder);
        let text = paragraphs
            .iter()
            .map(|p| paragraph_text(p))
            .collect::<Vec<_>>()
            .join("\n");
        if text.trim().is_empty() {
            return None;
        }
        let shape_text = shape
            .attr_in(Ns::Draw, "text-style-name")
            .map(|name| Layer {
                doc,
                family: Family::Paragraph,
                name,
            });
        let paragraph_layers = |p: &'e Element| -> Vec<Layer<'e>> {
            let own = p.attr_in(Ns::Text, "style-name").map(|name| Layer {
                doc,
                family: Family::Paragraph,
                name,
            });
            own.into_iter()
                .chain(shape_text)
                .chain(layers.iter().copied())
                .collect()
        };
        let runs: Vec<RunStyle> = paragraphs
            .iter()
            .flat_map(|p| {
                let under = paragraph_layers(p);
                runs(p)
                    .into_iter()
                    .filter(|(_, text)| !text.trim().is_empty())
                    .map(|(span, _)| {
                        let span = span.map(|name| Layer {
                            doc,
                            family: Family::Text,
                            name,
                        });
                        let all: Vec<Layer<'_>> =
                            span.into_iter().chain(under.iter().copied()).collect();
                        self.run_style(&all)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let first = runs.first().cloned().unwrap_or_default();
        if runs.iter().skip(1).any(|r| !same_look(r, &first)) {
            self.report
                .record(DeckConstruct::RichText, DeckOutcome::Approximated);
        }
        let first_paragraph = paragraphs
            .first()
            .map(|p| paragraph_layers(p))
            .unwrap_or_default();
        let align = match self.index.first(
            &first_paragraph,
            Prop::new(Props::Paragraph, Ns::Fo, "text-align"),
        ) {
            Some("center") => TextAlign::Centre,
            _ => TextAlign::Left,
        };
        let graphic = |ns: Ns, name: &'static str| {
            self.index
                .first(layers, Prop::new(Props::Graphic, ns, name))
        };
        let anchor = match graphic(Ns::Draw, "textarea-vertical-align") {
            Some("middle") => TextAnchor::Middle,
            _ => TextAnchor::Top,
        };
        let inset = graphic(Ns::Fo, "padding-left")
            .or_else(|| graphic(Ns::Fo, "padding"))
            .and_then(length)
            .unwrap_or(DEFAULT_INSET);
        Some(TextBody {
            text,
            typeface: first.typeface.unwrap_or_default(),
            size: first.size.unwrap_or(DEFAULT_TEXT_SIZE),
            colour: first.colour.unwrap_or(Rgba::from_bits(0x0000_00FF)),
            weight: first.weight.unwrap_or(Weight::Regular),
            slant: first.slant.unwrap_or(Slant::Upright),
            underline: first.underline.unwrap_or(Underline::Plain),
            strikethrough: first.strikethrough.unwrap_or(Strikethrough::Plain),
            anchor,
            align,
            inset,
        })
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

/// The paragraphs and headings `holder` holds, a list item's included, in
/// order.
pub(super) fn paragraphs(holder: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    let mut stack: Vec<&Element> = holder.elements().collect();
    stack.reverse();
    while let Some(e) = stack.pop() {
        match (e.ns, e.name()) {
            (Ns::Text, "p" | "h") => out.push(e),
            (Ns::Text, "list" | "list-item" | "list-header") => {
                stack.extend(e.elements().collect::<Vec<_>>().into_iter().rev());
            }
            _ => {}
        }
    }
    out
}

/// The runs of a paragraph: the style of the span each one sits in, and
/// its text, white space collapsed as ODF section 6.1.2 states.
fn runs<'a>(paragraph: &'a Element) -> Vec<(Option<&'a str>, String)> {
    let mut out: Vec<(Option<&'a str>, String)> = Vec::new();
    // The open spans, each with the style it names and the index of the
    // child to read next.
    let mut stack: Vec<(&'a Element, Option<&'a str>, usize)> = vec![(paragraph, None, 0)];
    while let Some((element, style, index)) = stack.pop() {
        let Some(node) = element.children.get(index) else {
            continue;
        };
        stack.push((element, style, index + 1));
        let push = |text: &str, out: &mut Vec<(Option<&'a str>, String)>| match out.last_mut() {
            Some((held, run)) if *held == style => run.push_str(text),
            _ => out.push((style, text.to_owned())),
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
                push(&squeezed, &mut out);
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
                    push(&" ".repeat(spaces), &mut out);
                }
                "tab" => push("\t", &mut out),
                "line-break" => push("\n", &mut out),
                // A field, a date or a page number, shows the text it holds.
                "page-number" | "date" | "time" | "title" | "file-name" | "author-name"
                | "sender-name" | "page-count" => push(&child.text(), &mut out),
                _ => {}
            },
            super::xml::Node::Element(_) => {}
        }
    }
    out
}

/// The text of one paragraph, its runs joined, a space at either end
/// dropped as ODF section 6.1.2 states. A space `text:s` spells stays.
pub(super) fn paragraph_text(paragraph: &Element) -> String {
    let joined: String = runs(paragraph).into_iter().map(|(_, t)| t).collect();
    joined.trim_matches(' ').to_owned()
}
