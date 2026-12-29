//! The styles of both parts, their parent chains, the tracked changes and the
//! list styles.

use ambre_docx::model::{
    ListKind, MAX_TAB_STOPS, NumberFormat, Revision, RevisionKind, TabAlignment, TabLeader,
    TabStop, WordId,
};

use crate::read::parts::MAX_CHAIN;
use crate::read::points;
use crate::read::state::{
    Change, ChangeKind, DeclaredDropCap, Expansion, Family, ListLevel, Reader, RunProps, StyleDef,
};
use crate::read::values::{alignment, break_kind, decode_name, hex_color, odf_date};
use crate::xml::{Element, Ns};
use ambre_core::Flag as _;
use ambre_core::{Bounded, PrintLength};

impl Reader {
    pub(super) fn read_styles(&mut self, root: &Element) {
        for group in root.elements() {
            let automatic = group.is(Ns::Office, "automatic-styles");
            if !automatic && !group.is(Ns::Office, "styles") {
                continue;
            }
            for style in group.elements() {
                if style.is(Ns::Style, "default-style")
                    && style.attr(Ns::Style, "family") == Some("paragraph")
                {
                    self.default_line = style
                        .child(Ns::Style, "paragraph-properties")
                        .and_then(line_spacing);
                    continue;
                }
                if style.is(Ns::Text, "list-style") {
                    if let Some(name) = style.attr(Ns::Style, "name") {
                        self.lists.insert(name.to_owned(), list_levels(style));
                    }
                    continue;
                }
                if !style.is(Ns::Style, "style") {
                    continue;
                }
                let Some(name) = style.attr(Ns::Style, "name") else {
                    continue;
                };
                let family = Family::of(style.attr(Ns::Style, "family"));
                let display = style.attr(Ns::Style, "display-name").unwrap_or(name);
                let paragraph = style.child(Ns::Style, "paragraph-properties");
                let pick = |name: &str| paragraph.and_then(|p| p.attr(Ns::Fo, name));
                let margin = |name: &str| pick(name).and_then(points);
                let keep = |name: &str| pick(name).map(|value| value == "always");
                let cell = style.child(Ns::Style, "table-cell-properties");
                let (edges, fit) = cell.map_or(
                    ([None; 4], crate::read::borders::LineFit::Exact),
                    crate::read::borders::cell_edges,
                );
                if fit == crate::read::borders::LineFit::Approximated {
                    self.report.record(
                        ambre_docx::WordConstruct::BorderLine,
                        ambre_docx::Outcome::Approximated,
                    );
                }
                let def = StyleDef {
                    place: style
                        .child(Ns::Style, "graphic-properties")
                        .and_then(|p| p.attr(Ns::Style, "horizontal-pos"))
                        .map(crate::read::state::FramePlace::read),
                    floating: style
                        .child(Ns::Style, "graphic-properties")
                        .map(crate::read::floating::Floating::read)
                        .unwrap_or_default(),
                    spelled: decode_name(display),
                    format: ambre_docx::model::ParagraphFormat {
                        align: pick("text-align").and_then(alignment),
                        indent_left: margin("margin-left"),
                        indent_right: margin("margin-right"),
                        indent_first: margin("text-indent"),
                        space_before: margin("margin-top"),
                        space_after: margin("margin-bottom"),
                        keep_next: keep("keep-with-next")
                            .map(ambre_docx::model::KeepNext::from_bool),
                        keep_lines: keep("keep-together")
                            .map(ambre_docx::model::KeepLines::from_bool),
                        // A widow count under two lets a break leave one
                        // line alone, as Word's widow control off does.
                        widow_control: pick("widows")
                            .and_then(|count| count.trim().parse::<u32>().ok())
                            .map(|count| ambre_docx::model::WidowControl::from_bool(count >= 2)),
                        contextual: paragraph
                            .and_then(|p| p.attr(Ns::Style, "contextual-spacing"))
                            .map(|value| {
                                ambre_docx::model::ContextualSpacing::from_bool(value == "true")
                            }),
                        line: paragraph.and_then(line_spacing),
                    },
                    name: decode_name(display).to_lowercase(),
                    parent: style
                        .attr(Ns::Style, "parent-style-name")
                        .map(str::to_owned),
                    next: style
                        .attr(Ns::Style, "next-style-name")
                        .filter(|next| *next != name)
                        .map(str::to_owned),
                    automatic,
                    outline: style
                        .attr(Ns::Style, "default-outline-level")
                        .and_then(|level| level.parse().ok()),
                    align: pick("text-align").and_then(alignment),
                    tabs: paragraph.and_then(tab_stops),
                    drop_cap: paragraph.and_then(drop_cap),
                    list_style: style
                        .attr(Ns::Style, "list-style-name")
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
                    opening: crate::read::masters::Opening::read(style),
                    break_before: pick("break-before").and_then(break_kind),
                    break_after: pick("break-after").and_then(break_kind),
                    run: style
                        .child(Ns::Style, "text-properties")
                        .map(RunProps::read)
                        .unwrap_or_default(),
                    column_width: style
                        .child(Ns::Style, "table-column-properties")
                        .and_then(|p| p.attr(Ns::Style, "column-width"))
                        .and_then(points),
                    column_share: style
                        .child(Ns::Style, "table-column-properties")
                        .and_then(|p| p.attr(Ns::Style, "rel-column-width"))
                        .and_then(|share| share.trim_end_matches('*').parse::<f32>().ok())
                        .filter(|share| share.is_finite() && *share > 0.0),
                    table_place: style
                        .child(Ns::Style, "table-properties")
                        .and_then(|p| p.attr(Ns::Table, "align"))
                        .map(|align| match align {
                            "center" => ambre_docx::model::TablePlace::Centre,
                            "right" => ambre_docx::model::TablePlace::Right,
                            _ => ambre_docx::model::TablePlace::Left,
                        }),
                    row_height: style
                        .child(Ns::Style, "table-row-properties")
                        .and_then(|p| p.attr(Ns::Style, "min-row-height"))
                        .and_then(points)
                        .filter(|height| height.get() > 0.0),
                    table_width: style
                        .child(Ns::Style, "table-properties")
                        .and_then(|p| p.attr(Ns::Style, "width"))
                        .and_then(points),
                    fill: style
                        .child(Ns::Style, "table-cell-properties")
                        .and_then(|p| p.attr(Ns::Fo, "background-color"))
                        .and_then(hex_color),
                    rules: cell.and_then(rules_of),
                    edges,
                };
                self.styles.insert((family, name.to_owned()), def);
            }
        }
    }

    /// Take off each style with a contextual spacing the spaces its parents
    /// already give. An OpenDocument writer repeats them there, and they are
    /// no choice of the style.
    pub(super) fn drop_repeated_spaces(&mut self) {
        let repeated: Vec<_> = self
            .styles
            .iter()
            .filter(|(_, def)| def.format.contextual.is_some())
            .map(|((family, name), def)| {
                let (mut before, mut after) = (None, None);
                let mut next = def.parent.clone();
                for _ in 0..MAX_CHAIN {
                    let Some(parent) = next
                        .take()
                        .and_then(|name| self.styles.get(&(*family, name)))
                    else {
                        break;
                    };
                    before = before.or(parent.format.space_before);
                    after = after.or(parent.format.space_after);
                    next.clone_from(&parent.parent);
                }
                ((*family, name.clone()), before, after)
            })
            .collect();
        for (key, before, after) in repeated {
            let Some(def) = self.styles.get_mut(&key) else {
                continue;
            };
            let format = &mut def.format;
            format.space_before = format.space_before.filter(|own| Some(*own) != before);
            format.space_after = format.space_after.filter(|own| Some(*own) != after);
        }
    }

    /// The first named style of the chain of `name` in `family`, the
    /// writer's own aside, and recorded as used. Nothing in a story that
    /// keeps no style of `family`.
    pub(super) fn named(&mut self, family: Family, name: Option<&str>) -> Option<String> {
        if self.unlisted.contains(&family) {
            return None;
        }
        let mut next = name.map(str::to_owned);
        for _ in 0..MAX_CHAIN {
            let at = next.take()?;
            let def = self.styles.get(&(family, at.clone()))?;
            if !def.automatic {
                if self.own.contains(&(family, at.clone())) {
                    return None;
                }
                self.used.insert((family, at.clone()));
                return Some(at);
            }
            next.clone_from(&def.parent);
        }
        None
    }

    /// The named styles of the model, sorted by name: each one the text
    /// names, each style it derives from, and the style it names next. The
    /// writer's own stay out.
    pub(super) fn word_styles(&self) -> Vec<ambre_docx::model::WordStyle> {
        let mut keys = std::collections::BTreeSet::new();
        let mut pending: Vec<(Family, String)> = self.used.iter().cloned().collect();
        while let Some((family, name)) = pending.pop() {
            let mut next = Some(name);
            for _ in 0..MAX_CHAIN {
                let Some(at) = next.take() else { break };
                let key = (family, at);
                let Some(def) = self.styles.get(&key) else {
                    break;
                };
                if def.automatic || self.own.contains(&key) || !keys.insert(key) {
                    break;
                }
                // The style of the paragraph after it travels with it.
                pending.extend(def.next.clone().map(|after| (family, after)));
                next.clone_from(&def.parent);
            }
        }
        keys.into_iter()
            .filter_map(|key| self.word_style(&key))
            .collect()
    }

    /// The model of the named style `key`.
    pub(super) fn word_style(
        &self,
        key: &(Family, String),
    ) -> Option<ambre_docx::model::WordStyle> {
        let def = self.styles.get(key)?;
        let kind = match key.0 {
            Family::Paragraph => ambre_docx::model::WordStyleKind::Paragraph,
            Family::Text => ambre_docx::model::WordStyleKind::Character,
            _ => return None,
        };
        Some(ambre_docx::model::WordStyle {
            id: super::values::model_id(&key.1),
            name: def.spelled.clone(),
            kind,
            based_on: def.parent.as_deref().map(super::values::model_id),
            linked: None,
            next: def.next.as_deref().map(super::values::model_id),
            // The first level of the list style the style names alone.
            numbering: def
                .list_style
                .as_ref()
                .and_then(|name| self.lists.get(name)?.first()?.kind),
            paragraph: if kind == ambre_docx::model::WordStyleKind::Paragraph {
                def.format
            } else {
                ambre_docx::model::ParagraphFormat::default()
            },
            run: def.run.format(),
        })
    }

    /// The style `name` of `family`, then each style it derives from. A
    /// loop stops at the first style met twice. A chain stops at
    /// [`MAX_CHAIN`] styles, so the check of a loop scans a short list. A
    /// chain read per paragraph thus costs no walk of every style (`P66`).
    pub(super) fn chain(&self, family: Family, name: Option<&str>) -> Vec<&StyleDef> {
        let mut out: Vec<&StyleDef> = Vec::new();
        let mut next = name.map(str::to_owned);
        while let Some(name) = next.take() {
            if out.len() >= MAX_CHAIN {
                break;
            }
            let Some(def) = self.styles.get(&(family, name)) else {
                break;
            };
            if out.iter().any(|seen| std::ptr::eq(*seen, def)) {
                break;
            }
            next.clone_from(&def.parent);
            out.push(def);
        }
        out
    }

    pub(super) fn read_changes(&mut self, changes: &Element) {
        for region in changes.elements() {
            let Some(name) = region
                .attr(Ns::Text, "id")
                .or_else(|| region.attr(Ns::None, "id"))
            else {
                continue;
            };
            let Some(body) = region.elements().next() else {
                continue;
            };
            let kind = match body.name() {
                "insertion" => ChangeKind::Insertion,
                "deletion" => ChangeKind::Deletion,
                _ => ChangeKind::Format,
            };
            let info = body.child(Ns::Office, "change-info");
            let id = WordId::new(u32::try_from(self.changes.len()).unwrap_or(u32::MAX));
            let removed = body
                .elements()
                .filter(|e| !e.is(Ns::Office, "change-info"))
                .cloned()
                .collect();
            self.changes.insert(
                name.to_owned(),
                Change {
                    kind,
                    id,
                    author: info
                        .and_then(|i| i.child(Ns::DublinCore, "creator"))
                        .map(Element::text)
                        .unwrap_or_default(),
                    date: info
                        .and_then(|i| i.child(Ns::DublinCore, "date"))
                        .and_then(|d| odf_date(&d.text())),
                    removed,
                    expansion: Expansion::Pending,
                },
            );
        }
    }

    pub(super) fn revision(change: &Change) -> Revision {
        Revision {
            kind: match change.kind {
                ChangeKind::Deletion => RevisionKind::Deletion,
                ChangeKind::Insertion | ChangeKind::Format => RevisionKind::Insertion,
            },
            id: change.id,
            author: change.author.clone(),
            date: change.date,
        }
    }
}

/// The drop cap of a style's paragraph properties, `None` when it declares
/// none. A letter of `style:length` past 1 is held to one letter, as Word
/// draws one (`features/ambre-spec-prose-drop-caps.md section 3`).
fn drop_cap(paragraph: &Element) -> Option<DeclaredDropCap> {
    use ambre_docx::model::{DropCap, DropCapLines, DropCapPosition};
    let declared = paragraph.child(Ns::Style, "drop-cap")?;
    // ODF spans one line and one letter unless the style says more.
    let spanned = declared
        .attr(Ns::Style, "lines")
        .map_or(Some(1), |lines| lines.trim().parse::<u32>().ok())?;
    let letters = declared.attr(Ns::Style, "length").map(str::trim);
    if spanned < 2 || letters == Some("0") {
        return Some(DeclaredDropCap::Off);
    }
    let lines = u8::try_from(spanned)
        .ok()
        .and_then(Bounded::<DropCapLines>::new)
        .unwrap_or(Bounded::<DropCapLines>::MAX);
    let spaced = declared
        .attr(Ns::Style, "distance")
        .and_then(points)
        .unwrap_or(PrintLength::ZERO);
    let distance = ambre_docx::drop_cap::held_distance(spaced);
    let cap = DropCap {
        position: DropCapPosition::Dropped,
        lines,
        font: None,
        distance,
    };
    let one_letter = letters.is_none_or(|length| length == "1");
    if one_letter && u32::from(lines.get()) == spanned && distance == spaced {
        Some(DeclaredDropCap::Exact(cap))
    } else {
        Some(DeclaredDropCap::Held(cap))
    }
}

/// The levels of one list style, the first at 0.
/// The tab stops of a style's paragraph properties, `None` when it declares
/// none (`features/ambre-spec-prose-tabs.md section 3`). At most [`MAX_TAB_STOPS`], by position.
fn tab_stops(paragraph: &Element) -> Option<Vec<TabStop>> {
    let declared = paragraph.child(Ns::Style, "tab-stops")?;
    let mut stops: Vec<TabStop> = declared
        .elements()
        .filter(|e| e.is(Ns::Style, "tab-stop"))
        .filter_map(|stop| {
            let position = points(stop.attr(Ns::Style, "position")?)?;
            let alignment = match stop.attr(Ns::Style, "type") {
                Some("center") => TabAlignment::Center,
                Some("right") => TabAlignment::Right,
                Some("char") => TabAlignment::Decimal,
                _ => TabAlignment::Left,
            };
            let leader = match (
                stop.attr(Ns::Style, "leader-style"),
                stop.attr(Ns::Style, "leader-text"),
            ) {
                (Some("dotted"), _) | (_, Some(".")) => TabLeader::Dotted,
                (Some("dash" | "long-dash" | "dot-dash" | "dot-dot-dash"), _) | (_, Some("-")) => {
                    TabLeader::Dashed
                }
                (Some("solid" | "wave"), _) | (_, Some("_")) => TabLeader::Line,
                _ => TabLeader::None,
            };
            Some(TabStop {
                position,
                alignment,
                leader,
            })
        })
        .collect();
    stops.sort_by_key(TabStop::key);
    stops.dedup_by_key(|stop| stop.key());
    stops.truncate(MAX_TAB_STOPS);
    Some(stops)
}

fn list_levels(style: &Element) -> Vec<ListLevel> {
    let mut levels: Vec<ListLevel> = Vec::new();
    for level in style.elements() {
        let Some(at) = level
            .attr(Ns::Text, "level")
            .and_then(|l| l.parse::<usize>().ok())
            .filter(|l| (1..=10).contains(l))
        else {
            continue;
        };
        let mut defined = match level.name() {
            "list-level-style-bullet" | "list-level-style-image" => ListLevel {
                kind: Some(ListKind::Bullet),
                exact: true,
                marker: None,
                indent_left: None,
                indent_first: None,
            },
            "list-level-style-number" => number_level(level.attr(Ns::Style, "num-format")),
            _ => continue,
        };
        // The marker, read as the Word reader reads `w:lvlText`: the plain
        // one reads as none (`ambre-spec-prose-import-export.md section 3`).
        defined.marker = match defined.kind {
            Some(ListKind::Bullet) => level
                .attr(Ns::Text, "bullet-char")
                .and_then(ambre_docx::model::MarkerText::of_bullet),
            Some(ListKind::Numbered(_)) => {
                let prefix = level.attr(Ns::Style, "num-prefix").unwrap_or_default();
                let suffix = level.attr(Ns::Style, "num-suffix").unwrap_or_default();
                ambre_docx::model::MarkerText::of_numbered(&format!("{prefix}%1{suffix}"))
            }
            None => None,
        };
        // The indents of the level are those of its label alignment. In the
        // older mode of a label width and position, they are the space before
        // the label and its width. Each is 0 when absent, as LibreOffice lays
        // it.
        if let Some(properties) = level.child(Ns::Style, "list-level-properties") {
            if let Some(alignment) = properties.child(Ns::Style, "list-level-label-alignment") {
                let indent = |name: &str| alignment.attr(Ns::Fo, name).and_then(points);
                defined.indent_left = indent("margin-left");
                defined.indent_first = indent("text-indent");
            } else {
                let length = |name: &str| {
                    properties
                        .attr(Ns::Text, name)
                        .and_then(points)
                        .unwrap_or(ambre_core::PrintLength::ZERO)
                };
                let (before, width) = (length("space-before"), length("min-label-width"));
                defined.indent_left = Some(before + width);
                defined.indent_first = Some(-width);
            }
        }
        if levels.len() < at {
            levels.resize(
                at,
                ListLevel {
                    kind: Some(ListKind::Bullet),
                    exact: true,
                    marker: None,
                    indent_left: None,
                    indent_first: None,
                },
            );
        }
        if let Some(slot) = levels.get_mut(at - 1) {
            *slot = defined;
        }
    }
    levels
}

fn number_level(format: Option<&str>) -> ListLevel {
    let exact = |format| ListLevel {
        kind: Some(ListKind::Numbered(format)),
        exact: true,
        marker: None,
        indent_left: None,
        indent_first: None,
    };
    match format.unwrap_or_default() {
        "1" => exact(NumberFormat::Decimal),
        "a" => exact(NumberFormat::LowerLetter),
        "A" => exact(NumberFormat::UpperLetter),
        "i" => exact(NumberFormat::LowerRoman),
        "I" => exact(NumberFormat::UpperRoman),
        "" => ListLevel {
            kind: None,
            exact: true,
            marker: None,
            indent_left: None,
            indent_first: None,
        },
        _ => ListLevel {
            kind: Some(ListKind::Numbered(NumberFormat::Decimal)),
            exact: false,
            marker: None,
            indent_left: None,
            indent_first: None,
        },
    }
}

/// Whether the cell properties draw a border: `None` when they name none,
/// and a border of `none` or of no width draws nothing (`ambre-spec-prose-import-export.md section 3`).
fn rules_of(properties: &Element) -> Option<ambre_docx::model::TableRules> {
    let named: Vec<&str> = [
        "border",
        "border-top",
        "border-bottom",
        "border-left",
        "border-right",
    ]
    .into_iter()
    .filter_map(|side| properties.attr(Ns::Fo, side))
    .collect();
    let drawn = named.iter().any(|border| {
        let border = border.trim();
        border != "none"
            && !border.starts_with("0pt")
            && !border.starts_with("0cm")
            && !border.starts_with("0in")
    });
    (!named.is_empty()).then_some(if drawn {
        ambre_docx::model::TableRules::Drawn
    } else {
        ambre_docx::model::TableRules::Hidden
    })
}

/// The line spacing paragraph properties set. It is a percentage of the
/// single line, which the model counts as 12 pt, an exact height, or a floor
/// (`ambre-spec-prose-import-export.md section 3`).
fn line_spacing(properties: &Element) -> Option<ambre_docx::model::LineSpacing> {
    use ambre_docx::model::LineSpacing;
    if let Some(height) = properties.attr(Ns::Fo, "line-height") {
        let height = height.trim();
        if let Some(percent) = height.strip_suffix('%') {
            let share = percent.trim().parse::<f32>().ok()?;
            return (share.is_finite() && share > 0.0)
                .then(|| LineSpacing::Auto(ambre_core::PrintLength::new(share / 100.0 * 12.0)));
        }
        return points(height).map(LineSpacing::Exact);
    }
    properties
        .attr(Ns::Style, "line-height-at-least")
        .and_then(points)
        .map(LineSpacing::AtLeast)
}
