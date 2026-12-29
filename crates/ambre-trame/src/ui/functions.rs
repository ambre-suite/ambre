//! The functions a formula can call, as a user reads them: the name the file
//! stores, the arguments, and one line (`TRAME-UI-057`).
//!
//! The first ones are the most used, and the others follow by name. A list of
//! completions keeps that order. The names are the ones the engine
//! dispatches, and a test holds the two together.

use ambre_commands::{TitleWords, words};

/// One function of a formula.
#[derive(Debug)]
pub struct Function {
    /// The name, in capitals. It is the same in every language.
    pub name: &'static str,
    /// The arguments: one in brackets can be left out, and `...` repeats the
    /// ones before it. `None` for a function that takes none.
    pub args: Option<TitleWords>,
    /// What it answers, in one line.
    pub line: TitleWords,
}

/// The name says which function it is.
impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Function {}

/// The table: a name, its arguments and its line.
macro_rules! functions {
    ($($name:literal, $args:expr, $line:expr;)*) => {
        &[$(Function {
            name: $name,
            args: $args,
            line: $line,
        }),*]
    };
}

/// Every function the engine answers.
pub static FUNCTIONS: &[Function] = functions! {
    "SUM", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "Adds the numbers.");
    "AVERAGE", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The mean of the numbers.");
    "IF", Some(words!(ctxt = "sheet function", "test, then, [else]")), words!(ctxt = "sheet function", "One value or the other.");
    "COUNT", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "How many cells hold a number.");
    "MAX", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The largest number.");
    "MIN", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The smallest number.");
    "ROUND", Some(words!(ctxt = "sheet function", "number, places")), words!(ctxt = "sheet function", "Rounds to a number of places.");
    "SUMIF", Some(words!(ctxt = "sheet function", "range, test, [values]")), words!(ctxt = "sheet function", "Adds the numbers that pass a test.");
    "SUMIFS", Some(words!(ctxt = "sheet function", "values, range, test, ...")), words!(ctxt = "sheet function", "Adds the numbers that pass every test.");
    "COUNTIF", Some(words!(ctxt = "sheet function", "range, test")), words!(ctxt = "sheet function", "How many cells pass a test.");
    "COUNTA", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "How many cells hold something.");
    "COUNTIFS", Some(words!(ctxt = "sheet function", "range, test, ...")), words!(ctxt = "sheet function", "How many rows pass every test.");
    "VLOOKUP", Some(words!(ctxt = "sheet function", "key, table, column, [near]")), words!(ctxt = "sheet function", "Finds a key in the first column and gives a cell of its row.");
    "INDEX", Some(words!(ctxt = "sheet function", "range, row, [column]")), words!(ctxt = "sheet function", "The cell at a row and a column of a range.");
    "MATCH", Some(words!(ctxt = "sheet function", "key, range, [order]")), words!(ctxt = "sheet function", "The place of a key in a range.");
    "IFERROR", Some(words!(ctxt = "sheet function", "value, instead")), words!(ctxt = "sheet function", "A value, or another one if it is an error.");
    "TODAY", None, words!(ctxt = "sheet function", "The date of the day.");
    "AND", Some(words!(ctxt = "sheet function", "tests, ...")), words!(ctxt = "sheet function", "True when every test is true.");
    "OR", Some(words!(ctxt = "sheet function", "tests, ...")), words!(ctxt = "sheet function", "True when one test is true.");
    "ABS", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "The number without its sign.");
    "AVERAGEIF", Some(words!(ctxt = "sheet function", "range, test, [values]")), words!(ctxt = "sheet function", "The mean of the numbers that pass a test.");
    "AVERAGEIFS", Some(words!(ctxt = "sheet function", "values, range, test, ...")), words!(ctxt = "sheet function", "The mean of the numbers that pass every test.");
    "CEILING", Some(words!(ctxt = "sheet function", "number, [step]")), words!(ctxt = "sheet function", "Rounds up to a multiple of a step.");
    "CHAR", Some(words!(ctxt = "sheet function", "code")), words!(ctxt = "sheet function", "The character of a code.");
    "CHOOSE", Some(words!(ctxt = "sheet function", "place, values, ...")), words!(ctxt = "sheet function", "The value at a place in a list.");
    "CODE", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "The code of the first character.");
    "COLUMN", Some(words!(ctxt = "sheet function", "[cell]")), words!(ctxt = "sheet function", "The number of a column.");
    "COLUMNS", Some(words!(ctxt = "sheet function", "range")), words!(ctxt = "sheet function", "How many columns a range has.");
    "CONCAT", Some(words!(ctxt = "sheet function", "texts, ...")), words!(ctxt = "sheet function", "Joins texts and ranges.");
    "CONCATENATE", Some(words!(ctxt = "sheet function", "texts, ...")), words!(ctxt = "sheet function", "Joins texts.");
    "COS", Some(words!(ctxt = "sheet function", "angle")), words!(ctxt = "sheet function", "The cosine of an angle in radians.");
    "COUNTBLANK", Some(words!(ctxt = "sheet function", "range")), words!(ctxt = "sheet function", "How many cells are empty.");
    "DATE", Some(words!(ctxt = "sheet function", "year, month, day")), words!(ctxt = "sheet function", "A date from its three parts.");
    "DAY", Some(words!(ctxt = "sheet function", "date")), words!(ctxt = "sheet function", "The day of a date.");
    "DEGREES", Some(words!(ctxt = "sheet function", "angle")), words!(ctxt = "sheet function", "Turns radians into degrees.");
    "EDATE", Some(words!(ctxt = "sheet function", "date, months")), words!(ctxt = "sheet function", "The same day, some months away.");
    "EOMONTH", Some(words!(ctxt = "sheet function", "date, months")), words!(ctxt = "sheet function", "The last day of a month, some months away.");
    "EXACT", Some(words!(ctxt = "sheet function", "text, other")), words!(ctxt = "sheet function", "True when two texts are the same, capitals included.");
    "EXP", Some(words!(ctxt = "sheet function", "power")), words!(ctxt = "sheet function", "The number e raised to a power.");
    "FALSE", None, words!(ctxt = "sheet function", "The value false.");
    "FIND", Some(words!(ctxt = "sheet function", "find, text, [start]")), words!(ctxt = "sheet function", "The place of a text inside another, capitals included.");
    "FLOOR", Some(words!(ctxt = "sheet function", "number, [step]")), words!(ctxt = "sheet function", "Rounds down to a multiple of a step.");
    "FV", Some(words!(ctxt = "sheet function", "rate, periods, payment, [present], [type]")), words!(ctxt = "sheet function", "The future value of regular payments.");
    "HLOOKUP", Some(words!(ctxt = "sheet function", "key, table, row, [near]")), words!(ctxt = "sheet function", "Finds a key in the first row and gives a cell of its column.");
    "HOUR", Some(words!(ctxt = "sheet function", "time")), words!(ctxt = "sheet function", "The hour of a time.");
    "IFNA", Some(words!(ctxt = "sheet function", "value, instead")), words!(ctxt = "sheet function", "A value, or another one if it is #N/A.");
    "IFS", Some(words!(ctxt = "sheet function", "test, value, ...")), words!(ctxt = "sheet function", "The value of the first test that is true.");
    "INT", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "Rounds down to a whole number.");
    "IRR", Some(words!(ctxt = "sheet function", "values, [guess]")), words!(ctxt = "sheet function", "The rate of return of payments and receipts.");
    "ISBLANK", Some(words!(ctxt = "sheet function", "value")), words!(ctxt = "sheet function", "True when a cell is empty.");
    "ISERROR", Some(words!(ctxt = "sheet function", "value")), words!(ctxt = "sheet function", "True when a value is an error.");
    "ISEVEN", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "True when a number is even.");
    "ISNA", Some(words!(ctxt = "sheet function", "value")), words!(ctxt = "sheet function", "True when a value is #N/A.");
    "ISNUMBER", Some(words!(ctxt = "sheet function", "value")), words!(ctxt = "sheet function", "True when a value is a number.");
    "ISODD", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "True when a number is odd.");
    "ISTEXT", Some(words!(ctxt = "sheet function", "value")), words!(ctxt = "sheet function", "True when a value is a text.");
    "LARGE", Some(words!(ctxt = "sheet function", "range, place")), words!(ctxt = "sheet function", "The largest number at a place, such as the third.");
    "LEFT", Some(words!(ctxt = "sheet function", "text, [count]")), words!(ctxt = "sheet function", "The first characters of a text.");
    "LEN", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "How many characters a text has.");
    "LN", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "The natural logarithm.");
    "LOG", Some(words!(ctxt = "sheet function", "number, [base]")), words!(ctxt = "sheet function", "The logarithm in a base, 10 by default.");
    "LOG10", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "The logarithm in base 10.");
    "LOWER", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "A text in small letters.");
    "MEDIAN", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The number in the middle.");
    "MID", Some(words!(ctxt = "sheet function", "text, start, count")), words!(ctxt = "sheet function", "Some characters from the middle of a text.");
    "MINUTE", Some(words!(ctxt = "sheet function", "time")), words!(ctxt = "sheet function", "The minutes of a time.");
    "MOD", Some(words!(ctxt = "sheet function", "number, divisor")), words!(ctxt = "sheet function", "The rest of a division.");
    "MODE", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The number that comes most often.");
    "MONTH", Some(words!(ctxt = "sheet function", "date")), words!(ctxt = "sheet function", "The month of a date.");
    "NOT", Some(words!(ctxt = "sheet function", "test")), words!(ctxt = "sheet function", "The opposite of a test.");
    "NOW", None, words!(ctxt = "sheet function", "The date and the time of the moment.");
    "NPER", Some(words!(ctxt = "sheet function", "rate, payment, present, [future], [type]")), words!(ctxt = "sheet function", "How many payments a loan takes.");
    "NPV", Some(words!(ctxt = "sheet function", "rate, values, ...")), words!(ctxt = "sheet function", "The present value of payments and receipts.");
    "PI", None, words!(ctxt = "sheet function", "The number pi.");
    "PMT", Some(words!(ctxt = "sheet function", "rate, periods, present, [future], [type]")), words!(ctxt = "sheet function", "The payment of a loan for each period.");
    "POWER", Some(words!(ctxt = "sheet function", "number, power")), words!(ctxt = "sheet function", "A number raised to a power.");
    "PRODUCT", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "Multiplies the numbers.");
    "PROPER", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "A text with a capital to each word.");
    "PV", Some(words!(ctxt = "sheet function", "rate, periods, payment, [future], [type]")), words!(ctxt = "sheet function", "The present value of regular payments.");
    "RADIANS", Some(words!(ctxt = "sheet function", "angle")), words!(ctxt = "sheet function", "Turns degrees into radians.");
    "RANK", Some(words!(ctxt = "sheet function", "number, range, [order]")), words!(ctxt = "sheet function", "The rank of a number in a range.");
    "RATE", Some(words!(ctxt = "sheet function", "periods, payment, present, [future], [type], [guess]")), words!(ctxt = "sheet function", "The rate of a loan for each period.");
    "REPLACE", Some(words!(ctxt = "sheet function", "text, start, count, new")), words!(ctxt = "sheet function", "Replaces characters at a place.");
    "REPT", Some(words!(ctxt = "sheet function", "text, times")), words!(ctxt = "sheet function", "Repeats a text.");
    "RIGHT", Some(words!(ctxt = "sheet function", "text, [count]")), words!(ctxt = "sheet function", "The last characters of a text.");
    "ROUNDDOWN", Some(words!(ctxt = "sheet function", "number, places")), words!(ctxt = "sheet function", "Rounds toward zero.");
    "ROUNDUP", Some(words!(ctxt = "sheet function", "number, places")), words!(ctxt = "sheet function", "Rounds away from zero.");
    "ROW", Some(words!(ctxt = "sheet function", "[cell]")), words!(ctxt = "sheet function", "The number of a row.");
    "ROWS", Some(words!(ctxt = "sheet function", "range")), words!(ctxt = "sheet function", "How many rows a range has.");
    "SEARCH", Some(words!(ctxt = "sheet function", "find, text, [start]")), words!(ctxt = "sheet function", "The place of a text inside another.");
    "SECOND", Some(words!(ctxt = "sheet function", "time")), words!(ctxt = "sheet function", "The seconds of a time.");
    "SIGN", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "1, 0 or -1, after the sign of a number.");
    "SIN", Some(words!(ctxt = "sheet function", "angle")), words!(ctxt = "sheet function", "The sine of an angle in radians.");
    "SMALL", Some(words!(ctxt = "sheet function", "range, place")), words!(ctxt = "sheet function", "The smallest number at a place, such as the third.");
    "SQRT", Some(words!(ctxt = "sheet function", "number")), words!(ctxt = "sheet function", "The square root.");
    "STDEV", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The standard deviation of a sample.");
    "SUBSTITUTE", Some(words!(ctxt = "sheet function", "text, old, new, [which]")), words!(ctxt = "sheet function", "Replaces a text inside a text.");
    "SUBTOTAL", Some(words!(ctxt = "sheet function", "function, range, ...")), words!(ctxt = "sheet function", "A total that leaves out the rows a filter hides.");
    "SUMPRODUCT", Some(words!(ctxt = "sheet function", "ranges, ...")), words!(ctxt = "sheet function", "Multiplies ranges cell by cell, then adds.");
    "SUMSQ", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "Adds the squares of the numbers.");
    "SWITCH", Some(words!(ctxt = "sheet function", "value, case, result, ...")), words!(ctxt = "sheet function", "The result of the case a value equals.");
    "TAN", Some(words!(ctxt = "sheet function", "angle")), words!(ctxt = "sheet function", "The tangent of an angle in radians.");
    "TEXT", Some(words!(ctxt = "sheet function", "value, format")), words!(ctxt = "sheet function", "A number written with a format.");
    "TEXTJOIN", Some(words!(ctxt = "sheet function", "separator, skip, texts, ...")), words!(ctxt = "sheet function", "Joins texts with a separator.");
    "TIME", Some(words!(ctxt = "sheet function", "hour, minute, second")), words!(ctxt = "sheet function", "A time from its three parts.");
    "TRIM", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "Removes the spaces that are too many.");
    "TRUE", None, words!(ctxt = "sheet function", "The value true.");
    "TRUNC", Some(words!(ctxt = "sheet function", "number, [places]")), words!(ctxt = "sheet function", "Cuts the decimals.");
    "UPPER", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "A text in capitals.");
    "VALUE", Some(words!(ctxt = "sheet function", "text")), words!(ctxt = "sheet function", "The number a text holds.");
    "VAR", Some(words!(ctxt = "sheet function", "values, ...")), words!(ctxt = "sheet function", "The variance of a sample.");
    "WEEKDAY", Some(words!(ctxt = "sheet function", "date, [first]")), words!(ctxt = "sheet function", "The place of a day in its week.");
    "XOR", Some(words!(ctxt = "sheet function", "tests, ...")), words!(ctxt = "sheet function", "True when an odd number of tests are true.");
    "YEAR", Some(words!(ctxt = "sheet function", "date")), words!(ctxt = "sheet function", "The year of a date.");
};

/// The function `name` names, whatever its capitals.
#[must_use]
pub fn function_named(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|f| f.name.eq_ignore_ascii_case(name))
}
