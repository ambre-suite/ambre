use super::super::parser::parse_formula;
use super::super::render::render;
use super::super::test_index::index_with;
use super::*;
use crate::logic::formula::identity;
use crate::logic::test_support::{at, rect};

/// The two sheets of the tests, each of 20 rows by 10 columns.
struct Book {
    one: Id<Sheet>,
    two: Id<Sheet>,
    index: SheetIndex,
}

impl Book {
    fn new() -> Self {
        Self {
            one: Id::<Sheet>::from_text("s1".to_owned()),
            two: Id::<Sheet>::from_text("s2".to_owned()),
            index: index_with(20, 10),
        }
    }

    /// `text`, as typed on `before` and read on `after`, once `from` of sheet
    /// one lands on `to_sheet` at `to`. `None` when the move leaves it.
    fn moved(
        &self,
        text: &str,
        (before, after): (&Id<Sheet>, &Id<Sheet>),
        from: CellRect,
        (to_sheet, to): (&Id<Sheet>, CellPos),
    ) -> Option<String> {
        let of = |q: Option<&SheetQualifier>| match q {
            None => Some((before, &self.index)),
            Some(SheetQualifier::Id(id)) if *id == self.one => Some((&self.one, &self.index)),
            Some(SheetQualifier::Id(id)) if *id == self.two => Some((&self.two, &self.index)),
            Some(_) => None,
        };
        let layout = |q: Option<&SheetQualifier>| of(q).map(|(_, index)| index);
        let stored = identity::bind(parse_formula(text).unwrap(), &layout);
        let by = Relocation {
            from_sheet: &self.one,
            from,
            to_sheet,
            to: from.extent().block_at(to),
            to_index: &self.index,
            closing: None,
        };
        let expr = relocate(stored, &by, Reader::cell(before, after), &of)?;
        Some(render(&identity::unbind(expr, &layout)))
    }

    /// [`moved`](Self::moved), for a formula of sheet one that stays there.
    fn read_after(&self, text: &str, from: CellRect, to: CellPos) -> String {
        self.moved(text, (&self.one, &self.one), from, (&self.one, to))
            .unwrap_or_else(|| text.to_owned())
    }
}

/// `TRAME-391`: a reference wholly in the block follows it, whatever its
/// anchors. One outside stays, and so does one that only touches the block.
#[test]
fn a_reference_into_the_block_follows_it() {
    let book = Book::new();
    // B2:C4 lands on E6: three columns right, four rows down.
    let shown = |text| book.read_after(text, rect(1, 1, 3, 2), at(5, 4));
    assert_eq!(shown("B2"), "E6");
    assert_eq!(shown("$B$2+B$3+$C4"), "$E$6+E$7+$F8");
    assert_eq!(shown("SUM(B2:C4)"), "SUM(E6:F8)");
    assert_eq!(shown("SUM($B2:B$3)"), "SUM($E6:E$7)");
    assert_eq!(shown("A1+D5+$A$9"), "A1+D5+$A$9");
    assert_eq!(shown("SUM(A1:D9)"), "SUM(A1:D9)");
    assert_eq!(shown("SUM(B:C)"), "SUM(B:C)");
}

/// `TRAME-384`: a reference wholly under the paste reads `#REF!`. A cell of
/// the block itself follows, though the paste lands on it.
#[test]
fn a_reference_the_paste_covers_breaks() {
    let book = Book::new();
    let shown = |text| book.read_after(text, rect(0, 0, 2, 0), at(1, 0));
    // A1:A3 lands on A2:A4.
    assert_eq!(shown("A4+1"), "#REF!+1");
    assert_eq!(shown("A1+A2+A3"), "A2+A3+A4");
    let shown = |text| book.read_after(text, rect(0, 0, 2, 0), at(0, 3));
    assert_eq!(shown("SUM(D1:D3)"), "SUM(#REF!)");
    assert_eq!(shown("$D$2"), "#REF!");
}

/// `TRAME-384`: a range one end of which moves along it follows that end, and
/// keeps every value it read. Any other part that moves leaves it.
#[test]
fn a_range_follows_the_end_that_moves_along_it() {
    let book = Book::new();
    // The last row of the range moves down, then up.
    assert_eq!(
        book.read_after("SUM(A1:A5)", rect(4, 0, 4, 0), at(8, 0)),
        "SUM(A1:A9)"
    );
    assert_eq!(
        book.read_after("SUM(A3:A5)", rect(4, 0, 4, 0), at(0, 0)),
        "SUM(A1:A4)"
    );
    // The first row moves up. It moves past the other end: the rest stays.
    assert_eq!(
        book.read_after("SUM($A$3:A5)", rect(2, 0, 2, 0), at(0, 0)),
        "SUM($A$1:A5)"
    );
    assert_eq!(
        book.read_after("SUM(A3:A5)", rect(2, 0, 2, 0), at(8, 0)),
        "SUM(A4:A9)"
    );
    // Along the columns.
    assert_eq!(
        book.read_after("SUM(A1:C2)", rect(0, 2, 1, 2), at(0, 5)),
        "SUM(A1:F2)"
    );
    for (from, to, why) in [
        (rect(2, 0, 2, 0), at(8, 0), "the middle"),
        (rect(4, 0, 4, 0), at(4, 3), "an end that leaves sideways"),
    ] {
        assert_eq!(
            book.read_after("SUM(A1:A5)", from, to),
            "SUM(A1:A5)",
            "{why}"
        );
    }
    assert_eq!(
        book.read_after("SUM(A1:B5)", rect(4, 0, 4, 0), at(8, 0)),
        "SUM(A1:B5)",
        "a part of the end"
    );
}

/// `TRAME-384`: a range one whole end of which goes under the paste loses that
/// end. One the paste crosses elsewhere stays.
#[test]
fn a_range_the_paste_covers_an_end_of_shrinks() {
    let book = Book::new();
    let cut = rect(0, 5, 1, 5);
    assert_eq!(book.read_after("SUM(A1:A5)", cut, at(3, 0)), "SUM(A1:A3)");
    assert_eq!(book.read_after("SUM(A2:A5)", cut, at(0, 0)), "SUM(A3:A5)");
    assert_eq!(book.read_after("SUM(A1:A5)", cut, at(1, 0)), "SUM(A1:A5)");
    assert_eq!(book.read_after("SUM(A1:B5)", cut, at(3, 0)), "SUM(A1:B5)");
}

/// `TRAME-391`: across two sheets, a reference takes the sheet it now reads,
/// and drops a qualifier it no longer needs.
#[test]
fn a_reference_crosses_to_the_sheet_the_block_lands_on() {
    let book = Book::new();
    let (one, two) = (&book.one, &book.two);
    let moved = |text, reader| book.moved(text, reader, rect(0, 0, 1, 0), (two, at(4, 4)));
    // A formula that stays, on each sheet.
    assert_eq!(moved("A1+C1", (one, one)).unwrap(), "#s2!E5+C1");
    assert_eq!(moved("#s1!A2*2", (two, two)).unwrap(), "E6*2");
    assert_eq!(moved("E5", (one, one)), None);
    assert_eq!(moved("E5+E4", (two, two)).unwrap(), "#REF!+E4");
    // A formula of the block: what it leaves behind takes its old sheet.
    assert_eq!(
        moved("A1+C1+SUM($C:$D)", (one, two)).unwrap(),
        "E5+#s1!C1+SUM(#s1!$C:$D)"
    );
    // A qualifier the user wrote stays while it is right.
    assert_eq!(moved("#s2!B2", (one, two)), None);
}

/// Whole columns follow a block that holds them whole, and no other.
#[test]
fn whole_columns_follow_whole_columns() {
    let book = Book::new();
    let whole = CellRect::spanning(at(0, 1), CellPos::new(crate::LAST_ROW, Pos::new(2)));
    assert_eq!(book.read_after("SUM(B:C)", whole, at(0, 5)), "SUM(F:G)");
    assert_eq!(book.read_after("SUM($B:$B)", whole, at(0, 5)), "SUM($F:$F)");
    assert_eq!(book.read_after("SUM(F:F)", whole, at(0, 5)), "SUM(#REF!)");
    assert_eq!(
        book.read_after("SUM(B:C)", rect(0, 1, 19, 2), at(0, 5)),
        "SUM(B:C)"
    );
}

/// The operand of a conditional format stands for every cell of the rule: a
/// relative axis follows only when each cell it reads moved.
#[test]
fn an_operand_follows_only_with_every_cell_it_serves() {
    let book = Book::new();
    let of = |q: Option<&SheetQualifier>| q.is_none().then_some((&book.one, &book.index));
    let layout = |q: Option<&SheetQualifier>| q.is_none().then_some(&book.index);
    let after = |text: &str, rows| {
        let from = rect(0, 0, 2, 0);
        let by = Relocation {
            from_sheet: &book.one,
            from,
            to_sheet: &book.one,
            to: rect(0, 4, 2, 4),
            to_index: &book.index,
            closing: None,
        };
        let reader = Reader {
            serves: MergeSpan::new(Len::new(rows), Len::ONE),
            ..Reader::cell(&book.one, &book.one)
        };
        let stored = identity::bind(parse_formula(text).unwrap(), &layout);
        relocate(stored, &by, reader, &of).map(|e| render(&identity::unbind(e, &layout)))
    };
    assert_eq!(after("A1>1", 3).unwrap(), "E1>1");
    assert_eq!(after("A1>1", 4), None, "the fourth cell stays behind");
    assert_eq!(after("A$1>1", 4).unwrap(), "E$1>1");
}
