//! The reference parsers: a cell, a range, whole rows and columns, a sheet
//! qualifier, a stored line reference, an error literal and a defined name.

use super::grammar::identifier;
use crate::logic::document::{Element, ElementId, Uid};
use crate::logic::formula::types::{
    Anchor, Anchors, AxisSpan, CellRef, Expr, FormulaError, RangeDep, SheetQualifier, StoredAxis,
    StoredCell, alpha_to_col,
};
use crate::message::{DefinedName, SheetName};
use ambre_bus::Row;
use ambre_core::Validated;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use nom::Parser;
use nom::branch::alt;
use nom::bytes::complete::{tag, take_while1};
use nom::character::complete::{alphanumeric1, char, digit1, one_of};
use nom::combinator::{map, map_res, opt, recognize, value};
use nom::multi::many1;
use nom::sequence::preceded;

fn col_letters(input: &str) -> nom::IResult<&str, &str> {
    recognize(many1(one_of("ABCDEFGHIJKLMNOPQRSTUVWXYZ"))).parse(input)
}

/// The 1-based row number of an A1 reference, as a 0-based index. Row 0 does not
/// exist: `A0` is rejected here so it falls through to the named-range parser,
/// where it surfaces as an undefined name. Saturating it to row 1 would silently
/// rewrite the user's `=A0` into `=A1` on the canonicalization round-trip.
fn row_number(input: &str) -> nom::IResult<&str, Pos<Row>> {
    map_res(digit1, |s: &str| -> Result<Pos<Row>, ()> {
        let n: u32 = s.parse().map_err(|_| ())?;
        n.checked_sub(1).map(Pos::<Row>::new).ok_or(())
    })
    .parse(input)
}

/// The `$` in front of one axis of a reference, if one is there.
fn anchor(input: &str) -> nom::IResult<&str, Anchor> {
    map(opt(char('$')), |sign| match sign {
        Some(_) => Anchor::Absolute,
        None => Anchor::Relative,
    })
    .parse(input)
}

/// A typed cell, each axis behind its own anchor: `A1`, `$A1`, `A$1` or
/// `$A$1` (`TRAME-367`).
fn cell_ref(input: &str) -> nom::IResult<&str, CellRef> {
    let col = map_res(col_letters, alpha_to_col);
    let (input, (on_col, col, on_row, row)) = (anchor, col, anchor, row_number).parse(input)?;
    let anchors = Anchors {
        row: on_row,
        col: on_col,
    };
    Ok((
        input,
        CellRef {
            anchors,
            ..CellRef::new(row, col)
        },
    ))
}

/// A line identity as the stored text writes it: lowercase hex, `_`, lowercase
/// hex (`3fa1_2`). Lowercase keeps it apart from column letters.
fn line_uid(input: &str) -> nom::IResult<&str, Uid> {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    map_res(
        recognize((take_while1(hex), char('_'), take_while1(hex))),
        |s: &str| Uid::parse_hex(s).ok_or(()),
    )
    .parse(input)
}

/// A line reference as the stored text writes it: the uid, then `#` and the
/// element id for a derived line (`TRAME-278`). A bare uid names the minted
/// element whose id is that uid, as every version-1 reference does.
fn line_element(input: &str) -> nom::IResult<&str, Element> {
    let (input, uid) = line_uid(input)?;
    let (input, id) = opt(preceded(char('#'), line_uid)).parse(input)?;
    let element = match id {
        Some(id) => Element::derived(uid, ElementId::minted(id)),
        None => Element::minted(uid),
    };
    Ok((input, element))
}

/// A cell in stored form, `{row|col}` (`TRAME-228`). Each axis is a line
/// identity, or the position it held when no line stood there: a 1-based row
/// number, column letters. A `*` is the whole axis of a whole-line range. A
/// `$` in front of an axis anchors it (`TRAME-370`).
fn stored_cell(input: &str) -> nom::IResult<&str, StoredCell> {
    let row = alt((
        map(line_element, StoredAxis::Line),
        map(row_number, StoredAxis::At),
        value(StoredAxis::Whole, char('*')),
    ));
    let col = alt((
        map(line_element, StoredAxis::Line),
        map_res(col_letters, |s: &str| alpha_to_col(s).map(StoredAxis::At)),
        value(StoredAxis::Whole, char('*')),
    ));
    let (input, (_, on_row, row, _, on_col, col, _)) =
        (char('{'), anchor, row, char('|'), anchor, col, char('}')).parse(input)?;
    let anchors = Anchors {
        row: on_row,
        col: on_col,
    };
    Ok((input, StoredCell { row, col, anchors }))
}

/// One corner of a reference: the stored form, or a typed `A1`.
fn endpoint(input: &str) -> nom::IResult<&str, StoredCell> {
    alt((stored_cell, map(cell_ref, StoredCell::at))).parse(input)
}

/// Parse a range like `A1:B10`. Two positional corners make an `Expr::Range`,
/// normalized so its start is above and left of its end. A corner named by a
/// line makes an `Expr::StoredRange`, ordered once its lines have positions.
fn range(input: &str) -> nom::IResult<&str, Expr> {
    let (input, start) = endpoint.parse(input)?;
    let (input, _colon) = char(':').parse(input)?;
    let (input, end) = endpoint.parse(input)?;
    let (Some(start_at), Some(end_at)) = (start.as_position(), end.as_position()) else {
        return Ok((input, Expr::StoredRange(start, end)));
    };
    Ok((input, Expr::Range(RangeDep::between(start_at, end_at))))
}

/// A range of whole columns, `A:C` (`TRAME-048`).
fn whole_cols(input: &str) -> nom::IResult<&str, AxisSpan> {
    let col = || (anchor, map_res(col_letters, alpha_to_col));
    let (input, ((on_a, a), _, (on_b, b))) = (col(), char(':'), col()).parse(input)?;
    Ok((input, AxisSpan::cols((a, on_a), (b, on_b))))
}

/// A range of whole rows, `2:5` (`TRAME-048`). Tried before a number, which
/// would otherwise read its first row.
pub(super) fn whole_rows(input: &str) -> nom::IResult<&str, AxisSpan> {
    let row = || (anchor, row_number);
    let (input, ((on_a, a), _, (on_b, b))) = (row(), char(':'), row()).parse(input)?;
    Ok((input, AxisSpan::rows((a, on_a), (b, on_b))))
}

/// Try to parse a cell reference, a range or a range of whole lines.
pub(super) fn cell_or_range(input: &str) -> nom::IResult<&str, Expr> {
    if let Ok(result) = range(input) {
        return Ok(result);
    }
    if let Ok(result) = map(alt((whole_cols, whole_rows)), Expr::AxisSpan).parse(input) {
        return Ok(result);
    }
    map(endpoint, |cell| match cell.as_position() {
        Some(at) => Expr::CellRef(at),
        None => Expr::StoredCell(cell),
    })
    .parse(input)
}

/// A sheet name preceding a `!`: a bareword identifier (`Sheet2`) or a
/// single-quoted name (`'My Sheet'`, allowing spaces). Inside the quotes a
/// doubled apostrophe is one apostrophe (`'Bob''s'`), as Excel writes it. The
/// closing `!` is not consumed here.
///
/// The name is read as written, never checked against the rule a rename
/// obeys. A qualifier only names a sheet; resolution refuses a name that no
/// tab carries (`TRAME-211`, `TRAME-235`).
fn sheet_name(input: &str) -> nom::IResult<&str, SheetName> {
    if let Ok((mut rest, _)) = char::<&str, nom::error::Error<&str>>('\'').parse(input) {
        let mut name = String::new();
        loop {
            let end = rest.find('\'').ok_or_else(|| {
                nom::Err::Error(nom::error::Error::new(rest, nom::error::ErrorKind::Tag))
            })?;
            name.push_str(&rest[..end]);
            let after = &rest[end + 1..];
            match after.strip_prefix('\'') {
                Some(more) => {
                    name.push('\'');
                    rest = more;
                }
                None => return Ok((after, SheetName::stored(name))),
            }
        }
    }
    map(identifier, |s: &str| SheetName::stored(s.to_owned())).parse(input)
}

/// A stable sheet id token in canonical form: `#` followed by id characters
/// (hex digits and `_`, for example `#s0` or `#00..0_0000002a`). The id may start with
/// a digit, so a plain `identifier` parser does not fit.
fn sheet_id_token(input: &str) -> nom::IResult<&str, Id<Sheet>> {
    let (input, _) = char('#').parse(input)?;
    let (input, id) = recognize(many1(alt((alphanumeric1, tag("_"))))).parse(input)?;
    Ok((input, Id::<Sheet>::from_text(id.to_owned())))
}

/// The qualifier preceding a `!`: a stable id (`#s0`) or a display name
/// (`Sheet2`, `'My Sheet'`).
fn sheet_qualifier(input: &str) -> nom::IResult<&str, SheetQualifier> {
    if let Ok((rest, id)) = sheet_id_token(input) {
        return Ok((rest, SheetQualifier::Id(id)));
    }
    map(sheet_name, SheetQualifier::Name).parse(input)
}

/// A sheet-qualified reference `Sheet2!A1` / `'My Sheet'!A1:B2` / `#s0!A1`.
/// Resolution of the qualifier to an index happens later in [`resolve_refs`].
pub(super) fn sheet_qualified(input: &str) -> nom::IResult<&str, Expr> {
    let (input, sheet) = sheet_qualifier.parse(input)?;
    let (input, _) = char('!').parse(input)?;
    let (input, inner) = cell_or_range.parse(input)?;
    Ok((
        input,
        Expr::SheetRef {
            sheet,
            inner: Box::new(inner),
        },
    ))
}

/// An error literal (`#REF!`, `#DIV/0!`, ...). The renderer emits these whenever a
/// rewrite invalidates a reference. That covers a paste that drives one off the
/// grid (`shift_formula`), or a sheet qualifier that no longer resolves. That text
/// is written back to the CRDT and re-parsed. The grammar therefore has to read
/// back everything the renderer writes, otherwise `=#REF!` settles on `#PARSE!`.
///
/// `#PARSE!(msg)` is deliberately absent: evaluation produces it, no AST holds it.
pub(super) fn error_literal(input: &str) -> nom::IResult<&str, FormulaError> {
    preceded(
        char('#'),
        alt((
            value(FormulaError::BrokenRef, tag("REF!")),
            value(FormulaError::DivisionByZero, tag("DIV/0!")),
            value(FormulaError::CircularReference, tag("CIRCULAR!")),
            value(FormulaError::TypeError, tag("VALUE!")),
            value(FormulaError::NumError, tag("NUM!")),
            value(FormulaError::NaError, tag("N/A")),
        )),
    )
    .parse(input)
}

/// A bareword reference to a named range. Resolution happens in
/// [`resolve_refs`]; here we only capture the identifier, which always has a
/// name's shape.
pub(super) fn name_ref(input: &str) -> nom::IResult<&str, Expr> {
    map_res(identifier, |s: &str| {
        Validated::<DefinedName>::parse(s).map(Expr::Name)
    })
    .parse(input)
}
