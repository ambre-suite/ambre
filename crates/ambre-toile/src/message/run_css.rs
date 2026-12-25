//! The look of a run as the CSS a page and an SVG drawing both read.

use ambre_core::Flag as _;

use super::RunLook;

/// The property that inks the letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InkProperty {
    /// The one of HTML.
    Color,
    /// The one of SVG.
    Fill,
}

/// The declarations of each field `look` states, in a fixed order.
pub(crate) fn run_css(look: &RunLook, ink: InkProperty) -> String {
    let mut css = String::new();
    let mut set = |parts: [&str; 3]| {
        for part in parts {
            css.push_str(part);
        }
        css.push(';');
    };
    if let Some(weight) = look.weight {
        let value = if weight.as_bool() { "bold" } else { "normal" };
        set(["font-weight:", value, ""]);
    }
    if let Some(slant) = look.slant {
        let value = if slant.as_bool() { "italic" } else { "normal" };
        set(["font-style:", value, ""]);
    }
    let under = look.underline.is_some_and(|line| line.as_bool());
    let through = look.strike.is_some_and(|line| line.as_bool());
    if under || through {
        set([
            "text-decoration:",
            if under { "underline " } else { "" },
            if through { "line-through" } else { "" },
        ]);
    }
    if let Some(color) = look.ink {
        let name = match ink {
            InkProperty::Color => "color:#",
            InkProperty::Fill => "fill:#",
        };
        let digits = format!("{:08x}", color.bits());
        // Older readers know six digits alone, and full ink needs no more.
        set([name, digits.strip_suffix("ff").unwrap_or(&digits), ""]);
    }
    if let Some(size) = look.size {
        set(["font-size:", &size.points().to_string(), "pt"]);
    }
    if let Some(family) = &look.family {
        // A name a file carried may hold a character that ends the value.
        let mut name = family.label().to_owned();
        name.retain(|c| !matches!(c, '\'' | '"' | ';' | '\\') && !c.is_control());
        set(["font-family:'", &name, "'"]);
    }
    css
}

/// `text` with the characters a page and an XML file read as markup escaped.
pub(crate) fn escape(out: &mut String, text: &str) {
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
