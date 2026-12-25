// ambre-trame/src/logic/formula/functions/builtins_b.rs
// Spreadsheet builtin implementations dispatched by `call_builtin`. Cross-refs
// resolve through the module glob mesh.

use super::*;
use crate::logic::formula::text::{BoundedText, TEXT_MAX_CHARS, TextTooLong};
use crate::logic::formula::types::{Arg, Value};
use ambre_core::index::{Axis, Len, MapsTo, MeasuresAs, Pos};

/// PROPER(text) -- capitalize the first letter of each word, lowercase the rest.
pub(crate) fn proper(args: &[CellValue]) -> CellValue {
    if args.is_empty() {
        return CellValue::Error(FormulaError::NaError);
    }
    let mut out = String::new();
    let mut at_word_start = true;
    for c in arg(args, Pos::<Arg>::new(0)).to_display().chars() {
        if c.is_alphabetic() {
            if at_word_start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            at_word_start = false;
        } else {
            out.push(c);
            at_word_start = true;
        }
    }
    CellValue::Text(out)
}

/// SUBSTITUTE(text, old, new, [instance]) -- replace occurrences of `old`.
///
/// Without `instance`, every occurrence is replaced; with it, only the Nth
/// (1-based) occurrence is. An empty `old` returns the text unchanged.
pub(crate) fn substitute(args: &[CellValue]) -> CellValue {
    if args.len() < 3 {
        return CellValue::Error(FormulaError::NaError);
    }
    let text = arg(args, Pos::<Arg>::new(0)).to_display();
    let old = arg(args, Pos::<Arg>::new(1)).to_display();
    let new = arg(args, Pos::<Arg>::new(2)).to_display();
    if old.is_empty() {
        return CellValue::Text(text);
    }
    let instance = args
        .get(3)
        .and_then(|v| v.as_number().ok())
        .map(|n| n as usize);
    let result = match instance {
        None => {
            // Each replacement may grow the text, so the size of the result
            // is known before any allocation. One past the bound is `#VALUE!`
            // (`TRAME-313`). Matches never overlap, so they take no more
            // chars than the text holds.
            let chars = |s: &str| u64::from(ambre_core::char_len(s).get());
            let hits = u64::try_from(text.matches(old.as_str()).count()).unwrap_or(u64::MAX);
            let grown = chars(&text)
                .saturating_sub(hits.saturating_mul(chars(&old)))
                .saturating_add(hits.saturating_mul(chars(&new)));
            if grown > u64::from(TEXT_MAX_CHARS.get()) {
                return CellValue::Error(TextTooLong.into());
            }
            text.replace(&old, &new)
        }
        Some(target) if target >= 1 => {
            // One occurrence grows the text by the new text. A chain of cells
            // that each feed the one below doubles it, so the result is built
            // through `BoundedText` (`TRAME-313`, audit `W436`).
            let Some((pos, _)) = text.match_indices(old.as_str()).nth(target - 1) else {
                return CellValue::Text(text);
            };
            let mut out = BoundedText::new();
            let (head, tail) = (text.get(..pos), text.get(pos + old.len()..));
            let built = out
                .push(head.unwrap_or_default())
                .and_then(|()| out.push(&new))
                .and_then(|()| out.push(tail.unwrap_or_default()));
            return match built {
                Ok(()) => out.into_value(),
                Err(too_long) => CellValue::Error(too_long.into()),
            };
        }
        Some(_) => text,
    };
    CellValue::Text(result)
}

/// REPT(text, count) -- repeat `text` `count` times.
///
/// The size of the result is known before any allocation. A result past
/// [`TEXT_MAX_CHARS`] is `#VALUE!` and allocates nothing (`TRAME-313`).
pub(crate) fn rept(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let n = match arg(args, Pos::<Arg>::new(1)).as_number() {
        Ok(n) if n >= 0.0 && n.is_finite() => n.trunc(),
        Ok(_) => return CellValue::Error(FormulaError::NumError),
        Err(e) => return CellValue::Error(e),
    };
    let text = arg(args, Pos::<Arg>::new(0)).to_display();
    let unit = f64::from(ambre_core::char_len(&text).get());
    if unit * n > f64::from(TEXT_MAX_CHARS.get()) {
        return CellValue::Error(TextTooLong.into());
    }
    // Under the bound, so the count fits a `usize`.
    CellValue::Text(text.repeat(n as usize))
}

/// FIND(find_text, within_text, [start]) -- 1-based, case-sensitive position of
/// `find_text` in `within_text`. Returns `#VALUE!` (TypeError) when not found.
pub(crate) fn find_fn(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let needle = arg(args, Pos::<Arg>::new(0)).to_display();
    let haystack: Vec<char> = arg(args, Pos::<Arg>::new(1)).to_display().chars().collect();
    let start = args
        .get(2)
        .and_then(|v| v.as_number().ok())
        .map(|n| (n as usize).max(1) - 1)
        .unwrap_or(0);
    // Char-aware search from `start`: rebuild the searchable suffix as a string.
    let Some(tail) = haystack.get(start..) else {
        return CellValue::Error(FormulaError::TypeError);
    };
    let suffix: String = tail.iter().collect();
    match suffix.find(&needle) {
        // `find` yields a byte offset; convert it to a char offset.
        Some(byte_pos) => {
            let char_off = suffix.get(..byte_pos).unwrap_or_default().chars().count();
            CellValue::Number((start + char_off + 1) as f64)
        }
        None => CellValue::Error(FormulaError::TypeError),
    }
}

/// VALUE(text) -- coerce a textual number into a numeric value.
pub(crate) fn value_fn(args: &[CellValue]) -> CellValue {
    if args.is_empty() {
        return CellValue::Error(FormulaError::NaError);
    }
    match arg(args, Pos::<Arg>::new(0)).as_number() {
        Ok(n) => CellValue::Number(n),
        Err(_) => CellValue::Error(FormulaError::TypeError),
    }
}

/// TEXT(value, format) -- minimal numeric formatting.
///
/// Supports the common Excel patterns. A run of `0`/`#` with an optional `.`
/// decimal section controls the number of decimals. A leading `,` in the
/// integer section turns on the thousands separator. Non-numeric values are
/// returned via their display form. Full Excel format-code parsing is out of
/// scope.
pub(crate) fn text(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let fmt = arg(args, Pos::<Arg>::new(1)).to_display();
    let num = match arg(args, Pos::<Arg>::new(0)).as_number() {
        Ok(n) => n,
        Err(_) => return CellValue::Text(arg(args, Pos::<Arg>::new(0)).to_display()),
    };

    let decimals = match fmt.split_once('.') {
        Some((_, frac)) => frac.chars().filter(|c| *c == '0' || *c == '#').count(),
        None => 0,
    };
    let thousands = fmt.split('.').next().unwrap_or("").contains(',');

    let mut out = format!("{:.*}", decimals, num);
    if thousands {
        out = group_thousands(&out);
    }
    CellValue::Text(out)
}

/// Insert `,` every three digits in the integer part of a (possibly signed,
/// possibly fractional) numeric string.
pub(crate) fn group_thousands(s: &str) -> String {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    let bytes = int_part.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(*b as char);
    }
    match frac_part {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// COUNTIF(range, criterion) -- count cells in `range` matching `criterion`.
pub(crate) fn countif(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let crit = Criterion::parse(arg(args, Pos::<Arg>::new(1)));
    let n = range_cells(arg(args, Pos::<Arg>::new(0)))
        .filter(|v| crit.matches(v))
        .count();
    CellValue::Number(n as f64)
}

/// SUMIF(range, criterion, [sum_range]) -- sum cells matching `criterion`.
///
/// When `sum_range` is omitted, the criterion range is summed. Otherwise the
/// two ranges are paired by position: Excel anchors `sum_range` at its top-left
/// and walks it in parallel with `range`.
pub(crate) fn sumif(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let crit = Criterion::parse(arg(args, Pos::<Arg>::new(1)));
    let test: Vec<CellValue> = range_cells(arg(args, Pos::<Arg>::new(0)))
        .cloned()
        .collect();
    let sum_src: Vec<CellValue> = match args.get(2) {
        Some(r) => range_cells(r).cloned().collect(),
        None => test.clone(),
    };
    let mut total = 0.0;
    for (i, v) in test.iter().enumerate() {
        if crit.matches(v) {
            if let Some(CellValue::Number(n)) = sum_src.get(i) {
                total += n;
            } else if let Some(s) = sum_src.get(i)
                && let Ok(n) = s.as_number()
            {
                total += n;
            }
        }
    }
    CellValue::Number(total)
}

/// IFERROR(value, fallback) -- return `fallback` when `value` is an error.
pub(crate) fn iferror(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    match arg(args, Pos::<Arg>::new(0)) {
        CellValue::Error(_) => arg(args, Pos::<Arg>::new(1)).clone(),
        other => other.clone(),
    }
}

/// VLOOKUP(lookup, table, col_index, [range_lookup]).
///
/// Searches the first column of `table` and returns the value in column
/// `col_index` (1-based) of the matching row. `range_lookup` defaults to TRUE
/// (approximate match on an ascending first column); FALSE forces an exact
/// match.
pub(crate) fn vlookup(args: &[CellValue]) -> CellValue {
    if args.len() < 3 {
        return CellValue::Error(FormulaError::NaError);
    }
    let table = match arg(args, Pos::<Arg>::new(1)) {
        CellValue::Range(r) => r,
        _ => return CellValue::Error(FormulaError::NaError),
    };
    let col_index = match arg(args, Pos::<Arg>::new(2)).as_number() {
        Ok(n) if n >= 1.0 => Pos::<Col>::from_usize(n as usize - 1),
        _ => return CellValue::Error(FormulaError::NaError),
    };
    if col_index >= table.cols.as_end() {
        return CellValue::Error(FormulaError::NaError);
    }
    let approximate = match args.get(3) {
        Some(v) => is_truthy(v),
        None => true,
    };
    if approximate
        && !keys_ascending(
            table
                .row_offsets()
                .into_iter()
                .filter_map(|row| table.get(row, Pos::<Col>::ZERO)),
        )
    {
        return CellValue::Error(FormulaError::NaError);
    }

    let mut best: Option<Pos<Row>> = None;
    for row in table.row_offsets() {
        let key = match table.get(row, Pos::<Col>::ZERO) {
            Some(CellValue::Empty) if approximate => continue,
            Some(k) => k,
            None => continue,
        };
        if approximate {
            // Largest key <= lookup (first column assumed ascending).
            if compare_cells(key, arg(args, Pos::<Arg>::new(0)))
                .map(|o| o.is_le())
                .unwrap_or(false)
            {
                best = Some(row);
            } else {
                break;
            }
        } else if values_equal_ci(key, arg(args, Pos::<Arg>::new(0))) {
            best = Some(row);
            break;
        }
    }
    match best.and_then(|row| table.get(row, col_index)) {
        Some(v) => v.clone(),
        None => CellValue::Error(FormulaError::NaError),
    }
}

/// INDEX(range, row_num, [col_num]) -- 1-based cell lookup inside `range`.
///
/// For a single-row or single-column range, `col_num` may be omitted and
/// `row_num` is interpreted along the populated axis.
pub(crate) fn index(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let range = match arg(args, Pos::<Arg>::new(0)) {
        CellValue::Range(r) => r,
        // A scalar behaves like a 1x1 range.
        other => {
            return if to_index(arg(args, Pos::<Arg>::new(1))) == Some(Pos::ZERO) {
                other.clone()
            } else {
                CellValue::Error(FormulaError::NaError)
            };
        }
    };
    let n1 = match to_index(arg(args, Pos::<Arg>::new(1))) {
        Some(n) => n,
        None => return CellValue::Error(FormulaError::NaError),
    };
    let (row, col): (Pos<Row>, Pos<Col>) = match args.get(2).and_then(to_index) {
        Some(c) => (n1.as_axis(), c.as_axis()),
        None if range.rows == Len::<Row>::ONE => (Pos::ZERO, n1.as_axis()),
        None if range.cols == Len::<Col>::ONE => (n1.as_axis(), Pos::ZERO),
        None => (n1.as_axis(), Pos::ZERO),
    };
    match range.get(row, col) {
        Some(v) => v.clone(),
        None => CellValue::Error(FormulaError::NaError),
    }
}

/// MATCH(lookup, range, [match_type]) -- 1-based position in a 1D `range`.
///
/// `match_type`: 0 = exact; 1 (default) = largest value <= lookup (ascending);
/// -1 = smallest value >= lookup (descending).
pub(crate) fn match_fn(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let cells: Vec<&CellValue> = range_cells(arg(args, Pos::<Arg>::new(1))).collect();
    let match_type = args
        .get(2)
        .and_then(|v| v.as_number().ok())
        .map(|n| n as i64)
        .unwrap_or(1);

    if match_type == 0 {
        for (i, c) in cells.iter().enumerate() {
            if values_equal_ci(c, arg(args, Pos::<Arg>::new(0))) {
                return CellValue::Number((i + 1) as f64);
            }
        }
        return CellValue::Error(FormulaError::NaError);
    }

    let sorted = if match_type >= 1 {
        keys_ascending(cells.iter().copied())
    } else {
        keys_ascending(cells.iter().rev().copied())
    };
    if !sorted {
        return CellValue::Error(FormulaError::NaError);
    }
    let mut best: Option<usize> = None;
    for (i, c) in cells.iter().enumerate() {
        if matches!(c, CellValue::Empty) {
            continue;
        }
        let ord = match compare_cells(c, arg(args, Pos::<Arg>::new(0))) {
            Some(o) => o,
            None => continue,
        };
        let acceptable = if match_type >= 1 {
            ord.is_le() // value <= lookup, list ascending
        } else {
            ord.is_ge() // value >= lookup, list descending
        };
        if acceptable {
            best = Some(i);
        } else {
            break;
        }
    }
    match best {
        Some(i) => CellValue::Number((i + 1) as f64),
        None => CellValue::Error(FormulaError::NaError),
    }
}

/// The place a 1-based number argument of `INDEX` names, before the arity
/// says whether it counts rows or columns.
#[derive(PartialEq, Eq)]
pub(crate) enum IndexArg {}

impl Axis for IndexArg {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("IndexArg");
}

impl MeasuresAs<Row> for IndexArg {}
impl MapsTo<Row> for IndexArg {}
impl MeasuresAs<Col> for IndexArg {}
impl MapsTo<Col> for IndexArg {}

/// The place a 1-based positive number argument names, counted from zero,
/// if the argument is one.
pub(crate) fn to_index(value: &CellValue) -> Option<Pos<IndexArg>> {
    match value.as_number() {
        Ok(n) if n >= 1.0 => Some(Pos::from_usize((n as usize).saturating_sub(1))),
        _ => None,
    }
}

/// Iterate the cells of an argument: a `Range` yields its elements in order, a
/// scalar yields itself once.
pub(crate) fn range_cells(value: &CellValue) -> Box<dyn Iterator<Item = &CellValue> + '_> {
    match value {
        CellValue::Range(r) => Box::new(r.values.iter()),
        other => Box::new(std::iter::once(other)),
    }
}

/// Case-insensitive equality used by lookups (numbers compared numerically).
/// The case folds over the whole of Unicode, not ASCII alone, through the one
/// fold the find and SEARCH read (`TRAME-202`).
pub(crate) fn values_equal_ci(a: &CellValue, b: &CellValue) -> bool {
    match (a.as_number(), b.as_number()) {
        (Ok(x), Ok(y)) => nearly_equal(x, y),
        _ => {
            crate::logic::formula::text::fold_cmp(&a.to_display(), &b.to_display())
                == std::cmp::Ordering::Equal
        }
    }
}

/// Whether the keys an approximate lookup reads never fall, blanks left out.
/// A lookup over keys that fall answers `#N/A`, not a neighbour row
/// (`TRAME-197`).
pub(crate) fn keys_ascending<'a>(keys: impl Iterator<Item = &'a CellValue>) -> bool {
    let mut prev: Option<&CellValue> = None;
    for key in keys.filter(|k| !matches!(k, CellValue::Empty)) {
        if let Some(p) = prev
            && compare_cells(p, key).is_some_and(|o| o.is_gt())
        {
            return false;
        }
        prev = Some(key);
    }
    true
}

/// Ordering between two cells: numeric when both coerce to numbers, otherwise a
/// case-insensitive lexical comparison.
pub(crate) fn compare_cells(a: &CellValue, b: &CellValue) -> Option<std::cmp::Ordering> {
    match (a.as_number(), b.as_number()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y),
        _ => Some(crate::logic::formula::text::fold_cmp(
            &a.to_display(),
            &b.to_display(),
        )),
    }
}

/// DATE(year, month, day) -> serial number. Two-digit-style years (0..1899)
/// are offset by 1900, matching Excel.
pub(crate) fn date(args: &[CellValue]) -> CellValue {
    if args.len() < 3 {
        return CellValue::Error(FormulaError::NaError);
    }
    let (y, m, d) = match (
        arg(args, Pos::<Arg>::new(0)).as_number(),
        arg(args, Pos::<Arg>::new(1)).as_number(),
        arg(args, Pos::<Arg>::new(2)).as_number(),
    ) {
        (Ok(y), Ok(m), Ok(d)) if [y, m, d].into_iter().all(counts_on) => {
            (y as i64, m as i64, d as i64)
        }
        (Ok(_), Ok(_), Ok(_)) => return CellValue::Error(FormulaError::NumError),
        _ => return CellValue::Error(FormulaError::TypeError),
    };
    let year = if (0..1900).contains(&y) { y + 1900 } else { y };
    // A month past either end of the year carries into it (Excel allows it).
    let serial = DateParts::of_months(
        Year::new(year),
        TimeSpan::<Months>::new(m - 1),
        DayOfMonth::new(d),
    )
    .serial();
    dated(serial)
}

/// Whether the calendar counts `n` years, months or days on without an
/// overflow (`TRAME-380`). No date of a sheet is this far from another.
pub(super) fn counts_on(n: f64) -> bool {
    n.abs() <= 1e7
}

/// The day a date function computed, or `#NUM!` outside the years a sheet
/// names (`TRAME-380`).
pub(super) fn dated(day: Instant<SheetDay>) -> CellValue {
    let serial = day.get() as f64;
    match DateParts::at(Instant::<SheetDateTime>::new(serial)) {
        Some(_) => CellValue::Number(serial),
        None => CellValue::Error(FormulaError::NumError),
    }
}

pub(crate) fn year(args: &[CellValue]) -> CellValue {
    date_part(args, |date| date.year.get())
}

pub(crate) fn month(args: &[CellValue]) -> CellValue {
    date_part(args, |date| i64::from(date.month.get()))
}

pub(crate) fn day(args: &[CellValue]) -> CellValue {
    date_part(args, |date| date.day.get())
}

pub(crate) fn date_part(args: &[CellValue], pick: fn(DateParts) -> i64) -> CellValue {
    if args.is_empty() {
        return CellValue::Error(FormulaError::NaError);
    }
    match arg(args, Pos::<Arg>::new(0)).as_number() {
        Ok(serial) => match DateParts::at(Instant::<SheetDateTime>::new(serial)) {
            Some(date) => CellValue::Number(pick(date) as f64),
            None => CellValue::Error(FormulaError::NumError),
        },
        Err(_) => CellValue::Error(FormulaError::TypeError),
    }
}

/// Flatten a value (a range read cell by cell) into a bounded text builder.
///
/// # Errors
///
/// [`TextTooLong`] once the text would pass its bound (`TRAME-313`).
pub(crate) fn push_display(
    value: &CellValue,
    out: &mut crate::logic::formula::text::BoundedText,
) -> Result<(), TextTooLong> {
    match value {
        CellValue::Range(r) => r.values.iter().try_for_each(|v| out.push(&v.to_display())),
        other => out.push(&other.to_display()),
    }
}

/// TRUNC(number, [digits]) -- truncate toward zero at `digits` decimals.
pub(crate) fn trunc(args: &[CellValue]) -> CellValue {
    let num = match first_num(args) {
        Some(n) => n,
        None => return CellValue::Error(FormulaError::TypeError),
    };
    let digits = if args.len() >= 2 {
        flatten_numeric(one(args, Pos::<Arg>::new(1)))
            .first()
            .copied()
            .unwrap_or(0.0) as i32
    } else {
        0
    };
    let factor = 10f64.powi(digits);
    CellValue::Number((num * factor).trunc() / factor)
}

/// SIGN(number) -- -1, 0 or 1.
pub(crate) fn sign(args: &[CellValue]) -> CellValue {
    match first_num(args) {
        Some(n) => CellValue::Number(if n > 0.0 {
            1.0
        } else if n < 0.0 {
            -1.0
        } else {
            0.0
        }),
        None => CellValue::Error(FormulaError::TypeError),
    }
}

/// SUMSQ(...) -- sum of the squares of all numeric arguments.
pub(crate) fn sumsq(args: &[CellValue]) -> CellValue {
    match flatten_total(args) {
        Ok(nums) => CellValue::Number(exact_sum(nums.iter().map(|n| n * n))),
        Err(err) => err,
    }
}

/// Apply a total `f64 -> f64` function to the single numeric argument.
pub(crate) fn unary_math(args: &[CellValue], f: fn(f64) -> f64) -> CellValue {
    match first_num(args) {
        Some(n) => CellValue::Number(f(n)),
        None => CellValue::Error(FormulaError::TypeError),
    }
}

/// Apply a logarithm to the single argument, rejecting non-positive inputs.
pub(crate) fn log_checked(args: &[CellValue], f: fn(f64) -> f64) -> CellValue {
    match first_num(args) {
        Some(n) if n > 0.0 => CellValue::Number(f(n)),
        Some(_) => CellValue::Error(FormulaError::NumError),
        None => CellValue::Error(FormulaError::TypeError),
    }
}

/// LOG(number, [base=10]).
pub(crate) fn log_fn(args: &[CellValue]) -> CellValue {
    let num = match first_num(args) {
        Some(n) if n > 0.0 => n,
        Some(_) => return CellValue::Error(FormulaError::NumError),
        None => return CellValue::Error(FormulaError::TypeError),
    };
    let base = if args.len() >= 2 {
        flatten_numeric(one(args, Pos::<Arg>::new(1)))
            .first()
            .copied()
            .unwrap_or(10.0)
    } else {
        10.0
    };
    if base <= 0.0 || base == 1.0 {
        return CellValue::Error(FormulaError::NumError);
    }
    CellValue::Number(num.log(base))
}

/// Build the `(values, criterion)` pairs of a `*IFS`-style argument tail.
/// Returns `None` when the tail is empty or has an odd length.
pub(crate) fn criteria_pairs(args: &[CellValue]) -> Option<Vec<(Vec<CellValue>, Criterion)>> {
    if args.is_empty() || !args.len().is_multiple_of(2) {
        return None;
    }
    Some(
        args.as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                (
                    range_cells(arg(c, Pos::<Arg>::new(0))).cloned().collect(),
                    Criterion::parse(arg(c, Pos::<Arg>::new(1))),
                )
            })
            .collect(),
    )
}

/// The value at place `at` of `values`, `None` past their end.
fn value_at(values: &[CellValue], at: Pos<Value>) -> Option<&CellValue> {
    at.to_index().and_then(|i| values.get(i))
}

/// Positions where every criterion in `pairs` matches (ranges paired by index).
pub(crate) fn matching_indices(pairs: &[(Vec<CellValue>, Criterion)]) -> Vec<Pos<Value>> {
    let len = pairs.iter().map(|(v, _)| v.len()).min().unwrap_or(0);
    (0..len)
        .filter_map(Pos::<Value>::from_index)
        .filter(|&i| {
            pairs
                .iter()
                .all(|(vals, crit)| value_at(vals, i).is_some_and(|v| crit.matches(v)))
        })
        .collect()
}

/// The numbers of `src` at the places `idx`.
fn numbers_at(src: &[CellValue], idx: &[Pos<Value>]) -> Vec<f64> {
    idx.iter()
        .filter_map(|&i| value_at(src, i).and_then(|v| v.as_number().ok()))
        .collect()
}

/// Sum the numeric values of `src` at the given indices.
pub(crate) fn sum_at(src: &[CellValue], idx: &[Pos<Value>]) -> f64 {
    exact_sum(numbers_at(src, idx))
}

/// AVERAGEIF(range, criterion, [average_range]).
pub(crate) fn averageif(args: &[CellValue]) -> CellValue {
    if args.len() < 2 {
        return CellValue::Error(FormulaError::NaError);
    }
    let crit = Criterion::parse(arg(args, Pos::<Arg>::new(1)));
    let test: Vec<CellValue> = range_cells(arg(args, Pos::<Arg>::new(0)))
        .cloned()
        .collect();
    let avg_src: Vec<CellValue> = match args.get(2) {
        Some(r) => range_cells(r).cloned().collect(),
        None => test.clone(),
    };
    let idx: Vec<Pos<Value>> = test
        .iter()
        .enumerate()
        .filter(|(_, v)| crit.matches(v))
        .filter_map(|(i, _)| Pos::<Value>::from_index(i))
        .collect();
    average_at(&avg_src, &idx)
}

/// AVERAGEIFS(average_range, criteria_range1, criteria1, ...).
pub(crate) fn averageifs(args: &[CellValue]) -> CellValue {
    if args.len() < 3 {
        return CellValue::Error(FormulaError::NaError);
    }
    let avg_src: Vec<CellValue> = range_cells(arg(args, Pos::<Arg>::new(0)))
        .cloned()
        .collect();
    let Some(pairs) = criteria_pairs(rest_from(args, Pos::<Arg>::new(1))) else {
        return CellValue::Error(FormulaError::NaError);
    };
    average_at(&avg_src, &matching_indices(&pairs))
}

/// Average the numeric values of `src` at the given indices (`#DIV/0!` if none).
pub(crate) fn average_at(src: &[CellValue], idx: &[Pos<Value>]) -> CellValue {
    let nums = numbers_at(src, idx);
    if nums.is_empty() {
        return CellValue::Error(FormulaError::DivisionByZero);
    }
    let count = nums.len() as f64;
    CellValue::Number(exact_sum(nums) / count)
}

/// SUMIFS(sum_range, criteria_range1, criteria1, ...).
pub(crate) fn sumifs(args: &[CellValue]) -> CellValue {
    if args.len() < 3 {
        return CellValue::Error(FormulaError::NaError);
    }
    let sum_src: Vec<CellValue> = range_cells(arg(args, Pos::<Arg>::new(0)))
        .cloned()
        .collect();
    let Some(pairs) = criteria_pairs(rest_from(args, Pos::<Arg>::new(1))) else {
        return CellValue::Error(FormulaError::NaError);
    };
    CellValue::Number(sum_at(&sum_src, &matching_indices(&pairs)))
}

/// COUNTIFS(criteria_range1, criteria1, ...).
pub(crate) fn countifs(args: &[CellValue]) -> CellValue {
    let Some(pairs) = criteria_pairs(args) else {
        return CellValue::Error(FormulaError::NaError);
    };
    CellValue::Number(matching_indices(&pairs).len() as f64)
}
