//! What two peers on one document have to agree on (`PROSE-109`, `PROSE-110`,
//! `PROSE-111`).
//!
//! The faces are the only input a document does not carry. Ambre ships its
//! own, so the base set is the same bytes everywhere and only script coverage
//! can differ. These hold the three consequences. A context holding extra
//! faces measures no differently. A measurement short of a face says so, and
//! a face that arrives throws the layout away.

use crate::message::BlockType;
use ambre_core::Count;
use ambre_draw::LazyFont;
use loro::LoroDoc;
use proptest::prelude::*;

use super::{Paginator, ShapedRuns};

/// Where the faces the application ships sit in the workspace.
const FONT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");

/// A document of one paragraph per entry.
fn document_of(paragraphs: &[String]) -> LoroDoc {
    let document = LoroDoc::new();
    for text in paragraphs {
        let Some(id) = crate::logic::document::create_block(&document, None, BlockType::Paragraph)
        else {
            break;
        };
        let body = crate::logic::document::get_block_text(&document, &id);
        let _ = body.insert(0, text);
    }
    document
}

/// A paginator whose measurer holds the base faces plus the named files.
fn paginator_with(files: &[&str]) -> Paginator {
    let mut paginator = super::shipped_paginator();
    for file in files {
        let Ok(bytes) = std::fs::read(format!("{FONT_DIR}{file}")) else {
            continue;
        };
        paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
            ambre_core::FontBytes,
        >::new(bytes)));
    }
    paginator
}

/// A latin paragraph, of a length the generator picks.
fn any_paragraph() -> impl Strategy<Value = String> {
    (1usize..30).prop_map(|words| {
        let mut text = String::new();
        for word in 0..words {
            text.push_str(&format!("word{word} "));
        }
        text
    })
}

proptest! {
    /// Two peers covering the same scripts break one document alike
    /// (`PROSE-109`).
    ///
    /// The second peer holds two faces the first does not, and the text
    /// asks for neither. A resolution that read the context would answer
    /// differently on the two, and the layouts would part.
    #[test]
    fn two_peers_covering_the_same_scripts_paginate_alike(
        paragraphs in proptest::collection::vec(any_paragraph(), 0..20)
    ) {
        let document = document_of(&paragraphs);
        let mut one = paginator_with(&[]);
        let mut other = paginator_with(&[
            "NotoSansArabic-Regular.ttf",
            "NotoSansDevanagari-Regular.ttf",
        ]);
        let roots = crate::logic::Roots::watch(&document);
        let here = one.full(&document, &roots).clone();
        let there = other.full(&document, &roots).clone();
        prop_assert_eq!(here.page_count, there.page_count);
        prop_assert_eq!(here.blocks, there.blocks);
    }
}

/// A document the base faces cover names no missing script (`PROSE-110`).
#[test]
fn a_latin_document_names_no_missing_script() {
    let document = document_of(&["a plain latin paragraph".to_owned()]);
    let mut paginator = paginator_with(&[]);
    let roots = crate::logic::Roots::watch(&document);
    assert!(paginator.full(&document, &roots).missing_scripts.is_empty());
}

/// A measurement short of a face says which script it was short of
/// (`PROSE-110`).
#[test]
fn a_script_with_no_face_is_named_in_the_layout() {
    let document = document_of(&["\u{4e00}\u{4e8c}\u{4e09}".repeat(40)]);
    let mut paginator = paginator_with(&[]);
    let roots = crate::logic::Roots::watch(&document);
    let layout = paginator.full(&document, &roots);
    assert!(layout.missing_scripts.contains(LazyFont::Cjk.as_set()));
}

/// A body set in the page serif names the face as missing until it
/// arrives. Its arrival lays every block out again on it
/// (`PROSE-UI-286`).
#[test]
fn the_page_serif_is_missing_until_it_arrives_then_lays_the_page_out_again() {
    let paragraphs: Vec<String> = (0..4)
        .map(|_| "Dear members, the autumn workshop showed it. ".repeat(6))
        .collect();
    let document = LoroDoc::new();
    crate::logic::document::seed(&document).expect("a seeded document");
    for text in &paragraphs {
        let id = crate::logic::document::create_block(&document, None, BlockType::Paragraph)
            .expect("a block");
        let _ = crate::logic::document::get_block_text(&document, &id).insert(0, text);
    }
    crate::logic::document::write_default_font(
        &document,
        &ambre_core::FontFamily::Other(ambre_draw::BundledFamily::PageSerif.face_name().to_owned()),
    )
    .expect("the body font is written");
    let mut paginator = Paginator::new();
    for file in [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "NotoSans-Italic.ttf",
        "NotoSans-BoldItalic.ttf",
    ] {
        let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a base face");
        paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
            ambre_core::FontBytes,
        >::new(bytes)));
    }
    let roots = crate::logic::Roots::watch(&document);
    let after_full = {
        let layout = paginator.full(&document, &roots);
        assert!(
            layout
                .missing_scripts
                .contains(LazyFont::PageSerif.as_set())
        );
        paginator.shaped()
    };
    for file in [
        "NotoSerif-Regular.ttf",
        "NotoSerif-Bold.ttf",
        "NotoSerif-Italic.ttf",
    ] {
        let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a page face");
        paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
            ambre_core::FontBytes,
        >::new(bytes)));
    }
    let layout = paginator.reflow(&document, &roots, &[]).clone();
    assert!(
        paginator.shaped().get() > after_full.get(),
        "the arrival re-shapes the page"
    );
    assert!(layout.missing_scripts.is_empty());
}

/// A body set in Georgia names Gelasio as missing until it arrives
/// (`CANVAS-103`). Its arrival lays every block out again on it.
#[test]
fn a_metric_face_is_missing_until_it_arrives_then_lays_the_page_out_again() {
    let paragraphs: Vec<String> = (0..4)
        .map(|_| "Dear members, the autumn workshop showed it. ".repeat(6))
        .collect();
    let document = LoroDoc::new();
    crate::logic::document::seed(&document).expect("a seeded document");
    for text in &paragraphs {
        let id = crate::logic::document::create_block(&document, None, BlockType::Paragraph)
            .expect("a block");
        let _ = crate::logic::document::get_block_text(&document, &id).insert(0, text);
    }
    crate::logic::document::write_default_font(
        &document,
        &ambre_core::FontFamily::from_label("Georgia"),
    )
    .expect("the body font is written");
    let face = LazyFont::Metric(
        ambre_core::MetricFace::Gelasio,
        ambre_draw::MetricStyle::Regular,
    );
    let mut paginator = Paginator::new();
    let register = |paginator: &mut Paginator, file: &str| {
        let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a shipped face");
        paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
            ambre_core::FontBytes,
        >::new(bytes)));
    };
    for file in ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"] {
        register(&mut paginator, file);
    }
    let roots = crate::logic::Roots::watch(&document);
    let after_full = {
        let layout = paginator.full(&document, &roots);
        assert!(layout.missing_scripts.contains(face.as_set()));
        paginator.shaped()
    };
    for url in face.asset_urls() {
        register(&mut paginator, url.as_str().trim_start_matches("/fonts/"));
    }
    let layout = paginator.reflow(&document, &roots, &[]).clone();
    assert!(
        paginator.shaped().get() > after_full.get(),
        "the arrival re-shapes the page"
    );
    assert!(layout.missing_scripts.is_empty());
}

/// A face that arrives after a layout was measured throws it away
/// (`PROSE-111`).
///
/// Every block of that script re-shapes, wherever it sits, so the reflow
/// takes the full path however little the edit named.
#[test]
fn a_face_that_arrives_forces_a_full_recomputation() {
    let paragraphs: Vec<String> = (0..6)
        .map(|_| "\u{4e00}\u{4e8c}\u{4e09}".repeat(40))
        .collect();
    let document = document_of(&paragraphs);
    let mut paginator = paginator_with(&[]);
    let roots = crate::logic::Roots::watch(&document);
    let after_full = {
        let layout = paginator.full(&document, &roots);
        assert!(layout.missing_scripts.contains(LazyFont::Cjk.as_set()));
        paginator.shaped()
    };
    let Ok(bytes) = std::fs::read(format!("{FONT_DIR}NotoSansSC-Regular.otf")) else {
        return;
    };
    paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
        ambre_core::FontBytes,
    >::new(bytes)));
    let layout = paginator.reflow(&document, &roots, &[]).clone();
    assert_eq!(
        paginator.shaped(),
        after_full.plus(Count::<ShapedRuns>::of(paragraphs.len()))
    );
    assert!(layout.missing_scripts.is_empty());
}
