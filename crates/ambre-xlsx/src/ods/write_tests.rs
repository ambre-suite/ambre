use super::*;

#[test]
fn a_space_a_reader_would_collapse_leaves_as_a_spaces_element() {
    let mut out = String::new();
    paragraphs(&mut out, " a  b c \tz\nnext\r");
    assert_eq!(
        out,
        "<text:p><text:s/>a<text:s text:c=\"2\"/>b c <text:tab/>z</text:p>\
         <text:p>next&#13;</text:p>"
    );
}
