//! The automatic styles the walk names in the order it first needs them, and
//! the values the format spells.

use ambre_core::{PrintLength, Pt, Rgb, Slant, Strikethrough, Underline, Weight};
use ambre_docx::model::{
    Alignment, BreakKind, ListKind, NumberFormat, Orientation, RunFormat, TabAlignment, TabLeader,
    TabStop, VerticalPosition, WordDocument,
};

use crate::xml::XmlWriter;

/// The automatic styles one part needs, each named in the order the walk
/// first asks for it.
pub(super) struct Styles {
    pub(super) paragraph_prefix: &'static str,
    pub(super) text_prefix: &'static str,
    pub(super) paragraphs: Vec<ParagraphStyle>,
    pub(super) texts: Vec<RunFormat>,
    pub(super) lists: Vec<Vec<Option<ListKind>>>,
    pub(super) tables: Vec<(Vec<PrintLength<Pt>>, Vec<Rgb>)>,
}

#[derive(Clone, PartialEq)]
pub(super) struct ParagraphStyle {
    pub(super) parent: &'static str,
    pub(super) align: Option<Alignment>,
    pub(super) tabs: Vec<TabStop>,
    pub(super) before: Option<BreakKind>,
}

impl Styles {
    pub(super) fn paragraph(&mut self, style: ParagraphStyle) -> String {
        let at = match self.paragraphs.iter().position(|held| *held == style) {
            Some(at) => at,
            None => {
                self.paragraphs.push(style);
                self.paragraphs.len() - 1
            }
        };
        format!("{}{}", self.paragraph_prefix, at + 1)
    }

    pub(super) fn text(&mut self, format: &RunFormat) -> Option<String> {
        if *format == RunFormat::default() {
            return None;
        }
        let at = match self.texts.iter().position(|held| held == format) {
            Some(at) => at,
            None => {
                self.texts.push(format.clone());
                self.texts.len() - 1
            }
        };
        Some(format!("{}{}", self.text_prefix, at + 1))
    }

    pub(super) fn write(&self) -> String {
        let mut xml = XmlWriter::fragment();
        for (at, style) in self.paragraphs.iter().enumerate() {
            let name = format!("{}{}", self.paragraph_prefix, at + 1);
            xml.open(
                "style:style",
                &[
                    ("style:name", &name),
                    ("style:family", "paragraph"),
                    ("style:parent-style-name", style.parent),
                ],
            );
            let mut props: Vec<(&str, &str)> = Vec::new();
            if let Some(align) = style.align {
                props.push(("fo:text-align", align_value(align)));
            }
            match style.before {
                Some(BreakKind::Page) => props.push(("fo:break-before", "page")),
                Some(BreakKind::Column) => props.push(("fo:break-before", "column")),
                Some(BreakKind::Line) | None => {}
            }
            if style.tabs.is_empty() {
                if !props.is_empty() {
                    xml.empty("style:paragraph-properties", &props);
                }
            } else {
                xml.open("style:paragraph-properties", &props);
                tab_stops(&mut xml, &style.tabs);
                xml.close("style:paragraph-properties");
            }
            xml.close("style:style");
        }
        for (at, format) in self.texts.iter().enumerate() {
            let name = format!("{}{}", self.text_prefix, at + 1);
            xml.open(
                "style:style",
                &[("style:name", &name), ("style:family", "text")],
            );
            text_properties(&mut xml, format);
            xml.close("style:style");
        }
        for (at, levels) in self.lists.iter().enumerate() {
            let name = format!("L{}", at + 1);
            xml.open("text:list-style", &[("style:name", &name)]);
            for (level, kind) in levels.iter().enumerate() {
                let number = (level + 1).to_string();
                match kind {
                    Some(ListKind::Numbered(format)) => xml.empty(
                        "text:list-level-style-number",
                        &[
                            ("text:level", &number),
                            ("style:num-format", number_format(*format)),
                            ("style:num-suffix", "."),
                        ],
                    ),
                    Some(ListKind::Bullet) | None => xml.empty(
                        "text:list-level-style-bullet",
                        &[("text:level", &number), ("text:bullet-char", "\u{2022}")],
                    ),
                }
            }
            xml.close("text:list-style");
        }
        for (at, (columns, fills)) in self.tables.iter().enumerate() {
            let table = format!("Table{}", at + 1);
            for (column, width) in columns.iter().enumerate() {
                let name = format!("{table}.C{}", column + 1);
                let width = length(*width);
                xml.open(
                    "style:style",
                    &[("style:name", &name), ("style:family", "table-column")],
                );
                xml.empty(
                    "style:table-column-properties",
                    &[("style:column-width", &width)],
                );
                xml.close("style:style");
            }
            for (fill_at, fill) in fills.iter().enumerate() {
                let name = format!("{table}.F{}", fill_at + 1);
                let color = hex(*fill);
                xml.open(
                    "style:style",
                    &[("style:name", &name), ("style:family", "table-cell")],
                );
                xml.empty(
                    "style:table-cell-properties",
                    &[("fo:background-color", &color)],
                );
                xml.close("style:style");
            }
        }
        xml.into_string()
    }
}

fn text_properties(xml: &mut XmlWriter, format: &RunFormat) {
    let size = format.size.map(|size| format!("{}pt", size.points()));
    let color = format.color.map(hex);
    let fill = format.fill.map(hex);
    let font = format.font.as_ref().map(|font| format!("'{font}'"));
    let mut props: Vec<(&str, &str)> = Vec::new();
    if format.bold == Weight::Bold {
        props.push(("fo:font-weight", "bold"));
    }
    if format.italic == Slant::Italic {
        props.push(("fo:font-style", "italic"));
    }
    if format.underline == Underline::Underlined {
        props.push(("style:text-underline-style", "solid"));
        props.push(("style:text-underline-width", "auto"));
        props.push(("style:text-underline-color", "font-color"));
    }
    if format.strike == Strikethrough::Struck {
        props.push(("style:text-line-through-style", "solid"));
    }
    match format.position {
        VerticalPosition::Superscript => props.push(("style:text-position", "super 58%")),
        VerticalPosition::Subscript => props.push(("style:text-position", "sub 58%")),
        VerticalPosition::Baseline => {}
    }
    if let Some(size) = &size {
        props.push(("fo:font-size", size));
    }
    if let Some(color) = &color {
        props.push(("fo:color", color));
    }
    if let Some(fill) = &fill {
        props.push(("fo:background-color", fill));
    }
    if let Some(font) = &font {
        props.push(("fo:font-family", font));
    }
    xml.empty("style:text-properties", &props);
}

fn align_value(align: Alignment) -> &'static str {
    match align {
        Alignment::Start => "start",
        Alignment::Center => "center",
        Alignment::End => "end",
        Alignment::Justified => "justify",
    }
}

fn number_format(format: NumberFormat) -> &'static str {
    match format {
        NumberFormat::Decimal => "1",
        NumberFormat::LowerLetter => "a",
        NumberFormat::UpperLetter => "A",
        NumberFormat::LowerRoman => "i",
        NumberFormat::UpperRoman => "I",
    }
}

fn hex(color: Rgb) -> String {
    format!("#{:06x}", color.bits() & 0x00FF_FFFF)
}

/// The `style:tab-stops` of a paragraph's stops.
fn tab_stops(xml: &mut XmlWriter, tabs: &[TabStop]) {
    xml.open("style:tab-stops", &[]);
    for stop in tabs {
        let position = length(stop.position);
        let mut attrs = vec![("style:position", position.as_str())];
        match stop.alignment {
            TabAlignment::Left => {}
            TabAlignment::Center => attrs.push(("style:type", "center")),
            TabAlignment::Right => attrs.push(("style:type", "right")),
            TabAlignment::Decimal => {
                attrs.push(("style:type", "char"));
                attrs.push(("style:char", "."));
            }
        }
        match stop.leader {
            TabLeader::None => {}
            TabLeader::Dotted => {
                attrs.extend([("style:leader-style", "dotted"), ("style:leader-text", ".")])
            }
            TabLeader::Dashed => {
                attrs.extend([("style:leader-style", "dash"), ("style:leader-text", "-")])
            }
            TabLeader::Line => {
                attrs.extend([("style:leader-style", "solid"), ("style:leader-text", "_")])
            }
        }
        xml.empty("style:tab-stop", &attrs);
    }
    xml.close("style:tab-stops");
}

pub(super) fn length(length: PrintLength<Pt>) -> String {
    format!("{}pt", length.get())
}

pub(super) fn page_layout(xml: &mut XmlWriter, document: &WordDocument) {
    xml.open("style:page-layout", &[("style:name", "pm1")]);
    if let Some(page) = &document.page {
        let width = length(page.width);
        let height = length(page.height);
        let top = length(page.margins.top);
        let bottom = length(page.margins.bottom);
        let left = length(page.margins.left);
        let right = length(page.margins.right);
        let orientation = match page.orientation {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        };
        xml.empty(
            "style:page-layout-properties",
            &[
                ("fo:page-width", &width),
                ("fo:page-height", &height),
                ("style:print-orientation", orientation),
                ("fo:margin-top", &top),
                ("fo:margin-bottom", &bottom),
                ("fo:margin-left", &left),
                ("fo:margin-right", &right),
            ],
        );
    }
    xml.close("style:page-layout");
}
