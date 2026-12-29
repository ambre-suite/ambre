//! The formatting of a text under edit, driven through the view.

use super::*;
use crate::message::{Body, DisplayGeom, ListKind, TextEdit};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, OrderedStyle, TextAlign, Weight};

/// The body a bold middle and a right-aligned list give.
fn dressed() -> Body {
    let letters = |from, to| Span::new(Pos::<Char>::from_usize(from), Pos::<Char>::from_usize(to));
    let mut body = Body::from("one two\nmilk");
    body.restyle(letters(4, 7), |look| {
        look.weight = Some(Weight::Bold);
        look.ink = Some(Rgba::from_channels(200, 0, 0, 255));
    });
    body.realign(letters(0, 0), |look| look.align = Some(TextAlign::Right));
    body.realign(letters(8, 8), |look| {
        TextEdit::List(Some(ListKind::Ordered(OrderedStyle::Decimal))).on_paragraph(look);
    });
    body
}

/// A rig that shows one shape holding `body`, with its editor open.
fn editing_rig(body: Body) -> Rig {
    let mut rig = Rig::new();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect(body);
    rig.show(vec![DisplayNode::Element(shape)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.paint();
    rig.sent();
    rig
}

/// Answer the request the view sends for the data of its selection.
fn select(rig: &mut Rig, element: DisplayElement) {
    rig.answer(ToileEvent::SelectionData {
        elements: vec![element],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
}

/// What the close writes as the new body.
fn closed(rig: &mut Rig) -> Option<Body> {
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.sent().into_iter().find_map(|command| match command {
        ToileCommand::SetText { text, .. } => Some(text),
        _ => None,
    })
}

/// `TOILE-UI-501`: a text with looks, an alignment and a list is drawn under
/// edit where the board draws it, markers included.
#[test]
fn a_dressed_body_does_not_move_when_its_editor_opens() {
    let mut rig = Rig::new();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect(dressed());
    rig.show(vec![DisplayNode::Element(shape)]);
    let mut committed = glyph_runs(&rig.paint());
    assert!(
        committed.len() >= 4,
        "three runs and a marker: {committed:?}"
    );
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("r")));
    let mut edited = glyph_runs(&rig.paint());
    assert_eq!(edited.len(), committed.len());
    committed.sort_unstable();
    edited.sort_unstable();
    for (e, c) in edited.iter().zip(&committed) {
        assert!(
            e.iter().zip(c).all(|(a, b)| (a - b).abs() <= 500),
            "a run moved under edit: {e:?} against {c:?}"
        );
    }
}

/// `TOILE-UI-065`: a chord on a selection dresses that selection alone, and
/// the close writes it. An editor closed with no change writes nothing.
#[test]
fn a_chord_makes_the_selected_letters_bold() {
    let mut rig = editing_rig("one two".into());
    rig.key(Key::End, ModifierKeys::NONE);
    for _ in 0..3 {
        rig.key(Key::ArrowLeft, ModifierKeys::SHIFT);
    }
    assert!(rig.key(Key::Char(KeyChar::B), ModifierKeys::PRIMARY));
    rig.paint();
    let body = closed(&mut rig).expect("a change of look is a change");
    let bold: Vec<_> = body
        .runs()
        .map(|(span, look)| (span.start.to_usize(), span.end.to_usize(), look.weight))
        .collect();
    assert_eq!(bold, [(4, 7, Some(Weight::Bold))]);
    assert_eq!(closed(&mut editing_rig(body)), None);
}

/// `TOILE-UI-065`: the strikethrough has its chord, and the cut keeps its own.
#[test]
fn the_strike_chord_strikes_the_selected_letters() {
    let mut rig = editing_rig("one".into());
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    assert!(rig.key(
        Key::Char(KeyChar::X),
        ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT)
    ));
    assert!(!rig.key(Key::Char(KeyChar::X), ModifierKeys::PRIMARY));
    rig.paint();
    let body = closed(&mut rig).expect("a change of look is a change");
    let struck: Vec<_> = body.runs().map(|(_, look)| look.strike).collect();
    assert_eq!(struck, [Some(ambre_core::Strikethrough::Struck)]);
}

/// The chord again takes the look off, and a chord with nothing selected
/// dresses what is typed next.
#[test]
fn a_chord_is_a_switch() {
    let mut rig = editing_rig("one".into());
    for _ in 0..2 {
        rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
        rig.key(Key::Char(KeyChar::I), ModifierKeys::PRIMARY);
        rig.paint();
    }
    rig.key(Key::End, ModifierKeys::NONE);
    rig.key(Key::Char(KeyChar::U), ModifierKeys::PRIMARY);
    rig.type_text("!");
    rig.paint();
    let body = closed(&mut rig).expect("a letter came");
    let runs: Vec<_> = body.runs().map(|(span, _)| span.start.to_usize()).collect();
    assert_eq!((body.text(), runs.as_slice()), ("one!", [3].as_slice()));
}

/// `TOILE-UI-507`: a marker typed at the start of a text makes a list, and
/// `Tab` moves the level. `Enter` goes on with the list, and `Enter` again on
/// the empty item steps out of it.
#[test]
fn a_list_is_typed_from_the_keyboard() {
    let mut rig = editing_rig(Body::default());
    rig.type_text("-");
    rig.type_text(" ");
    rig.type_text("milk");
    rig.paint();
    assert!(rig.key(Key::Tab, ModifierKeys::NONE));
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.type_text("eggs");
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.type_text("done");
    rig.paint();
    let body = closed(&mut rig).expect("a text came");
    let read: Vec<_> = body
        .paragraphs()
        .map(|(_, text, look)| (text, look.list.map(|item| item.level.get())))
        .collect();
    assert_eq!(read, [("milk", Some(1)), ("eggs", Some(1)), ("done", None)]);
}

/// `Tab` outside a list is left to the page.
#[test]
fn tab_outside_a_list_is_not_taken() {
    let mut rig = editing_rig("one".into());
    assert!(!rig.key(Key::Tab, ModifierKeys::NONE));
    let mut rig = editing_rig(dressed());
    assert!(rig.key(Key::Tab, ModifierKeys::SHIFT));
    rig.paint();
    let body = closed(&mut rig).expect("the item left its list");
    assert!(body.paragraphs().all(|(_, _, look)| look.list.is_none()));
}

/// `TOILE-UI-509`: a copy inside a text keeps the looks of its letters, and a
/// paste into another text lands them with the letters. A plain paste lands
/// the letters alone.
#[test]
fn a_copy_inside_a_text_pastes_with_its_looks() {
    let mut rig = editing_rig(dressed());
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.paint();
    let ambre_bus::CopyOutcome::Rich(blob) = rig.view.clipboard_write(ClipboardWrite::Copy) else {
        panic!("a formatted copy");
    };
    assert_eq!(blob.text, "one two\nmilk");
    assert!(blob.html.as_ref().is_some_and(|html| html.contains("<ol")));
    let blob = *blob;

    let mut rig = editing_rig("".into());
    rig.view.paste_clipboard(blob.clone(), PasteSource::Foreign);
    rig.paint();
    assert_eq!(closed(&mut rig), Some(dressed()));

    let mut rig = editing_rig("".into());
    let plain = ambre_bus::ClipboardBlob {
        form: ambre_core::PasteForm::Plain,
        ..blob
    };
    rig.view.paste_clipboard(plain, PasteSource::Foreign);
    rig.paint();
    assert_eq!(closed(&mut rig), Some("one two\nmilk".into()));
}

/// `TOILE-UI-509`: a word pasted into a paragraph takes its own looks there,
/// and leaves the look of the paragraph alone.
#[test]
fn a_word_pasted_into_a_paragraph_keeps_that_paragraph() {
    let mut word = Body::from("X");
    word.restyle(Span::new(Pos::new(0), Pos::new(1)), |look| {
        look.weight = Some(Weight::Bold);
    });
    let mut rig = editing_rig(dressed());
    rig.key(Key::Home, ModifierKeys::NONE);
    rig.view
        .paste_clipboard(crate::ui::text_clip::blob(word), PasteSource::Foreign);
    rig.paint();
    let after = closed(&mut rig).expect("a change");
    let items = |body: &Body| body.paragraphs().map(|(.., look)| look).collect::<Vec<_>>();
    assert_eq!(items(&after), items(&dressed()));
    let at = after.text().chars().position(|c| c == 'X').expect("pasted");
    let (look, end) = after.run_at(Pos::from_usize(at));
    assert_eq!(look.weight, Some(Weight::Bold));
    assert_eq!(end, Some(Pos::from_usize(at + 1)));
}

/// The clipboard of a page: its plain text, and HTML.
fn page(text: &str) -> ambre_bus::ClipboardBlob {
    ambre_bus::ClipboardBlob {
        text: text.to_owned(),
        html: Some("<p>any</p>".to_owned()),
        ..ambre_bus::ClipboardBlob::default()
    }
}

/// The token of the read the last paste asked for.
fn asked(rig: &mut Rig) -> ambre_bus::Token<crate::message::TextPaste> {
    rig.sent()
        .into_iter()
        .find_map(|command| match command {
            ToileCommand::ReadPastedText { token, .. } => Some(token),
            _ => None,
        })
        .expect("the HTML goes to be read")
}

/// `TOILE-UI-510`: a page pasted into a text shows its letters at once. Its
/// looks land on those letters when they are read, wherever typing moved
/// them.
#[test]
fn the_looks_of_a_page_land_on_the_letters_already_pasted() {
    let mut rig = editing_rig("".into());
    rig.view
        .paste_clipboard(page("one two\nmilk"), PasteSource::Foreign);
    rig.paint();
    let token = asked(&mut rig);
    rig.type_text("!");
    rig.paint();
    rig.answer(ToileEvent::PastedText(token, dressed()));
    rig.paint();
    let after = closed(&mut rig).expect("a change");
    assert_eq!(after.text(), "one two\nmilk!");
    let letters = Span::new(Pos::new(0), Pos::new(12));
    assert_eq!(after.slice(letters), dressed());
}

/// `TOILE-UI-510`: a word processor spells its bullets out in the plain text.
/// The read of the HTML replaces them.
#[test]
fn a_spelled_out_bullet_leaves_when_its_item_is_read() {
    let mut rig = editing_rig("".into());
    rig.view
        .paste_clipboard(page("one two\n1.\tmilk"), PasteSource::Foreign);
    rig.paint();
    let token = asked(&mut rig);
    rig.answer(ToileEvent::PastedText(token, dressed()));
    rig.paint();
    assert_eq!(closed(&mut rig), Some(dressed()));
}

/// `TOILE-UI-511`: looks that come after the pasted letters changed land
/// nowhere, and no letter the user typed moves.
#[test]
fn looks_that_come_too_late_change_nothing() {
    let mut rig = editing_rig("".into());
    rig.view
        .paste_clipboard(page("one two\nmilk"), PasteSource::Foreign);
    rig.paint();
    let token = asked(&mut rig);
    rig.key(Key::Backspace, ModifierKeys::NONE);
    rig.paint();
    rig.answer(ToileEvent::PastedText(token, dressed()));
    rig.paint();
    assert_eq!(closed(&mut rig), Some("one two\nmil".into()));
}

/// What the view would publish to the panel and the bar.
fn model(rig: &Rig) -> crate::ui::style::StyleModel {
    rig.view.panel_model().expect("something is selected")
}

/// Press a text control of the panel or of the bar.
fn press(rig: &mut Rig, edit: TextEdit) {
    let edit = model(rig).text_look(edit);
    rig.view.apply_panel_edit(edit);
}

/// `TOILE-UI-513`: with a text under edit the panel shows its text section
/// alone, and reads the letters selected. A look some of them have is mixed.
#[test]
fn the_controls_follow_the_letters_under_edit() {
    use crate::ui::panel::{PanelKind, TEXT};
    let mut rig = editing_rig(dressed());
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.paint();
    let shown = model(&rig);
    let kind = PanelKind::of(Some(&shown));
    assert_eq!(kind, PanelKind::Text);
    assert_eq!(kind.sections(), [TEXT]);
    assert!(shown.mixed.bold.is_mixed() && shown.mixed.text_color.is_mixed());
    let text = shown.text.expect("a text is under edit");
    assert!(text.align.is_mixed() && text.list.is_mixed());

    // A caret between two plain letters of the first line.
    rig.key(Key::Home, ModifierKeys::NONE);
    rig.key(Key::ArrowUp, ModifierKeys::NONE);
    rig.key(Key::Home, ModifierKeys::NONE);
    rig.paint();
    let shown = model(&rig);
    let text = shown.text.expect("a text is under edit");
    assert_eq!(shown.mixed, Default::default());
    assert_eq!(text.align.uniform(), Some(TextAlign::Right));
    assert_eq!(text.selected(), None);

    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect(dressed());
    select(&mut rig, shape);
    assert_eq!(PanelKind::of(Some(&model(&rig))), PanelKind::Placed);
}

/// `TOILE-UI-514`: under edit a control writes the letters selected and
/// sends nothing before the close. A mixed switch goes on for all of them.
/// The model the panel reads follows the press.
#[test]
fn a_control_dresses_the_letters_selected_under_edit() {
    let mut rig = editing_rig(dressed());
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.key(Key::Char(KeyChar::B), ModifierKeys::PRIMARY);
    press(
        &mut rig,
        TextEdit::Strike(ambre_core::Strikethrough::Struck),
    );
    press(&mut rig, TextEdit::List(Some(ListKind::Bullet)));
    press(&mut rig, TextEdit::Align(TextAlign::Justify));
    rig.paint();
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::FormatText { .. })),
        "the close writes the text"
    );
    let shown = model(&rig);
    assert!(shown.base.font.weight.is_bold() && !shown.mixed.bold.is_mixed());
    let text = shown.text.expect("a text is under edit");
    assert_eq!(text.list.uniform(), Some(Some(ListKind::Bullet)));
    assert_eq!(text.align.uniform(), Some(TextAlign::Justify));
    let body = closed(&mut rig).expect("the looks changed");
    assert!(
        body.lines()
            .iter()
            .flat_map(|line| &line.pieces)
            .all(|(_, look)| look.weight == Some(Weight::Bold)
                && look.strike == Some(ambre_core::Strikethrough::Struck))
    );
    assert_eq!(body.text(), "one two\nmilk");
}

/// `TOILE-UI-608`: under edit, two presses between two paints give back what
/// was there: twice the button, then the chord and the button.
#[test]
fn two_presses_under_edit_undo_each_other() {
    let bold = TextEdit::Weight(Weight::Bold);
    let mut rig = editing_rig("one".into());
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.paint();
    let button = |rig: &mut Rig| {
        let edit = model(rig).text_switch(bold.clone());
        rig.view.apply_panel_edit(edit);
    };
    let is_bold = |rig: &Rig| model(rig).base.font.weight.is_bold();
    button(&mut rig);
    button(&mut rig);
    rig.paint();
    assert!(!is_bold(&rig));
    rig.key(Key::Char(KeyChar::B), ModifierKeys::PRIMARY);
    button(&mut rig);
    rig.paint();
    assert!(!is_bold(&rig));
    button(&mut rig);
    rig.paint();
    assert!(is_bold(&rig));
}

/// `TOILE-UI-514`: the place in height belongs to the element, so under edit
/// it is one command on it, and the editor stays open.
#[test]
fn the_place_of_a_text_under_edit_is_one_command() {
    let mut rig = editing_rig("one".into());
    let bottom = TextEdit::Place(ambre_core::cell::CellVAlign::Bottom);
    press(&mut rig, bottom.clone());
    let sent = rig.sent();
    assert!(
        matches!(sent.as_slice(), [ToileCommand::FormatText { ids, edit }]
            if *ids == [eid("r")] && *edit == bottom),
        "{sent:?}"
    );
    assert_eq!(editing(&rig), Some(eid("r")));
}

/// `TOILE-UI-514`: with no editor a control writes the whole text of each
/// element selected, in one command, and keeps the selection.
#[test]
fn a_control_dresses_each_whole_text_selected() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.selection = vec![eid("a"), eid("b")];
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A), sticky("b", B)],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.sent();
    press(&mut rig, TextEdit::Weight(Weight::Bold));
    let sent = rig.sent();
    assert!(
        matches!(sent.as_slice(), [ToileCommand::FormatText { ids, .. }]
            if *ids == [eid("a"), eid("b")]),
        "{sent:?}"
    );
    rig.view.selection.clear();
    assert!(rig.view.panel_model().is_none(), "nothing to write to");
}

/// `TOILE-UI-540`: a look made on the letters under edit reaches them alone.
/// Once the editor closed it reaches nothing, not the whole text.
#[test]
fn a_look_of_letters_ends_with_their_editor() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let bold = TextEdit::Weight(Weight::Bold);
    let held = crate::ui::style::Styled::Letters(eid("a"));
    let edit = crate::ui::panel::PanelEdit::Text(held, bold);
    rig.view.selection = vec![eid("a")];
    rig.sent();
    rig.view.apply_panel_edit(edit);
    assert!(rig.sent().is_empty(), "no letters are under edit");
}

/// `TOILE-UI-516`: the bar stays over the text under edit, at the top of its
/// element. A caption has no look, so its editor shows none.
#[test]
fn the_bar_stands_over_a_text_under_edit() {
    let mut rig = Rig::new();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect("one".into());
    rig.show(vec![DisplayNode::Element(shape.clone())]);
    rig.click(50.0, 50.0);
    select(&mut rig, shape);
    let bar = |rig: &Rig| rig.view.float_bar_at(ambre_core::Point::default());
    let before = bar(&rig).expect("a selection shows its bar");
    rig.double_click(50.0, 50.0);
    rig.paint();
    assert_eq!(editing(&rig), Some(eid("r")));
    assert_eq!(bar(&rig).map(|bar| bar.at), Some(before.at));
}

/// `TOILE-UI-595`: Ctrl takes a word with Backspace and with Delete, and moves
/// by word. Option does on a Mac. The element stays, and at the start of an
/// item the key leaves the list, as Backspace does.
#[test]
fn ctrl_with_backspace_or_delete_erases_a_word_of_the_text() {
    use ambre_commands::{Keyboard, set_keyboard};
    for (keyboard, held) in [
        (Keyboard::Mac, ModifierKeys::ALT),
        (Keyboard::Other, ModifierKeys::PRIMARY),
    ] {
        set_keyboard(keyboard);
        let mut rig = editing_rig("one two three four".into());
        rig.key(Key::End, ModifierKeys::NONE);
        rig.key(Key::Backspace, held);
        rig.key(Key::ArrowLeft, held);
        rig.key(Key::ArrowLeft, held);
        rig.key(Key::Delete, held);
        rig.paint();
        assert_eq!(editing(&rig), Some(eid("r")), "the shape is still there");
        let body = closed(&mut rig).expect("the text changed");
        assert_eq!(body.text(), "one  three ", "{held:?}");
    }
    let mut rig = editing_rig(dressed());
    rig.key(Key::End, ModifierKeys::PRIMARY);
    for _ in 0..2 {
        rig.key(Key::Backspace, ModifierKeys::PRIMARY);
        rig.paint();
    }
    let body = closed(&mut rig).expect("the text changed");
    assert_eq!(body.text(), "one two\n");
    let last = body.paragraphs().last().expect("a paragraph");
    assert!(last.2.list.is_none(), "the item left its list");
}
