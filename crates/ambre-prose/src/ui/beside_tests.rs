//! The view of a picture with text beside it: what a press takes, and what
//! the page draws before the document answers.

use super::input::{ProseInput, ProseKey};
use super::state::{ProseUiState, SendResult};
use super::tests::{append, view_at};
use crate::logic::ProseState;
use crate::logic::layout::fonts::{register_faces, shipped_faces};
use crate::logic::outcome::tree_id;
use crate::logic::tests::hash_of;
use crate::message::{BlockId, BlockInit, DocChar, ImageAlign, ImageWrap, Page, ProseCommand};
use ambre_core::index::Pos;
use ambre_core::{Instant, PageLoad, PeerId, Px, Size, Validated, View};

/// A picture of 300 pixels by 200, the text beside it, and what stands under.
struct Scene {
    logic: ProseState,
    ui: ProseUiState,
    picture: BlockId,
    beside: BlockId,
    /// A short second text beside it.
    second: BlockId,
    under: BlockId,
}

fn words(count: usize) -> String {
    vec!["word"; count].join(" ")
}

impl Scene {
    /// `count` words beside the picture, then a short text. The code under
    /// them never runs beside.
    fn new(count: usize, align: ImageAlign) -> Self {
        let mut logic = ProseState::with_peer(PeerId::new(1)).expect("a document");
        logic.load_faces(&shipped_faces());
        let first = logic.root_blocks()[0];
        let _ = logic.insert_picture(
            None,
            Some(first),
            &hash_of('a'),
            &Validated::new("a square"),
            Size::new(Px::new(300.0), Px::new(200.0)),
        );
        let picture = logic.root_blocks()[1];
        let beside = append(&mut logic, BlockInit::Paragraph, &words(count));
        let second = append(&mut logic, BlockInit::Paragraph, "and a word");
        let under = append(&mut logic, BlockInit::CodeBlock { lang: None }, "code");
        logic.handle_command(ProseCommand::SetImageAlign {
            block_id: picture,
            align,
        });
        logic.handle_command(ProseCommand::SetImageWrap {
            block_id: picture,
            wrap: ImageWrap::Side,
        });
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut scene = Self {
            logic,
            ui,
            picture,
            beside,
            second,
            under,
        };
        scene.lay();
        scene
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    /// Hand `input` to the view. Its commands wait in the answer.
    fn input(&mut self, input: &ProseInput) -> Vec<ProseCommand> {
        let mut sent = Vec::new();
        let _ = self.ui.handle_input(input, &mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        sent
    }

    /// The document answers `sent`, and the view takes the new layout.
    fn answer(&mut self, sent: Vec<ProseCommand>) {
        for command in sent {
            for event in &self.logic.handle_view_command(command).display {
                self.ui.apply_event(event);
            }
        }
        self.lay();
    }

    /// Shape what the document has not answered, as the host does each frame.
    fn shape(&mut self) {
        let mut font_cx = parley::FontContext::new();
        for bytes in shipped_faces() {
            register_faces(&mut font_cx, &bytes);
        }
        self.ui
            .shape_draft(&mut font_cx, &mut parley::LayoutContext::new());
    }

    /// Where the first page draws the top of `block`.
    fn top(&self, block: BlockId) -> f32 {
        let (pieces, _) = self.ui.pieces(Pos::<Page>::ZERO);
        let piece = pieces.iter().find(|piece| {
            self.ui.shaped.block(piece.index).map(|b| b.block_id) == Some(tree_id(block))
        });
        piece.expect("drawn on the first page").fragment.top.get()
    }

    /// Press the window `dx`, `dy` from the top left corner of the picture.
    fn press(&mut self, dx: f32, dy: f32) {
        let frame = self.ui.picture_box(self.picture).expect("a drawn picture");
        let scale = self.ui.viewport.scale();
        let left = self.ui.column.left(&self.ui.viewport).get();
        let at = view_at(
            left + (frame.origin.x.get() + dx) * scale,
            (frame.origin.y - self.ui.viewport.scroll_y).get() * scale + dy * scale,
        );
        let _ = self.input(&ProseInput::Press {
            at,
            mods: ambre_commands::ModifierKeys::NONE,
            now: Instant::<PageLoad>::new(0.0),
        });
        let _ = self.input(&ProseInput::Release);
    }
}

/// `PROSE-UI-744`: a press in the box of the picture selects it. A press
/// beside it puts the caret in the text there, even under its last line.
#[test]
fn a_press_beside_a_picture_goes_to_the_text_there() {
    for (align, beside) in [(ImageAlign::Left, 420.0), (ImageAlign::Right, -120.0)] {
        for (down, second) in [(4.0, false), (30.0, false), (190.0, true)] {
            let mut scene = Scene::new(25, align);
            scene.press(150.0, 100.0);
            assert_eq!(scene.ui.picture_selected(), Some(scene.picture));
            scene.press(beside, down);
            assert_eq!(scene.ui.picture_selected(), None, "{align:?} {down}");
            let caret = scene.ui.cursor.expect("a caret");
            let text = if second { scene.second } else { scene.beside };
            assert_eq!(caret.block_id, text, "{align:?} {down}");
        }
    }
}

/// `PROSE-UI-745`: what the view draws of a text typed beside a picture
/// stands where the document puts it. The block under the picture waits for
/// the text to pass the foot of the picture.
#[test]
fn the_block_under_a_picture_moves_only_when_the_text_passes_it() {
    let mut moved = Vec::new();
    for typed in [4_usize, 30, 80, 200] {
        let mut scene = Scene::new(20, ImageAlign::Left);
        let was = scene.top(scene.under);
        scene.ui.set_caret((scene.beside, Pos::<DocChar>::ZERO));
        let sent = scene.input(&ProseInput::Text(format!("{} ", words(typed))));
        scene.shape();
        let drawn = scene.top(scene.under);
        scene.answer(sent);
        let laid = scene.top(scene.under);
        assert!((drawn - laid).abs() < 0.6, "{typed}: {drawn}, then {laid}");
        moved.push(laid > was + 0.6);
    }
    assert_eq!(moved, [false, false, true, true]);
}

/// `PROSE-UI-745`: a line typed over the picture moves the picture, its text
/// and the block under it by the same height.
#[test]
fn a_text_that_grows_above_moves_the_picture_and_its_text() {
    let mut scene = Scene::new(20, ImageAlign::Left);
    let first = scene.logic.root_blocks()[0];
    let all = [scene.picture, scene.beside, scene.under];
    scene.ui.set_caret((first, Pos::<DocChar>::ZERO));
    let sent = scene.input(&ProseInput::Text(words(60)));
    scene.shape();
    let drawn = all.map(|block| scene.top(block));
    scene.answer(sent);
    for (block, drawn) in all.into_iter().zip(drawn) {
        let laid = scene.top(block);
        assert!((drawn - laid).abs() < 0.6, "{drawn}, then {laid}");
    }
}

/// `PROSE-UI-745`: the paragraph that Enter opens beside a picture is drawn
/// as the document lays it, with its short lines first.
#[test]
fn the_paragraph_enter_opens_beside_a_picture_keeps_its_place() {
    let mut scene = Scene::new(120, ImageAlign::Left);
    scene.ui.set_caret((scene.beside, Pos::<DocChar>::new(150)));
    let sent = scene.input(&ProseInput::Key {
        key: ProseKey::Enter,
        mods: ambre_commands::ModifierKeys::NONE,
    });
    scene.shape();
    let drawn = scene.top(scene.under);
    let ends = |run: &crate::logic::layout::run::ShapedRun| -> Vec<_> {
        run.data()
            .lines()
            .map(|(line, _)| line.text_range())
            .collect()
    };
    let ghost = ends(&scene.ui.ghost().expect("the new paragraph is drawn").run);
    scene.answer(sent);
    let opened = scene.logic.root_blocks()[3];
    assert_eq!(ghost, ends(&scene.ui.shaped.blocks[&tree_id(opened)]));
    let laid = scene.top(scene.under);
    assert!((drawn - laid).abs() < 0.6, "{drawn}, then {laid}");
}
