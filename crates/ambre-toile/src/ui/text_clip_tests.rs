use super::*;
use ambre_core::index::{Pos, Span};
use ambre_core::{Bounded, Char, FontFamily, FontSize, ListItem, Rgba, Weight};

fn at(from: usize, to: usize) -> Span<Char> {
    Span::new(Pos::from_usize(from), Pos::from_usize(to))
}

/// The HTML nests a list for a level, states each look, and escapes what the
/// user typed and what a file named its font.
#[test]
fn the_html_nests_the_levels_and_holds_no_markup_of_the_text() {
    let mut body = Body::from("<b>&\none\ntwo\nend");
    body.restyle(at(0, 2), |look| {
        look.weight = Some(Weight::Bold);
        look.ink = Some(Rgba::from_channels(1, 2, 3, 255));
        look.size = FontSize::new(12.5);
        look.family = Some(FontFamily::Other("A\";x:'<i>".into()));
    });
    body.realign(at(0, 0), |look| look.align = Some(TextAlign::Center));
    for (start, level) in [(5, 0), (9, 1)] {
        body.realign(at(start, start), |look| {
            look.list = Some(ListItem {
                kind: ListKind::Ordered(OrderedStyle::LowerRoman),
                level: Bounded::new(level).expect("in range"),
            });
        });
    }
    assert_eq!(
        blob(body).html.as_deref(),
        Some(concat!(
            "<meta charset=\"utf-8\">",
            "<p style=\"text-align:center;\">",
            "<span style=\"font-weight:bold;color:#010203ff;font-size:12.5pt;",
            "font-family:'Ax:&lt;i&gt;';\">&lt;b</span>&gt;&amp;</p>",
            "<ol type=\"i\"><li>one</li><ol type=\"i\"><li>two</li></ol></ol>",
            "<p>end</p>",
        ))
    );
}

/// The own bytes give the body back, and the bytes of another kind of copy
/// give nothing.
#[test]
fn the_own_bytes_read_back_and_no_others_do() {
    let mut body = Body::from("one two");
    body.restyle(at(4, 7), |look| look.weight = Some(Weight::Bold));
    let kept = blob(body.clone());
    assert_eq!(super::body(&kept), Some(body));
    let other = ClipboardBlob {
        ambre: Some(Payload::new(b"APR1 of another kind".to_vec())),
        ..ClipboardBlob::default()
    };
    assert_eq!(super::body(&other), None);
}
