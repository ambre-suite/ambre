use ambre_core::index::{Pos, Span};
use ambre_core::{
    Body, Char, FontFamily, FontSize, ParagraphLook, Rgba, RunLook, Strikethrough, Underline,
    Weight,
};

use super::*;
use crate::model::Item;
use crate::read::tests::{one_slide, one_slide_over, round_trip, sample, shapes_of};

fn letters(start: u32, end: u32) -> Span<Char> {
    Span::new(Pos::new(start), Pos::new(end))
}

fn item(kind: ListKind, level: u8) -> ListItem {
    ListItem {
        kind,
        level: Bounded::new(level).expect("a level"),
    }
}

/// `body` after a file, in the first shape of the sample deck.
fn through_a_file(body: &TextBody) -> TextBody {
    let mut deck = sample();
    let Some(Item::Shape(shape)) = deck.slides.first_mut().and_then(|s| s.items.first_mut()) else {
        panic!("the sample opens on a shape");
    };
    shape.text = Some(body.clone());
    let mut read = round_trip(&deck);
    match read.slides.remove(0).items.remove(0) {
        Item::Shape(shape) => shape.text.expect("the shape keeps its text"),
        other => panic!("the shape comes back: {other:?}"),
    }
}

fn plain(text: Body, align: TextAlign, anchor: CellVAlign) -> TextBody {
    TextBody {
        text,
        typeface: "Georgia".to_owned(),
        size: ambre_core::PrintLength::new(20.0),
        colour: Rgba::from_bits(0x1122_33FF),
        weight: Weight::Regular,
        slant: ambre_core::Slant::Upright,
        underline: Underline::Plain,
        strikethrough: Strikethrough::Plain,
        anchor,
        align,
        inset: ambre_core::PrintLength::new(7.2),
    }
}

/// Each field of a run leaves in the file and comes back, and so does a break
/// of a line inside a paragraph.
#[test]
fn the_runs_of_a_text_survive_the_file() {
    let mut text = Body::from("Red bold big\u{2028}struck\nplain Mono");
    text.restyle(letters(0, 3), |l| {
        l.ink = Some(Rgba::from_bits(0xFF00_00FF))
    });
    text.restyle(letters(2, 8), |l| l.weight = Some(Weight::Bold));
    text.restyle(letters(9, 12), |l| l.size = FontSize::new(32.0));
    // The break after a run belongs to it.
    text.restyle(letters(13, 20), |l| {
        l.strike = Some(Strikethrough::Struck);
        l.underline = Some(Underline::Underlined);
        l.slant = Some(ambre_core::Slant::Italic);
    });
    text.restyle(letters(26, 30), |l| {
        l.family = Some(FontFamily::Other("Courier New".to_owned()));
    });
    // The first run states the look of the text, so it opens plain.
    text.splice(letters(0, 0), "A ", RunLook::default());
    let text = plain(text, TextAlign::Left, CellVAlign::Top);
    assert_eq!(through_a_file(&text), text);
}

/// Each alignment and each place survives the file.
#[test]
fn the_alignments_and_the_place_of_a_text_survive_the_file() {
    for anchor in [CellVAlign::Top, CellVAlign::Middle, CellVAlign::Bottom] {
        let mut text = Body::from("one\ntwo\nthree\nfour");
        for (at, align) in [
            (4, TextAlign::Center),
            (8, TextAlign::Justify),
            (14, TextAlign::Left),
        ] {
            text.realign(letters(at, at), |p| p.align = Some(align));
        }
        let text = plain(text, TextAlign::Right, anchor);
        assert_eq!(through_a_file(&text), text);
    }
}

/// Each marker and each level of a list survives the file.
#[test]
fn the_lists_of_a_text_survive_the_file() {
    let kinds = [
        ListKind::Bullet,
        ListKind::Ordered(OrderedStyle::Decimal),
        ListKind::Ordered(OrderedStyle::LowerAlpha),
        ListKind::Ordered(OrderedStyle::UpperAlpha),
        ListKind::Ordered(OrderedStyle::LowerRoman),
        ListKind::Ordered(OrderedStyle::UpperRoman),
    ];
    let mut text = Body::from("a\nb\nc\nd\ne\nf\nend");
    for (i, kind) in (0u8..).zip(kinds) {
        let at = u32::from(i) * 2;
        text.realign(letters(at, at), |p| p.list = Some(item(kind, i)));
    }
    let text = plain(text, TextAlign::Left, CellVAlign::Top);
    assert_eq!(through_a_file(&text), text);
}

/// A slide of one text box whose body is `body`.
fn boxed(body: &str) -> (TextBody, usize) {
    let tree = format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"T\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\
         <p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"914400\" cy=\"914400\"/></a:xfrm>\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody>{body}</p:txBody></p:sp>"
    );
    let (mut shapes, report) = shapes_of(&one_slide(&tree, &[]));
    let lost = report
        .count(DeckConstruct::RichText, DeckOutcome::Approximated)
        .get();
    (
        shapes.remove(0).text.expect("the box holds text"),
        usize::try_from(lost).expect("a count"),
    )
}

/// A paragraph takes its marker from the list style of its level, and gives
/// it up where it says so. An item with no letter shows none.
#[test]
fn a_paragraph_takes_its_marker_and_its_look_from_the_chain() {
    let (text, lost) = boxed(
        "<a:bodyPr anchor=\"b\"><a:normAutofit fontScale=\"50000\"/></a:bodyPr><a:lstStyle>\
         <a:lvl1pPr algn=\"r\"><a:buChar char=\"-\"/><a:defRPr sz=\"4000\"/></a:lvl1pPr>\
         <a:lvl2pPr><a:buAutoNum type=\"alphaLcParenR\"/><a:defRPr sz=\"2000\" b=\"1\"/></a:lvl2pPr></a:lstStyle>\
         <a:p><a:r><a:t>top</a:t></a:r></a:p>\
         <a:p><a:pPr lvl=\"1\"/><a:r><a:t>in</a:t></a:r></a:p>\
         <a:p/>\
         <a:p><a:pPr algn=\"ctr\"><a:buNone/></a:pPr><a:r><a:t>end</a:t></a:r></a:p>",
    );
    assert_eq!(lost, 0);
    assert_eq!(text.text.text(), "top\nin\n\nend");
    assert_eq!(
        (text.align, text.anchor),
        (TextAlign::Right, CellVAlign::Bottom)
    );
    assert_eq!(text.size.get(), 20.0);
    let looks: Vec<ParagraphLook> = text.text.paragraphs().map(|(_, _, look)| look).collect();
    let look = |align, list| ParagraphLook { align, list };
    assert_eq!(
        looks,
        [
            look(None, Some(item(ListKind::Bullet, 0))),
            look(
                Some(TextAlign::Left),
                Some(item(ListKind::Ordered(OrderedStyle::LowerAlpha), 1))
            ),
            look(None, None),
            look(Some(TextAlign::Center), None),
        ]
    );
    let (inner, _) = text.text.run_at(Pos::new(4));
    assert_eq!(inner.weight, Some(Weight::Bold));
    assert_eq!(inner.size, FontSize::new(10.0));
}

/// The colour of the shape style comes before the default of the document,
/// and after a colour the shape writes itself. A style of no colour leaves
/// the default.
#[test]
fn the_colour_of_the_shape_style_comes_before_the_default_of_the_document() {
    let colour = |hex: &str| format!("<a:srgbClr val=\"{hex}\"/>");
    let fill = |hex: &str| format!("<a:solidFill>{}</a:solidFill>", colour(hex));
    let level = |hex: &str| {
        let look = fill(hex);
        format!("<a:lvl1pPr><a:defRPr sz=\"2400\">{look}</a:defRPr></a:lvl1pPr>")
    };
    let defaults = format!(
        "<p:defaultTextStyle>{}</p:defaultTextStyle>",
        level("000000")
    );
    let white = colour("FFFFFF");
    let run = format!("<a:rPr>{}</a:rPr>", fill("0000FF"));
    let list = format!("<a:lstStyle>{}</a:lstStyle>", level("FF0000"));
    for (style, own, run, read) in [
        (white.as_str(), "", "", 0xFFFF_FFFF),
        ("", "", "", 0x0000_00FF),
        (&white, list.as_str(), "", 0xFF00_00FF),
        (&white, "", run.as_str(), 0x0000_FFFF),
    ] {
        let tree = format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"T\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\
             <p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"914400\" cy=\"914400\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\
             <p:style><a:fontRef idx=\"minor\">{style}</a:fontRef></p:style>\
             <p:txBody><a:bodyPr/>{own}<a:p><a:r>{run}<a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"
        );
        let (mut shapes, _) = shapes_of(&one_slide_over(&defaults, &tree, &[]));
        let text = shapes.remove(0).text.expect("a text");
        let (look, _) = text.text.run_at(Pos::new(0));
        let ink = look.ink.unwrap_or(text.colour);
        assert_eq!(ink, Rgba::from_bits(read), "{style} {own} {run}");
        assert_eq!(text.size.get(), 24.0, "the default still gives the size");
    }
}

/// A look the deck has no field for is named, once a text.
#[test]
fn a_link_and_a_list_that_starts_past_one_are_named() {
    let paragraph = |props: &str, run: &str| {
        format!("<a:bodyPr/><a:p>{props}<a:r>{run}<a:t>x</a:t></a:r></a:p>")
    };
    for (props, run, lost) in [
        ("", "", 0),
        ("<a:pPr><a:buAutoNum type=\"arabicPeriod\"/></a:pPr>", "", 0),
        (
            "<a:pPr><a:buAutoNum type=\"arabicPeriod\" startAt=\"3\"/></a:pPr>",
            "",
            1,
        ),
        ("", "<a:rPr baseline=\"30000\"/>", 1),
        ("", "<a:rPr><a:hlinkClick r:id=\"rId9\"/></a:rPr>", 1),
    ] {
        assert_eq!(boxed(&paragraph(props, run)).1, lost, "{props} {run}");
    }
}
