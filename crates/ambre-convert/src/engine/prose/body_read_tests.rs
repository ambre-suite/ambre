use super::*;
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, OrderedStyle};

/// What `html` reads into, as a body.
fn read(html: &str) -> Body {
    super::read(crate::engine::prose::html_read::read(
        &crate::engine::html::read(html),
    ))
}

fn at(from: usize, to: usize) -> Span<Char> {
    Span::new(Pos::from_usize(from), Pos::from_usize(to))
}

/// The blocks of a copied page land as paragraphs, with the
/// looks a body holds. What it cannot hold lands as its text.
#[test]
fn a_formatted_page_reads_into_runs_and_items() {
    let body = read(concat!(
        "<h2>Plan</h2><p>one <strong>two</strong> <em>three</em>",
        "<br><a href=\"https://example.com\">four</a></p>",
        "<ol type=\"a\"><li><span style=\"color:#c80000;font-size:20pt;",
        "font-family:'Georgia'\">five</span></li></ol>",
        "<ul><li><u>six</u><s>seven</s></li></ul><pre>a\nb</pre>",
    ));
    let mut expected = Body::from("Plan\none two three\nfour\nfive\nsixseven\na\nb");
    let mut set = |from, to, change: &dyn Fn(&mut RunLook)| {
        expected.restyle(at(from, to), change);
    };
    set(0, 4, &|look| look.weight = Some(Weight::Bold));
    set(9, 12, &|look| look.weight = Some(Weight::Bold));
    set(13, 18, &|look| look.slant = Some(Slant::Italic));
    set(24, 28, &|look| {
        look.ink = Some(Rgba::from_channels(200, 0, 0, 255));
        look.size = FontSize::new(20.0);
        look.family = Some(FontFamily::Other("Georgia".into()));
    });
    set(29, 32, &|look| look.underline = Some(Underline::Underlined));
    set(32, 37, &|look| look.strike = Some(Strikethrough::Struck));
    set(38, 41, &|look| look.family = Some(FontFamily::Mono));
    for (start, kind) in [
        (24, ListKind::Ordered(OrderedStyle::LowerAlpha)),
        (29, ListKind::Bullet),
    ] {
        expected.realign(at(start, start), |look| {
            look.list = Some(ListItem {
                kind,
                level: Bounded::MIN,
            });
        });
    }
    assert_eq!(body.text(), expected.text());
    assert_eq!(body, expected);
}

/// `TOILE-362`: a range of a sheet reads as one line per row. An empty cell
/// and a merged one keep their tab, and a cell of two lines stays in its row.
#[test]
fn a_row_of_a_sheet_reads_as_one_line() {
    let body = read(concat!(
        "<table><tr><td>name</td><td><b>price</b></td><td></td></tr>",
        "<tr><td colspan=2>total</td><td>1<br>2</td></tr></table>",
    ));
    assert_eq!(body.text(), "name\tprice\t\ntotal\t\t1 2");
    let bold: Vec<_> = body.runs().map(|(span, _)| span).collect();
    assert_eq!(bold, [at(5, 10)]);
}

/// `TOILE-362`: a page lays its text out in a table. A table of one column
/// and a row that holds a list keep each of their blocks.
#[test]
fn a_table_that_lays_a_page_out_keeps_its_paragraphs() {
    assert_eq!(
        read("<table><tr><td><p>one</p><p>two</p></td></tr></table>").text(),
        "one\ntwo"
    );
    let body = read("<table><tr><td><ul><li>a</li><li>b</li></ul></td><td>c</td></tr></table>");
    assert_eq!(body.text(), "a\nb\nc");
    assert_eq!(
        body.paragraphs()
            .filter(|(.., look)| look.list.is_some())
            .count(),
        2
    );
}
