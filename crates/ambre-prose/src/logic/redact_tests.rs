/// Whether the `Debug` form of `value` leaves out `secret`, and names
/// its length instead.
pub(crate) fn hides(value: &impl std::fmt::Debug, secret: &str) -> bool {
    let printed = format!("{value:?}");
    // A delimiter, or the start of the form, before the count keeps
    // `6 chars` from matching `16 chars`.
    let length = format!("{} chars", secret.chars().count());
    !printed.contains(secret)
        && (printed.starts_with(&length)
            || printed.contains(&format!("({length}"))
            || printed.contains(&format!(" {length}")))
}

#[test]
fn redacted_text_prints_its_length_alone() {
    let text = ambre_core::Redacted::new("secret");
    assert_eq!(format!("{text:?}"), "6 chars");
    assert!(hides(&text, "secret"));
}

#[test]
fn an_input_prints_its_text_by_length_alone() {
    use crate::ui::input::ProseInput;
    assert!(hides(&ProseInput::Text("typed".into()), "typed"));
    assert!(hides(&ProseInput::Compose("composed".into()), "composed"));
    assert!(hides(
        &ProseInput::ComposeEnd("committed".into()),
        "committed"
    ));
    let paste = ProseInput::Paste {
        text: "pasted".into(),
        html: Some("<b>marked</b>".into()),
        rich: None,
    };
    assert!(hides(&paste, "pasted") && hides(&paste, "<b>marked</b>"));
}

#[test]
fn a_run_of_the_form_prints_its_text_by_length_alone() {
    assert!(hides(
        &crate::logic::interop::IrRun::plain("imported"),
        "imported"
    ));
}

#[test]
fn a_block_of_the_form_prints_its_text_by_length_alone() {
    use crate::logic::interop::IrBlock;
    let code = IrBlock::CodeBlock {
        lang: ambre_core::Validated::<crate::message::CodeLang>::parse("privatelang").ok(),
        text: "let secret = 1;".into(),
    };
    assert!(hides(&code, "let secret = 1;"));
    // The language is a word the user typed after a fence.
    assert!(hides(&code, "privatelang"));
    let image = IrBlock::Image(Box::new(ambre_prose_form::IrImage {
        alt: ambre_core::Validated::new("a private photo"),
        caption: ambre_core::Validated::new("the private caption"),
        ..ambre_prose_form::IrImage::default()
    }));
    assert!(hides(&image, "a private photo"));
    assert!(hides(&image, "the private caption"));
}

#[test]
fn the_meta_of_the_form_prints_its_title_by_length_alone() {
    let meta = crate::logic::interop::IrMeta {
        title: Some("Quarterly plan".into()),
        ..crate::logic::interop::IrMeta::default()
    };
    assert!(hides(&meta, "Quarterly plan"));
}

#[test]
fn a_reply_intent_prints_its_text_by_length_alone() {
    let reply = crate::ui::annotate::AnnotationIntent::Reply {
        comment_id: ambre_core::Id::mint(),
        text: "my reply".into(),
    };
    assert!(hides(&reply, "my reply"));
}
