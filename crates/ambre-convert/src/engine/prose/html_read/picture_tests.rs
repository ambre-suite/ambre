use ambre_prose_form::clip::ClipItem;

use super::*;

/// The blocks of a paste of `html`, each table flattened: a text, or a picture
/// with its alternative text, its two sides and its file.
fn drawn(html: &str) -> Vec<String> {
    let blocks = crate::engine::prose::html_read::read(&crate::engine::html::read(html));
    blocks
        .into_iter()
        .flat_map(ClipItem::flattened)
        .map(|block| match block.kind {
            ClipKind::Picture(picture) => {
                let side = |side: Option<Px<Doc>>| {
                    side.map_or("-".to_owned(), |side| side.get().round().to_string())
                };
                let file = match &picture.file {
                    ClipFile::Missing => "missing".to_owned(),
                    ClipFile::TooLarge => "too large".to_owned(),
                    ClipFile::Whole(file) => format!("{:?}", file.as_bytes()),
                };
                let (width, height) = (side(picture.size.width), side(picture.size.height));
                format!("[{} {width}x{height} {file}]", picture.alt.as_str())
            }
            _ => block.runs.iter().map(|run| run.text.as_str()).collect(),
        })
        .collect()
}

/// `PROSE-UI-226`: a picture splits no paragraph. It lands before a text that
/// has not begun, and after any other, and its element adds no empty line.
#[test]
fn a_picture_lands_beside_the_paragraph_that_holds_it() {
    let html = "<p>one</p><p><span><img src='data:image/png;base64,AQID' alt=' a cat '></span></p>\
                <p>two <img src='DATA:image/png;base64,BAUG' width=30 height=20> three</p>\
                <p><img src='data:image/png;base64,Bw=='>four</p>five<br>\
                <img src='data:image/png;base64,Bw'><br>six";
    let expected = [
        "one",
        "[a cat -x- [1, 2, 3]]",
        "two three",
        "[ 30x20 [4, 5, 6]]",
        "[ -x- [7]]",
        "four",
        "five",
        "[ -x- [7]]",
        "six",
    ];
    assert_eq!(drawn(html), expected);
    let cell = "<table><tr><td><img src='data:image/png;base64,AQID'></td><td>b</td></tr></table>";
    assert_eq!(drawn(cell), ["[ -x- [1, 2, 3]]", "b"]);
}

/// `PROSE-UI-541`: a picture of another address holds no file, and neither
/// does data that is no base64. A picture of one pixel, or of no address,
/// reads as nothing.
#[test]
fn a_remote_picture_is_named_and_never_read() {
    let html = "<p>a<img src='https://example.org/a.png' alt=logo></p>\
                <img src='data:image/svg+xml,%3Csvg%3E'><img src='data:image/png;base64,!!'>\
                <img src='https://example.org/t.gif' width=1 height=1><img><img src=''>";
    let expected = [
        "a",
        "[logo -x- missing]",
        "[ -x- missing]",
        "[ -x- missing]",
    ];
    assert_eq!(drawn(html), expected);
}

/// `PROSE-UI-226`: a side in points, inches or pixels lands in pixels, the
/// style before the attribute. A share of the page is no size.
#[test]
fn a_picture_takes_the_size_its_page_states() {
    let img = |attrs: &str| drawn(&format!("<img src='https://a' {attrs}>")).join("");
    assert_eq!(
        img("style='width:75pt;height:auto' width=9"),
        "[ 100x- missing]"
    );
    assert_eq!(img("style='width:1in' height=50px"), "[ 96x50 missing]");
    assert_eq!(img("width='50%' style='height:2em'"), "[ -x- missing]");
}

/// `PROSE-UI-542`: the pictures Word names on the disk come from the RTF half,
/// in order, and only when both halves hold as many.
#[test]
fn the_rtf_half_gives_word_its_pictures() {
    let rtf = r"{\rtf1{\pict\pngblip 01}{\pict\wmetafile8 02}{\pict\jpegblip 03}}";
    let word = |images: usize| {
        let image = "<p><img src='file:///C:/tmp/clip.png'></p>".repeat(images);
        drawn(&format!(
            "<script type='text/rtf'>{rtf}</script><p>a</p>{image}"
        ))
    };
    assert_eq!(word(3), ["a", "[ -x- [1]]", "[ -x- missing]", "[ -x- [3]]"]);
    assert_eq!(word(2), ["a", "[ -x- missing]", "[ -x- missing]"]);
}

/// `PROSE-UI-543`: the files of one page are held to their bound together.
#[test]
fn the_files_of_a_page_share_a_bound() {
    let half = PASTED_FILES_MAX.to_usize() / 2 + 3;
    let data = "AAAA".repeat(half / 3);
    let drawn = drawn(&format!("<img src='data:image/png;base64,{data}'>").repeat(2));
    assert_eq!(drawn.len(), 2);
    assert!(drawn[0].len() > 100);
    assert_eq!(drawn[1], "[ -x- too large]");
}
