//! The expression grammar, by precedence climbing: a function call, an atom,
//! then each operator level from the unary minus to the comparison.

use super::literals::{number, parse_bool, string_literal, ws};
use super::references::{cell_or_range, error_literal, name_ref, sheet_qualified, whole_rows};
use crate::logic::formula::types::{BinOpKind, CellValue, Expr, FunctionName, UnaryOpKind};
use ambre_core::Validated;
use nom::Parser;
use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{alpha1, alphanumeric1, char, multispace0};
use nom::combinator::{map, map_opt, opt, recognize, value};
use nom::multi::{many0, separated_list0};
use nom::sequence::{delimited, preceded};

pub(super) fn identifier(input: &str) -> nom::IResult<&str, &str> {
    recognize((
        alt((alpha1, tag("_"))),
        many0(alt((alphanumeric1, tag("_")))),
    ))
    .parse(input)
}

fn function_call(input: &str) -> nom::IResult<&str, Expr> {
    let (input, name) = map_opt(identifier, |name: &str| {
        Validated::<FunctionName>::parse(name).ok()
    })
    .parse(input)?;
    let (input, _) = char('(').parse(input)?;
    let (input, args) = separated_list0(ws(char(',')), expr).parse(input)?;
    let (input, _) = ws(char(')')).parse(input)?;
    Ok((input, Expr::FnCall { name, args }))
}

/// Parse any atomic expression (literal, cell ref, range, function call, or
/// parenthesized sub-expression).
fn atom_inner(input: &str) -> nom::IResult<&str, Expr> {
    // Try each atomic parser in priority order.
    if let Ok(result) = map(whole_rows, Expr::AxisSpan).parse(input) {
        return Ok(result);
    }
    if let Ok(result) = map(number, |n| Expr::Literal(CellValue::Number(n))).parse(input) {
        return Ok(result);
    }
    if let Ok(result) = map(string_literal, |s| Expr::Literal(CellValue::Text(s))).parse(input) {
        return Ok(result);
    }
    if let Ok(result) = map(parse_bool, |b| Expr::Literal(CellValue::Boolean(b))).parse(input) {
        return Ok(result);
    }
    if let Ok(result) = function_call(input) {
        return Ok(result);
    }
    // Sheet-qualified (`Sheet2!A1`) before a plain ref: it starts like an
    // identifier but is disambiguated by the `!`.
    if let Ok(result) = sheet_qualified(input) {
        return Ok(result);
    }
    // After `sheet_qualified`: both open on `#`, and a stable sheet id followed
    // by a reference (`#s0!A1`) must not be read as an error literal.
    if let Ok(result) = map(error_literal, |e| Expr::Literal(CellValue::Error(e))).parse(input) {
        return Ok(result);
    }
    if let Ok(result) = cell_or_range(input) {
        return Ok(result);
    }
    // A bareword that is neither a function call, a cell ref, nor a range is a
    // named-range reference, resolved later against the context.
    if let Ok(result) = name_ref(input) {
        return Ok(result);
    }
    delimited(char('('), expr, char(')')).parse(input)
}

fn atom(input: &str) -> nom::IResult<&str, Expr> {
    ws(atom_inner).parse(input)
}

/// Unary minus.
fn unary(input: &str) -> nom::IResult<&str, Expr> {
    let (input, ops) = many0(preceded(multispace0, char('-'))).parse(input)?;
    let (input, operand) = atom.parse(input)?;
    let mut result = operand;
    for _ in ops.into_iter().rev() {
        result = Expr::UnaryOp {
            kind: UnaryOpKind::Neg,
            operand: Box::new(result),
        };
    }
    Ok((input, result))
}

/// `^` operator, grouped to the left as Excel, Calc and OpenFormula group it, so
/// `2^3^2` reads 64 on both sides of a round trip (`TRAME-037`). The loop also
/// keeps a long chain off the call stack.
fn pow_expr(input: &str) -> nom::IResult<&str, Expr> {
    let (mut input, mut lhs) = unary.parse(input)?;
    while let (rest, Some(_)) = opt(ws(char('^'))).parse(input)? {
        let (rest, rhs) = unary.parse(rest)?;
        lhs = Expr::BinOp {
            kind: BinOpKind::Pow,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        };
        input = rest;
    }
    Ok((input, lhs))
}

/// `*` `/` operators.
fn mul_div(input: &str) -> nom::IResult<&str, Expr> {
    let (mut input, mut lhs) = pow_expr.parse(input)?;
    loop {
        let (rest, op) = opt(ws(alt((
            value(BinOpKind::Mul, char('*')),
            value(BinOpKind::Div, char('/')),
        ))))
        .parse(input)?;
        match op {
            Some(kind) => {
                let (rest, rhs) = pow_expr.parse(rest)?;
                lhs = Expr::BinOp {
                    kind,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
                input = rest;
            }
            None => break,
        }
    }
    Ok((input, lhs))
}

/// `+` `-` operators.
fn add_sub(input: &str) -> nom::IResult<&str, Expr> {
    let (mut input, mut lhs) = mul_div.parse(input)?;
    loop {
        let (rest, op) = opt(ws(alt((
            value(BinOpKind::Add, char('+')),
            value(BinOpKind::Sub, char('-')),
        ))))
        .parse(input)?;
        match op {
            Some(kind) => {
                let (rest, rhs) = mul_div.parse(rest)?;
                lhs = Expr::BinOp {
                    kind,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
                input = rest;
            }
            None => break,
        }
    }
    Ok((input, lhs))
}

/// `&` concatenation operator.
fn concat_expr(input: &str) -> nom::IResult<&str, Expr> {
    let (mut input, mut lhs) = add_sub.parse(input)?;
    loop {
        let (rest, found) = opt(ws(char('&'))).parse(input)?;
        match found {
            Some(_) => {
                let (rest, rhs) = add_sub.parse(rest)?;
                lhs = Expr::BinOp {
                    kind: BinOpKind::Concat,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
                input = rest;
            }
            None => break,
        }
    }
    Ok((input, lhs))
}

/// Comparison operators (`=`, `<>`, `<=`, `>=`, `<`, `>`).
fn comparison(input: &str) -> nom::IResult<&str, Expr> {
    let (input, lhs) = concat_expr.parse(input)?;
    let (input, op) = opt(ws(alt((
        value(BinOpKind::Eq, tag("=")),
        value(BinOpKind::Ne, tag("<>")),
        value(BinOpKind::Le, tag("<=")),
        value(BinOpKind::Ge, tag(">=")),
        value(BinOpKind::Lt, tag("<")),
        value(BinOpKind::Gt, tag(">")),
    ))))
    .parse(input)?;
    match op {
        Some(kind) => {
            let (input, rhs) = concat_expr.parse(input)?;
            Ok((
                input,
                Expr::BinOp {
                    kind,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            ))
        }
        None => Ok((input, lhs)),
    }
}

/// Top-level expression.
pub(super) fn expr(input: &str) -> nom::IResult<&str, Expr> {
    comparison.parse(input)
}
