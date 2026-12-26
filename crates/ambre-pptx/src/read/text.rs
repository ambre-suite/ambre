//! The text body of a shape or of a table cell: its paragraphs, its runs, and
//! the look each takes from its chain.

use ambre_core::cell::CellVAlign;
use ambre_core::{Bounded, ListItem, ListKind, ListLevel, OrderedStyle, TextAlign};

use super::body::{LINE_BREAK, Mark, TextBuilder};
use super::package::{DEFAULT_INSET, length};
use super::placeholders::{Placeholder, PlaceholderKind};
use super::state::{Context, Reader};
use super::style::{self, Palette, RunStyle};
use super::xml::{Element, Ns};
use crate::model::TextBody;
use crate::report::{DeckConstruct, DeckOutcome};

/// What one level of the chain sets for a paragraph.
#[derive(Clone, Debug, Default)]
struct LevelLook {
    run: RunStyle,
    align: Option<TextAlign>,
    mark: Option<Mark>,
}

impl LevelLook {
    /// What `props`, an `a:pPr` or a level of a list style, sets.
    fn read(props: &Element, palette: Palette<'_>) -> Self {
        Self {
            run: props
                .child(Ns::A, "defRPr")
                .map(|def| RunStyle::read(def, palette))
                .unwrap_or_default(),
            align: props.attr("algn").map(|align| match align {
                "ctr" => TextAlign::Center,
                "r" => TextAlign::Right,
                "just" | "justLow" | "dist" | "thaiDist" => TextAlign::Justify,
                _ => TextAlign::Left,
            }),
            mark: props
                .elements()
                .filter(|e| e.ns == Ns::A)
                .find_map(|e| match e.name() {
                    "buNone" => Some(Mark::Plain),
                    "buChar" | "buBlip" => Some(Mark::Item(ListKind::Bullet)),
                    "buAutoNum" => Some(Mark::Item(ListKind::Ordered(numbering(
                        e.attr("type").unwrap_or_default(),
                    )))),
                    _ => None,
                }),
        }
    }

    /// This look, with each field it leaves unset taken from `below`.
    fn over(self, below: Self) -> Self {
        Self {
            run: self.run.over(below.run),
            align: self.align.or(below.align),
            mark: self.mark.or(below.mark),
        }
    }
}

/// The numbering a scheme of `a:buAutoNum` spells. The punctuation around the
/// number is the board's own, and a script with no counterpart counts in
/// digits.
fn numbering(scheme: &str) -> OrderedStyle {
    [
        ("alphaLc", OrderedStyle::LowerAlpha),
        ("alphaUc", OrderedStyle::UpperAlpha),
        ("romanLc", OrderedStyle::LowerRoman),
        ("romanUc", OrderedStyle::UpperRoman),
    ]
    .into_iter()
    .find(|(prefix, _)| scheme.starts_with(prefix))
    .map_or(OrderedStyle::Decimal, |(_, style)| style)
}

/// Whether a text states a look the deck has no field for: a link, a
/// highlight, a superscript, or a list that starts past one.
fn states_more(body: &Element) -> bool {
    let of_run = |props: &Element| {
        props.child(Ns::A, "hlinkClick").is_some()
            || props.child(Ns::A, "highlight").is_some()
            || props.attr("baseline").is_some_and(|b| b != "0")
    };
    body.elements()
        .filter(|p| p.is(Ns::A, "p"))
        .flat_map(Element::elements)
        .any(|e| match e.name() {
            "pPr" => e
                .child(Ns::A, "buAutoNum")
                .and_then(|n| n.attr("startAt"))
                .is_some_and(|at| at != "1"),
            _ => e.child(Ns::A, "rPr").is_some_and(of_run),
        })
}

impl Reader<'_> {
    /// The text `body` holds, each run and each paragraph in the look its
    /// chain gives it. `None` for a body with no character to show.
    ///
    /// `ph` and `inherited` are the placeholder of the shape and the shapes
    /// it inherits from, nearest first. `style` is the style reference of the
    /// shape.
    pub(super) fn text(
        &mut self,
        body: &Element,
        ph: Option<&Placeholder>,
        inherited: &[&Element],
        style: Option<&Element>,
        context: &Context<'_>,
    ) -> Option<TextBody> {
        let palette = context.palette;
        // The chain of a level is read once per text, not once per paragraph
        // (`W305`).
        let mut chains: [Option<LevelLook>; 9] = [const { None }; 9];
        let mut text = TextBuilder::default();
        for p in body.elements().filter(|p| p.is(Ns::A, "p")) {
            let own = p.child(Ns::A, "pPr");
            let level = own
                .and_then(|p| p.attr("lvl"))
                .and_then(|l| l.parse::<u8>().ok())
                .and_then(Bounded::<ListLevel>::new)
                .unwrap_or(Bounded::<ListLevel>::MIN);
            let mut look = chains
                .get_mut(usize::from(level.get()))
                .map(|slot| {
                    slot.get_or_insert_with(|| {
                        level_chain(body, ph, inherited, style, context, level)
                    })
                    .clone()
                })
                .unwrap_or_default();
            if let Some(own) = own {
                look = LevelLook::read(own, palette).over(look);
            }
            let list = match look.mark {
                Some(Mark::Item(kind)) => Some(ListItem { kind, level }),
                Some(Mark::Plain) | None => None,
            };
            text.paragraph(look.align.unwrap_or(TextAlign::Left), list);
            for run in p.elements() {
                let letters = match run.name() {
                    "r" | "fld" => run.child(Ns::A, "t").map(Element::text).unwrap_or_default(),
                    "br" => LINE_BREAK.to_owned(),
                    _ => continue,
                };
                let own = run
                    .child(Ns::A, "rPr")
                    .map(|props| RunStyle::read(props, palette))
                    .unwrap_or_default();
                text.run(&letters, own.over(look.run.clone()));
            }
        }
        let body_props = std::iter::once(body)
            .chain(inherited.iter().filter_map(|s| s.child(Ns::P, "txBody")))
            .filter_map(|b| b.child(Ns::A, "bodyPr"));
        let anchor = anchor_of(body_props.clone().find_map(|b| b.attr("anchor")));
        let inset = body_props
            .clone()
            .find_map(|b| length(b, "lIns"))
            .unwrap_or(DEFAULT_INSET);
        let scale = body
            .child(Ns::A, "bodyPr")
            .and_then(|b| b.child(Ns::A, "normAutofit"))
            .and_then(|a| a.attr("fontScale"))
            .and_then(|s| s.parse::<f32>().ok())
            .map_or(1.0, |s| (s / 100_000.0).clamp(0.01, 1.0));
        let text = text.finish(anchor, inset, scale)?;
        if states_more(body) {
            self.report
                .record(DeckConstruct::RichText, DeckOutcome::Approximated);
        }
        Some(text)
    }
}

/// The place an `anchor` attribute names, the top where there is none.
pub(super) fn anchor_of(anchor: Option<&str>) -> CellVAlign {
    match anchor {
        Some("ctr") => CellVAlign::Middle,
        Some("b") => CellVAlign::Bottom,
        _ => CellVAlign::Top,
    }
}

/// What the chain under a paragraph of `level` sets, nearest first. The
/// list styles of the shape, of the layout and of the master come first, then
/// the colour of the style of the shape. The defaults and the text styles of
/// the master follow. Each is borrowed from its part and never copied
/// (`W305`).
fn level_chain(
    body: &Element,
    ph: Option<&Placeholder>,
    inherited: &[&Element],
    style: Option<&Element>,
    context: &Context<'_>,
    level: Bounded<ListLevel>,
) -> LevelLook {
    let level_name = style::level_name(usize::from(level.get()));
    let of_body = |b: &'_ Element| -> Option<LevelLook> {
        let level = b.child(Ns::A, "lstStyle")?.child(Ns::A, level_name)?;
        Some(LevelLook::read(level, context.palette))
    };
    let own = of_body(body);
    let from_layout = inherited
        .iter()
        .filter_map(|s| s.child(Ns::P, "txBody"))
        .filter_map(of_body);
    let defaults = context
        .defaults
        .filter(|_| ph.is_none())
        .and_then(|d| d.child(Ns::A, level_name))
        .map(|level| LevelLook::read(level, context.palette));
    let master = context.chain.master.as_ref().and_then(|m| {
        let styles = m.root.child(Ns::P, "txStyles")?;
        let which = match ph.map(|ph| ph.kind) {
            Some(PlaceholderKind::Title | PlaceholderKind::CentredTitle) => "titleStyle",
            Some(PlaceholderKind::Body | PlaceholderKind::Other) => "bodyStyle",
            None => "otherStyle",
        };
        let level = styles.child(Ns::P, which)?.child(Ns::A, level_name)?;
        Some(LevelLook::read(level, context.palette))
    });
    let of_shape = LevelLook {
        run: RunStyle {
            colour: style
                .and_then(|s| s.child(Ns::A, "fontRef"))
                .and_then(|r| context.palette.first(r)),
            ..RunStyle::default()
        },
        ..LevelLook::default()
    };
    let mut look = own
        .into_iter()
        .chain(from_layout)
        .chain([of_shape])
        .chain(defaults)
        .chain(master)
        .reduce(LevelLook::over)
        .unwrap_or_default();
    // A level that names no face draws in the body face of the theme.
    let theme = context.palette.theme;
    look.run.typeface = look.run.typeface.or_else(|| Some(theme.face("+mn-lt")));
    look
}

/// The unit tests of the texts both readers build.
#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
