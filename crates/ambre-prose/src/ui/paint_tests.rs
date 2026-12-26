use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use crate::message::HeadingLevel;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{PrintLength, Pt};

use ambre_core::Byte;
use ambre_core::id::{Id, User};
use ambre_core::{Count, Doc, Px, Surface, View};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{Color, DocumentWalk};

use super::{PagePalette, PageView, PageWalk};
use crate::logic::ProseState;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, BlockInit, CursorPosition, ProseCommand, RemoteCursor};
use crate::ui::cache::{Builds, RunCache, RunKey};
use crate::ui::state::ProseUiState;
use crate::ui::tests::{append, down, laid_out};
use crate::ui::{Highlight, HighlightKind};

fn palette() -> PagePalette {
    PagePalette {
        sheet: Color::from_rgba8(255, 255, 255, 255),
        rule: Color::from_rgba8(200, 200, 200, 255),
        sheet_border: Color::from_rgba8(190, 180, 170, 255),
        text: Color::from_rgba8(20, 20, 20, 255),
        accent: Color::from_rgba8(0, 90, 200, 255),
        warning: Color::from_rgba8(230, 160, 0, 255),
        success: Color::from_rgba8(0, 160, 60, 255),
        error: Color::from_rgba8(200, 30, 30, 255),
        muted: Color::from_rgba8(111, 103, 92, 255),
    }
}

fn view_of(state: &mut ProseState) -> ProseUiState {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    ui
}

fn paint(ui: &mut ProseUiState) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    ui.paint(&mut surface, &palette());
    surface
}

/// A glyph run is handed to the surface at its baseline, which sits
/// inside the line its fragment clips to. Handed the top of its line,
/// every glyph is drawn above the clip and only its descender shows.
#[test]
fn a_glyph_run_is_drawn_at_its_baseline_inside_its_clip() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    append(&mut state, BlockInit::Paragraph, "Hello world");
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    let mut clips = Vec::new();
    let mut runs = 0;
    for op in surface.ops() {
        match op {
            DrawOp::PushClip { rect } => clips.push(*rect),
            DrawOp::PopClip => {
                clips.pop();
            }
            DrawOp::Glyphs { transform, .. } => {
                let clip = clips.last().expect("a run is drawn inside its clip");
                let y = transform.translation().y;
                assert!(
                    clip.y0 < y && y < clip.y1,
                    "the baseline {y} lies inside the clip {clip:?}"
                );
                runs += 1;
            }
            _ => {}
        }
    }
    assert!(runs > 0, "the paragraph is drawn");
}

/// A page drawn by the screen's own walk and written as a PDF reads back
/// as its text (`PDF-005`). The paragraph is edited after its first
/// layout, so the walk draws lines of a run re-shaped in part. A
/// ligature and a combining mark ride along.
#[test]
fn a_page_written_to_pdf_reads_back_as_its_text() {
    use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
    let compact = |t: &str| t.split_whitespace().collect::<String>();
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let words = "The quick brown fox jumps over the lazy dog, then over another one. ";
    let text = format!("{} office cafe\u{301}", words.repeat(4));
    let block = append(&mut state, BlockInit::Paragraph, &text);
    let _ = state.shaped_layout();
    let inserted = "inserted ";
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(150),
        text: inserted.to_owned(),
    });
    let expected = format!("{}{inserted}{}", &text[..150], &text[150..]);
    let mut ui = view_of(&mut state);
    let mut document = PrintDocument::new(PrintPage {
        width: PrintLength::<Pt>::new(1200.0),
        height: PrintLength::<Pt>::new(4000.0),
    });
    let mut tables = RecorderTables::default();
    let mut recorder = ListRecorder::new(&mut document, &mut tables);
    ui.paint(&mut recorder, &palette());
    recorder.finish();
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let Ok(ambre_convert::Converted::File(bytes)) =
        converter.convert(&ambre_convert::Conversion::WritePdf { document })
    else {
        panic!("the page writes");
    };
    let read = pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads");
    assert!(
        compact(&read).contains(&compact(&expected)),
        "read back: {read:?}"
    );
}

/// `PDF-015`: a finished PDF reaches the host once, by name and bytes,
/// and the view asks nothing, keeps its selection and paints the same
/// operations.
#[test]
fn a_finished_pdf_is_handed_to_the_browser_and_nothing_else() {
    use ambre_bus::interop::{Direction, ExportedFile, FileFormat, InteropAnswer};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let block = append(&mut state, BlockInit::Paragraph, "a page to print");
    let mut ui = view_of(&mut state);
    ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(2),
        anchor: Some((block, Pos::<DocChar>::new(6))),
    });
    let _ = ui.window_request();
    let before = paint(&mut ui);
    let filename = ambre_client_core::ExportFilename::named(
        "document",
        ambre_client_core::ExportExtension::Pdf,
    );
    let bytes = ambre_core::Payload::<ambre_client_core::FileBytes>::new(b"%PDF-1.7".to_vec());
    ui.apply_event(&crate::message::ProseEvent::Interop(
        InteropAnswer::ExportReady {
            file: ExportedFile {
                filename: filename.clone(),
                media_type: ambre_core::MediaType::from("application/pdf"),
                data: bytes.clone(),
            },
            report: crate::message::ConversionReport::new(Direction::Export, FileFormat::Pdf),
        },
    ));
    let handed = ui.take_export().expect("the file waits for the host");
    assert_eq!((handed.filename, handed.bytes), (filename, bytes));
    assert_eq!(ui.take_export(), None, "the file is handed once");
    assert_eq!(ui.window_request(), None, "the handoff asked for a page");
    assert_eq!(
        ui.cursor.as_ref().and_then(|cursor| cursor.anchor),
        Some((block, Pos::<DocChar>::new(6)))
    );
    assert_eq!(paint(&mut ui).ops(), before.ops(), "the page changed");
}

fn sheets(surface: &RecordingSurface) -> usize {
    let sheet = palette().sheet;
    let count = surface.count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == sheet));
    count.get() as usize
}

/// The first block that carries text: the document opens on an empty one.
fn first_block(ui: &ProseUiState) -> BlockId {
    let block = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| !ui.shaped.blocks[&block.block_id].data().is_empty())
        .expect("a block with text");
    block_id(block.block_id)
}

/// The position of the first op matching `pred`.
fn first(surface: &RecordingSurface, pred: impl Fn(&DrawOp) -> bool) -> usize {
    surface
        .ops()
        .iter()
        .position(pred)
        .expect("the op was drawn")
}

fn glyphs(op: &DrawOp) -> bool {
    matches!(op, DrawOp::Glyphs { .. })
}

#[test]
fn a_long_document_builds_only_the_pages_around_the_canvas() {
    let (_, shaped) = laid_out(400, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let pages = ui.column.page_count;
    assert!(pages.get() > 20, "the document spans {pages} pages");
    let surface = paint(&mut ui);
    let built = ui.column.built_pages(&ui.viewport).expect("a page");
    assert_eq!(sheets(&surface), built.into_iter().count());
    assert!(sheets(&surface) < 5);
    // No block past the built pages holds drawing state.
    for block in &ui.shaped.layout.blocks {
        let run = &ui.shaped.blocks[&block.block_id];
        if block.page_start > built.end {
            assert!(!ui.runs.holds(RunKey::Block(block.block_id), run));
        }
    }
}

/// While the ruler shows, each sheet on screen carries the dashed
/// outline of its margins, on the content box and in the accent. With
/// the ruler hidden, no sheet carries it (`PROSE-UI-288`).
#[test]
fn each_sheet_shows_its_margins_as_a_dashed_box_while_the_ruler_shows() {
    let (_, shaped) = laid_out(6, 30);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let ink = super::margin_ink(&palette());
    let bare = paint(&mut ui);
    assert!(
        !bare
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == ink)),
        "a hidden ruler leaves the page bare"
    );
    ui.ruler_shown = ambre_client_core::RulerShown::Shown;
    let surface = paint(&mut ui);
    let layout = &ui.shaped.layout;
    let left = f64::from(layout.margin_left.get());
    let right = left + f64::from(layout.content_width.get());
    let dashes: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. } if *color == ink => Some(*line),
            _ => None,
        })
        .collect();
    assert!(dashes.len() > 40, "{} dashes", dashes.len());
    for dash in &dashes {
        for x in [dash.p0.x, dash.p1.x] {
            assert!(x >= left - 0.01 && x <= right + 0.01, "{x} off the box");
        }
        assert!(dash.length() <= 4.0 + 1e-6, "a dash, not a rule");
    }
}

#[test]
fn a_run_is_built_on_its_first_paint_and_reused_after() {
    let (_, shaped) = laid_out(6, 30);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    assert_eq!(ui.runs.built(), Count::<Builds>::ZERO);
    let first_paint = paint(&mut ui);
    let built = ui.runs.built();
    assert!(built >= Count::<Builds>::new(6));
    let second_paint = paint(&mut ui);
    assert_eq!(ui.runs.built(), built);
    // A paint reads the layout and changes nothing: two paints agree.
    assert_eq!(first_paint.ops(), second_paint.ops());
}

#[test]
fn the_run_cache_stays_bounded_over_a_long_scroll() {
    let (mut state, shaped) = laid_out(1200, 8);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let bottom = ui.column.max_scroll(&ui.viewport);
    while ui.viewport.scroll_y < bottom {
        super::super::tests::follow(&mut ui, &mut state);
        paint(&mut ui);
        ui.scroll_by(down(800.0));
    }
    paint(&mut ui);
    assert!(ui.runs.built().get() > super::super::cache::RUN_CACHE_RUNS.get());
    assert!(ui.runs.len() <= super::super::cache::RUN_CACHE_RUNS);
}

#[test]
fn selections_go_under_the_glyphs_and_highlights_over_them() {
    let (_, shaped) = laid_out(1, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    ui.cursor = Some(CursorPosition {
        block_id: id,
        offset: Pos::<DocChar>::new(12),
        anchor: Some((id, Pos::<DocChar>::new(2))),
    });
    ui.highlights.insert(
        id,
        vec![Highlight {
            kind: HighlightKind::Comment,
            span: crate::ui::answered_span(Pos::<DocChar>::new(5), Pos::<DocChar>::new(15)),
        }],
    );
    let surface = paint(&mut ui);
    let pal = palette();
    let selection = pal.accent.multiply_alpha(0.2);
    let comment = pal.highlight(HighlightKind::Comment);
    let under = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == selection),
    );
    let text = first(&surface, glyphs);
    let over = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == comment),
    );
    assert!(under < text && text < over);
}

#[test]
fn a_remote_caret_is_painted_after_every_glyph_of_its_page() {
    let (_, shaped) = laid_out(3, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    let user = Id::<User>::from_bytes([7; 16]);
    ui.remote_at.insert(
        id,
        vec![RemoteCursor {
            user_id: user,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").ok(),
            position: CursorPosition {
                block_id: id,
                offset: Pos::<DocChar>::new(3),
                anchor: None,
            },
        }],
    );
    let surface = paint(&mut ui);
    let caret = ambre_draw::peer_color(&user).multiply_alpha(0.8);
    let at = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == caret),
    );
    let last_glyphs = surface.ops().iter().rposition(glyphs).expect("glyphs");
    assert!(at > last_glyphs);
}

/// `PROSE-UI-593`: of the matches of a search, the current one alone wears an
/// outline, and the outline moves with each step.
#[test]
fn the_current_match_alone_is_outlined() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    append(&mut state, BlockInit::Paragraph, "needle, needle");
    let mut ui = view_of(&mut state);
    let accent = palette().accent;
    let mut outline = |ui: &mut ProseUiState, command| {
        for event in state.handle_command(command).display {
            ui.apply_event(&event);
        }
        let surface = paint(ui);
        // The fill of the lines: the outline stays inside it, for the page
        // clips what passes the last line.
        let fill = palette().accent.multiply_alpha(0.3);
        let line = surface.ops().iter().find_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == fill => Some(*rect),
            _ => None,
        });
        for op in surface.ops() {
            if let DrawOp::StrokeLine {
                line: side, color, ..
            } = op
                && *color == accent
            {
                let fill = line.expect("a match is filled");
                assert!(side.p0.y > fill.y0 && side.p0.y < fill.y1, "{side:?}");
            }
        }
        let sides = surface.ops().iter().filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. } if *color == accent => Some(line.p0.x),
            _ => None,
        });
        sides.collect::<Vec<_>>()
    };
    let text = ambre_bus::app::find::FindText::new("needle".to_owned());
    let query = text.map(|text| {
        ambre_bus::app::find::FindQuery::new(text, crate::message::FindOptions::default())
    });
    let first = outline(&mut ui, ProseCommand::FindStart { query });
    let second = outline(&mut ui, ProseCommand::FindNext);
    assert_eq!((first.len(), second.len()), (4, 4), "one box");
    assert!(second[0] > first[1], "{first:?} then {second:?}");
    assert!(outline(&mut ui, ProseCommand::FindClose).is_empty());
}

#[test]
fn every_colour_comes_from_the_palette_or_a_peer() {
    let (_, shaped) = laid_out(4, 30);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    // The ruler shows, so the margin outline is drawn and read too.
    ui.ruler_shown = ambre_client_core::RulerShown::Shown;
    let id = first_block(&ui);
    let user = Id::<User>::from_bytes([9; 16]);
    ui.remote_at.insert(
        id,
        vec![RemoteCursor {
            user_id: user,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Eve").ok(),
            position: CursorPosition {
                block_id: id,
                offset: Pos::<DocChar>::new(8),
                anchor: Some((id, Pos::<DocChar>::new(1))),
            },
        }],
    );
    let kinds = [
        HighlightKind::Comment,
        HighlightKind::Insertion,
        HighlightKind::Deletion,
        HighlightKind::Find,
        HighlightKind::FindCurrent,
    ];
    let marks = kinds
        .iter()
        .map(|kind| Highlight {
            kind: *kind,
            span: crate::ui::answered_span(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(4)),
        })
        .collect();
    ui.highlights.insert(id, marks);
    ui.cursor = Some(CursorPosition {
        block_id: id,
        offset: Pos::<DocChar>::new(2),
        anchor: None,
    });
    let surface = paint(&mut ui);
    let pal = palette();
    let peer = ambre_draw::peer_color(&user);
    let mut allowed = vec![
        pal.sheet,
        pal.rule,
        pal.sheet_border,
        pal.text,
        pal.accent,
        pal.error,
        pal.success,
        pal.accent.multiply_alpha(0.2),
        super::margin_ink(&pal),
        peer,
        peer.multiply_alpha(0.8),
        peer.multiply_alpha(1.0 / 6.0),
    ];
    allowed.extend(kinds.iter().map(|kind| pal.highlight(*kind)));
    for op in surface.ops() {
        let colour = match op {
            DrawOp::FillRect { color, .. }
            | DrawOp::StrokeRect { color, .. }
            | DrawOp::StrokeLine { color, .. } => Some(*color),
            DrawOp::Glyphs { color, .. } => *color,
            _ => None,
        };
        if let Some(colour) = colour {
            assert!(allowed.contains(&colour), "{colour:?} is off the palette");
        }
    }
}

#[test]
fn a_page_carries_its_bands_and_its_footnotes_below_a_separator() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let body = append(&mut state, BlockInit::Paragraph, "Body text with a note.");
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("the header block");
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Header".to_owned(),
    });
    let footer = state.bands().footer.expect("the footer block");
    state.handle_command(ProseCommand::InsertText {
        block_id: footer,
        pos: Pos::<DocChar>::ZERO,
        text: "Footer".to_owned(),
    });
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: body,
        pos: Pos::<DocChar>::new(4),
        note_text: "The note.".to_owned(),
    });
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    assert_eq!(sheets(&surface), 1);
    let pal = palette();
    for key in [header, footer] {
        let tree = crate::logic::outcome::tree_id(key);
        let run = &ui.shaped.blocks[&tree];
        assert!(ui.runs.holds(RunKey::Block(tree), run), "a band was drawn");
    }
    let note = *ui.shaped.notes.keys().next().expect("a shaped note");
    assert!(ui.runs.holds(RunKey::Note(note), &ui.shaped.notes[&note]));
    let separator =
        surface.count(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == pal.rule));
    assert_eq!(separator.get(), 1);
}

#[test]
fn a_block_split_across_two_pages_is_drawn_on_both() {
    let (_, shaped) = laid_out(3, 900);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(4000.0));
    ui.apply_layout(shaped);
    let split = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| !block.split_points.is_empty())
        .expect("a split block")
        .block_id;
    let surface = paint(&mut ui);
    let pages = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| block.block_id == split)
        .map(|block| (block.page_start, block.continuation_heights.len()))
        .expect("the block");
    assert!(pages.1 >= 1);
    // One clip per page each block shows, so a split block has two.
    let clips = surface.count(|op| matches!(op, DrawOp::PushClip { .. }));
    assert!(clips.get() as usize >= ui.shaped.layout.blocks.len() + pages.1);
}

#[test]
fn highlights_are_walked_on_the_blocks_drawn_and_no_other() {
    let (_, shaped) = laid_out(300, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let mark = Highlight {
        kind: HighlightKind::Comment,
        span: crate::ui::answered_span(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(3)),
    };
    let ids: Vec<BlockId> = ui
        .shaped
        .layout
        .blocks
        .iter()
        .map(|block| block_id(block.block_id))
        .collect();
    for id in &ids {
        ui.highlights.insert(*id, vec![mark]);
    }
    paint(&mut ui);
    let built = ui.column.built_pages(&ui.viewport).expect("a page");
    let drawn: usize = built.into_iter().map(|page| ui.blocks_on(page).len()).sum();
    assert_eq!(
        ui.highlights_walked,
        ambre_core::Count::<crate::ui::walk::Highlights>::of(drawn)
    );
    assert!(drawn < ids.len());
}

/// `PROSE-UI-147`: a merged region is drawn once, as wide as the columns
/// it covers. A covered cell draws nothing, not even the text it kept.
#[test]
fn a_merged_region_is_drawn_as_one_cell_and_a_covered_cell_not_at_all() {
    use crate::logic::tables::tests::{cell_at, document_with_table, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let outcome = state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: crate::logic::tables::tests::pos((0, 0)),
        end: crate::logic::tables::tests::pos((0, 1)),
        mode: crate::message::MergeMode::All,
    });
    assert!(outcome.update.is_some(), "the merge is written");
    let covered = cell_at(&state, table, 0, 1);
    for (row, col, text) in [(0, 0, "merged"), (1, 0, "left"), (1, 1, "right")] {
        let cell = cell_at(&state, table, row, col);
        type_in(&mut state, cell, text);
    }
    // The covered cell keeps its text, and the region hides it.
    type_in(&mut state, covered, "hidden");
    let mut ui = view_of(&mut state);
    assert!(
        ui.shaped.tables[&table]
            .cells
            .iter()
            .all(|cell| cell.cell != covered)
    );

    let surface = paint(&mut ui);
    let border = palette().rule;
    let page_width = f64::from(ui.shaped.layout.page_width.get());
    let widths: Vec<f64> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeRect { rect, color, .. }
                if *color == border && rect.width() < page_width =>
            {
                Some(rect.width())
            }
            _ => None,
        })
        .collect();
    assert_eq!(widths.len(), 3, "one region and two cells");
    let region = widths.iter().copied().fold(0.0, f64::max);
    let cell = widths.iter().copied().fold(f64::MAX, f64::min);
    assert!(
        (region - 2.0 * cell).abs() < 0.5,
        "the region spans two columns"
    );
    assert_eq!(
        surface.count(glyphs).get(),
        3,
        "the covered text is not drawn"
    );
}

/// A styled table: two cells, the first one typed, both laid out and
/// painted with the shipped faces.
fn styled_table() -> (ProseState, loro::TreeID, loro::TreeID) {
    use crate::logic::tables::tests::{cell_at, document_with_table, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let first = cell_at(&state, table, 0, 0);
    let second = cell_at(&state, table, 0, 1);
    type_in(&mut state, first, "a");
    type_in(&mut state, second, "b");
    (state, first, second)
}

fn style(state: &mut ProseState, cell: loro::TreeID, edit: impl FnOnce(&mut ProseCommand)) {
    let mut command = ProseCommand::SetCellStyle {
        cell_id: block_id(cell),
        bg: None,
        valign: None,
        border: None,
        padding: None,
    };
    edit(&mut command);
    assert!(
        state.handle_command(command).update.is_some(),
        "the style is written"
    );
}

/// Where the leftmost glyph run is drawn: the first cell's text.
fn first_text_at(surface: &RecordingSurface) -> (f64, f64) {
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs { transform, .. } => {
                let at = transform.translation();
                Some((at.x, at.y))
            }
            _ => None,
        })
        .fold(
            (f64::MAX, 0.0),
            |best, at| if at.0 < best.0 { at } else { best },
        )
}

/// `PROSE-UI-179`, `PROSE-UI-181`: a styled cell draws its fill and its
/// four edges in its colour; the cell beside it keeps the hairline.
#[test]
fn a_cell_draws_its_fill_and_its_border_and_a_plain_one_the_hairline() {
    use crate::message::CellBorder;
    let (mut state, first, _) = styled_table();
    style(&mut state, first, |command| {
        if let ProseCommand::SetCellStyle { bg, border, .. } = command {
            *bg = Some(ambre_core::Rgb::from_bits(0x00ff_8800));
            *border = Some(CellBorder {
                width: PrintLength::<Pt>::new(3.0),
                color: ambre_core::Rgb::from_bits(0x0012_3456),
            });
        }
    });
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    let fill = Color::from_rgba8(0xff, 0x88, 0x00, 0xff);
    let edge = Color::from_rgba8(0x12, 0x34, 0x56, 0xff);
    let fills = |colour: Color| {
        surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == colour))
            .count()
    };
    assert_eq!(fills(fill), 1, "one fill");
    assert_eq!(fills(edge), 4, "four edges");
    let page_width = f64::from(ui.shaped.layout.page_width.get());
    let hairlines = surface
        .ops()
        .iter()
        .filter(|op| {
            matches!(op, DrawOp::StrokeRect { rect, color, .. }
                if *color == palette().rule && rect.width() < page_width)
        })
        .count();
    assert_eq!(hairlines, 1, "the plain cell alone keeps the hairline");
}

/// `PROSE-UI-180`: the padding moves the text in and makes the row taller
/// by twice its width. The bottom alignment drops the text in a row a
/// taller neighbour sized.
#[test]
fn the_padding_insets_the_text_and_the_alignment_places_it() {
    let (mut state, first, second) = styled_table();
    let mut ui = view_of(&mut state);
    let (x0, y0) = first_text_at(&paint(&mut ui));
    let table = |ui: &ProseUiState| {
        ui.shaped
            .tables
            .values()
            .next()
            .map_or(Px::<Doc>::ZERO, |t| {
                t.row_tops.iter().last().copied().unwrap_or(Px::<Doc>::ZERO)
            })
    };
    let height0 = table(&ui);

    style(&mut state, first, |command| {
        if let ProseCommand::SetCellStyle { padding, .. } = command {
            *padding = Some(PrintLength::<Pt>::new(12.0));
        }
    });
    let mut ui = view_of(&mut state);
    let (x1, y1) = first_text_at(&paint(&mut ui));
    let pad = f64::from(PrintLength::<Pt>::new(12.0).to_doc_px().get());
    assert!(
        (x1 - x0 - pad).abs() < 0.5,
        "the text moves in by the padding"
    );
    assert!((y1 - y0 - pad).abs() < 0.5, "and down by it");
    assert!(
        (f64::from((table(&ui) - height0).get()) - 2.0 * pad).abs() < 0.5,
        "the row grows by both sides"
    );

    // The neighbour pads more, so the first cell has room below its text.
    style(&mut state, second, |command| {
        if let ProseCommand::SetCellStyle { padding, .. } = command {
            *padding = Some(PrintLength::<Pt>::new(48.0));
        }
    });
    style(&mut state, first, |command| {
        if let ProseCommand::SetCellStyle { valign, .. } = command {
            *valign = Some(crate::message::VAlign::Bottom);
        }
    });
    let mut ui = view_of(&mut state);
    let (_, y2) = first_text_at(&paint(&mut ui));
    let room = 2.0 * f64::from(PrintLength::<Pt>::new(36.0).to_doc_px().get());
    assert!((y2 - y1 - room).abs() < 0.5, "the text sits at the bottom");
}

/// Shape the paragraphs the draft changes, as the host does each frame.
fn shape(ui: &mut ProseUiState) {
    let mut font_cx = parley::FontContext::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        crate::logic::layout::fonts::register_faces(&mut font_cx, &bytes);
    }
    let mut layout_cx = parley::LayoutContext::new();
    ui.shape_draft(&mut font_cx, &mut layout_cx);
}

/// The text of the paragraph drawn for `block` in place of its run.
fn provisional(ui: &ProseUiState, block: BlockId) -> String {
    ui.provisional_run(block)
        .expect("the paragraph is shaped again")
        .data()
        .text()
        .to_owned()
}

fn drawn_glyphs(surface: &RecordingSurface, n: u32) -> bool {
    surface
        .ops()
        .iter()
        .any(|op| matches!(op, DrawOp::Glyphs { glyph_count, .. } if glyph_count.get() == n))
}

/// `PROSE-UI-142`: a composition opened away from a draft still in
/// flight is drawn at once, in glyphs of its own at the caret.
#[test]
fn a_composition_away_from_the_draft_is_drawn_at_once() {
    let (_, shaped) = laid_out(1, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "abc",
        &id,
        Pos::<DocChar>::new(14),
    );
    ui.cursor = Some(CursorPosition {
        block_id: id,
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    });
    ui.composing = "ni".to_owned();
    shape(&mut ui);
    let surface = paint(&mut ui);
    assert!(
        drawn_glyphs(&surface, 17),
        "the draft is drawn in its paragraph"
    );
    assert!(drawn_glyphs(&surface, 2), "the composition is drawn");
}

/// `PROSE-UI-134`: the draft is drawn at its anchor before the document
/// has answered, in the paragraph shaped again around it.
#[test]
fn a_draft_is_drawn_before_the_document_answers() {
    let (_, shaped) = laid_out(1, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    assert!(drawn_glyphs(&paint(&mut ui), 14));
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "abc",
        &id,
        Pos::<DocChar>::new(4),
    );
    shape(&mut ui);
    assert_eq!(provisional(&ui, id), "wordabc word word");
    assert!(drawn_glyphs(&paint(&mut ui), 17));
}

/// `PROSE-UI-134`: a draft typed into a header is drawn there before the
/// document answers, as body text is.
#[test]
fn a_draft_in_a_header_is_drawn_before_the_document_answers() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    append(&mut state, BlockInit::Paragraph, "Body");
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("the header block");
    let mut ui = view_of(&mut state);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "Head",
        &header,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    assert_eq!(provisional(&ui, header), "Head");
    assert!(drawn_glyphs(&paint(&mut ui), 4));
}

/// `PROSE-UI-213`: a draft typed into a cell is drawn there before the
/// document answers, wrapped at its column's width. Its row grows until
/// the answer, and the cell beside it with it.
#[test]
fn a_draft_in_a_cell_is_drawn_before_the_document_answers() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    let block = block_id(first_block_of(&state, cell));
    let mut ui = view_of(&mut state);
    let laid = ui.shaped.tables[&table].clone();
    let row = laid.row_tops.as_slice()[1] - laid.row_tops.as_slice()[0];

    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "Cell",
        &block,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    assert_eq!(provisional(&ui, block), "Cell");
    assert!(drawn_glyphs(&paint(&mut ui), 4));

    // A column is half the text wide: this wraps over many lines.
    let long = "word ".repeat(60);
    ui.draft.clear();
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        &long,
        &block,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    let run = ui.provisional_run(block).expect("the cell is shaped again");
    let first = &laid.cells[Pos::<crate::logic::layout::run::ShapeCell>::ZERO];
    let text_width = first.width - first.style.padding * 2.0;
    assert!(
        run.data().line_count().get() > 1,
        "the draft wraps in its column"
    );
    let widest = (0..=run.data().len().get())
        .map(|at| run.data().caret_box(Pos::<RunChar>::new(at)).x0)
        .fold(0.0, f64::max);
    assert!(
        widest <= f64::from(text_width.get()) + 0.5,
        "at the column's width"
    );
    let (pieces, _) = ui.pieces(Pos::<crate::message::Page>::new(0));
    let grown = pieces
        .iter()
        .find_map(|piece| piece.table.clone())
        .expect("the table is drawn");
    let tall = grown.row_tops.as_slice()[1] - grown.row_tops.as_slice()[0];
    assert!(tall > row + run.data().height() / 2.0, "the row grows");
}

/// Where offset `at` of the paragraph drawn for `block` sits, from its
/// left edge.
fn x_of(ui: &ProseUiState, block: BlockId, at: u32) -> f64 {
    ui.run_of(block)
        .expect("a run")
        .caret_box(Pos::<RunChar>::new(at))
        .x0
}

/// `PROSE-UI-199`: the text after the draft is drawn after it, a draft's
/// width to the right of where it was, and never under it.
#[test]
fn the_text_after_a_draft_moves_right_by_its_width() {
    let (_, shaped) = laid_out(1, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    let after = x_of(&ui, id, 4);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "abc",
        &id,
        Pos::<DocChar>::new(4),
    );
    shape(&mut ui);
    let width = x_of(&ui, id, 7) - x_of(&ui, id, 4);
    assert!(width > 0.0, "the draft takes room");
    assert!((x_of(&ui, id, 7) - (after + width)).abs() < 0.5);
}

/// The width of `text` typed at the start of `block`, as drawn.
fn draft_width(ui: &mut ProseUiState, block: BlockId, text: &str) -> f64 {
    ui.draft.clear();
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        text,
        &block,
        Pos::<DocChar>::ZERO,
    );
    shape(ui);
    x_of(ui, block, ambre_core::char_len(text).get())
}

/// `PROSE-UI-200`: the draft takes the style its block is laid out in,
/// even when the same text was shaped for another block just before.
#[test]
fn a_draft_in_a_heading_is_drawn_as_the_heading() {
    let (mut state, _) = laid_out(1, 3);
    let heading = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        "Title",
    );
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let paragraph = first_block(&ui);
    let laid = ui.shaped.blocks[&tree_id(heading)].data().style().cloned();
    let plain = draft_width(&mut ui, paragraph, "abc");
    let titled = draft_width(&mut ui, heading, "abc");
    let run = ui
        .provisional_run(heading)
        .expect("the heading is shaped again");
    assert_eq!(
        run.data().style(),
        laid.as_ref(),
        "the draft is in the heading's style"
    );
    assert!(titled > plain, "the heading's bold reaches the draft");
}

/// `PROSE-UI-208`: a draft typed right after a bold word is shaped
/// bold, and one typed after plain text is not.
#[test]
fn a_draft_after_a_bold_word_is_drawn_bold() {
    let (mut state, _) = laid_out(1, 2);
    let block = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..4),
        key: "b".into(),
        value: None,
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let id = block;
    let bold_at = |ui: &mut ProseUiState, at: u32| {
        ui.draft.clear();
        ui.draft.push_str(
            ambre_core::Seq::<crate::message::TextAck>::nth(1),
            "abc",
            &id,
            Pos::<DocChar>::new(at),
        );
        shape(ui);
        let run = ui
            .provisional_run(id)
            .expect("the paragraph is shaped again");
        let (start, end) = (at as usize, at as usize + 3);
        run.data().marks().iter().any(|span| {
            span.bold == Some(ambre_core::Weight::Bold)
                && span.start <= Pos::<Byte>::from_usize(start)
                && span.end >= Pos::<Byte>::from_usize(end)
        })
    };
    assert!(bold_at(&mut ui, 4), "after the bold word");
    assert!(!bold_at(&mut ui, 9), "after the plain word");
    assert!(!bold_at(&mut ui, 0), "before any text");
}

/// `PROSE-UI-209`: an underline and a strike-through are each drawn as
/// one line across the text they cover, the strike above the underline.
#[test]
fn an_underline_and_a_strike_through_are_drawn_across_their_text() {
    let (mut state, _) = laid_out(1, 2);
    let block = *state.root_blocks().last().expect("a block");
    for key in ["u", "s"] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
            value: None,
        });
    }
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let text = palette().text;
    let surface = paint(&mut ui);
    let lines: Vec<(f64, f64, f64)> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. } if *color == text => {
                Some((line.p0.x, line.p1.x, line.p0.y))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2, "one underline and one strike-through");
    let (under, strike) = (lines[0], lines[1]);
    assert!(under.1 > under.0, "the underline spans the word");
    assert!((under.0 - strike.0).abs() < 0.01 && (under.1 - strike.1).abs() < 0.01);
    assert!(strike.2 < under.2, "the strike sits above the underline");
}

/// `PROSE-UI-210`: a colour mark draws the glyphs it covers, and their
/// underline, in its colour. The rest of the block keeps the page's ink.
#[test]
fn a_colour_mark_draws_its_glyphs_and_their_line_in_its_colour() {
    let (mut state, _) = laid_out(1, 2);
    let block = *state.root_blocks().last().expect("a block");
    for (key, value) in [("fg", Some("#c00000")), ("u", None)] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
            value: value.map(crate::logic::document::mark::test_value),
        });
    }
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let red = Color::from_rgba8(0xc0, 0x00, 0x00, 0xff);
    let surface = paint(&mut ui);
    let inked = |wanted: Color| {
        surface.count(|op| matches!(op, DrawOp::Glyphs { color: Some(c), .. } if *c == wanted))
    };
    assert!(
        inked(red) > Count::<ambre_draw::testing::Ops>::ZERO,
        "the marked word"
    );
    assert!(
        inked(palette().text) > Count::<ambre_draw::testing::Ops>::ZERO,
        "the rest"
    );
    assert!(
        surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == red)),
        "the underline takes the ink of its text"
    );
}

/// `PROSE-UI-280`: a highlight mark fills the box of its text under the
/// glyphs. On screen it goes under the local selection too, so an opaque
/// fill never hides the selection.
#[test]
fn a_highlight_mark_goes_under_the_selection_and_the_glyphs() {
    let (mut state, _) = laid_out(1, 2);
    let block = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..4),
        key: "bg".into(),
        value: Some(crate::logic::document::mark::test_value("#ffff00")),
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(3),
        anchor: Some((block, Pos::<DocChar>::new(0))),
    });
    let yellow = Color::from_rgba8(0xff, 0xff, 0x00, 0xff);
    let selection = palette().accent.multiply_alpha(0.2);
    let surface = paint(&mut ui);
    let fills =
        surface.count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == yellow));
    assert_eq!(
        fills,
        Count::<ambre_draw::testing::Ops>::of(1),
        "drawn once, by the screen"
    );
    let fill = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == yellow),
    );
    let selected = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == selection),
    );
    let text = first(&surface, glyphs);
    assert!(fill < selected && selected < text);
}

/// `PROSE-UI-283`: a cell fill goes under the selection of the text it
/// holds, so an opaque fill never hides the selection. The screen draws
/// it once, and a print, which has no selection, draws it from its walk.
#[test]
fn a_cell_fill_goes_under_the_selection_and_a_print_still_fills_it() {
    use crate::logic::tables::tests::first_block_of;
    let (mut state, first_cell, _) = styled_table();
    style(&mut state, first_cell, |command| {
        if let ProseCommand::SetCellStyle { bg, .. } = command {
            *bg = Some(ambre_core::Rgb::from_bits(0x00ff_8800));
        }
    });
    let block = block_id(first_block_of(&state, first_cell));
    let mut ui = view_of(&mut state);
    ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(1),
        anchor: Some((block, Pos::<DocChar>::ZERO)),
    });
    let orange = Color::from_rgba8(0xff, 0x88, 0x00, 0xff);
    let selection = palette().accent.multiply_alpha(0.2);
    let filled = |op: &DrawOp| matches!(op, DrawOp::FillRect { color, .. } if *color == orange);
    let surface = paint(&mut ui);
    assert_eq!(
        surface.count(filled),
        Count::<ambre_draw::testing::Ops>::of(1),
        "drawn once, by the screen"
    );
    let fill = first(&surface, filled);
    let selected = first(
        &surface,
        |op| matches!(op, DrawOp::FillRect { color, .. } if *color == selection),
    );
    let text = first(&surface, glyphs);
    assert!(fill < selected && selected < text);

    let mut printed = RecordingSurface::new();
    ui.print_page(&mut printed, Pos::<crate::message::Page>::ZERO);
    assert_eq!(
        printed.count(filled),
        Count::<ambre_draw::testing::Ops>::of(1),
        "a print fills the cell from its walk"
    );
    assert!(first(&printed, filled) < first(&printed, glyphs));
}

/// `PROSE-UI-208`: a draft typed right after an underlined word is
/// drawn underlined, one line running from the word through the draft.
#[test]
fn a_draft_after_an_underlined_word_is_drawn_underlined() {
    let (mut state, _) = laid_out(1, 2);
    let block = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..4),
        key: "u".into(),
        value: None,
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let id = block;
    let text = palette().text;
    let lines = |ui: &mut ProseUiState| -> Vec<(f64, f64)> {
        paint(ui)
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::StrokeLine { line, color, .. } if *color == text => {
                    Some((line.p0.x, line.p1.x))
                }
                _ => None,
            })
            .collect()
    };
    let word = lines(&mut ui);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "abc",
        &id,
        Pos::<DocChar>::new(4),
    );
    shape(&mut ui);
    let drawn = lines(&mut ui);
    let (Some(word), Some(line)) = (word.first(), drawn.first()) else {
        panic!("the word and the draft are underlined");
    };
    assert_eq!(drawn.len(), 1, "one line under the word and the draft");
    assert!((line.0 - word.0).abs() < 0.5, "it starts with the word");
    assert!(line.1 > word.1 + 1.0, "it runs on under the draft");
}

/// `PROSE-UI-201`: a draft longer than its line wraps where the
/// document will wrap the paragraph, before the document answers.
#[test]
fn a_long_draft_wraps_as_the_paragraph_will() {
    let (mut state, _) = laid_out(1, 3);
    let block = *state.root_blocks().last().expect("a block");
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let id = block;
    let typed = " more".repeat(40);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        &typed,
        &id,
        Pos::<DocChar>::new(14),
    );
    shape(&mut ui);
    let drawn = ui
        .provisional_run(id)
        .expect("the paragraph is shaped again");
    state.handle_command(ProseCommand::InsertText {
        block_id: id,
        pos: Pos::<DocChar>::new(14),
        text: typed.clone(),
    });
    let answered = state.shaped_layout();
    let laid = answered.blocks[&tree_id(block)].data();
    assert!(drawn.data().line_count().get() > 1, "the draft wraps");
    assert_eq!(drawn.data().text(), laid.text());
    assert_eq!(drawn.data().line_tops(), laid.line_tops());
    let starts = |run: &crate::logic::layout::run::ParleyRunData| {
        (0..run.line_count().get())
            .map(|line| {
                run.at_line(
                    Pos::<crate::logic::layout::run::RunLine>::new(line),
                    Px::<Doc>::new(0.0),
                )
                .0
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(starts(drawn.data()), starts(laid), "the lines break alike");
}

/// `PROSE-UI-202`: the text a deletion takes out is gone from the screen
/// before the document answers.
#[test]
fn deleted_text_leaves_the_screen_before_the_answer() {
    let (_, shaped) = laid_out(1, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    ui.draft.push_delete(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        &id,
        Pos::<DocChar>::ZERO,
        Pos::<DocChar>::new(5),
    );
    shape(&mut ui);
    assert_eq!(provisional(&ui, id), "word word");
    let surface = paint(&mut ui);
    assert!(drawn_glyphs(&surface, 9));
    assert!(!drawn_glyphs(&surface, 14), "the old line is not drawn");
}

/// `PROSE-UI-203`: the paragraph a split opens is drawn below the part
/// it leaves, with the text typed into it, before the document answers.
/// The blocks after it move down to make room.
#[test]
fn the_paragraph_a_split_opens_is_drawn_before_the_answer() {
    let (_, shaped) = laid_out(2, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let first = first_block(&ui);
    let top_of_second = |ui: &ProseUiState| {
        let pieces = ui.pieces(Pos::<crate::message::Page>::new(0)).0;
        let at = pieces
            .iter()
            .position(|piece| {
                ui.shaped.block(piece.index).map(|b| b.block_id) == Some(tree_id(first))
            })
            .expect("the split block is drawn");
        pieces[at + 1].fragment.top
    };
    let before = top_of_second(&ui);
    ui.splitting = Some(crate::ui::provisional::Splitting {
        block: first,
        at: Pos::<DocChar>::new(10),
        new_block: None,
        room: crate::ui::slash::MenuRoom::Open,
    });
    // Typed while the split is unanswered: held, and drawn.
    ui.queued
        .push_back(crate::ui::input::ProseInput::Text("xy".to_owned()));
    shape(&mut ui);
    assert_eq!(provisional(&ui, first), "word word ");
    let ghost = ui.ghost().expect("the new paragraph is shaped").run.clone();
    assert_eq!(ghost.data().text(), "xyword");
    let surface = paint(&mut ui);
    assert!(drawn_glyphs(&surface, 6), "the new paragraph is drawn");
    let moved = top_of_second(&ui) - before;
    assert!(
        (moved - ghost.data().height()).abs() < Px::<Doc>::new(0.5),
        "the next block moves down by the new paragraph"
    );
    // The document answers with the block it minted: the text typed
    // into it is drawn there, and the caret with it.
    let minted = BlockId::new(ambre_core::PeerId::new(9), ambre_core::OpCounter::new(9));
    ui.apply_event(&crate::message::ProseEvent::BlockSplit {
        source: first,
        new_block: minted,
    });
    ui.queued.clear();
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "xy",
        &minted,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    assert_eq!(provisional(&ui, minted), "xyword");
    assert_eq!(ui.block_len(minted), Len::<DocChar>::new(6));
}

/// `PROSE-UI-214`: a press in the paragraph a split opens lands in the
/// block the document minted, before a layout carries it. It still does
/// when an input replayed since has made the drawn paragraph stale.
#[test]
fn a_press_in_the_paragraph_a_split_opens_lands_in_it() {
    let (_, shaped) = laid_out(2, 3);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let first = first_block(&ui);
    ui.splitting = Some(crate::ui::provisional::Splitting {
        block: first,
        at: Pos::<DocChar>::new(10),
        new_block: None,
        room: crate::ui::slash::MenuRoom::Open,
    });
    let minted = BlockId::new(ambre_core::PeerId::new(9), ambre_core::OpCounter::new(9));
    ui.apply_event(&crate::message::ProseEvent::BlockSplit {
        source: first,
        new_block: minted,
    });
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "xy",
        &minted,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    let at = ui
        .pieces(Pos::<crate::message::Page>::new(0))
        .1
        .expect("the new paragraph is drawn");
    let run = ui.ghost().expect("shaped").run.clone();
    let caret = run.data().caret_box(Pos::<RunChar>::new(3));
    let layout = &ui.shaped.layout;
    let x = layout.margin_left
        + run.data().indent()
        + Px::<Doc>::new(caret.x0 as f32)
        + Px::<Doc>::new(0.5);
    let y = ui.column.page_top_y(Pos::<crate::message::Page>::new(0))
        + layout.body_top()
        + at.top
        + Px::<Doc>::new((caret.y0 + caret.y1) as f32 / 2.0);
    let scale = ui.viewport.scale();
    let point = (
        ui.column.left(&ui.viewport) + Px::<View>::new(x.get() * scale),
        (y - ui.viewport.scroll_y).get() * scale,
    );
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0.get(), point.1)),
        Some((minted, Pos::<DocChar>::new(3)))
    );
    // A keystroke replayed before the next frame shapes again.
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(2),
        "z",
        &minted,
        Pos::<DocChar>::new(2),
    );
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0.get(), point.1)),
        Some((minted, Pos::<DocChar>::new(3)))
    );
}

/// The screen point of offset `at` in the text of `block`, a cell of
/// the table drawn on page 0.
fn cell_point(ui: &ProseUiState, block: BlockId, at: u32) -> (f32, f32) {
    let (pieces, _) = ui.pieces(Pos::<crate::message::Page>::new(0));
    let piece = pieces
        .iter()
        .find(|piece| piece.table.is_some())
        .expect("the table is drawn");
    let table = piece.table.as_ref().expect("a table");
    let (frame, top, run) = table
        .cells
        .iter()
        .find_map(|cell| {
            let (_, top, run) = cell
                .blocks
                .iter()
                .find(|(held, _, _)| block_id(*held) == block)?;
            Some((crate::ui::hit::cell_frame(table, cell)?, *top, run.clone()))
        })
        .expect("the block is in a cell");
    let run = ui.provisional_run(block).cloned().unwrap_or(run);
    let caret = run.data().caret_box(Pos::<RunChar>::new(at));
    let layout = &ui.shaped.layout;
    let x = layout.margin_left
        + frame.text_x
        + run.data().indent()
        + Px::<Doc>::new(caret.x0 as f32)
        + Px::<Doc>::new(0.5);
    let y = ui.column.page_top_y(Pos::<crate::message::Page>::new(0))
        + layout.body_top()
        + piece.fragment.top
        + frame.text_y
        + top
        + Px::<Doc>::new((caret.y0 + caret.y1) as f32 / 2.0);
    let scale = ui.viewport.scale();
    (
        (ui.column.left(&ui.viewport) + Px::<View>::new(x.get() * scale)).get(),
        (y - ui.viewport.scroll_y).get() * scale,
    )
}

/// `PROSE-UI-216`: a press in a cell lands in its text, at the offset
/// under the pointer. It does so in a laid run and in a draft.
#[test]
fn a_press_in_a_cell_lands_in_its_text() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let (left, right) = (cell_at(&state, table, 0, 0), cell_at(&state, table, 0, 1));
    type_in(&mut state, right, "abcdef");
    let (left, right) = (
        block_id(first_block_of(&state, left)),
        block_id(first_block_of(&state, right)),
    );
    let mut ui = view_of(&mut state);
    let point = cell_point(&ui, right, 3);
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0, point.1)),
        Some((right, Pos::<DocChar>::new(3)))
    );

    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        &"word ".repeat(60),
        &left,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    let point = cell_point(&ui, left, 200);
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0, point.1)),
        Some((left, Pos::<DocChar>::new(200)))
    );
    let point = cell_point(&ui, right, 3);
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0, point.1)),
        Some((right, Pos::<DocChar>::new(3)))
    );
}

/// `PROSE-UI-216`: a press in a cell reads the provisional run drawn
/// there as a document offset. A stale run still counts so.
#[test]
fn a_press_in_a_stale_cell_draft_lands_where_it_was_drawn() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    type_in(&mut state, cell, "abcdef");
    let cell = block_id(first_block_of(&state, cell));
    let mut ui = view_of(&mut state);
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "xy",
        &cell,
        Pos::<DocChar>::ZERO,
    );
    shape(&mut ui);
    let point = cell_point(&ui, cell, 1);
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0, point.1)),
        Some((cell, Pos::<DocChar>::new(1)))
    );
    // A keystroke replayed before the next frame, after the point.
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(2),
        "z",
        &cell,
        Pos::<DocChar>::new(2),
    );
    assert_eq!(
        ui.place_at(crate::ui::tests::view_at(point.0, point.1)),
        Some((cell, Pos::<DocChar>::new(1)))
    );
}

fn thread(block: BlockId, start: u32, end: u32) -> crate::message::CommentThread {
    crate::message::CommentThread {
        comment_id: Id::mint(),
        anchor_block: Some(block),
        anchor_start: Pos::<DocChar>::new(start),
        anchor_end: Pos::<DocChar>::new(end),
        orphaned: crate::message::AnchorState::Anchored,
        resolved: ambre_core::ThreadState::Open,
        replies: Vec::new(),
    }
}

/// The tinted rectangles of `color`, left to right.
fn tints(surface: &RecordingSurface, tint: Color) -> Vec<(f64, f64)> {
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == tint => Some((rect.x0, rect.x1)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_thread_the_logic_thread_sends_is_painted_over_its_range_and_no_other() {
    let (_, shaped) = laid_out(1, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    let comment = palette().highlight(HighlightKind::Comment);
    assert!(tints(&paint(&mut ui), comment).is_empty());
    ui.apply_event(&crate::message::ProseEvent::CommentsUpdated {
        threads: vec![thread(id, 4, 9)],
    });
    let surface = paint(&mut ui);
    let data = ui.shaped.blocks[&crate::logic::outcome::tree_id(id)].data();
    let (start, end) = (
        data.caret_box(Pos::<RunChar>::new(4)).x0,
        data.caret_box(Pos::<RunChar>::new(9)).x0,
    );
    let painted = tints(&surface, comment);
    assert_eq!(painted.len(), 1);
    let (x0, x1) = painted[0];
    assert!((x1 - x0 - (end - start)).abs() < 0.5, "{painted:?}");
}

#[test]
fn two_overlapping_threads_are_both_painted() {
    let (_, shaped) = laid_out(1, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    ui.apply_event(&crate::message::ProseEvent::CommentsUpdated {
        threads: vec![thread(id, 2, 10), thread(id, 6, 14)],
    });
    let surface = paint(&mut ui);
    let painted = tints(&surface, palette().highlight(HighlightKind::Comment));
    assert_eq!(painted.len(), 2);
    // The second overlaps the first: each is drawn whole, one over the other.
    assert!(painted[1].0 < painted[0].1);
}

#[test]
fn an_insertion_is_underlined_and_a_deletion_struck_through() {
    let (_, shaped) = laid_out(1, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    let mark = |kind| Highlight {
        kind,
        span: crate::ui::answered_span(Pos::<DocChar>::new(2), Pos::<DocChar>::new(6)),
    };
    ui.highlights.insert(
        id,
        vec![
            mark(HighlightKind::Insertion),
            mark(HighlightKind::Deletion),
        ],
    );
    let surface = paint(&mut ui);
    let pal = palette();
    let tint = |color| {
        surface
            .ops()
            .iter()
            .find_map(|op| match op {
                DrawOp::FillRect { rect, color: c } if *c == color => Some(*rect),
                _ => None,
            })
            .expect("the tint")
    };
    let line = |color| {
        surface
            .ops()
            .iter()
            .find_map(|op| match op {
                DrawOp::StrokeLine { line, color: c, .. } if *c == color => Some(line.p0.y),
                _ => None,
            })
            .expect("the line")
    };
    let inserted = tint(pal.highlight(HighlightKind::Insertion));
    let deleted = tint(pal.highlight(HighlightKind::Deletion));
    // Under the text for an insertion, through its middle for a deletion.
    assert!(line(pal.success) > inserted.y0 + inserted.height() * 0.75);
    let middle = (deleted.y0 + deleted.y1) / 2.0;
    assert!((line(pal.error) - middle).abs() < 0.5);
}

/// `PROSE-UI-247`: a misspelled word is drawn bare, with a wave of short
/// strokes in the error colour along its bottom, across its width alone.
#[test]
fn a_misspelled_word_is_drawn_with_a_wave_and_no_tint() {
    let (_, shaped) = laid_out(1, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    let id = first_block(&ui);
    ui.apply_event(&crate::message::ProseEvent::Misspelled {
        block_id: id,
        ranges: vec![Span::<DocChar>::new(
            Pos::<DocChar>::new(5),
            Pos::<DocChar>::new(9),
        )],
    });
    let surface = paint(&mut ui);
    let pal = palette();
    let wave: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. } if *color == pal.error => Some(*line),
            _ => None,
        })
        .collect();
    assert!(wave.len() > 2, "a wave of several strokes: {}", wave.len());
    assert!(
        wave.windows(2).all(|pair| pair[0].p0.y != pair[1].p0.y),
        "each stroke turns"
    );
    let tinted = surface
        .ops()
        .iter()
        .any(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == pal.error));
    assert!(!tinted, "the word itself stays bare");
    let width = wave.last().map_or(0.0, |l| l.p1.x) - wave[0].p0.x;
    assert!(
        width > 0.0 && width < 80.0,
        "across the word alone: {width}"
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(32))]

    /// The screen draws the walk unchanged among its own layers,
    /// whatever the zoom, scroll and canvas (`CANVAS-074`). Every request
    /// of the view is answered, as the host does. A canvas narrower than
    /// the page then draws its flow (`PROSE-UI-354`), a wider one the
    /// pages.
    #[test]
    fn the_screen_draws_the_walk_at_any_camera(
        zoom in 0.25f32..4.0,
        scroll in 0.0f32..1.0,
        width in 320.0f32..2400.0,
        height in 240.0f32..1600.0,
    ) {
        let (mut state, _) = laid_out(1, 20);
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(width), Px::<View>::new(height));
        ui.apply_event(&state.layout_event().expect("a first layout"));
        ui.viewport.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(f64::from(zoom));
        crate::ui::tests::follow(&mut ui, &mut state);
        proptest::prop_assert_eq!(ui.shown_flow(), ui.wanted_flow());
        let bottom = ui.column.page_top_y(Pos::<crate::message::Page>::new(1)).get();
        ui.viewport.scroll_y = ui.column.clamp_scroll(&ui.viewport, Px::<Doc>::new(scroll * bottom));
        let id = first_block(&ui);
        ui.cursor = Some(CursorPosition {
            block_id: id,
            offset: Pos::<DocChar>::new(12),
            anchor: Some((id, Pos::<DocChar>::new(2))),
        });
        ui.highlights.insert(
            id,
            vec![Highlight {
                kind: HighlightKind::Comment,
                span: crate::ui::answered_span(Pos::<DocChar>::new(5), Pos::<DocChar>::new(15)),
            }],
        );
        let screen = paint(&mut ui);

        let mut frame = super::Frame::default();
        for page in ui.column.built_pages(&ui.viewport).into_iter().flatten() {
            let top = Px::<Surface>::new(f64::from(ui.column.page_top_y(page).get()));
            ui.resolve_page(&mut frame, page, top);
        }
        let region = ui.walk_region(ui.camera(), &frame);
        let palette = palette();
        let view = PageView {
            palette: &palette,
            width: Px::<Surface>::new(f64::from(ui.shaped.layout.page_width.get())),
            height: Px::<Surface>::new(f64::from(ui.shaped.layout.page_height.get())),
            pages: &frame.pages,
            pictures: &ui.pictures,
            underlays: crate::ui::walk::Underlays::Underlaid,
        };
        let mut runs = RunCache::default();
        let mut walked = RecordingSurface::new();
        PageWalk {
            runs: Some(&mut runs),
            highlights_walked: ambre_core::Count::<crate::ui::walk::Highlights>::ZERO,
        }
        .walk(&view, region, &mut walked);
        proptest::prop_assert!(walked.count(glyphs) > ambre_core::Count::<ambre_draw::testing::Ops>::ZERO);
        proptest::prop_assert!(screen.holds_walk(&walked));
    }
}

/// A document of one paragraph and one picture of `size`, laid out on
/// the shipped faces, its view, and the picture's address.
fn picture_view(
    alt: &str,
    size: (f32, f32),
) -> (ProseUiState, ambre_core::Validated<ambre_core::ContentHash>) {
    let (mut state, address) = picture_state(alt, size);
    (view_of(&mut state), address)
}

/// The document of [`picture_view`], before its layout.
fn picture_state(
    alt: &str,
    size: (f32, f32),
) -> (ProseState, ambre_core::Validated<ambre_core::ContentHash>) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let first = state.root_blocks()[0];
    let address =
        ambre_core::Validated::<ambre_core::ContentHash>::parse("a".repeat(64)).expect("a hash");
    state.handle_command(ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(first),
        content_hash: address.clone(),
        alt: ambre_core::Validated::new(alt),
        size: ambre_core::Size::new(Px::<Doc>::new(size.0), Px::<Doc>::new(size.1)),
    });
    (state, address)
}

/// The red cross of the broken mark: the error colour's stroked lines.
fn crosses(surface: &RecordingSurface) -> usize {
    let error = palette().error;
    surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == error))
        .count()
}

/// `PROSE-UI-146`: a picture not resolved yet paints a neutral
/// placeholder carrying its alternative text, and no broken mark.
#[test]
fn a_waiting_picture_paints_a_placeholder_with_its_alternative_text() {
    let (mut ui, _) = picture_view("a red square", (200.0, 100.0));
    let surface = paint(&mut ui);
    let fill = palette().text.multiply_alpha(0.06);
    let frame = surface
        .ops()
        .iter()
        .find_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == fill => Some(*rect),
            _ => None,
        })
        .expect("the placeholder");
    assert!((frame.width() - 200.0).abs() < 0.5 && (frame.height() - 100.0).abs() < 0.5);
    let alt_drawn = surface.ops().iter().any(|op| match op {
        DrawOp::Glyphs { transform, .. } => {
            let at = transform.translation();
            frame.contains(ambre_draw::Point::new(at.x, at.y))
        }
        _ => false,
    });
    assert!(alt_drawn, "the alternative text sits in the placeholder");
    assert_eq!(crosses(&surface), 0);
    assert!(
        !surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::DrawImage { .. }))
    );
}

/// `PROSE-UI-046`: a picture that failed for good paints the broken
/// mark, which the loading placeholder never paints. A decoded one paints
/// its samples in the box.
#[test]
fn a_failed_picture_paints_a_mark_the_placeholder_does_not() {
    let (mut ui, address) = picture_view("", (200.0, 100.0));
    ui.pictures.insert(
        address.clone(),
        crate::message::PictureShown::Failed(crate::message::MediaFailure::Unavailable),
    );
    assert_eq!(crosses(&paint(&mut ui)), 2);
    ui.pictures.insert(
        address,
        crate::message::PictureShown::Ready(std::sync::Arc::new(crate::message::DecodedPicture {
            pixels: ambre_core::Payload::new(vec![255; 4 * 4 * 2]),
            size: ambre_core::Size::new(ambre_core::Px::new(4), ambre_core::Px::new(2)),
        })),
    );
    let surface = paint(&mut ui);
    assert_eq!(crosses(&surface), 0);
    let dest = surface
        .ops()
        .iter()
        .find_map(|op| match op {
            DrawOp::DrawImage { dest, .. } => Some(*dest),
            _ => None,
        })
        .expect("the samples are drawn");
    assert!((dest.width() - 200.0).abs() < 0.5 && (dest.height() - 100.0).abs() < 0.5);
}

/// `PROSE-FEAT-317`: a picture wider than the text is drawn at the
/// text's width, its ratio kept, and the document keeps its size.
#[test]
fn a_picture_wider_than_the_text_is_drawn_at_its_width() {
    let (mut ui, _) = picture_view("", (4000.0, 1000.0));
    let column = f64::from(ui.shaped.layout.content_width.get());
    let surface = paint(&mut ui);
    let fill = palette().text.multiply_alpha(0.06);
    let frame = surface
        .ops()
        .iter()
        .find_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == fill => Some(*rect),
            _ => None,
        })
        .expect("the placeholder");
    assert!((frame.width() - column).abs() < 0.5);
    assert!((frame.height() - column / 4.0).abs() < 0.5);
}

/// The rectangle of the placeholder of the one picture `ui` paints.
fn placeholder(surface: &RecordingSurface) -> ambre_draw::Rect {
    let fill = palette().text.multiply_alpha(0.06);
    surface
        .ops()
        .iter()
        .find_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == fill => Some(*rect),
            _ => None,
        })
        .expect("the placeholder")
}

/// The left of each glyph run painted inside `rows`, from top to bottom.
fn glyphs_in(surface: &RecordingSurface, rows: std::ops::Range<f64>) -> Vec<f64> {
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs { transform, .. } => Some(transform.translation()),
            _ => None,
        })
        .filter(|at| rows.contains(&at.y))
        .map(|at| at.x)
        .collect()
}

/// `PROSE-UI-493`: the placeholder, its alternative text, the
/// broken mark and the caption stand where the alignment puts the picture. A
/// picture as wide as the text or wider fills it under every alignment.
#[test]
fn a_placeholder_a_broken_mark_and_a_caption_follow_the_alignment() {
    use crate::message::ImageAlign;
    for width in [200.0, 4000.0] {
        for align in [
            ImageAlign::Block,
            ImageAlign::Left,
            ImageAlign::Center,
            ImageAlign::Right,
        ] {
            let (mut state, address) = picture_state("alt", (width, width / 2.0));
            let picture = state.root_blocks()[1];
            state.handle_command(ProseCommand::SetImageAlign {
                block_id: picture,
                align,
            });
            state.handle_command(ProseCommand::SetImageCaption {
                block_id: picture,
                caption: ambre_core::Validated::new("caption"),
            });
            let mut ui = view_of(&mut state);
            let layout = &ui.shaped.layout;
            let left = f64::from(layout.margin_left.get());
            let column = f64::from(layout.content_width.get());
            let drawn = f64::from(width).min(column);
            let x = match align {
                ImageAlign::Block | ImageAlign::Left => left,
                ImageAlign::Center => left + (column - drawn) / 2.0,
                ImageAlign::Right => left + column - drawn,
            };
            let surface = paint(&mut ui);
            let frame = placeholder(&surface);
            assert!((frame.x0 - x).abs() < 0.5, "{align:?}: {frame:?}, not {x}");
            assert!((frame.width() - drawn).abs() < 0.5);
            assert!(
                glyphs_in(&surface, frame.y0..frame.y1)
                    .iter()
                    .all(|at| (frame.x0..frame.x1).contains(at)),
                "{align:?}: the alternative text sits in the box"
            );
            let run = ui.shaped.pictures.values().next().expect("one picture");
            let caption = run.caption.as_ref().expect("a caption").data();
            let ink = f64::from(caption.full_width().get());
            let starts = match align {
                ImageAlign::Block | ImageAlign::Left => left,
                ImageAlign::Center => left + (column - ink) / 2.0,
                ImageAlign::Right => left + column - ink,
            };
            let drawn_at = glyphs_in(&surface, frame.y1..frame.y1 + 40.0);
            let first = drawn_at.first().expect("the caption is drawn");
            assert!(
                (first - starts).abs() < 1.5,
                "{align:?}: {first}, not {starts}"
            );

            ui.pictures.insert(
                address,
                crate::message::PictureShown::Failed(crate::message::MediaFailure::Unavailable),
            );
            let error = palette().error;
            let mark: Vec<f64> = paint(&mut ui)
                .ops()
                .iter()
                .filter_map(|op| match op {
                    DrawOp::StrokeLine { line, color, .. } if *color == error => {
                        Some([line.p0.x, line.p1.x])
                    }
                    _ => None,
                })
                .flatten()
                .collect();
            assert_eq!(mark.len(), 4, "two lines cross the box");
            assert!(mark.iter().all(|at| (frame.x0..=frame.x1).contains(at)));
        }
    }
}

/// `PROSE-UI-492`: a picture the end of a page has no room for goes whole to
/// the next page. It stands there where its alignment puts it.
#[test]
fn a_picture_moved_to_the_next_page_keeps_its_place_across() {
    let (mut state, _) = picture_state("", (300.0, 700.0));
    let first = state.root_blocks()[0];
    let picture = state.root_blocks()[1];
    state.handle_command(ProseCommand::SetImageAlign {
        block_id: picture,
        align: crate::message::ImageAlign::Right,
    });
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "word ".repeat(400),
    });
    let mut ui = view_of(&mut state);
    let index = ui
        .flow_index(&crate::logic::outcome::tree_id(picture))
        .expect("the picture is laid out");
    let block = ui.shaped.block(index).expect("in the window");
    assert_eq!(block.page_start.get(), 1, "the first page has no room");
    assert_eq!(block.y_in_page, Px::<Doc>::ZERO);
    let layout = &ui.shaped.layout;
    let right = f64::from((layout.margin_left + layout.content_width).get());
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(4000.0));
    let frame = placeholder(&paint(&mut ui));
    assert!((frame.x1 - right).abs() < 0.5, "{frame:?}, not {right}");
}

/// `PROSE-FEAT-347`: a dotted leader paints a row of dots in the ink of the
/// text. The dots sit on one line, across the gap its tab leaves.
#[test]
fn a_dotted_leader_paints_a_row_of_dots_across_its_tab() {
    use crate::message::{TabAlignment, TabLeader, TabStop};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Title\t7".to_owned(),
    });
    let _ = state.handle_command(ProseCommand::SetTabStop {
        block_id: block,
        from: None,
        to: Some(TabStop {
            position: PrintLength::<Pt>::new(400.0),
            alignment: TabAlignment::Right,
            leader: TabLeader::Dotted,
        }),
    });
    let mut ui = view_of(&mut state);
    let text = palette().text;
    let surface = paint(&mut ui);
    let dots: Vec<(f64, f64, f64)> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. } if *color == text => {
                Some((line.p0.x, line.p1.x, line.p0.y))
            }
            _ => None,
        })
        .collect();
    assert!(dots.len() > 20, "a row of dots, {} drawn", dots.len());
    let y = dots.first().map(|d| d.2).unwrap_or_default();
    assert!(dots.iter().all(|d| (d.2 - y).abs() < 0.01), "one line");
    let (left, right) = (
        dots.iter().map(|d| d.0).fold(f64::MAX, f64::min),
        dots.iter().map(|d| d.1).fold(f64::MIN, f64::max),
    );
    let span = PrintLength::<Pt>::new(400.0).to_doc_px().get();
    assert!(
        right - left > f64::from(span) / 2.0,
        "the dots fill the gap"
    );
}

/// An item shaped again, as a face that arrives shapes it, takes its marker
/// along. The number is shaped again in the face the item now draws. A
/// layout that leaves the item alone keeps its shape (`PROSE-UI-407`).
#[test]
fn a_marker_is_shaped_again_with_its_item() {
    use crate::logic::layout::measure::{MarkedSpan, shape_draft};
    use crate::logic::layout::run::ShapedRun;
    use crate::message::{ListStyle, OrderedStyle};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let item = append(
        &mut state,
        BlockInit::ListItem {
            style: ListStyle::Ordered(OrderedStyle::Decimal),
        },
        "one",
    );
    let mut ui = view_of(&mut state);
    shape(&mut ui);
    let first = ui
        .marker_shapes
        .get(&tree_id(item))
        .expect("the item draws its number")
        .run
        .clone();
    shape(&mut ui);
    assert!(
        ui.marker_shapes[&tree_id(item)].run.is_same(&first),
        "a layout that leaves the item alone keeps its marker"
    );
    // The item is shaped again: a run of its own text and style, as the
    // layout after a face arrives carries it.
    let old = ui.shaped.blocks[&tree_id(item)].clone();
    let style = old
        .data()
        .style()
        .cloned()
        .expect("the run keeps its style");
    let text = old.data().text().to_owned();
    let marks: Vec<MarkedSpan> = old.data().marks().to_vec();
    let mut font_cx = parley::FontContext::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        crate::logic::layout::fonts::register_faces(&mut font_cx, &bytes);
    }
    let mut layout_cx = parley::LayoutContext::new();
    let layout = shape_draft(&mut font_cx, &mut layout_cx, (&text, &marks), &style);
    let again = ShapedRun::marked(&text, layout, &style, &marks);
    let mut shaped = (*ui.shaped).clone();
    shaped.blocks.insert(tree_id(item), again);
    ui.shaped = std::sync::Arc::new(shaped);
    shape(&mut ui);
    assert!(
        !ui.marker_shapes[&tree_id(item)].run.is_same(&first),
        "an item shaped again shapes its marker again"
    );
}

/// The left edge of the text and of the marker each list item of the
/// first page is drawn at, by block.
fn item_edges(
    ui: &ProseUiState,
) -> (
    std::collections::HashMap<loro::TreeID, f64>,
    std::collections::HashMap<loro::TreeID, f64>,
) {
    let mut frame = super::Frame::default();
    ui.resolve_page(
        &mut frame,
        Pos::<crate::message::Page>::ZERO,
        Px::<Surface>::ZERO,
    );
    let (mut texts, mut markers) = (
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    for item in frame.pages.iter().flat_map(|page| page.items.iter()) {
        if let super::PageItem::Block(block) = item {
            match block.key {
                RunKey::Block(id) => texts.insert(id, block.placed.origin.x),
                RunKey::Marker(id) => markers.insert(id, block.placed.origin.x),
                RunKey::Note(_) => None,
            };
        }
    }
    (texts, markers)
}

/// `PROSE-FEAT-375`, `PROSE-FEAT-379`: a list item hangs its text one step
/// in per level, its own level included. It draws its marker in the step
/// before its text. A paragraph draws no marker.
#[test]
fn a_list_item_hangs_one_step_per_level_with_its_marker_before_it() {
    use crate::message::ListStyle;
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let body = append(&mut state, BlockInit::Paragraph, "body");
    let bullet = BlockInit::ListItem {
        style: ListStyle::Bullet,
    };
    let items: Vec<BlockId> = ["one", "two", "three"]
        .iter()
        .map(|text| append(&mut state, bullet.clone(), text))
        .collect();
    // `two` nests under `one`, then `three` under `two`.
    for (item, times) in items.iter().zip([0, 1, 2]) {
        for _ in 0..times {
            state.handle_command(ProseCommand::IndentList { block_id: *item });
        }
    }
    let mut ui = view_of(&mut state);
    shape(&mut ui);
    let (texts, markers) = item_edges(&ui);
    let text = |block: BlockId| texts[&tree_id(block)];
    let step = f64::from(crate::logic::layout::markers::LIST_STEP.to_doc_px().get());
    let scale = (text(items[0]) - text(body)) / step;
    assert!(scale > 0.0, "the first level is indented");
    let mut left = text(body);
    for item in &items {
        assert!(
            (text(*item) - left - step * scale).abs() < 0.01,
            "each level hangs one step past the one above it"
        );
        let marker = markers
            .get(&tree_id(*item))
            .expect("the item draws its marker");
        assert!(
            (text(*item) - marker - step * scale).abs() < 0.01,
            "the marker stands in the step before the text"
        );
        left = text(*item);
    }
    assert!(
        !markers.contains_key(&tree_id(body)),
        "a paragraph draws no marker"
    );
}

/// `PROSE-FEAT-376`: the marker takes the face, the size and the colour of the first
/// character of its item. It never takes its underline, its strike or its
/// highlight, nor the look of a later character.
#[test]
fn a_marker_takes_the_look_of_the_first_character() {
    use crate::message::{ListStyle, OrderedStyle};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let item = append(
        &mut state,
        BlockInit::ListItem {
            style: ListStyle::Ordered(OrderedStyle::Decimal),
        },
        "Red then plain",
    );
    for (key, value, range) in [
        ("fg", Some("#c81e1e"), 0..1),
        ("fs", Some("20"), 0..1),
        ("b", None, 0..1),
        ("u", None, 0..1),
        ("s", None, 0..1),
        ("bg", Some("#ffff00"), 0..1),
        ("fs", Some("8"), 1..14),
    ] {
        let outcome = state.handle_command(ProseCommand::ApplyMark {
            block_id: item,
            range: Span::<DocChar>::from_usize_range(range),
            key: key.into(),
            value: value.map(crate::logic::document::mark::test_value),
        });
        assert!(outcome.update.is_some(), "the mark {key} is written");
    }
    let mut ui = view_of(&mut state);
    shape(&mut ui);
    let first = ui.shaped.blocks[&tree_id(item)]
        .data()
        .marks_before(Pos::<RunChar>::from_usize(1));
    assert!(first.ink.is_some() && first.size.is_some() && first.bold.is_some());
    let marker = ui.marker_shapes[&tree_id(item)].run.data().marks().to_vec();
    let [look] = marker.as_slice() else {
        panic!("the marker is one span: {marker:?}");
    };
    assert_eq!(
        (look.ink, look.size, look.bold, look.family),
        (first.ink, first.size, first.bold, first.family),
        "the marker takes the colour, the size and the face of the first character"
    );
    assert_eq!(look.underline, ambre_core::Underline::default());
    assert_eq!(look.strike, ambre_core::Strikethrough::default());
    assert_eq!(look.highlight, None);
}

/// `PROSE-FEAT-369`: a row taller than a page is cut between two lines of
/// its cells. So the table runs on to the next page instead of moving there
/// whole and running past its foot. The table is drawn on every page it
/// takes.
#[test]
fn a_row_taller_than_a_page_runs_on_to_the_next() {
    use crate::logic::tables::tests::{cell_at, document_with_table, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    type_in(&mut state, cell, &"word ".repeat(3000));
    let ui = view_of(&mut state);
    let body = ui.shaped.layout.body_height();
    let laid = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| block.block_id == table)
        .expect("the table is laid out")
        .clone();
    assert!(
        !laid.split_points.is_empty(),
        "the row is cut across pages: one fragment of {} on a body of {body}",
        laid.height
    );
    assert!(laid.y_in_page + laid.height <= body + Px::<Doc>::new(0.5));
    assert!(
        laid.continuation_heights
            .iter()
            .all(|height| *height <= body + Px::<Doc>::new(0.5))
    );
}

/// `PROSE-FEAT-369`: a note called from a row lands on the page that row
/// starts on, though the row above it was cut across pages. The call is
/// counted among the cuts, not taken for the row's index.
#[test]
fn a_note_in_a_row_after_a_cut_one_lands_on_its_rows_page() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let above = cell_at(&state, table, 0, 0);
    type_in(&mut state, above, &"word ".repeat(3000));
    let below = cell_at(&state, table, 1, 0);
    type_in(&mut state, below, "called");
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: block_id(first_block_of(&state, below)),
        pos: Pos::<DocChar>::new(6),
        note_text: "the note".to_owned(),
    });
    let ui = view_of(&mut state);
    let laid = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| block.block_id == table)
        .expect("the table is laid out");
    let shape = &ui.shaped.tables[&table];
    let second_row = shape.row_tops.as_slice()[1];
    let cut = shape
        .break_tops
        .iter()
        .position(|top| (top.get() - second_row.get()).abs() < 0.01)
        .expect("the second row starts at a cut");
    let row_page = laid
        .split_points
        .iter()
        .rposition(|point| point.to_usize() <= cut)
        .map_or(laid.page_start, |k| {
            laid.page_start + Len::<crate::message::Page>::of(k + 1)
        });
    let note = laid.notes.first().expect("the call reserves its note");
    assert!(laid.page_start < row_page, "the first row runs on");
    assert_eq!(note.page, row_page, "the note sits on its row's page");
}

/// The number each call of `block` is drawn as.
fn call_numbers(ui: &ProseUiState, block: BlockId) -> Vec<String> {
    ui.run_of(block)
        .expect("a run")
        .call_numbers()
        .map(|number| number.text.to_owned())
        .collect()
}

/// `PROSE-UI-638`: a call is drawn as the number of its note, in the body
/// and in a table. A call added ahead of it renumbers it.
#[test]
fn a_call_is_drawn_as_the_number_of_its_note() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    type_in(&mut state, cell, "called");
    let in_cell = block_id(first_block_of(&state, cell));
    let body = append(&mut state, BlockInit::Paragraph, "Body text");
    let note = |state: &mut ProseState, block_id, pos| {
        state.handle_command(ProseCommand::InsertFootnote {
            block_id,
            pos: Pos::<DocChar>::new(pos),
            note_text: "n".to_owned(),
        });
    };
    note(&mut state, body, 4);
    let mut ui = view_of(&mut state);
    let glyphs_before = paint(&mut ui).count(glyphs);
    assert_eq!(call_numbers(&ui, body), ["1"]);
    note(&mut state, in_cell, 6);
    let mut ui = view_of(&mut state);
    assert_eq!(call_numbers(&ui, body), ["2"]);
    assert_eq!(call_numbers(&ui, in_cell), ["1"]);
    // A second call draws its number, the number of its note and its text.
    let drawn = paint(&mut ui).count(glyphs).get() - glyphs_before.get();
    assert!(drawn >= 3, "the page draws the new number: {drawn}");
}

/// `PROSE-UI-408`: a caret in a table cell is a caret in the document, so
/// the context panel shows the caret, not the page. The paragraph it names
/// is the table's place in the flow.
#[test]
fn a_caret_in_a_cell_is_a_caret_for_the_panel() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    type_in(&mut state, cell, "inside");
    let mut ui = view_of(&mut state);
    ui.cursor = Some(CursorPosition {
        block_id: block_id(first_block_of(&state, cell)),
        offset: Pos::<DocChar>::new(2),
        anchor: None,
    });
    assert_eq!(ui.caret_paragraph(), ui.flow_index(&table));
    assert!(ui.caret_paragraph().is_some(), "the panel names a caret");
}

/// `PROSE-UI-411`: the hairline of a plain cell is drawn whole on its four
/// sides. The stroke stands half outside the cell. So the clip of the table
/// reaches a pixel past its top and its left as past its right and bottom.
#[test]
fn a_plain_cell_draws_its_top_and_left_hairline_inside_the_table_clip() {
    let (mut state, _, _) = styled_table();
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    let ops = surface.ops();
    let mut clips: Vec<ambre_draw::Rect> = Vec::new();
    let mut checked = 0;
    for op in ops {
        match op {
            DrawOp::PushClip { rect } => clips.push(*rect),
            DrawOp::PopClip => {
                clips.pop();
            }
            DrawOp::StrokeRect { rect, color, .. } if *color == palette().rule => {
                let Some(clip) = clips.last() else { continue };
                if rect.width() >= f64::from(ui.shaped.layout.page_width.get()) {
                    continue;
                }
                checked += 1;
                assert!(
                    clip.x0 <= rect.x0 - 0.5 && clip.y0 <= rect.y0 - 0.5,
                    "the hairline at {rect:?} stands outside the clip {clip:?}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(checked, 2, "two plain cells");
}

/// Each fill of `colour`, in pixels of the canvas: the transforms the
/// paint pushed around it applied.
fn fills_on_canvas(surface: &RecordingSurface, colour: Color) -> Vec<ambre_draw::Rect> {
    let mut stack = vec![ambre_draw::Affine::IDENTITY];
    let mut out = Vec::new();
    for op in surface.ops() {
        let top = stack
            .last()
            .copied()
            .unwrap_or(ambre_draw::Affine::IDENTITY);
        match op {
            DrawOp::PushTransform { transform } => stack.push(top * *transform),
            DrawOp::PopTransform => {
                stack.pop();
            }
            DrawOp::FillRect { rect, color } if *color == colour => {
                out.push(top.transform_rect_bbox(*rect));
            }
            _ => {}
        }
    }
    out
}

/// The sheets on the canvas, each one a box in pixels of the canvas.
fn sheets_on_canvas(surface: &RecordingSurface) -> Vec<ambre_draw::Rect> {
    fills_on_canvas(surface, palette().sheet)
}

/// Whether `line` is a band one pixel thick that touches `sheet` from
/// outside on the side `side` names.
fn edge_of(sheet: ambre_draw::Rect, line: ambre_draw::Rect) -> Option<&'static str> {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let thin_x = near(line.width(), 1.0);
    let thin_y = near(line.height(), 1.0);
    let along_y = line.y0 <= sheet.y0 + 1e-6 && line.y1 >= sheet.y1 - 1e-6;
    let along_x = line.x0 <= sheet.x0 + 1e-6 && line.x1 >= sheet.x1 - 1e-6;
    if thin_x && along_y && near(line.x1, sheet.x0) {
        Some("left")
    } else if thin_x && along_y && near(line.x0, sheet.x1) {
        Some("right")
    } else if thin_y && along_x && near(line.y1, sheet.y0) {
        Some("top")
    } else if thin_y && along_x && near(line.y0, sheet.y1) {
        Some("bottom")
    } else {
        None
    }
}

/// The sides of `sheet` the lines outline, in the order left, right, top,
/// bottom.
fn outlined(sheet: ambre_draw::Rect, lines: &[ambre_draw::Rect]) -> Vec<&'static str> {
    let found: Vec<_> = lines
        .iter()
        .filter_map(|line| edge_of(sheet, *line))
        .collect();
    ["left", "right", "top", "bottom"]
        .into_iter()
        .filter(|side| found.contains(side))
        .collect()
}

/// `PROSE-UI-425`: each sheet is outlined by a line one canvas pixel wide,
/// in the theme's `sheet_border`, at 100 % and at 200 %. Nothing else is
/// filled past the edge of a sheet: no shadow falls on the ground.
#[test]
fn a_sheet_is_outlined_by_one_pixel_of_the_theme_and_casts_no_shadow() {
    let (_, shaped) = laid_out(120, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1800.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    assert!(ui.column.page_count.get() > 2, "several pages");
    for zoom in [1.0, 2.0] {
        let factor = ambre_core::Scale::<Doc, View>::new(zoom).expect("a zoom");
        let _ = ui.zoom_to(factor);
        let surface = paint(&mut ui);
        let sheets = sheets_on_canvas(&surface);
        let lines = fills_on_canvas(&surface, palette().sheet_border);
        assert!(!sheets.is_empty(), "a sheet at {zoom}");
        for sheet in &sheets {
            assert_eq!(
                outlined(*sheet, &lines),
                ["left", "right", "top", "bottom"],
                "the four sides of {sheet:?} at {zoom}"
            );
        }
        assert_eq!(lines.len(), sheets.len() * 4, "no other line at {zoom}");
        // Nothing but the line lands past a sheet: no ring of a shadow.
        let mut stack = vec![ambre_draw::Affine::IDENTITY];
        for op in surface.ops() {
            let top = stack
                .last()
                .copied()
                .unwrap_or(ambre_draw::Affine::IDENTITY);
            match op {
                DrawOp::PushTransform { transform } => stack.push(top * *transform),
                DrawOp::PopTransform => {
                    stack.pop();
                }
                DrawOp::FillRect { rect, color } if *color != palette().sheet_border => {
                    let on_canvas = top.transform_rect_bbox(*rect);
                    assert!(
                        sheets.iter().any(|sheet| on_canvas.x0 >= sheet.x0 - 1e-6
                            && on_canvas.x1 <= sheet.x1 + 1e-6
                            && on_canvas.y0 >= sheet.y0 - 1e-6
                            && on_canvas.y1 <= sheet.y1 + 1e-6),
                        "a fill past the sheet at {zoom}: {on_canvas:?}"
                    );
                }
                _ => {}
            }
        }
    }
}

/// `PROSE-UI-426`: with the page breaks hidden, the sheets touch and read
/// as one sheet. No line and no shadow cross the seam between two sheets.
/// The line runs down the sides of each, over the first and under the last.
#[test]
fn hidden_page_breaks_draw_no_line_and_no_shadow_between_the_sheets() {
    use crate::ui::column::PageBreaks;
    let (_, shaped) = laid_out(70, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(8000.0));
    ui.apply_layout(shaped);
    let _ = ui.set_page_breaks(PageBreaks::Hidden);
    let count = ui.column.page_count.get() as usize;
    assert!(count >= 3, "{count} pages");
    let surface = paint(&mut ui);
    let sheets = sheets_on_canvas(&surface);
    assert_eq!(sheets.len(), count, "every sheet on the tall canvas");
    for pair in sheets.windows(2) {
        assert!((pair[0].y1 - pair[1].y0).abs() < 1e-3, "the sheets touch");
    }
    let lines = fills_on_canvas(&surface, palette().sheet_border);
    for (at, sheet) in sheets.iter().enumerate() {
        let mut want = vec!["left", "right"];
        if at == 0 {
            want.push("top");
        }
        if at + 1 == count {
            want.push("bottom");
        }
        assert_eq!(outlined(*sheet, &lines), want, "sheet {at}");
    }
    assert_eq!(lines.len(), count * 2 + 2, "no line between two sheets");
    // Nothing is filled across the seam but the two sheets themselves.
    let seam = sheets[0].y1;
    let mut stack = vec![ambre_draw::Affine::IDENTITY];
    for op in surface.ops() {
        let top = stack
            .last()
            .copied()
            .unwrap_or(ambre_draw::Affine::IDENTITY);
        match op {
            DrawOp::PushTransform { transform } => stack.push(top * *transform),
            DrawOp::PopTransform => {
                stack.pop();
            }
            DrawOp::FillRect { rect, color } if *color != palette().sheet => {
                let on_canvas = top.transform_rect_bbox(*rect);
                assert!(
                    !(on_canvas.y0 < seam
                        && on_canvas.y1 > seam
                        && on_canvas.x0 < sheets[0].x1
                        && on_canvas.x1 > sheets[0].x0),
                    "a fill across the seam: {on_canvas:?}"
                );
            }
            _ => {}
        }
    }
}

/// A paragraph that opens on "Once upon a time" and runs on for many
/// lines, its letter dropped over three.
fn dropped_paragraph() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let words = "upon a time there was a quick brown fox that jumped over the lazy dog. ";
    let text = format!("Once {}", words.repeat(4));
    let block = append(&mut state, BlockInit::Paragraph, &text);
    let caret = (block, Pos::<DocChar>::new(1));
    state.handle_command(ProseCommand::SetSelectionDropCap {
        anchor: caret,
        focus: caret,
        edit: crate::message::DropCapEdit {
            place: Some(crate::message::DropCapPlace::Dropped),
            ..crate::message::DropCapEdit::default()
        },
    });
    state
}

/// `PROSE-FEAT-391`: the letter is one glyph run of its own, in the ink of
/// the text. Its baseline is the third line's, left of the first line.
#[test]
fn a_drop_cap_paints_its_letter_beside_its_lines() {
    let mut state = dropped_paragraph();
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    let runs: Vec<(u32, Option<Color>, f64, f64)> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                glyph_count,
                color,
                transform,
            } => {
                let at = transform.translation();
                Some((glyph_count.get(), *color, at.x, at.y))
            }
            _ => None,
        })
        .collect();
    let (_, color, x, y) = *runs
        .iter()
        .find(|(count, ..)| *count == 1)
        .expect("the letter is drawn alone");
    assert_eq!(color, Some(palette().text));
    let mut baselines: Vec<f64> = runs
        .iter()
        .filter(|(count, ..)| *count > 1)
        .map(|(.., y)| *y)
        .collect();
    baselines.sort_by(f64::total_cmp);
    baselines.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert!(baselines.len() > 3, "{baselines:?}");
    assert!((y - baselines[2]).abs() < 1.0, "{y} against {baselines:?}");
    let text_x = runs
        .iter()
        .filter(|(count, .., at)| *count > 1 && (*at - baselines[0]).abs() < 0.5)
        .map(|(_, _, x, _)| *x)
        .fold(f64::INFINITY, f64::min);
    let under_x = runs
        .iter()
        .filter(|(count, .., at)| *count > 1 && (*at - baselines[3]).abs() < 0.5)
        .map(|(_, _, x, _)| *x)
        .fold(f64::INFINITY, f64::min);
    assert!(x < text_x, "the letter at {x}, the text at {text_x}");
    assert!((x - under_x).abs() < 1.0, "the letter stands on the indent");
}

/// `PROSE-IO-178`: the print walks the page as the screen does, so the PDF
/// holds the letter before the rest of its word.
#[test]
fn a_drop_cap_prints_its_letter_into_the_pdf() {
    use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
    let compact = |t: &str| t.split_whitespace().collect::<String>();
    let mut state = dropped_paragraph();
    let mut ui = view_of(&mut state);
    let mut document = PrintDocument::new(PrintPage {
        width: PrintLength::<Pt>::new(1200.0),
        height: PrintLength::<Pt>::new(4000.0),
    });
    let mut tables = RecorderTables::default();
    let mut recorder = ListRecorder::new(&mut document, &mut tables);
    ui.paint(&mut recorder, &palette());
    recorder.finish();
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let Ok(ambre_convert::Converted::File(bytes)) =
        converter.convert(&ambre_convert::Conversion::WritePdf { document })
    else {
        panic!("the page writes");
    };
    let read = pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads");
    assert!(
        compact(&read).contains("Onceuponatime"),
        "read back: {read:?}"
    );
}

/// `PROSE-UI-477`: each cell of a selection of cells is tinted over its whole
/// box, under its text, and no text selection is drawn. A print tints none.
#[test]
fn a_selection_of_cells_tints_each_cell_whole_and_draws_no_text_selection() {
    use crate::logic::tables::tests::first_block_of;
    let (mut state, first_cell, second_cell) = styled_table();
    let head = block_id(first_block_of(&state, first_cell));
    let second = block_id(first_block_of(&state, second_cell));
    let mut ui = view_of(&mut state);
    ui.cursor = Some(CursorPosition {
        block_id: second,
        offset: Pos::<DocChar>::new(1),
        anchor: Some((head, Pos::<DocChar>::ZERO)),
    });
    let tint = palette().accent.multiply_alpha(0.2);
    let tinted = |op: &DrawOp| matches!(op, DrawOp::FillRect { color, .. } if *color == tint);
    let surface = paint(&mut ui);
    assert_eq!(
        surface.count(tinted),
        Count::<ambre_draw::testing::Ops>::of(2),
        "one tint per cell, and no box per selected glyph run"
    );
    assert!(first(&surface, tinted) < first(&surface, glyphs));
    let mut printed = RecordingSurface::new();
    ui.print_page(&mut printed, Pos::<crate::message::Page>::ZERO);
    assert_eq!(
        printed.count(tinted),
        Count::<ambre_draw::testing::Ops>::ZERO
    );
}

/// `PROSE-UI-484`: each edge is drawn in its own line and colour, on screen
/// and in a print. A dashed edge fills pieces, and a double one two bands.
#[test]
fn each_edge_draws_in_its_own_line_and_colour() {
    use crate::logic::tables::tests::{document_with_table, pos};
    use ambre_core::{BorderLine, BorderPen, BorderPreset, Rgb};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let mut draw = |at, preset, line, colour| {
        let command = ProseCommand::DrawTableBorders(crate::message::TableBorders {
            table_id: block_id(table),
            start: pos(at),
            end: pos(at),
            preset,
            pen: BorderPen {
                line,
                colour: Some(Rgb::from_bits(colour)),
            },
        });
        assert!(state.handle_command(command).update.is_some());
    };
    draw((0, 0), BorderPreset::Top, BorderLine::Dashed, 0x00ff_0000);
    draw(
        (0, 1),
        BorderPreset::Bottom,
        BorderLine::Double,
        0x0000_00ff,
    );
    let mut ui = view_of(&mut state);
    let surface = paint(&mut ui);
    let red = Color::from_rgba8(0xff, 0, 0, 0xff);
    let blue = Color::from_rgba8(0, 0, 0xff, 0xff);
    let of = |ink: Color| move |op: &DrawOp| matches!(op, DrawOp::FillRect { color, .. } if *color == ink);
    assert!(
        surface.count(of(red)) > Count::<ambre_draw::testing::Ops>::of(4),
        "a dashed top edge draws many pieces"
    );
    assert_eq!(
        surface.count(of(blue)),
        Count::<ambre_draw::testing::Ops>::of(2),
        "a double bottom edge draws two bands"
    );
    let mut printed = RecordingSurface::new();
    ui.print_page(&mut printed, Pos::<crate::message::Page>::ZERO);
    assert_eq!(
        printed.count(of(blue)),
        Count::<ambre_draw::testing::Ops>::of(2),
        "the PDF draws the same walk"
    );
}

/// `PROSE-UI-482`: a table that runs onto a second page draws its header
/// rows again at the top of that page, and its body below them.
#[test]
fn the_header_rows_are_drawn_again_on_each_page_the_table_runs_onto() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 60, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let head = cell_at(&state, table, 0, 0);
    type_in(&mut state, head, "Name");
    for row in 1..60 {
        let cell = cell_at(&state, table, row, 0);
        type_in(&mut state, cell, "value");
    }
    state.handle_command(ProseCommand::RepeatHeaderRows {
        table_id: block_id(table),
        through: Pos::new(0),
    });
    let ui = view_of(&mut state);
    let body = ui.shaped.layout.body_height();
    let laid = ui
        .shaped
        .layout
        .blocks
        .iter()
        .find(|block| block.block_id == table)
        .expect("the table is laid out")
        .clone();
    assert!(
        !laid.split_points.is_empty(),
        "the table runs onto a second page"
    );
    let shape = &ui.shaped.tables[&table];
    let head_height = shape.row_top(Pos::new(1)).expect("the header row");
    assert_eq!(
        laid.head, head_height,
        "each continuation keeps room for the header"
    );
    assert!(
        laid.continuation_heights
            .iter()
            .all(|height| *height <= body + Px::<Doc>::new(0.5))
    );

    let mut frame = super::Frame::default();
    let second = laid.page_start + Len::<crate::message::Page>::ONE;
    ui.resolve_page(&mut frame, second, Px::<Surface>::ZERO);
    let tables: Vec<_> = frame
        .pages
        .iter()
        .flat_map(|page| page.items.iter())
        .filter_map(|item| match item {
            super::PageItem::Table { clip, cells } => Some((*clip, cells.clone())),
            _ => None,
        })
        .collect();
    let clip = tables
        .first()
        .expect("the table shows on the second page")
        .0;
    let cells: Vec<_> = tables.into_iter().flat_map(|(_, cells)| cells).collect();
    let header_block = first_block_of(&state, head);
    let top = clip.y0 + 1.0;
    let header = cells
        .iter()
        .find(|cell| {
            cell.blocks
                .iter()
                .any(|block| block.key == RunKey::Block(header_block))
        })
        .expect("the header row is drawn again");
    assert!((header.bounds.y0 - top).abs() < 0.5, "it opens the page");
    let below = cells
        .iter()
        .filter(|cell| cell.bounds.y0 > header.bounds.y0)
        .map(|cell| cell.bounds.y0)
        .fold(f64::MAX, f64::min);
    assert!(
        (below - (top + f64::from(head_height.get()))).abs() < 0.5,
        "the body runs on under it: {below} after {top}"
    );
}
