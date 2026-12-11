use super::*;

#[test]
fn libreoffice_formulas_read_as_the_text_excel_stores() {
    for (open, excel) in [
        ("of:=SUM([.B1:.C1])", "SUM(B1:C1)"),
        (
            "of:=IF([.B1]>1;\"big\";\"small\")",
            "IF(B1>1,\"big\",\"small\")",
        ),
        ("of:=[$Hidden.A1]*2", "Hidden!A1*2"),
        ("of:=[$'My Sheet'.$A$1]+[.A:.C]", "'My Sheet'!$A$1+A:C"),
        ("of:=SUM([$Jan.A1:$Mar.B2])", "SUM(Jan:Mar!A1:B2)"),
        (
            "of:=COM.MICROSOFT.IFS([.A1]>0;1;TRUE();0)",
            "_xlfn.IFS(A1>0,1,TRUE,0)",
        ),
        (
            "of:=LEGACY.CHIDIST(1;2)+FDIST(1;2;3)",
            "CHIDIST(1,2)+_xlfn.F.DIST(1,2,3)",
        ),
        (
            "of:=IFNA(1;2)+COM.MICROSOFT.CEILING(1)",
            "_xlfn.IFNA(1,2)+CEILING(1)",
        ),
        (
            "of:=_xlfn.xlookup(1)+_xlfn._xlws.filter(1)",
            "_xlfn.XLOOKUP(1)+_xlfn._xlws.FILTER(1)",
        ),
        ("of:=SUM({1;2|3;4})", "SUM({1,2;3,4})"),
        ("of:=[.#REF!]+[$#REF!.A1]", "#REF!+#REF!"),
        ("of:=[$'It''s'.A1]&\"[.x];\"", "'It''s'!A1&\"[.x];\""),
        ("of:=[$A1.B2]", "'A1'!B2"),
        ("msoxl:=Table1[Col]", "Table1[Col]"),
        ("of:=1E+3/#DIV/0!", "1E+3/#DIV/0!"),
    ] {
        assert_eq!(excel_of(open).as_deref(), Some(excel), "{open}");
    }
}

#[test]
fn a_formula_no_excel_text_spells_reads_as_none() {
    for open in [
        "of:=['file:///x.ods'#$Sheet1.A1]",
        "of:=SUM([.A1)",
        "of:=\"open",
        "of:=1}",
        "ooow:=x",
        "of:=",
    ] {
        assert_eq!(excel_of(open), None, "{open}");
    }
}

#[test]
fn an_excel_formula_survives_the_trip_through_openformula() {
    for excel in [
        "SUM(B1:C1)*2",
        "IF(B1>1,\"big\",\"small\")",
        "Hidden!A1*2+'My Sheet'!$B$2:C3",
        "_xlfn.IFS(A1>0,\"pos\",TRUE,\"neg\")",
        "_xlfn.CONCAT(\"a\",B2)&FALSE",
        "_xlfn.F.DIST(1,2,3,TRUE)+CHIDIST(1,2)+CEILING(2.5)",
        "_xlfn.XLOOKUP(1,A:A,B:B)+SUM(2:3)",
        "_xlfn._xlws.SORT(A1:A3)",
        "SUM({1,2;3,4})+10%",
        "A1&\"x;y\"",
        "IF(A1,#N/A,#DIV/0!)",
        "Table1[Amount]",
        "[1]Sheet1!A1",
        "SUM(Sheet1:Sheet3!A1)",
        "SUM( A1 , 2 )",
    ] {
        let attribute = attribute_of(excel);
        assert_eq!(excel_of(&attribute).as_deref(), Some(excel), "{attribute}");
    }
    assert_eq!(attribute_of("SUM(A1:B2)"), "of:=SUM([.A1:.B2])");
    assert_eq!(attribute_of("Table1[Amount]"), "msoxl:=Table1[Amount]");
    assert_eq!(
        attribute_of("_xlfn.IFS(A1,TRUE,1)"),
        "of:=COM.MICROSOFT.IFS([.A1];TRUE();1)"
    );
}
