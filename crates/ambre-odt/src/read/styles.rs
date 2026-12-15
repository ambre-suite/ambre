//! The styles of both parts, their parent chains, the tracked changes and the
//! list styles.

use ambre_docx::model::{
    ListKind, MAX_TAB_STOPS, NumberFormat, Revision, RevisionKind, TabAlignment, TabLeader,
    TabStop, WordId,
};

use crate::read::parts::MAX_CHAIN;
use crate::read::points;
use crate::read::state::{
    Change, ChangeKind, Expansion, Family, ListLevel, Reader, RunProps, StyleDef,
};
use crate::read::values::{alignment, break_kind, decode_name, hex_color, odf_date};
use crate::xml::{Element, Ns};

impl Reader {
    pub(super) fn read_styles(&mut self, root: &Element) {
        for group in root.elements() {
            let automatic = group.is(Ns::Office, "automatic-styles");
            if !automatic && !group.is(Ns::Office, "styles") {
                continue;
            }
            for style in group.elements() {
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
                let def = StyleDef {
                    name: decode_name(display).to_lowercase(),
                    parent: style
                        .attr(Ns::Style, "parent-style-name")
                        .map(str::to_owned),
                    automatic,
                    outline: style
                        .attr(Ns::Style, "default-outline-level")
                        .and_then(|level| level.parse().ok()),
                    align: pick("text-align").and_then(alignment),
                    tabs: paragraph.and_then(tab_stops),
                    list_style: style
                        .attr(Ns::Style, "list-style-name")
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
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
                    fill: style
                        .child(Ns::Style, "table-cell-properties")
                        .and_then(|p| p.attr(Ns::Fo, "background-color"))
                        .and_then(hex_color),
                };
                self.styles.insert((family, name.to_owned()), def);
            }
        }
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
        let defined = match level.name() {
            "list-level-style-bullet" | "list-level-style-image" => ListLevel {
                kind: Some(ListKind::Bullet),
                exact: true,
            },
            "list-level-style-number" => number_level(level.attr(Ns::Style, "num-format")),
            _ => continue,
        };
        if levels.len() < at {
            levels.resize(
                at,
                ListLevel {
                    kind: Some(ListKind::Bullet),
                    exact: true,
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
        },
        _ => ListLevel {
            kind: Some(ListKind::Numbered(NumberFormat::Decimal)),
            exact: false,
        },
    }
}
