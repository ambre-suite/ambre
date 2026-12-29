//! The marks a number pattern is typed and read with
//! (`features/ambre-spec-trame-number-formats.md` section 2).
//!
//! A pattern is stored with `.` for the decimal mark and `,` for the group
//! one, whatever the locale. A person types and reads those of the document:
//! `# ##0,00` in a French one.

use ambre_client_core::{Grouping, NumberForms};

/// The decimal and the group marks of one locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternMarks {
    pub(crate) decimal: char,
    pub(crate) group: char,
}

impl Default for PatternMarks {
    /// The marks of the stored form.
    fn default() -> Self {
        Self {
            decimal: '.',
            group: ',',
        }
    }
}

/// Where the reading of a pattern stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// In the language of the pattern.
    Bare,
    /// In a quoted text.
    Quoted,
    /// Behind a backslash.
    Escaped,
}

impl PatternMarks {
    /// The marks of `forms`. The neutral forms group nothing on their own, and
    /// a pattern that asks for a group gets the comma it wrote.
    #[must_use]
    pub fn of(forms: &NumberForms) -> Self {
        // Five digits, which every locale groups whatever its minimum.
        let probe = forms.localize("10000.5", Grouping::Grouped);
        let mut marks = probe.chars().filter(|c| !c.is_ascii_digit());
        match (marks.next(), marks.next()) {
            (Some(group), Some(decimal)) => Self { decimal, group },
            (Some(decimal), None) => Self {
                decimal,
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    /// The stored form of `typed` (`TRAME-436`).
    ///
    /// A mark counts beside a digit place alone, so `dd.mm.yyyy` keeps its
    /// points. A `.` or a `,` that is no mark of the locale keeps its stored
    /// sense: a French user who types `0.00` means two places.
    #[must_use]
    pub fn stored(self, typed: &str) -> String {
        turned(typed, |c, before, after, out| {
            out.push(self.mark_at(c, before, after).unwrap_or(c));
        })
    }

    /// The pattern `stored` as a person reads it in the document.
    #[must_use]
    pub fn shown(self, stored: &str) -> String {
        turned(stored, |c, before, after, out| {
            let shown = match c {
                '.' if is_beside(before, after) => self.decimal,
                ',' if is_beside(before, after) => self.group,
                _ => c,
            };
            // A character of a file that would read back as a mark.
            if shown == c && !matches!(c, '.' | ',') && self.mark_at(c, before, after).is_some() {
                out.push('\\');
            }
            out.push(shown);
        })
    }

    /// The stored mark a typed `c` stands for, if it is one.
    fn mark_at(self, c: char, before: Option<char>, after: &[char]) -> Option<char> {
        let beside = is_beside(before, after);
        if c == self.decimal && beside {
            Some('.')
        } else if c == self.group && beside || self.is_typed_space(c, before, after) {
            Some(',')
        } else {
            None
        }
    }

    /// Whether `c` is the plain space a keyboard has, typed for a group mark
    /// that is a narrow one. It stands between two places and opens a group
    /// of three. The spaces of `00 00 00 00 00` print as they stand.
    fn is_typed_space(self, c: char, before: Option<char>, after: &[char]) -> bool {
        c == ' '
            && self.group.is_whitespace()
            && before.is_some_and(is_place)
            && after.iter().take_while(|c| is_place(**c)).count() == 3
    }
}

/// `pattern`, each bare character written by `turn`, which reads the one before
/// it and the ones after it. A quoted or an escaped one is copied.
fn turned(pattern: &str, turn: impl Fn(char, Option<char>, &[char], &mut String)) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut standing = Standing::Bare;
    let mut before = None;
    let mut out = String::with_capacity(pattern.len());
    for (at, &c) in chars.iter().enumerate() {
        let next = match (standing, c) {
            (Standing::Bare, '"') => Standing::Quoted,
            (Standing::Bare, '\\') => Standing::Escaped,
            (Standing::Quoted, '"') | (Standing::Escaped, _) => Standing::Bare,
            (same, _) => same,
        };
        if standing == Standing::Bare && next == Standing::Bare {
            turn(c, before, chars.get(at + 1..).unwrap_or_default(), &mut out);
            before = Some(c);
        } else {
            out.push(c);
            before = None;
        }
        standing = next;
    }
    out
}

/// Whether a digit place stands on one side.
fn is_beside(before: Option<char>, after: &[char]) -> bool {
    before.is_some_and(is_place) || after.first().is_some_and(|c| is_place(*c))
}

/// Whether `c` holds the place of a digit.
fn is_place(c: char) -> bool {
    matches!(c, '0' | '#')
}

#[cfg(test)]
#[path = "pattern_marks_tests.rs"]
mod tests;
