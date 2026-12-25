//! What a copy inside a text under edit puts on the clipboard
//! (`TOILE-UI-509`).
//!
//! Three halves, all on the copy event. The text is for any program. The HTML
//! is for one that reads formatting, Prose among them. The own bytes are for
//! a board, which reads back each look and each level.

use ambre_bus::ClipboardBlob;
use ambre_core::{
    ClipboardBytes, FixedBytes, Flag, FormatMagic, ListKind, OrderedStyle, Payload, TextAlign,
};
use serde::{Deserialize, Serialize};

use crate::message::{Body, RunLook};

/// What opens the own bytes, so a payload of another kind never decodes as
/// this one.
const MAGIC: FixedBytes<FormatMagic> = FixedBytes::from_array(*b"ATB1");

/// The own bytes of a copied text.
#[derive(Serialize, Deserialize)]
struct TextClip {
    magic: FixedBytes<FormatMagic>,
    body: Body,
}

/// The clipboard of a copy of `body`.
pub(super) fn blob(body: Body) -> ClipboardBlob {
    ClipboardBlob {
        text: body.text().to_owned(),
        html: Some(html(&body)),
        ambre: postcard::to_allocvec(&TextClip { magic: MAGIC, body })
            .ok()
            .map(Payload::<ClipboardBytes>::new),
        form: ambre_core::PasteForm::Rich,
    }
}

/// The body a copy of this kind put in `blob`.
pub(super) fn body(blob: &ClipboardBlob) -> Option<Body> {
    postcard::from_bytes::<TextClip>(blob.ambre.as_ref()?.as_bytes())
        .ok()
        .filter(|clip| clip.magic == MAGIC)
        .map(|clip| clip.body)
}

/// The end tag of a list of `kind`.
fn close_list(out: &mut String, kind: ListKind) {
    out.push_str(match kind {
        ListKind::Bullet => "</ul>",
        ListKind::Ordered(_) => "</ol>",
    });
}

/// The start tag of a list of `kind`.
fn open_list(out: &mut String, kind: ListKind) {
    out.push_str(match kind {
        ListKind::Bullet => "<ul>",
        ListKind::Ordered(OrderedStyle::Decimal) => "<ol>",
        ListKind::Ordered(OrderedStyle::LowerAlpha) => "<ol type=\"a\">",
        ListKind::Ordered(OrderedStyle::UpperAlpha) => "<ol type=\"A\">",
        ListKind::Ordered(OrderedStyle::LowerRoman) => "<ol type=\"i\">",
        ListKind::Ordered(OrderedStyle::UpperRoman) => "<ol type=\"I\">",
    });
}

/// `body` as an inert HTML fragment. A level is a list inside a list.
fn html(body: &Body) -> String {
    let mut out = String::from("<meta charset=\"utf-8\">");
    let mut open: Vec<ListKind> = Vec::new();
    for line in body.lines() {
        let depth = line
            .look
            .list
            .map_or(0, |item| usize::from(item.level.get()) + 1);
        while open.len() > depth
            || (open.len() == depth && open.last() != line.look.list.map(|i| i.kind).as_ref())
        {
            let Some(kind) = open.pop() else { break };
            close_list(&mut out, kind);
        }
        while let Some(item) = line.look.list.filter(|_| open.len() < depth) {
            open_list(&mut out, item.kind);
            open.push(item.kind);
        }
        let name = if depth == 0 { "p" } else { "li" };
        let align = line.look.align.map_or("", |align| match align {
            TextAlign::Left => "text-align:left;",
            TextAlign::Center => "text-align:center;",
            TextAlign::Right => "text-align:right;",
            TextAlign::Justify => "text-align:justify;",
        });
        tag(&mut out, "<", name, align);
        for (letters, look) in line.pieces {
            let style = run_style(look);
            if !style.is_empty() {
                tag(&mut out, "<", "span", &style);
            }
            for (i, row) in letters.split('\u{2028}').enumerate() {
                if i > 0 {
                    out.push_str("<br>");
                }
                escape(&mut out, row);
            }
            if !style.is_empty() {
                out.push_str("</span>");
            }
        }
        tag(&mut out, "</", name, "");
    }
    for kind in open.into_iter().rev() {
        close_list(&mut out, kind);
    }
    out
}

/// One tag, with its style when it has one.
fn tag(out: &mut String, open: &str, name: &str, style: &str) {
    out.push_str(open);
    out.push_str(name);
    if !style.is_empty() {
        out.push_str(" style=\"");
        escape(out, style);
        out.push('"');
    }
    out.push('>');
}

/// The declarations of `look`.
fn run_style(look: &RunLook) -> String {
    let mut css = String::new();
    let mut set = |name: &str, value: &str| {
        css.push_str(name);
        css.push(':');
        css.push_str(value);
        css.push(';');
    };
    if let Some(weight) = look.weight {
        set(
            "font-weight",
            if weight.as_bool() { "bold" } else { "normal" },
        );
    }
    if let Some(slant) = look.slant {
        set(
            "font-style",
            if slant.as_bool() { "italic" } else { "normal" },
        );
    }
    let underline = look.underline.is_some_and(Flag::as_bool);
    let strike = look.strike.is_some_and(Flag::as_bool);
    if underline || strike {
        set(
            "text-decoration",
            match (underline, strike) {
                (true, true) => "underline line-through",
                (true, false) => "underline",
                _ => "line-through",
            },
        );
    }
    if let Some(ink) = look.ink {
        set("color", &format!("#{:08x}", ink.bits()));
    }
    if let Some(size) = look.size {
        set("font-size", &format!("{}pt", size.points()));
    }
    if let Some(family) = &look.family {
        // A name a file carried may hold a character that ends the value.
        let name: String = family
            .label()
            .chars()
            .filter(|c| !matches!(c, '\'' | '"' | ';' | '\\') && !c.is_control())
            .collect();
        set("font-family", &format!("'{name}'"));
    }
    css
}

/// `text` with the characters HTML reads as markup escaped.
fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_clip_tests.rs"]
mod tests;
