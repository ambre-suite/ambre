// ambre-trame/src/logic/data_rules.rs
// What the panel lists of the data rules.
//
// The validation and the conditional formats over the selection, and the
// values a list rule offers its cell.
//
// Read-only queries: no delta, no undo item. The answer is sent again after
// a local or a peer's rule change, so the panel never shows a stale rule
// (`TRAME-FEAT-093`).

use super::*;
use crate::message::{
    CondFormatEntry, ListArrow, RuleScope, SheetProtections, ValidationEntry, ValidationKind,
};
use ambre_core::Flag as _;

impl TrameState {
    /// Answer [`TrameCommand::RequestDataRules`], and keep `scope` for the
    /// answers a rule change sends later.
    pub(super) fn data_rules(&mut self, scope: RuleScope) -> TrameOutcome {
        self.rule_scope = scope;
        TrameOutcome::display_only(vec![self.data_rules_event()])
    }

    /// The data rules over the tracked selection (`TRAME-FEAT-093`,
    /// `TRAME-FEAT-094`). The validation is the first, in the order the gate
    /// reads them, whose range meets the selection. The conditional formats
    /// are those of the kept scope, in the order they apply.
    pub(super) fn data_rules_event(&self) -> TrameEvent {
        let rects = self.selection_rects();
        let meets = |range: CellRect| rects.iter().any(|s| s.overlaps(range));
        let validations = self.validations();
        let validation = validations
            .iter()
            .find(|v| meets(v.rect))
            .map(|v| ValidationEntry {
                range: v.rect,
                kind: v.kind.clone(),
                on_invalid: v.on_invalid,
                message: v.message.clone(),
            });
        let list_arrow = self.list_arrow_at(self.active);
        let cond_formats = self
            .cond_formats()
            .into_iter()
            .filter(|c| self.rule_scope == RuleScope::Sheet || meets(c.rect))
            .map(|c| CondFormatEntry {
                id: c.id,
                range: c.rect,
                rule: c.rule,
                style: c.style,
            })
            .collect();
        TrameEvent::DataRules {
            sheet_id: self.active_sheet.clone(),
            selection: self.selected().every_cell(),
            validation,
            cond_formats,
            protections: Box::new(SheetProtections {
                me: self.my_user_id,
                entries: self.protection_entries(),
                members: self.members.clone(),
            }),
            list_arrow,
        }
    }

    /// Whether the first rule over `at`, in the order of the gate, is a list:
    /// its cell then draws an arrow (`TRAME-UI-246`).
    pub(super) fn list_arrow_at(&self, at: CellPos) -> ListArrow {
        ListArrow::from_bool(
            self.validations()
                .iter()
                .find(|v| v.rect.contains(at))
                .is_some_and(|v| is_list(&v.kind)),
        )
    }

    /// The values the list rule over the active cell offers, in its order,
    /// blanks of a source range left out (`TRAME-FEAT-095`). Empty when no
    /// list rule covers the cell.
    pub(super) fn cell_list(&self) -> TrameOutcome {
        let at = self.active;
        let values = match self
            .validations()
            .into_iter()
            .find(|v| v.rect.contains(at))
            .map(|v| v.kind)
        {
            Some(ValidationKind::List(values)) => values,
            Some(ValidationKind::ListRange { sheet, range }) => self
                .list_values(&sheet, range)
                .iter()
                .map(CellValue::to_display)
                .collect(),
            _ => Vec::new(),
        };
        let current = self
            .engine
            .evaluated_value(self.active_cell_id(at))
            .map(|v| v.to_display())
            .unwrap_or_default();
        TrameOutcome::display_only(vec![TrameEvent::CellList {
            row: at.row,
            col: at.col,
            values,
            current,
        }])
    }
}

/// Whether a rule offers a list, and its cell an arrow.
fn is_list(kind: &ValidationKind) -> bool {
    matches!(
        kind,
        ValidationKind::List(_) | ValidationKind::ListRange { .. }
    )
}
