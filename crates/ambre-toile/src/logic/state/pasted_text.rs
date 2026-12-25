//! The formatted half of a text pasted into a text under edit
//! (`TOILE-UI-510`).
//!
//! The markup module reads the HTML of Prose, of a word processor or of a
//! page into the blocks a Prose paste takes. This maps them onto a body. A
//! body holds no link, no highlight, no raised letter and no table, so each
//! lands as its text.

use ambre_convert::{ConvertError, Converted};
use ambre_core::{
    Bounded, FontFamily, FontSize, ListItem, ListKind, Rgba, Slant, Strikethrough, Underline,
    Weight, char_len,
};
use ambre_prose_form::clip::{ClipBlock, ClipItem, ClipKind, ClipRun, ClipValue, safe_family};

use super::ToileState;
use crate::logic::command::{ToileEvent, ToileOutcome};
use crate::message::{Body, ParagraphLook, Run, RunLook, TextPaste};

impl ToileState {
    /// Answer the read of a pasted text. The view landed its plain letters
    /// already, so a read that failed answers nothing.
    pub(super) fn pasted_text(
        token: ambre_bus::Token<TextPaste>,
        answer: Result<Converted, ConvertError>,
    ) -> ToileOutcome {
        let Ok(Converted::Pasted(items)) = answer else {
            return ToileOutcome::display_only(Vec::new());
        };
        ToileOutcome::display_only(vec![ToileEvent::PastedText(token, body_of(items))])
    }
}

/// The body the blocks of `items` hold, one paragraph per block.
fn body_of(items: Vec<ClipItem>) -> Body {
    let (mut text, mut runs, mut paragraphs) = (String::new(), Vec::new(), Vec::new());
    for block in items.into_iter().flat_map(ClipItem::flattened) {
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
#[path = "pasted_text_tests.rs"]
mod tests;
