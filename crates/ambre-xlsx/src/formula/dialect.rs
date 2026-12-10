//! The translation of a formula between Excel's dialect and Trame's.

use ambre_core::Validated;

use crate::formula::functions::SHARED_ERRORS;
use crate::formula::reference::Anchors;
use crate::formula::{
    AmbreFormula, FUTURE_FUNCTIONS, Kind, Token, WORKSHEET_FUNCTIONS, reference_parts, tokenize,
};
use crate::report::{Outcome, Report, XlsxConstruct};

/// The Trame text of the Excel formula `excel`, or `None` when Trame's
/// dialect cannot spell it.
pub(super) fn excel_to_ambre(excel: &str, report: &mut Report) -> Option<Validated<AmbreFormula>> {
    let tokens = tokenize(excel)?;
    let parts = reference_parts(&tokens);
    let mut out = String::with_capacity(excel.len() + 1);
    out.push('=');
    let mut anchored = false;
    // One entry per open parenthesis: whether it opens a function call.
    let mut calls: Vec<Call> = Vec::new();
    let significant = |i: usize, step: isize| -> Option<&Token<'_>> {
        let mut at = i.checked_add_signed(step)?;
        loop {
            let t = tokens.get(at)?;
            if t.kind != Kind::Space {
                return Some(t);
            }
            at = at.checked_add_signed(step)?;
        }
    };
    for (i, (token, part)) in tokens.iter().zip(parts.iter()).enumerate() {
        if let Some(part) = part {
            anchored |= part.has_anchor();
            part.write(&mut out, Anchors::Dropped);
            continue;
        }
        match token.kind {
            Kind::Bracket | Kind::Brace => return None,
            Kind::Error => {
                let (_, ambre) = SHARED_ERRORS
                    .iter()
                    .find(|(xl, _)| xl.eq_ignore_ascii_case(token.text))?;
                out.push_str(ambre);
            }
            Kind::Sheet => {
                // A 3D reference spans sheets: `Sheet1:Sheet3!A1`.
                let three_d = token.text.contains(':')
                    || significant(i, -1).is_some_and(|t| t.kind == Kind::Op && t.text == ":");
                if three_d {
                    return None;
                }
                out.push_str(token.text);
            }
            Kind::Word => {
                let is_call = tokens.get(i + 1).is_some_and(|n| n.kind == Kind::Open);
                if is_call {
                    out.push_str(&strip_future_prefix(token.text)?);
                } else {
                    out.push_str(token.text);
                }
            }
            Kind::Open => {
                let after_word = i
                    .checked_sub(1)
                    .and_then(|p| tokens.get(p))
                    .is_some_and(|p| p.kind == Kind::Word);
                calls.push(if after_word {
                    Call::Function
                } else {
                    Call::Group
                });
                out.push('(');
            }
            Kind::Close => {
                calls.pop()?;
                out.push(')');
            }
            Kind::Comma => {
                // A comma outside a call's arguments is the union operator.
                if calls.last() != Some(&Call::Function) {
                    return None;
                }
                out.push(',');
            }
            Kind::Space => {
                // A space between two references is the intersection operator.
                let ends_ref = |t: Option<&Token<'_>>| {
                    t.is_some_and(|t| matches!(t.kind, Kind::Word | Kind::Close | Kind::Sheet))
                };
                let starts_ref = |t: Option<&Token<'_>>| {
                    t.is_some_and(|t| matches!(t.kind, Kind::Word | Kind::Open | Kind::Sheet))
                };
                if ends_ref(significant(i, -1)) && starts_ref(significant(i, 1)) {
                    return None;
                }
                out.push_str(token.text);
            }
            Kind::Op => {
                if matches!(token.text, "%" | "@" | "#" | ";") {
                    return None;
                }
                out.push_str(token.text);
            }
            Kind::Str | Kind::Number => out.push_str(token.text),
        }
    }
    if !calls.is_empty() {
        return None;
    }
    let formula = Validated::<AmbreFormula>::parse(out).ok()?;
    if anchored {
        report.record(XlsxConstruct::AbsoluteReference, Outcome::Approximated);
    }
    Some(formula)
}

/// What an open parenthesis opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Function,
    Group,
}

/// The function name `word` without its `_xlfn.` and `_xlws.` prefixes.
/// `None` names a function Trame cannot call by name: a user-defined one, or
/// the implicit intersection `_xlfn.SINGLE`.
fn strip_future_prefix(word: &str) -> Option<String> {
    let mut name = word;
    loop {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("_xludf.") {
            return None;
        }
        match ["_xlfn.", "_xlws."].iter().find(|p| lower.starts_with(*p)) {
            Some(prefix) => name = name.get(prefix.len()..).unwrap_or_default(),
            None => break,
        }
    }
    if name.eq_ignore_ascii_case("SINGLE") || name.eq_ignore_ascii_case("ANCHORARRAY") {
        return None;
    }
    Some(name.to_owned())
}

/// The Excel text of the Trame formula body `ambre`: each newer function
/// takes its prefix, and each error its Excel spelling. A text that does not
/// lex is returned as it is, for Excel to judge.
pub(super) fn ambre_to_excel(ambre: &str) -> String {
    let Some(tokens) = tokenize(ambre) else {
        return ambre.to_owned();
    };
    let mut out = String::with_capacity(ambre.len() + 8);
    for (i, token) in tokens.iter().enumerate() {
        let is_call = tokens.get(i + 1).is_some_and(|n| n.kind == Kind::Open);
        match token.kind {
            Kind::Word if is_call => {
                let upper = token.text.to_ascii_uppercase();
                if WORKSHEET_FUNCTIONS.contains(&upper.as_str()) {
                    out.push_str("_xlfn._xlws.");
                } else if FUTURE_FUNCTIONS.contains(&upper.as_str()) {
                    out.push_str("_xlfn.");
                }
                out.push_str(token.text);
            }
            Kind::Error => {
                let excel = SHARED_ERRORS
                    .iter()
                    .find(|(_, am)| am.eq_ignore_ascii_case(token.text))
                    .map_or("#REF!", |(xl, _)| *xl);
                out.push_str(excel);
            }
            _ => out.push_str(token.text),
        }
    }
    out
}
