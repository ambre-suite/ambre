//! AST-to-text rendering and sheet-qualifier rewriting.
//!
//! Used for two host flows around the CRDT `v` text (`trame-formula-engine`):
//!
//! - **Canonicalization** (user input -> stored `v`): [`canonicalize`] rewrites
//!   every display-name sheet qualifier into its stable id, then [`render`]
//!   serializes back to formula text. The stored form survives rename/reorder.
//! - **Display** (stored `v` -> formula bar): [`to_display_form`] rewrites every
//!   id qualifier back into the sheet's current display name, then [`render`]
//!   produces the human-facing text.
//!
//! The renderer is precedence-aware and emits the minimum parentheses needed, so
//! the output re-parses to an equivalent AST. Whitespace is normalized (Excel
//! and Sheets reformat typed formulas the same way).

use super::types::{
    AxisSpan, BinOpKind, CellRef, CellValue, Expr, RangeDep, SheetQualifier, SpanLines, StoredAxis,
    StoredCell, UnaryOpKind, col_to_alpha,
};
use crate::logic::document::columns::row_label;
use crate::logic::document::{Element, Uid};
use crate::message::SheetName;
use ambre_core::id::{Id, Sheet};

// -----------------------------------------------------------------------------
// Qualifier rewriting
// -----------------------------------------------------------------------------

/// Rewrite every sheet qualifier in `expr` through `f` (post-order: `inner`
/// nodes are left untouched, only the qualifier token is mapped).
fn map_qualifiers(expr: Expr, f: &impl Fn(SheetQualifier) -> SheetQualifier) -> Expr {
    match expr {
        Expr::SheetRef { sheet, inner } => Expr::SheetRef {
            sheet: f(sheet),
            inner: Box::new(map_qualifiers(*inner, f)),
        },
        Expr::BinOp { kind, lhs, rhs } => Expr::BinOp {
            kind,
            lhs: Box::new(map_qualifiers(*lhs, f)),
            rhs: Box::new(map_qualifiers(*rhs, f)),
        },
        Expr::UnaryOp { kind, operand } => Expr::UnaryOp {
            kind,
            operand: Box::new(map_qualifiers(*operand, f)),
        },
        Expr::FnCall { name, args } => Expr::FnCall {
            name,
            args: args.into_iter().map(|a| map_qualifiers(a, f)).collect(),
        },
        leaf => leaf,
    }
}

/// Rewrite display-name qualifiers (`Sheet2!`) into stable-id form (`#s0!`).
/// A name that `name_to_id` cannot resolve is left as-is (it will surface as a
/// parse error, never silently dropping user input).
pub fn canonicalize(expr: Expr, name_to_id: &dyn Fn(&SheetName) -> Option<Id<Sheet>>) -> Expr {
    map_qualifiers(expr, &|q| match q {
        SheetQualifier::Name(n) => match name_to_id(&n) {
            Some(id) => SheetQualifier::Id(id),
            None => SheetQualifier::Name(n),
        },
        id => id,
    })
}

/// The first display-name qualifier left in `expr`, the one
/// [`canonicalize`] could not resolve to a sheet id.
pub fn first_name_qualifier(expr: &Expr) -> Option<SheetName> {
    match expr {
        Expr::SheetRef {
            sheet: SheetQualifier::Name(name),
            ..
        } => Some(name.clone()),
        Expr::SheetRef { inner, .. } => first_name_qualifier(inner),
        Expr::BinOp { lhs, rhs, .. } => {
            first_name_qualifier(lhs).or_else(|| first_name_qualifier(rhs))
        }
        Expr::UnaryOp { operand, .. } => first_name_qualifier(operand),
        Expr::FnCall { args, .. } => args.iter().find_map(first_name_qualifier),
        _ => None,
    }
}

/// Rewrite stable-id qualifiers (`#s0!`) back into the sheet's current display
/// name (`Data!`). An id that `id_to_name` cannot resolve (deleted sheet) is
/// left in `#id` form, which signals the dangling reference in the formula bar.
pub fn to_display_form(expr: Expr, id_to_name: &impl Fn(&Id<Sheet>) -> Option<SheetName>) -> Expr {
    map_qualifiers(expr, &|q| match q {
        SheetQualifier::Id(id) => match id_to_name(&id) {
            Some(name) => SheetQualifier::Name(name),
            None => SheetQualifier::Id(id),
        },
        name => name,
    })
}

// -----------------------------------------------------------------------------
// Rendering
// -----------------------------------------------------------------------------

/// Serialize an [`Expr`] AST back to formula text (without the leading `=`).
pub fn render(expr: &Expr) -> String {
    // Top-level context: the lowest binary precedence, so no outer parens.
    emit(expr, 1)
}

/// Binding precedence of a node (higher binds tighter); mirrors the parser's
/// grammar layering so the renderer can decide parenthesization.
fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::BinOp { kind, .. } => match kind {
            BinOpKind::Eq
            | BinOpKind::Ne
            | BinOpKind::Lt
            | BinOpKind::Le
            | BinOpKind::Gt
            | BinOpKind::Ge => 1,
            BinOpKind::Concat => 2,
            BinOpKind::Add | BinOpKind::Sub => 3,
            BinOpKind::Mul | BinOpKind::Div => 4,
            BinOpKind::Pow => 5,
        },
        Expr::UnaryOp { .. } => 6,
        _ => 7,
    }
}

/// Render `expr`, wrapping it in parentheses when its precedence is below the
/// `min_prec` required by its parent context.
fn emit(expr: &Expr, min_prec: u8) -> String {
    let s = render_node(expr);
    if precedence(expr) < min_prec {
        format!("({s})")
    } else {
        s
    }
}

fn render_node(expr: &Expr) -> String {
    match expr {
        Expr::Literal(v) => render_literal(v),
        Expr::CellRef(r) => render_cell(r),
        Expr::Range(r) => render_range(r),
        Expr::AxisSpan(s) => render_span(s),
        Expr::StoredCell(c) => render_stored(c),
        Expr::StoredRange(start, end) => {
            format!("{}:{}", render_stored(start), render_stored(end))
        }
        Expr::Name(n) => n.as_str().to_owned(),
        Expr::SheetRef { sheet, inner } => {
            format!("{}!{}", render_qualifier(sheet), render_node(inner))
        }
        Expr::BinOp { kind, lhs, rhs } => {
            let p = precedence(expr);
            // Comparison operators are non-associative in the grammar. The parser
            // accepts a single comparison, and only a parenthesized one may nest.
            // So both operands need a strictly tighter context. `^` is right- and
            // the rest left-associative.
            let is_cmp = matches!(
                kind,
                BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
            );
            let (lhs_min, rhs_min) = if is_cmp { (p + 1, p + 1) } else { (p, p + 1) };
            format!(
                "{}{}{}",
                emit(lhs, lhs_min),
                binop_symbol(*kind),
                emit(rhs, rhs_min)
            )
        }
        Expr::UnaryOp { kind, operand } => match kind {
            UnaryOpKind::Neg => format!("-{}", emit(operand, 6)),
            // `Not` is never produced by the parser (NOT is a function); render
            // defensively as the function form.
            UnaryOpKind::Not => format!("NOT({})", render(operand)),
        },
        Expr::FnCall { name, args } => {
            let rendered: Vec<String> = args.iter().map(|a| emit(a, 1)).collect();
            format!("{}({})", name, rendered.join(","))
        }
    }
}

/// The magnitudes a literal writes in plain digits. Past either end the zeros
/// would hide the figures, so it takes an exponent, `1E+21`.
const PLAIN_DIGITS: std::ops::Range<f64> = 1e-9..1e21;

/// A number as the grammar reads it back (`TRAME-032`, `TRAME-397`).
fn render_number(n: f64) -> String {
    if n == 0.0 || PLAIN_DIGITS.contains(&n.abs()) {
        return format!("{n}");
    }
    let written = format!("{n:E}");
    match written.split_once('E') {
        Some((figures, power)) if !power.starts_with('-') => format!("{figures}E+{power}"),
        _ => written,
    }
}

fn render_literal(v: &CellValue) -> String {
    match v {
        CellValue::Number(n) => render_number(*n),
        // Escape embedded quotes by doubling, per the parser's string rules.
        CellValue::Text(s) => format!("\"{}\"", s.replace('"', "\"\"")),
        CellValue::Boolean(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        CellValue::Empty => String::new(),
        // Internal-only / defensive: an error or range literal in source text.
        CellValue::Error(e) => format!("{e}"),
        CellValue::Range(_) => String::new(),
    }
}

fn render_cell(r: &CellRef) -> String {
    format!(
        "{}{}{}{}",
        r.anchors.col,
        col_to_alpha(r.col),
        r.anchors.row,
        row_label(r.row)
    )
}

fn render_range(r: &RangeDep) -> String {
    let (start, end) = r.corners();
    format!("{}:{}", render_cell(&start), render_cell(&end))
}

/// A range of whole lines as typed: `A:C`, `2:5` or `$A:$C`.
fn render_span(s: &AxisSpan) -> String {
    let (first, last) = match s.lines {
        SpanLines::Cols { first, last } => (col_to_alpha(first), col_to_alpha(last)),
        SpanLines::Rows { first, last } => (row_label(first), row_label(last)),
    };
    format!("{}{first}:{}{last}", s.first_anchor, s.last_anchor)
}

/// A stored cell as `{row|col}`, each axis a line uid or a position. A cell with
/// no line on either axis is a plain `A1`. So a reference past the used range is
/// stored as the user typed it.
fn render_stored(c: &StoredCell) -> String {
    if let Some(at) = c.as_position() {
        return render_cell(&at);
    }
    let row = match c.row {
        StoredAxis::Line(element) => render_element(element),
        StoredAxis::At(row) => row_label(row),
        StoredAxis::Whole => "*".to_owned(),
    };
    let col = match c.col {
        StoredAxis::Line(element) => render_element(element),
        StoredAxis::At(col) => col_to_alpha(col),
        StoredAxis::Whole => "*".to_owned(),
    };
    let (on_row, on_col) = (c.anchors.row, c.anchors.col);
    format!("{{{on_row}{row}|{on_col}{col}}}")
}

/// A line uid in its shortest form, lowercase hex with no leading zero.
fn render_uid(uid: Uid) -> String {
    format!("{:x}_{:x}", uid.peer, uid.counter.get())
}

/// A line reference: its uid, then `#` and the element id for a derived line.
/// A minted line's element is its uid, so it carries no suffix.
fn render_element(element: Element) -> String {
    if element.is_minted() {
        render_uid(element.uid)
    } else {
        format!(
            "{}#{}",
            render_uid(element.uid),
            render_uid(element.id.spelled())
        )
    }
}

fn render_qualifier(q: &SheetQualifier) -> String {
    match q {
        SheetQualifier::Id(id) => format!("#{id}"),
        // An apostrophe inside a quoted name doubles, as Excel writes it, so
        // the parser reads the name back whole (`TRAME-236`).
        SheetQualifier::Name(name) => {
            if needs_quoting(name) {
                format!("'{}'", name.as_str().replace('\'', "''"))
            } else {
                name.to_string()
            }
        }
    }
}

/// A sheet display name must be single-quoted unless it is a plain identifier
/// (`alpha`/`_` start, then `alphanumeric`/`_`). This matches the bareword form
/// the parser accepts without quotes.
fn needs_quoting(name: &SheetName) -> bool {
    let mut chars = name.as_str().chars();
    match chars.next() {
        None => true,
        Some(c) if !c.is_ascii_alphabetic() && c != '_' => true,
        _ => chars.any(|c| !c.is_ascii_alphanumeric() && c != '_'),
    }
}

fn binop_symbol(kind: BinOpKind) -> &'static str {
    match kind {
        BinOpKind::Add => "+",
        BinOpKind::Sub => "-",
        BinOpKind::Mul => "*",
        BinOpKind::Div => "/",
        BinOpKind::Pow => "^",
        BinOpKind::Eq => "=",
        BinOpKind::Ne => "<>",
        BinOpKind::Lt => "<",
        BinOpKind::Le => "<=",
        BinOpKind::Gt => ">",
        BinOpKind::Ge => ">=",
        BinOpKind::Concat => "&",
    }
}

/// The unit tests of the render module.
#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
