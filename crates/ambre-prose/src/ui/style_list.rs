// ambre-prose/src/ui/style_list.rs
// ============================================================================
// The rows of the style list and of the Styles section of the context panel
// (`features/ambre-spec-prose-style-management.md section 4`). Pure, so the
// host tier reads it.
//
// The list offers the built-ins in the order of `PROSE-UI-294`. The
// paragraph styles of the document follow by name, then its character
// styles by name (`PROSE-STYLE-013`). Two live styles of one name both show: the one
// of greater id takes a number after its name (`PROSE-STYLE-011`).
// ============================================================================

use crate::logic::document::sheet::StyleKind;
use crate::message::{ParagraphKind, StyleChoice, StyleId};

/// What a row of the style list applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleTarget {
    /// A built-in, as the paragraph kind it sets.
    Kind(ParagraphKind),
    /// A live style of the document.
    Named(StyleId),
}

/// One row of the style list. A user may have typed the label, so `Debug`
/// prints its length alone.
#[derive(Clone, PartialEq, Eq)]
pub struct StyleRow {
    /// What the row applies.
    pub target: StyleTarget,
    /// The name the row shows.
    pub label: String,
    /// Whether the style formats a paragraph or a run.
    pub kind: StyleKind,
}

impl std::fmt::Debug for StyleRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StyleRow")
            .field("target", &self.target)
            .field("label_len", &self.label.len())
            .field("kind", &self.kind)
            .finish()
    }
}

impl StyleRow {
    /// The words a screen reader says for the row: its name and its kind
    /// (`PROSE-STYLE-014`).
    #[must_use]
    pub fn spoken(&self) -> String {
        let kind = match self.kind {
            StyleKind::Paragraph => {
                ambre_commands::tr!("paragraph style", "style de paragraphe")
            }
            StyleKind::Character => {
                ambre_commands::tr!("character style", "style de caract\u{e8}re")
            }
        };
        format!("{}, {kind}", self.label)
    }

    /// The id of the stored style the row names, `None` for a built-in.
    #[must_use]
    pub fn style(&self) -> Option<&StyleId> {
        match &self.target {
            StyleTarget::Named(id) => Some(id),
            StyleTarget::Kind(_) => None,
        }
    }
}

/// The rows of the style list: the built-ins, then the live styles of the
/// document (`PROSE-STYLE-013`).
#[must_use]
pub fn style_rows(styles: &[StyleChoice]) -> Vec<StyleRow> {
    crate::ui::panel::KINDS
        .iter()
        .map(|(kind, label)| StyleRow {
            target: StyleTarget::Kind(*kind),
            label: ambre_commands::shown(label).to_owned(),
            kind: StyleKind::Paragraph,
        })
        .chain(document_rows(styles))
        .collect()
}

/// The rows of the live styles of the document alone, as the Styles section
/// shows them (`PROSE-STYLE-016`). The paragraph styles come by name, then
/// the character styles by name.
#[must_use]
pub fn document_rows(styles: &[StyleChoice]) -> Vec<StyleRow> {
    let mut sorted: Vec<&StyleChoice> = styles.iter().collect();
    sorted.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| folded(a).cmp(&folded(b)))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut rows: Vec<StyleRow> = Vec::with_capacity(sorted.len());
    let mut seen: Vec<(StyleKind, String, u32)> = Vec::new();
    for style in sorted {
        let name = style.name.as_str().to_owned();
        let key = folded(style);
        // The sort puts the least id of a name first: it keeps the bare
        // name, and each later one takes the next number.
        let label = match seen
            .iter_mut()
            .find(|(kind, folded, _)| *kind == style.kind && *folded == key)
        {
            Some((_, _, count)) => {
                *count += 1;
                format!("{name} {count}")
            }
            None => {
                seen.push((style.kind, key, 1));
                name
            }
        };
        rows.push(StyleRow {
            target: StyleTarget::Named(style.id.clone()),
            label,
            kind: style.kind,
        });
    }
    rows
}

/// The name of a style with no case and no space at either end, as the name
/// check compares it.
fn folded(style: &StyleChoice) -> String {
    style.name.as_str().trim().to_lowercase()
}

/// The unit tests of the `style_list` module.
#[cfg(test)]
#[path = "style_list_tests.rs"]
mod tests;
