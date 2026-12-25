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
