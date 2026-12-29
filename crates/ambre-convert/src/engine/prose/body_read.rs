//! The blocks of a pasted page, as the body of a text of a board.
//!
//! The walk of a paste reads the HTML of Prose, of a word processor or of a
//! page into blocks. This maps them onto a body. A body holds no link, no
//! highlight, no raised letter and no table, so each lands as its text. A row
//! of a table lands as one line, its cells apart by a tab.

use ambre_core::{
    Body, Bounded, FontFamily, FontSize, ListItem, ListKind, ParagraphLook, Rgba, Run, RunLook,
    Slant, Strikethrough, Underline, Weight, char_len,
};
use ambre_prose_form::clip::{
    ClipBlock, ClipCell, ClipItem, ClipKind, ClipRow, ClipRun, ClipValue, safe_family,
};

/// The body the blocks of `items` hold, one paragraph per block or per row.
pub fn read(items: Vec<ClipItem>) -> Body {
    let (mut text, mut runs, mut paragraphs) = (String::new(), Vec::new(), Vec::new());
    for block in items.into_iter().flat_map(blocks_of) {
        if !paragraphs.is_empty() {
            text.push('\n');
            runs.push(run("\n", RunLook::default()));
        }
        paragraphs.push(ParagraphLook {
            align: None,
            list: list_of(&block.kind),
        });
        push_letters(block, &mut text, &mut runs, &mut paragraphs);
    }
    Body::from_parts(text, runs, paragraphs)
}

/// The blocks `item` reads as.
fn blocks_of(item: ClipItem) -> Vec<ClipBlock> {
    match item {
        ClipItem::Block(block) => vec![block],
        ClipItem::Table(table) => table.rows.into_iter().flat_map(row_blocks).collect(),
    }
}

/// The blocks of one row: one line for the cells of a sheet. A page lays its
/// text out in tables too. So a row of one cell keeps its blocks. A row that
/// holds a list, a heading, a code block or a picture does as well.
fn row_blocks(row: ClipRow) -> Vec<ClipBlock> {
    let columns = row.cells.len();
    let cells: Vec<Vec<ClipBlock>> = row
        .cells
        .into_iter()
        .map(|cell| match cell {
            ClipCell::Own(blocks) => blocks,
            ClipCell::Covered(_) => Vec::new(),
        })
        .collect();
    let one_line = cells
        .iter()
        .flatten()
        .all(|block| matches!(block.kind, ClipKind::Paragraph));
    if columns <= 1 || !one_line {
        return cells.into_iter().flatten().collect();
    }
    let mut runs = Vec::new();
    for (column, cell) in cells.into_iter().enumerate() {
        if column > 0 {
            runs.push(plain("\t"));
        }
        for (line, block) in cell.into_iter().enumerate() {
            if line > 0 {
                runs.push(plain(" "));
            }
            runs.extend(block.runs);
        }
    }
    vec![ClipBlock {
        kind: ClipKind::Paragraph,
        runs,
    }]
}

/// A run with no mark.
fn plain(letters: &str) -> ClipRun {
    ClipRun {
        text: letters.to_owned(),
        marks: Vec::new(),
    }
}

/// Add the letters of `block`. A code block alone holds several lines, and
/// each opens a paragraph.
fn push_letters(
    block: ClipBlock,
    text: &mut String,
    runs: &mut Vec<Run>,
    paragraphs: &mut Vec<ParagraphLook>,
) {
    let code = matches!(block.kind, ClipKind::Code(_));
    let heading = matches!(block.kind, ClipKind::Heading(_));
    for part in block.runs {
        let mut look = look_of(&part);
        if code {
            look.family = Some(FontFamily::Mono);
        }
        if heading {
            look.weight = look.weight.or(Some(Weight::Bold));
        }
        let opened = part.text.matches('\n').count();
        paragraphs.extend(std::iter::repeat_n(ParagraphLook::default(), opened));
        runs.push(run(&part.text, look));
        text.push_str(&part.text);
    }
}

fn run(letters: &str, look: RunLook) -> Run {
    Run {
        len: char_len(letters),
        look,
    }
}

/// The list a block is an item of. A clipboard block names no level.
fn list_of(kind: &ClipKind) -> Option<ListItem> {
    let kind = match kind {
        ClipKind::Bullet | ClipKind::Todo(_) => ListKind::Bullet,
        ClipKind::Ordered(style) => ListKind::Ordered(*style),
        _ => return None,
    };
    Some(ListItem {
        kind,
        level: Bounded::MIN,
    })
}

/// The look the marks of `run` give. The HTML may come from a crafted page,
/// so each value passes the check of its own type.
fn look_of(run: &ClipRun) -> RunLook {
    let mut look = RunLook::default();
    for (key, value) in &run.marks {
        let raw = match value {
            ClipValue::Text(raw) => raw.as_str(),
            ClipValue::Bool(true) => "",
            _ => continue,
        };
        match key.as_str() {
            "b" => look.weight = Some(Weight::Bold),
            "rg" => look.weight = Some(Weight::Regular),
            "i" => look.slant = Some(Slant::Italic),
            "ni" => look.slant = Some(Slant::Upright),
            "nu" => look.underline = Some(Underline::Plain),
            "ns" => look.strike = Some(Strikethrough::Plain),
            "u" => look.underline = Some(Underline::Underlined),
            "s" => look.strike = Some(Strikethrough::Struck),
            "c" => look.family = Some(FontFamily::Mono),
            "fg" => look.ink = ink(raw),
            "fs" => look.size = raw.parse().ok().and_then(FontSize::new),
            "ff" => look.family = safe_family(raw).then(|| FontFamily::from_label(raw)),
            _ => {}
        }
    }
    look
}

/// A colour of six digits, or of eight with its alpha.
fn ink(raw: &str) -> Option<Rgba> {
    let digits = raw.strip_prefix('#')?;
    let bits = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(Rgba::from_bits(bits << 8 | 0xFF)),
        8 => Some(Rgba::from_bits(bits)),
        _ => None,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "body_read_tests.rs"]
mod tests;
