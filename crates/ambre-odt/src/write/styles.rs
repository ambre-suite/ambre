//! The automatic styles the walk names in the order it first needs them, and
//! the values the format spells.

use crate::write::sections::Opening;
use ambre_core::Flag as _;
use ambre_core::{Bounded, PrintLength, Pt, Rgb, Slant, Strikethrough, Underline, Weight};
use ambre_docx::floating::{Beside, Side};
use ambre_docx::model::{
    Alignment, BreakKind, DropCap, LIST_STEP, LineSpacing, ListDepth, ListKind, MarkerText,
    NumberFormat, Orientation, PageSetup, ParagraphFormat, RunFormat, TabAlignment, TabLeader,
    TabStop, VerticalPosition, WordDocument, WordStyleKind,
};

use crate::read::COLON;
use crate::write::parts::HEADINGS;
use crate::xml::XmlWriter;

/// The style of a frame at the top of its paragraph, with the text beside it.
fn frame_style(xml: &mut XmlWriter, name: &str, beside: &Beside) {
    let distance = length(beside.distance);
    let (left, right, side) = match beside.side {
        Side::Left => ("0pt", distance.as_str(), "left"),
        Side::Right => (distance.as_str(), "0pt", "right"),
    };
    xml.open(
        "style:style",
        &[("style:name", name), ("style:family", "graphic")],
    );
    xml.empty(
        "style:graphic-properties",
        &[
            ("fo:margin-left", left),
            ("fo:margin-right", right),
            ("fo:margin-top", "0pt"),
            ("fo:margin-bottom", &distance),
            ("style:wrap", "parallel"),
            ("style:number-wrapped-paragraphs", "no-limit"),
            ("style:wrap-contour", "false"),
            ("style:vertical-pos", "top"),
            ("style:vertical-rel", "paragraph"),
            ("style:horizontal-pos", side),
            ("style:horizontal-rel", "page-content"),
        ],
    );
    xml.close("style:style");
}

/// The kind and the marker of one level of a list, as its first paragraph
/// gave them.
type ListLevel = Option<(ListKind, Option<MarkerText>)>;

/// The automatic styles one part needs, each named in the order the walk
/// first asks for it.
pub(super) struct Styles {
    pub(super) paragraph_prefix: &'static str,
    pub(super) text_prefix: &'static str,
    pub(super) paragraphs: Vec<ParagraphStyle>,
    /// Each run format, with the named text style it derives from.
    pub(super) texts: Vec<(RunFormat, Option<String>)>,
    /// Each frame with the text beside it.
    pub(super) frames: Vec<Beside>,
    /// Each list's levels: its kind, and its marker when it is not the
    /// plain one.
    pub(super) lists: Vec<Vec<ListLevel>>,
    /// Each table's own styles.
    pub(super) tables: Vec<TableStyles>,
}

/// The styles of one table: its place, its column widths, the heights its
/// rows keep at least, and the looks of its cells.
pub(super) struct TableStyles {
    /// The section the table starts.
    pub(super) opening: Option<Opening>,
    pub(super) place: ambre_docx::model::TablePlace,
    pub(super) columns: Vec<PrintLength<Pt>>,
    pub(super) heights: Vec<PrintLength<Pt>>,
    pub(super) looks: Vec<CellLook>,
}

/// The look of a cell: its fill and its four edges.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct CellLook {
    pub(super) fill: Option<Rgb>,
    pub(super) border: Option<ambre_docx::model::CellBorder>,
}

#[derive(Clone, PartialEq)]
pub(super) struct ParagraphStyle {
    /// The named style it derives from: the file's own, or the role's.
    pub(super) parent: String,
    /// The paragraph's own format, its alignment included.
    pub(super) format: ParagraphFormat,
    pub(super) tabs: Vec<TabStop>,
    /// The drop cap of the paragraph, always dropped.
    pub(super) drop_cap: Option<DropCap>,
    pub(super) before: Option<BreakKind>,
    /// The section the paragraph starts.
    pub(super) opening: Option<Opening>,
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

    pub(super) fn text(&mut self, format: &RunFormat, style: Option<&str>) -> Option<String> {
        if *format == RunFormat::default() && style.is_none() {
            return None;
        }
        let key = (
            format.clone(),
            style.map(|name| odf_name(name).into_owned()),
        );
        let at = match self.texts.iter().position(|held| *held == key) {
            Some(at) => at,
            None => {
                self.texts.push(key);
                self.texts.len() - 1
            }
        };
        Some(format!("{}{}", self.text_prefix, at + 1))
    }

    /// The style of a frame with the text beside it.
    pub(super) fn frame(&mut self, beside: Beside) -> String {
        let at = match self.frames.iter().position(|held| *held == beside) {
            Some(at) => at,
            None => {
                self.frames.push(beside);
                self.frames.len() - 1
            }
        };
        self.frame_name(at)
    }

    fn frame_name(&self, at: usize) -> String {
        format!("{}Frame{}", self.paragraph_prefix, at + 1)
    }

    pub(super) fn write(&self) -> String {
        let mut xml = XmlWriter::fragment();
        for (at, beside) in self.frames.iter().enumerate() {
            frame_style(&mut xml, &self.frame_name(at), beside);
        }
        for (at, style) in self.paragraphs.iter().enumerate() {
            let name = format!("{}{}", self.paragraph_prefix, at + 1);
            let mut attrs = vec![
                ("style:name", name.as_str()),
                ("style:family", "paragraph"),
                ("style:parent-style-name", style.parent.as_str()),
            ];
            let number = style.opening.as_ref().map(Opening::number);
            if let Some(opening) = &style.opening {
                attrs.push(("style:master-page-name", opening.master.as_str()));
            }
            xml.open("style:style", &attrs);
            let spelled = paragraph_props(&style.format);
            let mut props: Vec<(&str, &str)> =
                spelled.iter().map(|(k, v)| (*k, v.as_str())).collect();
            match style.before {
                Some(BreakKind::Page) => props.push(("fo:break-before", "page")),
                Some(BreakKind::Column) => props.push(("fo:break-before", "column")),
                Some(BreakKind::Line) | None => {}
            }
            if let Some(number) = &number {
                props.push(("style:page-number", number));
            }
            if style.tabs.is_empty() && style.drop_cap.is_none() {
                if !props.is_empty() {
                    xml.empty("style:paragraph-properties", &props);
                }
            } else {
                // The schema orders the stops before the drop cap.
                xml.open("style:paragraph-properties", &props);
                if !style.tabs.is_empty() {
                    tab_stops(&mut xml, &style.tabs);
                }
                if let Some(cap) = &style.drop_cap {
                    drop_cap(&mut xml, cap);
                }
                xml.close("style:paragraph-properties");
            }
            xml.close("style:style");
        }
        for (at, (format, parent)) in self.texts.iter().enumerate() {
            let name = format!("{}{}", self.text_prefix, at + 1);
            let mut attrs = vec![("style:name", name.as_str()), ("style:family", "text")];
            if let Some(parent) = parent {
                attrs.push(("style:parent-style-name", parent));
            }
            xml.open("style:style", &attrs);
            text_properties(&mut xml, format);
            xml.close("style:style");
        }
        for (at, levels) in self.lists.iter().enumerate() {
            list_style(&mut xml, &format!("L{}", at + 1), levels);
        }
        for (at, styles) in self.tables.iter().enumerate() {
            let table = format!("Table{}", at + 1);
            // A table of no place of its own spans the margins.
            let align = match styles.place {
                ambre_docx::model::TablePlace::Left => None,
                ambre_docx::model::TablePlace::Centre => Some("center"),
                ambre_docx::model::TablePlace::Right => Some("right"),
            };
            // A place holds with a width alone: a table of no width spans
            // the margins.
            let width = (!styles.columns.is_empty()).then(|| {
                length(
                    styles
                        .columns
                        .iter()
                        .copied()
                        .fold(PrintLength::ZERO, |a, b| a + b),
                )
            });
            let placed = align.zip(width.as_deref());
            if placed.is_some() || styles.opening.is_some() {
                let mut attrs = vec![("style:name", table.as_str()), ("style:family", "table")];
                let mut props = Vec::new();
                if let Some((align, width)) = placed {
                    props.extend([("style:width", width), ("table:align", align)]);
                }
                let number = styles.opening.as_ref().map(Opening::number);
                if let (Some(opening), Some(number)) = (&styles.opening, &number) {
                    attrs.push(("style:master-page-name", opening.master.as_str()));
                    props.push(("style:page-number", number.as_str()));
                }
                xml.open("style:style", &attrs);
                xml.empty("style:table-properties", &props);
                xml.close("style:style");
            }
            for (row, height) in styles.heights.iter().enumerate() {
                let name = format!("{table}.R{}", row + 1);
                let height = length(*height);
                xml.open(
                    "style:style",
                    &[("style:name", &name), ("style:family", "table-row")],
                );
                xml.empty(
                    "style:table-row-properties",
                    &[("style:min-row-height", &height)],
                );
                xml.close("style:style");
            }
            for (column, width) in styles.columns.iter().enumerate() {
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
            for (look_at, look) in styles.looks.iter().enumerate() {
                let name = format!("{table}.S{}", look_at + 1);
                xml.open(
                    "style:style",
                    &[("style:name", &name), ("style:family", "table-cell")],
                );
                let color = look.fill.map(hex);
                let edges = look.border.map(|border| border.edges().map(edge_value));
                let mut props: Vec<(&str, &str)> = Vec::new();
                if let Some(color) = &color {
                    props.push(("fo:background-color", color));
                }
                if let Some(edges) = &edges {
                    for (side, value) in [
                        "fo:border-top",
                        "fo:border-left",
                        "fo:border-bottom",
                        "fo:border-right",
                    ]
                    .into_iter()
                    .zip(edges)
                    {
                        props.push((side, value));
                    }
                }
                xml.empty("style:table-cell-properties", &props);
                xml.close("style:style");
            }
        }
        xml.into_string()
    }
}

/// One `text:list-style` under `name`, each level showing what `levels`
/// holds, the plain bullet where it holds nothing.
fn list_style(xml: &mut XmlWriter, name: &str, levels: &[Option<(ListKind, Option<MarkerText>)>]) {
    xml.open("text:list-style", &[("style:name", name)]);
    for (at, held) in (0_u8..).zip(levels.iter()) {
        let depth = Bounded::<ListDepth>::saturating_from(i64::from(at));
        let number = (at + 1).to_string();
        // A list of no marker of its own draws the plain one
        // (`ambre-spec-prose-import-export.md section 3`).
        let kind = held.map_or(ListKind::Bullet, |(kind, _)| kind);
        let marker = held
            .and_then(|(_, marker)| marker)
            .unwrap_or(MarkerText::plain(kind, depth));
        let spelled = |c: Option<char>| c.map(String::from).unwrap_or_default();
        match kind {
            ListKind::Numbered(format) => {
                let (prefix, suffix) = (spelled(marker.before), spelled(marker.after));
                let mut attrs = vec![
                    ("text:level", number.as_str()),
                    ("style:num-format", number_format(format)),
                ];
                if !prefix.is_empty() {
                    attrs.push(("style:num-prefix", &prefix));
                }
                if !suffix.is_empty() {
                    attrs.push(("style:num-suffix", &suffix));
                }
                xml.open("text:list-level-style-number", &attrs);
                level_indents(xml, depth);
                xml.close("text:list-level-style-number");
            }
            ListKind::Bullet => {
                let bullet = marker.before.unwrap_or('\u{2022}').to_string();
                xml.open(
                    "text:list-level-style-bullet",
                    &[("text:level", &number), ("text:bullet-char", &bullet)],
                );
                level_indents(xml, depth);
                xml.close("text:list-level-style-bullet");
            }
        }
    }
    xml.close("text:list-style");
}

/// The indent of one level: its text one step past the level above, its
/// marker hanging in that step. LibreOffice sets a level of none flush, its
/// bullet against the text.
fn level_indents(xml: &mut XmlWriter, depth: Bounded<ListDepth>) {
    let left = length(LIST_STEP * f32::from(depth.get() + 1));
    let hanging = length(-LIST_STEP);
    xml.open(
        "style:list-level-properties",
        &[("text:list-level-position-and-space-mode", "label-alignment")],
    );
    xml.empty(
        "style:list-level-label-alignment",
        &[
            ("text:label-followed-by", "listtab"),
            ("text:list-tab-stop-position", &left),
            ("fo:text-indent", &hanging),
            ("fo:margin-left", &left),
        ],
    );
    xml.close("style:list-level-properties");
}

/// The ODF name of the style a model names by `id`. A Word role id becomes
/// the name OpenDocument gives that role. So a style in the place of a role
/// replaces the writer's own. Any other id is its own name, with each colon
/// spelled `_3a_`: a style name is an `NCName`, which holds no colon.
pub(super) fn odf_name(id: &str) -> std::borrow::Cow<'_, str> {
    let heading = id
        .strip_prefix("Heading")
        .and_then(|level| level.parse::<usize>().ok())
        .and_then(|level| HEADINGS.get(level.checked_sub(1)?));
    match (id, heading) {
        (_, Some(name)) => std::borrow::Cow::Borrowed(name),
        ("Normal", _) => std::borrow::Cow::Borrowed("Standard"),
        ("Quote", _) => std::borrow::Cow::Borrowed("Quotations"),
        ("SourceCode", _) => std::borrow::Cow::Borrowed("Preformatted_20_Text"),
        _ if id.contains(':') => std::borrow::Cow::Owned(id.replace(':', COLON)),
        _ => std::borrow::Cow::Borrowed(id),
    }
}

/// The named styles of `document`, each with its parent, its paragraph
/// fields and its run format, as `office:styles` holds them.
pub(super) fn named_styles(xml: &mut XmlWriter, document: &WordDocument) {
    for style in &document.styles {
        let family = match style.kind {
            WordStyleKind::Paragraph => "paragraph",
            WordStyleKind::Character => "text",
        };
        let name = odf_name(&style.id);
        let parent = style.based_on.as_deref().map(odf_name);
        let next = style.next.as_deref().map(odf_name);
        let mut attrs = vec![
            ("style:name", name.as_ref()),
            ("style:display-name", style.name.as_str()),
            ("style:family", family),
        ];
        if let Some(parent) = &parent {
            attrs.push(("style:parent-style-name", parent));
        }
        if let Some(next) = &next {
            attrs.push(("style:next-style-name", next));
        }
        let list = style.numbering.map(|kind| {
            // The list style a numbered paragraph style names.
            let name = format!("{}_numbering", style.id);
            let mut levels = vec![None; 9];
            if let Some(first) = levels.first_mut() {
                *first = Some((kind, None));
            }
            list_style(xml, &name, &levels);
            name
        });
        if let Some(list) = &list {
            attrs.push(("style:list-style-name", list));
        }
        xml.open("style:style", &attrs);
        if style.kind == WordStyleKind::Paragraph {
            let format = with_spaces(document, parent.as_deref(), &style.paragraph);
            paragraph_properties(xml, &format);
        }
        if style.run != RunFormat::default() {
            text_properties(xml, &style.run);
        }
        xml.close("style:style");
    }
}

/// `format`, with the two spaces its parent `parent` gives beside a contextual
/// spacing. LibreOffice holds the three as one value, so a style that sets
/// the last alone loses the spaces it derives. The reader takes them off again.
pub(super) fn with_spaces(
    document: &WordDocument,
    parent: Option<&str>,
    format: &ParagraphFormat,
) -> ParagraphFormat {
    let mut spaced = *format;
    if format.contextual.is_none() {
        return spaced;
    }
    let mut next = parent.map(str::to_owned);
    // A chain never holds more styles than the document, so a cycle ends.
    for _ in 0..document.styles.len() {
        let Some(style) = next.take().and_then(|name| {
            document
                .styles
                .iter()
                .find(|style| odf_name(&style.id) == name.as_str())
        }) else {
            break;
        };
        spaced.space_before = spaced.space_before.or(style.paragraph.space_before);
        spaced.space_after = spaced.space_after.or(style.paragraph.space_after);
        next = style
            .based_on
            .as_deref()
            .map(|id| odf_name(id).into_owned());
    }
    spaced
}

/// The paragraph default style: the line spacing every paragraph that sets
/// none takes (`ambre-spec-prose-import-export.md section 3`). Nothing when the document sets none.
pub(super) fn default_style(xml: &mut XmlWriter, document: &WordDocument) {
    let Some(line) = document.default_paragraph.line else {
        return;
    };
    xml.open("style:default-style", &[("style:family", "paragraph")]);
    paragraph_properties(
        xml,
        &ParagraphFormat {
            line: Some(line),
            ..ParagraphFormat::default()
        },
    );
    xml.close("style:default-style");
}

/// The paragraph properties of a named style. Nothing when it sets none.
fn paragraph_properties(xml: &mut XmlWriter, format: &ParagraphFormat) {
    let spelled = paragraph_props(format);
    let props: Vec<(&str, &str)> = spelled.iter().map(|(k, v)| (*k, v.as_str())).collect();
    if !props.is_empty() {
        xml.empty("style:paragraph-properties", &props);
    }
}

/// The attributes of `style:paragraph-properties` a paragraph format sets.
fn paragraph_props(format: &ParagraphFormat) -> Vec<(&'static str, String)> {
    let lengths = [
        ("fo:margin-left", format.indent_left),
        ("fo:margin-right", format.indent_right),
        ("fo:text-indent", format.indent_first),
        ("fo:margin-top", format.space_before),
        ("fo:margin-bottom", format.space_after),
    ];
    let mut props: Vec<(&'static str, String)> = lengths
        .into_iter()
        .filter_map(|(name, length)| Some((name, self::length(length?))))
        .collect();
    let keep = |on: bool| if on { "always" } else { "auto" }.to_owned();
    if let Some(align) = format.align {
        props.push(("fo:text-align", align_value(align).to_owned()));
    }
    if let Some(next) = format.keep_next {
        props.push(("fo:keep-with-next", keep(next.as_bool())));
    }
    if let Some(lines) = format.keep_lines {
        props.push(("fo:keep-together", keep(lines.as_bool())));
    }
    if let Some(control) = format.widow_control {
        let count = if control.as_bool() { "2" } else { "0" };
        props.push(("fo:widows", count.to_owned()));
        props.push(("fo:orphans", count.to_owned()));
    }
    if let Some(contextual) = format.contextual {
        props.push(("style:contextual-spacing", contextual.as_bool().to_string()));
    }
    // A share of a line is a percentage of the single line, 12 pt in the
    // model (`ambre-spec-prose-import-export.md section 3`).
    match format.line {
        Some(LineSpacing::Auto(share)) => {
            props.push(("fo:line-height", format!("{}%", share.get() / 12.0 * 100.0)));
        }
        Some(LineSpacing::Exact(height)) => props.push(("fo:line-height", length(height))),
        Some(LineSpacing::AtLeast(height)) => {
            props.push(("style:line-height-at-least", length(height)));
        }
        None => {}
    }
    props
}

fn text_properties(xml: &mut XmlWriter, format: &RunFormat) {
    let size = format.size.map(|size| format!("{}pt", size.points()));
    let color = format.color.map(hex);
    let fill = format.fill.map(hex);
    let font = format.font.as_ref().map(|font| format!("'{font}'"));
    let mut props: Vec<(&str, &str)> = Vec::new();
    match format.bold {
        Some(Weight::Bold) => props.push(("fo:font-weight", "bold")),
        // A regular weight turns off a bold style, as the slant and the two
        // lines below turn off theirs (`ambre-spec-prose-import-export.md section 3`).
        Some(Weight::Regular) => props.push(("fo:font-weight", "normal")),
        None => {}
    }
    match format.italic {
        Some(Slant::Italic) => props.push(("fo:font-style", "italic")),
        Some(Slant::Upright) => props.push(("fo:font-style", "normal")),
        None => {}
    }
    match format.underline {
        Some(Underline::Underlined) => {
            props.push(("style:text-underline-style", "solid"));
            props.push(("style:text-underline-width", "auto"));
            props.push(("style:text-underline-color", "font-color"));
        }
        Some(Underline::Plain) => props.push(("style:text-underline-style", "none")),
        None => {}
    }
    if format.casing == ambre_core::Casing::Capitals {
        props.push(("fo:text-transform", "uppercase"));
    }
    match format.strike {
        Some(Strikethrough::Struck) => props.push(("style:text-line-through-style", "solid")),
        Some(Strikethrough::Plain) => props.push(("style:text-line-through-style", "none")),
        None => {}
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

/// The value of one edge: its width, its line and its colour, or `none`
/// (`ambre-spec-prose-table-configuration.md section 3`). The automatic colour names none. A medium and a
/// thick line are solid lines of their width.
fn edge_value(edge: Option<ambre_docx::model::CellEdge>) -> String {
    let Some(edge) = edge else {
        return "none".to_owned();
    };
    let line = match edge.line {
        ambre_core::BorderLine::Solid
        | ambre_core::BorderLine::Medium
        | ambre_core::BorderLine::Thick => "solid",
        ambre_core::BorderLine::Dashed => "dashed",
        ambre_core::BorderLine::Dotted => "dotted",
        ambre_core::BorderLine::Double => "double",
    };
    match edge.color {
        Some(color) => format!("{} {line} {}", length(edge.width), hex(color)),
        None => format!("{} {line}", length(edge.width)),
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

/// The `style:drop-cap` of a paragraph's drop cap: one letter, over its
/// lines, at its distance (`features/ambre-spec-prose-drop-caps.md
/// section 3`).
fn drop_cap(xml: &mut XmlWriter, cap: &DropCap) {
    let lines = cap.lines.get().to_string();
    let distance = length(cap.distance);
    xml.empty(
        "style:drop-cap",
        &[
            ("style:lines", lines.as_str()),
            ("style:length", "1"),
            ("style:distance", distance.as_str()),
        ],
    );
}

pub(super) fn length(length: PrintLength<Pt>) -> String {
    format!("{}pt", length.get())
}

pub(super) fn page_layout(xml: &mut XmlWriter, name: &str, page: Option<&PageSetup>) {
    xml.open("style:page-layout", &[("style:name", name)]);
    if let Some(page) = page {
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
