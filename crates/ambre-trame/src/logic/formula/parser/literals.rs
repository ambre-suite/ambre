//! The whitespace wrapper and the literal parsers: number, string and boolean.

use nom::Parser;
use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{char, digit1, multispace0, one_of};
use nom::combinator::{map_opt, opt, recognize, value};

pub(super) fn ws<'a, P, O>(
    mut inner: P,
) -> impl Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>
where
    P: Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>,
{
    move |input: &'a str| {
        let (input, _) = multispace0.parse(input)?;
        let (input, val) = inner.parse(input)?;
        let (input, _) = multispace0.parse(input)?;
        Ok((input, val))
    }
}

/// A number literal, with an exponent or none (`TRAME-397`). One past the
/// largest number is refused (`TRAME-245`).
pub(super) fn number(input: &str) -> nom::IResult<&str, f64> {
    let exponent = (one_of("eE"), opt(one_of("+-")), digit1);
    map_opt(
        recognize((
            opt(char('-')),
            digit1,
            opt((char('.'), digit1)),
            opt(exponent),
        )),
        crate::logic::formula::types::finite_number,
    )
    .parse(input)
}

pub(super) fn string_literal(input: &str) -> nom::IResult<&str, String> {
    let (input, _) = char('"').parse(input)?;
    let mut s = String::new();
    let mut chars = input.chars();
    let mut pos = 0;
    loop {
        match chars.next() {
            Some('"') => {
                pos += 1;
                if chars.clone().next() == Some('"') {
                    chars.next();
                    s.push('"');
                    pos += 1;
                } else {
                    break;
                }
            }
            Some(c) => {
                s.push(c);
                pos += c.len_utf8();
            }
            None => {
                return Err(nom::Err::Error(nom::error::Error::new(
                    input,
                    nom::error::ErrorKind::Tag,
                )));
            }
        }
    }
    Ok((&input[pos..], s))
}

/// `TRUE` / `FALSE`, matched as a whole word only. A bareword that merely starts
/// with one must reach the name and sheet parsers intact. A named range
/// `TRUEVALUE` or a sheet `FALSEY` must not leave its tail as trailing input.
pub(super) fn parse_bool(input: &str) -> nom::IResult<&str, bool> {
    let (rest, b) = alt((value(true, tag("TRUE")), value(false, tag("FALSE")))).parse(input)?;
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )));
    }
    Ok((rest, b))
}
