//! A whole HTML document onto the intermediate form, for an import
//! (`features/ambre-spec-prose-import-export.md section 3`).
//!
//! The blocks are the ones the walk of a paste reads, through the one reader
//! of `html_read` (`PROSE-IO-025`). This mapping only lifts them into the
//! form. A list item nests under the item its list sits in. Each mark takes
//! the field the form holds for it. The walk already dropped every
//! script, remote reference and handler, and named each in its report
//! (`PROSE-IO-016`, `PROSE-IO-062`).

use ambre_core::{
    Count, FontFamily, FontSize, LinkUrl, Rgba, Slant, Strikethrough, Underline, Weight,
};
use ambre_prose_form::clip::{ClipKind, ClipRun, ClipValue};
use ambre_prose_form::{
    DroppedElement, FormReport, InlineCode, IrBlock, IrListStyle, IrOrderedStyle, IrRun,
    OrderedStyle, OwnStyle, ProseIr, StoredLevel, Subscript, Superscript,
};

use super::html_read::{DocumentRead, ListNesting, parse_hex};
use super::md_read::MAX_LIST_DEPTH;

/// The form of a document the walk read, and the report of the walk and of
/// this mapping.
pub fn read(read: DocumentRead) -> (ProseIr, FormReport) {
    let DocumentRead {
        blocks,
        nesting,
        mut losses,
    } = read;
    let mut out: Vec<IrBlock> = Vec::new();
    for (block, depth) in blocks.into_iter().zip(nesting) {
        let runs: Vec<IrRun> = block.runs.iter().map(ir_run).collect();
        let style = match block.kind {
            // An import names each picture it leaves out instead.
            ClipKind::Picture(_) => continue,
            ClipKind::Paragraph => {
                out.push(IrBlock::Paragraph {
                    style: None,
                    styled: OwnStyle::Plain,
                    runs,
                    tabs: Vec::new(),
                    format: Default::default(),
                    drop_cap: None,
                });
                continue;
            }
            ClipKind::Heading(level) => {
                out.push(IrBlock::Heading {
                    style: None,
                    level: StoredLevel::of(level),
                    runs,
                    format: Default::default(),
                });
                continue;
            }
            ClipKind::Code(lang) => {
                out.push(IrBlock::CodeBlock {
                    lang,
                    text: block.runs.iter().map(|run| run.text.as_str()).collect(),
                });
                continue;
            }
            ClipKind::Bullet => IrListStyle::Bullet,
            ClipKind::Ordered(style) => IrListStyle::Ordered(ordered(style)),
            ClipKind::Todo(mark) => IrListStyle::Todo(mark),
        };
        let item = IrBlock::ListItem {
            style,
            runs,
            children: Vec::new(),
            format: Default::default(),
            marker: Default::default(),
            paragraph_style: None,
        };
        nest(&mut out, depth, item, &mut losses);
    }
    (
        ProseIr {
            blocks: out,
            ..ProseIr::default()
        },
        losses,
    )
}

/// Put `item` under the last item of the list it nests in. A list inside an
/// item sits one level under it. An item one level past the item before it
/// at most nests, and one past [`MAX_LIST_DEPTH`] lands at that depth,
/// reported (`PROSE-IO-005`).
fn nest(out: &mut Vec<IrBlock>, depth: Count<ListNesting>, item: IrBlock, losses: &mut FormReport) {
    // A Word item is a paragraph outside any list: it reads at the top.
    let cap = Count::<ListNesting>::recount(MAX_LIST_DEPTH);
    let depth = if depth > cap {
        losses.dropped(DroppedElement::DeepList);
        cap
    } else {
        depth
    };
    push_at(out, depth.minus(ONE), item);
}

/// One level of list nesting.
const ONE: Count<ListNesting> = Count::<ListNesting>::new(1);

/// Push `item` `level` levels down the last items of `siblings`. Where the
/// items stop sooner, it lands as deep as they go. The level is capped, so
/// the recursion is bounded.
fn push_at(siblings: &mut Vec<IrBlock>, level: Count<ListNesting>, item: IrBlock) {
    if !level.is_zero()
        && let Some(IrBlock::ListItem { children, .. }) = siblings.last_mut()
    {
        push_at(children, level.minus(ONE), item);
        return;
    }
    siblings.push(item);
}

fn ordered(style: OrderedStyle) -> IrOrderedStyle {
    match style {
        OrderedStyle::Decimal => IrOrderedStyle::Decimal,
        OrderedStyle::LowerAlpha => IrOrderedStyle::LowerAlpha,
        OrderedStyle::UpperAlpha => IrOrderedStyle::UpperAlpha,
        OrderedStyle::LowerRoman => IrOrderedStyle::LowerRoman,
        OrderedStyle::UpperRoman => IrOrderedStyle::UpperRoman,
    }
}

/// The run of the form a pasted run stands for. The walk spells each value
/// as the document stores it. A value that does not read back is one the
/// walk never writes, so it is left out.
fn ir_run(run: &ClipRun) -> IrRun {
    let mut out = IrRun::plain(run.text.clone());
    for (key, value) in &run.marks {
        let text = match value {
            ClipValue::Text(text) => text.as_str(),
            ClipValue::Bool(_) | ClipValue::Int(_) | ClipValue::Float(_) => "",
        };
        match key.as_str() {
            "b" => out.bold = Some(Weight::Bold),
            "i" => out.italic = Some(Slant::Italic),
            "u" => out.underline = Some(Underline::Underlined),
            "s" => out.strikethrough = Some(Strikethrough::Struck),
            "sup" => out.superscript = Superscript::Raised,
            "sub" => out.subscript = Subscript::Lowered,
            "c" => out.code = InlineCode::Code,
            "a" => out.link = Some(LinkUrl::new(text.to_owned())),
            "fg" => out.look.color = color(text),
            "bg" => out.look.background = color(text),
            "fs" => out.look.font_size = text.parse::<f32>().ok().and_then(FontSize::new),
            "ff" => out.look.font_family = Some(FontFamily::from_label(text)),
            _ => {}
        }
    }
    out
}

/// A colour of six or eight hexadecimal digits after a hash: the two
/// spellings the walk writes.
fn color(text: &str) -> Option<Rgba> {
    parse_hex(text.strip_prefix('#')?)
}

/// The tests of the HTML document reader.
#[cfg(test)]
#[path = "html_doc_tests.rs"]
mod tests;
