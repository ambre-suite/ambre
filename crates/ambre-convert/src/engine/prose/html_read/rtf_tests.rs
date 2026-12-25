use super::*;

fn found(rtf: &str) -> Vec<Option<Vec<u8>>> {
    pictures(rtf)
        .into_iter()
        .map(|file| file.map(Payload::into_bytes))
        .collect()
}

/// `PROSE-UI-534`: Word writes each picture twice, in a form of today and in
/// one for an old reader. The first is read, in the order of the text, and the
/// identifier in its group is no byte of it.
#[test]
fn each_picture_of_an_rtf_text_is_read_once_in_order() {
    let rtf = r"{\rtf1\ansi a \{ brace
{\*\listpicture{\pict\pngblip 00}}
{\*\shppict{\pict{\*\picprop}\picw100\pngblip\bliptag-12{\*\blipuid 0123abcd}
0a0B
0c}}{\nonshppict{\pict\wmetafile8 ffff}}
text{\pict\jpegblip d8ff}
{\pict\wmetafile8 0102}}";
    let read = [Some(vec![10, 11, 12]), Some(vec![0xd8, 0xff]), None];
    assert_eq!(found(rtf), read);
}

/// `PROSE-UI-534`: a text cut anywhere reads to its end, and never panics.
#[test]
fn a_cut_rtf_text_reads_to_its_end() {
    let rtf = r"{\rtf1 é{\pict\pngblip 0a0b}\'e9}}}}\";
    for end in (0..=rtf.len()).filter(|end| rtf.is_char_boundary(*end)) {
        let _ = found(&rtf[..end]);
    }
    assert_eq!(found(rtf), [Some(vec![10, 11])]);
}
