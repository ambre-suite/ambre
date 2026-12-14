//! The presentation part and the notes page of a slide.

use super::*;

/// The presentation part: the master, the notes master, the slides in play
/// order, and the two sizes.
pub(super) fn presentation_xml(
    deck: &Deck,
    master: &RelId,
    notes_master: Option<&RelId>,
    slides: &[RelId],
) -> Result<Payload<PartBytes>, PptxError> {
    let mut x = Xml::part();
    x.open(
        "p:presentation",
        &[
            ("xmlns:a", NS_A),
            ("xmlns:r", NS_R),
            ("xmlns:p", NS_P),
            ("saveSubsetFonts", "1"),
        ],
    );
    x.open("p:sldMasterIdLst", &[]);
    x.leaf(
        "p:sldMasterId",
        // A master id starts at 2^31; the static layout takes the next one.
        &[("id", "2147483648"), ("r:id", master.as_str())],
    );
    x.close("p:sldMasterIdLst");
    if let Some(notes) = notes_master {
        x.open("p:notesMasterIdLst", &[]);
        x.leaf("p:notesMasterId", &[("r:id", notes.as_str())]);
        x.close("p:notesMasterIdLst");
    }
    x.open("p:sldIdLst", &[]);
    for (index, rid) in slides.iter().enumerate() {
        // A slide id lies at 256 or above.
        let id = (256 + index).to_string();
        x.leaf("p:sldId", &[("id", &id), ("r:id", rid.as_str())]);
    }
    x.close("p:sldIdLst");
    x.leaf(
        "p:sldSz",
        &[
            ("cx", &emu(deck.size.width)),
            ("cy", &emu(deck.size.height)),
        ],
    );
    // The portrait letter page every notes page prints on.
    x.leaf("p:notesSz", &[("cx", "6858000"), ("cy", "9144000")]);
    x.close("p:presentation");
    x.finish()
        .map(Payload::new)
        .map_err(|e| PptxError::Xml(e.to_string()))
}

/// The notes page of a slide: the slide image and the notes, one paragraph
/// per line.
pub(super) fn notes_xml(notes: &str) -> Result<Payload<PartBytes>, PptxError> {
    let mut x = Xml::part();
    x.open(
        "p:notes",
        &[("xmlns:a", NS_A), ("xmlns:r", NS_R), ("xmlns:p", NS_P)],
    );
    x.open("p:cSld", &[]);
    open_tree(&mut x);
    x.open("p:sp", &[]);
    x.open("p:nvSpPr", &[]);
    x.leaf(
        "p:cNvPr",
        &[("id", "2"), ("name", "Slide Image Placeholder 1")],
    );
    x.open("p:cNvSpPr", &[]);
    x.leaf(
        "a:spLocks",
        &[("noGrp", "1"), ("noRot", "1"), ("noChangeAspect", "1")],
    );
    x.close("p:cNvSpPr");
    x.open("p:nvPr", &[]);
    x.leaf("p:ph", &[("type", "sldImg")]);
    x.close("p:nvPr");
    x.close("p:nvSpPr");
    x.leaf("p:spPr", &[]);
    x.close("p:sp");
    x.open("p:sp", &[]);
    x.open("p:nvSpPr", &[]);
    x.leaf("p:cNvPr", &[("id", "3"), ("name", "Notes Placeholder 2")]);
    x.open("p:cNvSpPr", &[]);
    x.leaf("a:spLocks", &[("noGrp", "1")]);
    x.close("p:cNvSpPr");
    x.open("p:nvPr", &[]);
    x.leaf("p:ph", &[("type", "body"), ("idx", "1")]);
    x.close("p:nvPr");
    x.close("p:nvSpPr");
    x.leaf("p:spPr", &[]);
    x.open("p:txBody", &[]);
    x.leaf("a:bodyPr", &[]);
    x.leaf("a:lstStyle", &[]);
    for line in notes.split('\n') {
        x.open("a:p", &[]);
        if line.is_empty() {
            x.leaf("a:endParaRPr", &[("lang", "en-US")]);
        } else {
            x.open("a:r", &[]);
            x.leaf("a:rPr", &[("lang", "en-US"), ("dirty", "0")]);
            x.open("a:t", &[]);
            x.text(line);
            x.close("a:t");
            x.close("a:r");
        }
        x.close("a:p");
    }
    x.close("p:txBody");
    x.close("p:sp");
    x.close("p:spTree");
    x.close("p:cSld");
    x.open("p:clrMapOvr", &[]);
    x.leaf("a:masterClrMapping", &[]);
    x.close("p:clrMapOvr");
    x.close("p:notes");
    x.finish()
        .map(Payload::new)
        .map_err(|e| PptxError::Xml(e.to_string()))
}
