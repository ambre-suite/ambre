//! The rewrite of a formula once a defined name takes another (`TRAME-398`).

use ambre_core::Validated;

use super::types::Expr;
use crate::message::DefinedName;

/// A defined name, and the one it takes.
#[derive(Debug, Clone, Copy)]
pub struct Renaming<'a> {
    pub from: &'a Validated<DefinedName>,
    pub to: &'a Validated<DefinedName>,
}

/// Whether a formula uses the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Absent,
    Present,
}

impl Renaming<'_> {
    /// `expr` with each use of the name rewritten. `None` when it uses none.
    pub fn of(self, mut expr: Expr) -> Option<Expr> {
        let mut found = Use::Absent;
        self.rewrite(&mut expr, &mut found);
        (found == Use::Present).then_some(expr)
    }

    fn rewrite(self, expr: &mut Expr, found: &mut Use) {
        match expr {
            Expr::Name(name) if name == self.from => {
                name.clone_from(self.to);
                *found = Use::Present;
            }
            Expr::BinOp { lhs, rhs, .. } => {
                self.rewrite(lhs, found);
                self.rewrite(rhs, found);
            }
            Expr::UnaryOp { operand, .. } => self.rewrite(operand, found),
            Expr::FnCall { args, .. } => {
                for arg in args {
                    self.rewrite(arg, found);
                }
            }
            // A sheet qualifies a cell or a range, never a name.
            Expr::Name(_)
            | Expr::SheetRef { .. }
            | Expr::Literal(_)
            | Expr::CellRef(_)
            | Expr::Range(_)
            | Expr::StoredCell(_)
            | Expr::StoredRange(..)
            | Expr::AxisSpan(_) => {}
        }
    }
}
