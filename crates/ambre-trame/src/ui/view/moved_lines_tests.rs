//! A peer moves the lines of the sheet while the view and the Logic thread
//! have messages on their way to each other (`TRAME-UI-282`, `TRAME-UI-283`).
//!
//! Each line carries a label nobody writes on: column A names the row, and row
//! 1 names the column. A text then says by itself whether it landed on the
//! line its author saw, whatever moved in between.

use super::*;
use crate::TrameState;
use crate::logic::gestures;
use crate::message::{HeaderRow, SortOrder, TrameRefusal};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[path = "band_tests.rs"]
mod bands;

/// A view, its Logic state and a peer. The messages wait in three queues.
struct Table {
    rig: Rig,
    state: TrameState,
    peer: TrameState,
    to_logic: VecDeque<Note<TrameCommand>>,
    to_view: VecDeque<Note<TrameEvent>>,
    /// The own changes of the lines the screen does not show yet.
    unseen: usize,
    /// What the state wrote, on its way to the peer.
    to_peer: VecDeque<ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// The refusals and the texts given back.
    told: Vec<&'static str>,
}

/// A message, or the mark of an own change of the lines. The mark goes to the
/// Logic thread and back twice: once with the change, once with the cells the
/// view asked for then.
enum Note<T> {
    Says(T),
    Mark(Trip),
}

#[derive(Clone, Copy)]
enum Trip {
    Change,
    Cells,
}

const ROWS: u32 = 6;
const COLS: u32 = 5;

fn row(n: u32) -> Pos<Row> {
    Pos::<Row>::new(n)
}

fn col(n: u32) -> Pos<Col> {
    Pos::<Col>::new(n)
}

impl Table {
    /// Rows `r1` to `r5` and columns `c1` to `c4`, and every side up to date.
    fn new() -> Self {
        // A third side wrote the labels, so no undo takes them away.
        let mut author = TrameState::new();
        let labels = (1..ROWS)
            .map(|r| (at(r, 0), format!("r{r}")))
            .chain((1..COLS).map(|c| (at(0, c), format!("c{c}"))))
            .collect();
        author.handle_command(TrameCommand::SetCellsBatch { cells: labels });
        let base = author.export_snapshot();
        let mut state = TrameState::new();
        let mut peer = TrameState::new();
        for side in [&mut state, &mut peer] {
            side.import_snapshot(&base).expect("a fresh snapshot reads");
        }
        let mut table = Self {
            rig: Rig::new(),
            to_view: state.whole_state().into_iter().map(Note::Says).collect(),
            state,
            peer,
            to_logic: VecDeque::new(),
            to_peer: VecDeque::new(),
            told: Vec::new(),
            unseen: 0,
        };
        table.settle();
        table
    }

    /// The view paints, and what it sent joins the queue.
    fn frame(&mut self) {
        self.rig.frame();
        self.collect();
    }

    fn collect(&mut self) {
        self.to_logic
            .extend(self.rig.sent().into_iter().map(Note::Says));
    }

    /// The user changed the lines of their own sheet.
    fn own_change(&mut self) {
        self.collect();
        self.to_logic.push_back(Note::Mark(Trip::Change));
        self.unseen += 1;
    }

    /// The Logic thread takes the next command.
    fn logic_step(&mut self) -> bool {
        self.collect();
        let Some(cmd) = self.to_logic.pop_front() else {
            return false;
        };
        let cmd = match cmd {
            Note::Says(cmd) => cmd,
            Note::Mark(trip) => {
                self.to_view.push_back(Note::Mark(trip));
                return true;
            }
        };
        let out = self.state.handle_command(cmd);
        self.to_view.extend(out.display.into_iter().map(Note::Says));
        self.to_peer.extend(out.update);
        true
    }

    /// The view hears the next event.
    fn view_step(&mut self) -> bool {
        let Some(event) = self.to_view.pop_front() else {
            return false;
        };
        let event = match event {
            Note::Says(event) => event,
            Note::Mark(Trip::Change) => {
                self.collect();
                self.to_logic.push_back(Note::Mark(Trip::Cells));
                return true;
            }
            Note::Mark(Trip::Cells) => {
                self.unseen -= 1;
                return true;
            }
        };
        match &event {
            TrameEvent::Error {
                refusal: TrameRefusal::LinesMoved,
            } => self.told.push("refused"),
            TrameEvent::EditTargetGone { .. } => self.told.push("gone"),
            _ => {}
        }
        self.rig.answer(event);
        self.collect();
        true
    }

    /// The peer runs `cmd`, and the state merges it.
    fn peer_runs(&mut self, cmd: impl Into<gestures::Gesture>) {
        if let Some(delta) = self.peer.act(cmd).update {
            let events = self.state.apply_remote(&delta);
            self.to_view.extend(events.into_iter().map(Note::Says));
        }
    }

    /// The peer takes what the state wrote.
    fn peer_hears(&mut self) {
        for delta in std::mem::take(&mut self.to_peer) {
            self.peer.apply_remote(&delta);
        }
    }

    /// Run every side until nothing waits.
    fn settle(&mut self) {
        for _ in 0..400 {
            self.frame();
            let ran = self.logic_step();
            if !self.view_step() && !ran {
                self.peer_hears();
                return;
            }
        }
        panic!("the sides never settle");
    }

    /// Every text of the document, with the labels of its row and column.
    fn texts(&mut self) -> BTreeMap<String, Vec<(String, String)>> {
        let mut fresh = TrameState::new();
        fresh
            .import_snapshot(&self.state.export_snapshot())
            .expect("a fresh snapshot reads");
        let out = fresh.handle_command(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::nth(1),
            row_start: row(0),
            row_end: row(40),
            col_start: col(0),
            col_end: col(40),
        });
        let cells: BTreeMap<(u32, u32), String> = out
            .display
            .into_iter()
            .find_map(|e| match e {
                TrameEvent::ViewportData { cells, .. } => Some(cells),
                _ => None,
            })
            .expect("the window is answered")
            .into_iter()
            .filter(|cell| !cell.raw.is_empty())
            .map(|cell| ((cell.row.get(), cell.col.get()), cell.raw))
            .collect();
        let mut texts: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for ((r, c), text) in &cells {
            let label = |r, c| cells.get(&(r, c)).cloned().unwrap_or_default();
            texts
                .entry(text.clone())
                .or_default()
                .push((label(*r, 0), label(0, *c)));
        }
        texts
    }

    /// Every text the document holds.
    fn state_labels(&mut self) -> BTreeSet<String> {
        self.texts().into_keys().collect()
    }

    /// The labels the screen shows for the cell at `r`, `c`.
    fn seen(&self, r: u32, c: u32) -> (String, String) {
        let view = &self.rig.view;
        (view.cell_seed(at(r, 0)), view.cell_seed(at(0, c)))
    }

    /// The user cuts `block`, and the blob of the cut reaches the clipboard.
    fn cuts(&mut self, block: CellRect) -> ambre_bus::ClipboardBlob {
        self.rig.view.state.select_rect(block);
        self.view_sends(self.rig.view.set_active_cmd());
        let _ = self.rig.view.clipboard_write(ClipboardWrite::Cut);
        self.settle();
        self.rig.view.poll_clipboard().expect("the cut answered")
    }

    fn view_sends(&mut self, cmd: TrameCommand) {
        let _ = self.rig.view.send_command_lossless(cmd);
        self.collect();
    }

    /// The user selects the cell at `r`, `c` and types `text` in it.
    fn types(&mut self, r: u32, c: u32, text: &str) {
        self.rig.view.select_cell(at(r, c));
        self.rig.type_text(text);
        self.rig.key(Key::Enter);
        self.frame();
    }
}

/// One thing that happens. A number is a row or a column of the screen of the
/// one who acts.
#[derive(Clone, Copy, Debug)]
enum Step {
    Types(u32, u32),
    Pastes(u32, u32),
    Opens(u32, u32),
    Commits,
    Clears(u32, u32),
    InsertsRow(u32),
    Names(u32),
    Adds,
    InsertsCol(u32),
    DeletesRow(u32),
    MovesRow(u32, u32),
    Undoes,
    Redoes,
    PeerInsertsRow(u32),
    PeerInsertsCol(u32),
    PeerDeletesRow(u32),
    PeerDeletesCol(u32),
    PeerMovesRow(u32, u32),
    PeerSorts(bool),
    PeerHears,
    LogicRuns,
    ViewHears,
}

fn step() -> impl Strategy<Value = Step> {
    let r = 1..ROWS + 1;
    let c = 1..COLS;
    prop_oneof![
        6 => (r.clone(), c.clone()).prop_map(|(r, c)| Step::Types(r, c)),
        2 => (r.clone(), c.clone()).prop_map(|(r, c)| Step::Pastes(r, c)),
        2 => (r.clone(), c.clone()).prop_map(|(r, c)| Step::Opens(r, c)),
        2 => Just(Step::Commits),
        2 => (r.clone(), c.clone()).prop_map(|(r, c)| Step::Clears(r, c)),
        2 => r.clone().prop_map(Step::InsertsRow),
        1 => r.clone().prop_map(Step::Names),
        2 => Just(Step::Adds),
        1 => c.clone().prop_map(Step::InsertsCol),
        2 => r.clone().prop_map(Step::DeletesRow),
        1 => (r.clone(), r.clone()).prop_map(|(a, b)| Step::MovesRow(a, b)),
        2 => Just(Step::Undoes),
        1 => Just(Step::Redoes),
        3 => r.clone().prop_map(Step::PeerInsertsRow),
        1 => c.clone().prop_map(Step::PeerInsertsCol),
        2 => r.clone().prop_map(Step::PeerDeletesRow),
        1 => c.prop_map(Step::PeerDeletesCol),
        1 => (r.clone(), r).prop_map(|(a, b)| Step::PeerMovesRow(a, b)),
        1 => any::<bool>().prop_map(Step::PeerSorts),
        2 => Just(Step::PeerHears),
        8 => Just(Step::LogicRuns),
        12 => Just(Step::ViewHears),
    ]
}

/// What the user meant by each text, and what may have taken one away.
#[derive(Default)]
struct Meant {
    /// The labels the screen showed at the cell of each text.
    texts: BTreeMap<String, (String, String)>,
    /// The rows the user chose to delete.
    deleted: BTreeSet<String>,
    /// A text may be nowhere: the peer deleted a line, or the user wrote on a
    /// cell again or took a step of the history.
    lossy: bool,
}

/// Run `steps`, settle, and check each text and each label.
fn play(steps: &[Step]) -> Result<(), TestCaseError> {
    let mut table = Table::new();
    let mut meant = Meant::default();
    let mut peer_deleted: BTreeSet<String> = BTreeSet::new();
    let mut open: Option<(String, (String, String))> = None;
    for (n, step) in steps.iter().enumerate() {
        let text = format!("t{n}");
        let editing = table.rig.view.is_editing();
        // A user reads the screen before they pick a cell of it. After an own
        // change of the lines, they wait to see it.
        let blind = table.unseen > 0
            && matches!(
                step,
                Step::Types(..)
                    | Step::Pastes(..)
                    | Step::Opens(..)
                    | Step::Clears(..)
                    | Step::InsertsRow(_)
                    | Step::InsertsCol(_)
                    | Step::DeletesRow(_)
                    | Step::MovesRow(..)
                    | Step::Names(_)
                    | Step::Adds
            );
        if blind {
            continue;
        }
        match *step {
            Step::Types(r, c) | Step::Pastes(r, c) | Step::Opens(r, c) if !editing => {
                let labels = table.seen(r, c);
                // A new line has no label, so nothing tells it apart.
                if labels.0.is_empty() || labels.1.is_empty() {
                    continue;
                }
                // The user's own name of a row can still come back refused. It
                // tells the row apart only once the document holds it.
                if meant.texts.contains_key(&labels.0) && !table.state_labels().contains(&labels.0)
                {
                    continue;
                }
                meant.lossy |= meant.texts.values().any(|l| *l == labels);
                match step {
                    Step::Types(..) => table.types(r, c, &text),
                    Step::Pastes(..) => {
                        table.rig.view.select_cell(at(r, c));
                        table.rig.view.grid_paste_text(&text);
                    }
                    _ => {
                        table.rig.view.select_cell(at(r, c));
                        table.rig.type_text(&text);
                        open = Some((text, labels));
                        continue;
                    }
                }
                meant.texts.insert(text, labels);
            }
            Step::Commits => {
                if let Some((text, labels)) = open.take() {
                    meant.lossy |= meant.texts.values().any(|l| *l == labels);
                    meant.texts.insert(text, labels);
                    table.rig.key(Key::Enter);
                    table.frame();
                }
            }
            Step::Clears(r, c) if !editing => {
                let labels = table.seen(r, c);
                if labels.0.is_empty() || labels.1.is_empty() {
                    continue;
                }
                meant.lossy |= meant.texts.values().any(|l| *l == labels);
                table.rig.view.select_cell(at(r, c));
                table.rig.key(Key::Delete);
            }
            Step::InsertsRow(r) if !editing => {
                table.rig.view.insert_row_at(row(r));
                table.own_change();
            }
            // The user inserts a row and types its label at once.
            Step::Names(r) if !editing => {
                table.rig.view.insert_row_at(row(r));
                table.own_change();
                table.rig.type_text(&text);
                table.rig.key(Key::Enter);
                table.frame();
                meant.texts.insert(text.clone(), (text, String::new()));
            }
            // The user names a new row, in the first empty one below the data.
            Step::Adds if !editing => {
                let last = (0..40).rfind(|r| !table.seen(*r, 0).0.is_empty());
                table.types(last.map_or(1, |r| r + 1), 0, &text);
                meant.texts.insert(text.clone(), (text, String::new()));
            }
            Step::InsertsCol(c) if !editing => {
                table.rig.view.insert_col_at(col(c));
                table.own_change();
            }
            Step::DeletesRow(r) if !editing => {
                let (label, _) = table.seen(r, 0);
                if label.is_empty() {
                    continue;
                }
                meant.deleted.insert(label);
                meant.lossy = true;
                table.rig.view.select_cell(at(r, 1));
                table.view_sends(TrameCommand::DeleteSelectedRows);
                table.own_change();
            }
            Step::MovesRow(from, to) if !editing && from != to => {
                table.view_sends(TrameCommand::MoveRow {
                    from: row(from),
                    to: row(to),
                });
                table.own_change();
            }
            Step::Undoes if !editing => {
                meant.lossy = true;
                table.view_sends(TrameCommand::Undo);
                table.own_change();
            }
            Step::Redoes if !editing => {
                meant.lossy = true;
                table.view_sends(TrameCommand::Redo);
                table.own_change();
            }
            Step::PeerInsertsRow(r) => table.peer_runs(gestures::insert(row(r))),
            Step::PeerInsertsCol(c) => table.peer_runs(gestures::insert(col(c))),
            Step::PeerDeletesRow(r) => {
                peer_deleted.insert(peer_label(&mut table.peer, r, 0));
                meant.lossy = true;
                table.peer_runs(gestures::delete(row(r)));
            }
            Step::PeerDeletesCol(c) => {
                peer_deleted.insert(peer_label(&mut table.peer, 0, c));
                meant.lossy = true;
                table.peer_runs(gestures::delete(col(c)));
            }
            Step::PeerMovesRow(from, to) if from != to => table.peer_runs(TrameCommand::MoveRow {
                from: row(from),
                to: row(to),
            }),
            Step::PeerSorts(up) => table.peer_runs(gestures::sort(
                rect(1, 0, ROWS - 1, 20),
                Len::<Col>::ZERO,
                if up {
                    SortOrder::Ascending
                } else {
                    SortOrder::Descending
                },
                HeaderRow::Absent,
            )),
            Step::PeerHears => table.peer_hears(),
            Step::LogicRuns => {
                table.logic_step();
            }
            Step::ViewHears => {
                table.view_step();
            }
            _ => {}
        }
        table.collect();
    }
    if let Some((text, labels)) = open.take() {
        meant.lossy |= meant.texts.values().any(|l| *l == labels);
        meant.texts.insert(text, labels);
        table.rig.key(Key::Enter);
    }
    table.settle();

    let texts = table.texts();
    for (text, labels) in &meant.texts {
        let held = texts.get(text).cloned().unwrap_or_default();
        for found in &held {
            // A label goes when its own line does, never alone.
            prop_assert_eq!(found, labels, "{} sits on another line", text);
        }
        prop_assert!(held.len() <= 1, "{} was written twice", text);
        if !meant.lossy && table.told.is_empty() {
            prop_assert_eq!(held.len(), 1, "{} was lost in silence", text);
        }
    }
    for label in (1..ROWS).map(|r| format!("r{r}")) {
        if !texts.contains_key(&label) {
            prop_assert!(
                meant.deleted.contains(&label) || peer_deleted.contains(&label),
                "{} was deleted, and nobody chose it",
                label
            );
        }
    }
    Ok(())
}

/// The text the peer's cell at `r`, `c` holds.
fn peer_label(peer: &mut TrameState, r: u32, c: u32) -> String {
    let out = peer.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: row(r),
        row_end: row(r),
        col_start: col(c),
        col_end: col(c),
    });
    let cells = out.display.into_iter().find_map(|e| match e {
        TrameEvent::ViewportData { cells, .. } => Some(cells),
        _ => None,
    });
    cells
        .and_then(|cells| cells.into_iter().next())
        .map(|cell| cell.raw)
        .unwrap_or_default()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    /// `TRAME-UI-282`: whatever a peer does to the lines, and however late each
    /// message is, a text lands on the line its author saw or nowhere. A row
    /// goes only when someone chose that row.
    #[test]
    fn a_write_lands_on_the_line_its_author_saw(
        steps in proptest::collection::vec(step(), 1..40)
    ) {
        play(&steps)?;
    }
}

/// The peer's half of a race: what it does before the view hears of it.
fn after_peer(change: gestures::Gesture) -> Table {
    let mut table = Table::new();
    table.peer_runs(change);
    table
}

/// `TRAME-UI-285`: the user names a new row below the data, and a peer sorts the
/// sheet. The sort puts the last row in the middle. The row below the data stays
/// below them all, so the name takes the place of no other.
#[test]
fn a_row_named_below_the_data_stays_below_a_sort() {
    let steps = [
        Step::PeerDeletesCol(1),
        Step::Names(6),
        Step::LogicRuns,
        Step::LogicRuns,
        Step::PeerSorts(false),
        Step::Redoes,
        Step::PeerDeletesCol(1),
    ];
    play(&steps).expect("each label is still there");
    play(&[Step::PeerSorts(false), Step::Adds]).expect("each label is still there");
}

/// `TRAME-UI-282`: a peer inserts a row above, and each way to write sends its
/// command before the view hears of it. Each lands on the row its author saw.
#[test]
fn each_write_lands_on_its_row_after_an_insert_above() {
    type Act = fn(&mut Table);
    let acts: [(&str, Act); 4] = [
        ("typed", |t| t.types(3, 2, "new")),
        ("pasted", |t| {
            t.rig.view.select_cell(at(3, 2));
            t.rig.view.grid_paste_text("new");
        }),
        ("filled", |t| {
            t.view_sends(TrameCommand::SetCellsBatch {
                cells: vec![(at(3, 2), "new".to_owned())],
            });
        }),
        ("in the bar", |t| {
            t.rig.view.select_cell(at(3, 2));
            t.rig.view.formula.focused = BarFocus::Focused;
            t.rig.view.formula.text = "new".to_owned();
            t.rig.frame();
            t.rig.view.formula.action = Some(FormulaAction::Commit(CommitDirection::Down));
            t.rig.frame();
            t.rig.view.formula.focused = BarFocus::Blurred;
        }),
    ];
    for (name, act) in acts {
        let mut table = after_peer(gestures::insert(row(1)));
        act(&mut table);
        table.settle();
        let texts = table.texts();
        let wanted = vec![("r3".to_owned(), "c2".to_owned())];
        assert_eq!(texts.get("new"), Some(&wanted), "{name}");
        assert!(
            table.told.is_empty(),
            "{name} was refused: {:?}",
            table.told
        );
    }
}

/// `TRAME-UI-282`: a peer's sort inserts and deletes nothing, and still moves
/// the lines. A text follows its row, and a block the sort scattered is
/// refused whole (`TRAME-UI-283`).
#[test]
fn a_write_follows_its_row_through_a_sort_and_a_scattered_block_is_refused() {
    let sort = || {
        gestures::sort(
            rect(1, 0, 5, 4),
            Len::<Col>::ZERO,
            SortOrder::Descending,
            HeaderRow::Absent,
        )
    };
    let mut table = Table::new();
    table.peer_runs(sort());
    table.types(2, 1, "new");
    table.settle();
    let wanted = vec![("r2".to_owned(), "c1".to_owned())];
    assert_eq!(table.texts().get("new"), Some(&wanted));

    let mut table = Table::new();
    table.peer_runs(sort());
    let held = table.texts();
    table.rig.view.state.select_rect(rect(2, 0, 3, 1));
    table.view_sends(table.rig.view.set_active_cmd());
    table.view_sends(TrameCommand::MergeSelection);
    table.view_sends(TrameCommand::DeleteSelectedRows);
    table.settle();
    assert_eq!(table.told, ["refused", "refused"]);
    assert_eq!(table.texts(), held);
}

/// `TRAME-UI-283`: the row a user deletes is gone already, so nothing is
/// deleted in its place, and the user reads why.
#[test]
fn a_delete_of_a_gone_row_takes_no_other() {
    let mut table = after_peer(gestures::delete(row(3)));
    let held = table.texts();
    table.rig.view.select_cell(at(3, 1));
    table.view_sends(TrameCommand::DeleteSelectedRows);
    table.settle();
    assert_eq!(table.told, ["refused"]);
    assert_eq!(table.texts(), held);
}

/// `TRAME-UI-283`: the author of a refused insert counts a new row in. What
/// they typed on it writes over no other row, and comes back in the editor.
#[test]
fn a_text_typed_on_a_refused_new_row_comes_back() {
    let mut table = after_peer(gestures::delete(row(3)));
    let held = table.texts();
    table.rig.view.insert_row_at(row(3));
    table.rig.type_text("new");
    table.rig.key(Key::Enter);
    table.frame();
    table.settle();
    assert_eq!(table.texts(), held);
    let open = table.rig.view.editor.as_ref().map(|e| e.text());
    assert_eq!(open.as_deref(), Some("new"));
}

/// `TRAME-UI-176`: a peer deletes the row of an open editor, before or after
/// its commit leaves. The text stays in the editor, Enter writes it on no
/// other row however often it is pressed, and Escape closes it.
#[test]
fn a_text_whose_row_is_gone_stays_in_the_editor() {
    for sent in [false, true] {
        let mut table = Table::new();
        table.rig.view.select_cell(at(3, 2));
        table.rig.type_text("new");
        table.settle();
        table.peer_runs(gestures::delete(row(3)));
        let held = table.texts();
        for _ in 0..3 {
            if sent {
                table.rig.key(Key::Enter);
                table.frame();
            }
            table.settle();
            let open = table.rig.view.editor.as_ref().map(|e| e.text());
            assert_eq!(open.as_deref(), Some("new"), "sent: {sent}");
            assert_eq!(table.texts(), held, "sent: {sent}");
        }
        assert!(table.told.contains(&"gone"), "sent: {sent}");
        table.rig.key(Key::Escape);
        table.settle();
        assert!(!table.rig.view.is_editing(), "sent: {sent}");
        assert_eq!(table.texts(), held, "sent: {sent}");
    }
}

/// `TRAME-UI-176`: the view knows the cell is gone, so `Enter` closes nothing
/// and sends nothing. An `Escape` right behind it closes the editor for good,
/// and the arrows move the selection again.
#[test]
fn enter_then_escape_close_an_editor_whose_cell_is_gone() {
    let mut table = Table::new();
    table.rig.view.select_cell(at(3, 2));
    table.rig.type_text("new");
    table.settle();
    table.peer_runs(gestures::delete(row(3)));
    table.settle();
    for _ in 0..2 {
        table.rig.key(Key::Enter);
        table.frame();
        assert!(table.rig.view.is_editing(), "the text is on screen");
        assert_eq!(table.rig.view.state.active_cell(), at(3, 2));
    }
    for action in [
        FormulaAction::Commit(CommitDirection::Down),
        FormulaAction::CommitFill,
    ] {
        table.rig.view.formula.focused = BarFocus::Focused;
        table.rig.frame();
        table.rig.view.formula.action = Some(action);
        table.rig.frame();
        table.rig.frame();
        table.rig.view.formula.focused = BarFocus::Blurred;
        table.settle();
        let open = table.rig.view.editor.as_ref().map(|e| e.text());
        assert_eq!(open.as_deref(), Some("new"), "the bar keeps the text");
    }
    table.rig.key(Key::Escape);
    table.frame();
    table.settle();
    assert!(!table.rig.view.is_editing());
    table.rig.key(Key::ArrowDown);
    table.settle();
    assert_eq!(table.rig.view.state.active_cell(), at(4, 2));
}

/// `TRAME-UI-282`: the editor and the cells on screen follow their row in the
/// frame that hears of the change, before any answer.
#[test]
fn the_screen_follows_its_lines_before_an_answer() {
    let mut table = Table::new();
    table.rig.view.select_cell(at(3, 2));
    table.rig.type_text("new");
    table.settle();
    table.peer_runs(gestures::insert(row(1)));
    while !matches!(
        table.to_view.front(),
        Some(Note::Says(TrameEvent::LinesMoved { .. }))
    ) {
        assert!(table.view_step(), "the merge tells the lines");
    }
    table.view_step();
    assert_eq!(table.seen(1, 0).0, "", "the new row shows no cell yet");
    assert_eq!(table.seen(4, 0).0, "r3");
    assert_eq!(table.rig.view.editor.as_ref().map(|e| e.at), Some(at(4, 2)));
}

/// `TRAME-UI-176`: the whole sheet goes. The reader lands on another tab with
/// their text still in the editor, and Enter writes it on no cell there.
#[test]
fn a_text_whose_sheet_is_gone_stays_in_the_editor() {
    let mut table = Table::new();
    let home = table.rig.view.state.active_sheet.clone();
    table.peer_runs(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Other"),
    });
    table.settle();
    table.rig.view.select_cell(at(3, 2));
    table.rig.type_text("new");
    table.settle();
    table.peer_runs(TrameCommand::DeleteSheet { sheet_id: home });
    table.settle();
    for _ in 0..2 {
        let open = table.rig.view.editor.as_ref().map(|e| e.text());
        assert_eq!(open.as_deref(), Some("new"));
        table.rig.key(Key::Enter);
        table.frame();
        table.settle();
        assert_eq!(table.texts().get("new"), None);
    }
}

/// The labels of the rows a selection covers, on the screen.
fn selected_rows(table: &Table) -> BTreeSet<String> {
    let rows = table
        .rig
        .view
        .state
        .selection
        .selected()
        .every_cell()
        .rows();
    rows.into_iter()
        .map(|r| table.seen(r.get(), 0).0)
        .filter(|label| !label.is_empty())
        .collect()
}

/// `TRAME-UI-286`: the selection, its active cell and an open editor stand on
/// the lines they were on, in the view and in the Logic thread.
#[test]
fn the_selection_and_the_editor_follow_their_lines() {
    let mut table = Table::new();
    table.rig.view.state.select_rect(rect(2, 1, 3, 2));
    table.view_sends(table.rig.view.set_active_cmd());
    table.settle();
    table.peer_runs(gestures::insert(row(1)));
    table.peer_runs(gestures::insert(col(1)));
    table.settle();
    assert_eq!(
        table.rig.view.state.selection.selected().every_cell(),
        rect(3, 2, 4, 3)
    );
    // A row inserted inside joins the block, and a deleted one leaves it.
    table.peer_runs(gestures::insert(row(4)));
    table.settle();
    assert_eq!(
        table.rig.view.state.selection.selected().every_cell(),
        rect(3, 2, 5, 3)
    );
    table.peer_runs(gestures::delete(row(3)));
    table.settle();
    assert_eq!(
        table.rig.view.state.selection.selected().every_cell(),
        rect(3, 2, 4, 3)
    );
    let state = &table.state;
    assert_eq!(state.selection_corners(), (at(3, 2), at(4, 3)));

    table.rig.type_text("new");
    table.settle();
    table.peer_runs(gestures::insert(row(0)));
    table.settle();
    assert_eq!(table.rig.view.editor.as_ref().map(|e| e.at), Some(at(4, 2)));
    let live = table.rig.view.state.selection.selected().every_cell();
    assert_eq!(live, rect(4, 2, 5, 3), "the range of a fill stays");
}

/// `TRAME-UI-286`: a header selection keeps its line, and the whole sheet
/// stays the whole sheet.
#[test]
fn a_band_follows_its_line() {
    let mut table = Table::new();
    table.rig.view.select_axis(AxisPos::Row(row(3)));
    table.view_sends(table.rig.view.set_active_cmd());
    table.settle();
    table.peer_runs(gestures::insert(row(1)));
    table.peer_runs(gestures::insert(col(0)));
    table.settle();
    let selection = &table.rig.view.state.selection;
    assert_eq!(selection.kind, SelKind::Rows);
    assert_eq!((selection.anchor, selection.corner), (at(4, 0), at(4, 0)));
    table.view_sends(TrameCommand::DeleteSelectedRows);
    table.settle();
    assert!(!table.state_labels().contains("r3"));
}

/// `TRAME-UI-287`: a selection whose lines are all gone falls on the nearest
/// cell. One of several blocks gives way to another.
#[test]
fn a_selection_whose_lines_are_gone_falls_beside_them() {
    let mut table = Table::new();
    table.rig.view.select_cell(at(3, 1));
    table.settle();
    table.peer_runs(gestures::delete(row(3)));
    table.settle();
    assert_eq!(table.rig.view.state.active_cell(), at(3, 1));

    let mut table = Table::new();
    table.rig.view.select_cell(at(1, 1));
    table.rig.view.state.selection.add_disjoint(at(3, 1));
    table.settle();
    table.peer_runs(gestures::delete(row(3)));
    table.settle();
    let selection = &table.rig.view.state.selection;
    assert_eq!(selection.selected().every_cell(), rect(1, 1, 1, 1));
    assert!(selection.extra.is_empty());
}

/// `TRAME-UI-288`: a cut waits for its paste while a peer moves the block. The
/// paste empties the cells that were cut, or none once the block is apart.
#[test]
fn a_cut_moves_the_block_it_took() {
    for (change, moved) in [
        (gestures::insert(row(1)), true),
        (gestures::insert(row(3)), false),
    ] {
        let mut table = Table::new();
        let blob = table.cuts(rect(2, 0, 3, 0));
        table.peer_runs(change);
        table.settle();
        table.rig.view.select_cell(at(9, 3));
        table.rig.view.paste_clipboard(blob, PasteSource::Own);
        table.settle();
        let texts = table.texts();
        for label in ["r1", "r4", "r5"] {
            assert_eq!(texts[label].len(), 1, "{label} was not cut");
        }
        for label in ["r2", "r3"] {
            let copies = if moved { 1 } else { 2 };
            assert_eq!(texts[label].len(), copies, "{label}");
        }
    }
}

/// `TRAME-UI-283`, `TRAME-UI-125`: a paste that a peer's insert refuses moves
/// no cell of its cut, and the next paste of the same cut moves them.
#[test]
fn a_refused_paste_of_a_cut_keeps_its_source() {
    let mut table = Table::new();
    let blob = table.cuts(rect(1, 0, 2, 0));
    table.rig.view.select_cell(at(4, 2));
    table.settle();
    table.peer_runs(gestures::insert(row(5)));
    let held = table.texts();
    table
        .rig
        .view
        .paste_clipboard(blob.clone(), PasteSource::Own);
    table.settle();
    assert_eq!(table.texts(), held);
    assert_eq!(table.told, ["refused"]);
    table.rig.view.paste_clipboard(blob, PasteSource::Own);
    table.settle();
    assert_eq!(table.texts()["r1"].len(), 1, "the block moved");
    assert_ne!(table.texts(), held);
}

/// The view hears one event. Whatever it says of the lines, the selection
/// covers no labelled row it did not cover before. Once none of them is left,
/// it is one cell.
fn hears_and_covers_no_other(table: &mut Table) -> Result<(), TestCaseError> {
    let moved = matches!(
        table.to_view.front(),
        Some(Note::Says(TrameEvent::LinesMoved { .. }))
    );
    let before = selected_rows(table);
    table.view_step();
    if !moved {
        return Ok(());
    }
    let after = selected_rows(table);
    let shown: BTreeSet<String> = (0..40).map(|r| table.seen(r, 0).0).collect();
    if before.is_disjoint(&shown) {
        let one = !table.rig.view.state.selection.is_multi();
        prop_assert!(one || after.is_empty(), "{before:?} became {after:?}");
    } else {
        prop_assert!(after.is_subset(&before), "{before:?} became {after:?}");
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    /// `TRAME-UI-286`, `TRAME-UI-289`: whatever a peer does to the lines, the
    /// selection covers no labelled row the user did not select. The active
    /// cell keeps its row while that row is there.
    #[test]
    fn a_selection_covers_no_line_its_user_did_not_select(
        (from, to) in (1..ROWS, 1..ROWS),
        steps in proptest::collection::vec(step(), 1..30)
    ) {
        let mut table = Table::new();
        table.rig.view.state.select_rect(rect(from, 1, to, 1));
        table.rig.view.state.selection.anchor = at(from, 1);
        table.rig.view.state.selection.corner = at(to, 1);
        table.view_sends(table.rig.view.set_active_cmd());
        table.settle();
        let own = table.seen(from, 0).0;
        for step in steps {
            match step {
                Step::PeerInsertsRow(r) => table.peer_runs(gestures::insert(row(r))),
                Step::PeerDeletesRow(r) => table.peer_runs(gestures::delete(row(r))),
                Step::PeerMovesRow(a, b) if a != b => {
                    table.peer_runs(TrameCommand::MoveRow { from: row(a), to: row(b) });
                }
                Step::LogicRuns => {
                    table.logic_step();
                }
                Step::ViewHears => {
                    hears_and_covers_no_other(&mut table)?;
                }
                _ => {}
            }
        }
        while !table.to_view.is_empty() {
            hears_and_covers_no_other(&mut table)?;
        }
        table.settle();
        let labels = table.state_labels();
        if labels.contains(&own) {
            let active = table.rig.view.state.active_cell();
            prop_assert_eq!(table.seen(active.row.get(), 0).0, own);
        }
        let live = &table.rig.view.state.selection;
        prop_assert_eq!(table.state.selection_corners(), (live.anchor, live.corner));
    }
}

/// `TRAME-UI-019`, `TRAME-UI-414`: the cell of a collaborator asks the Logic
/// thread nothing and leaves the cells as they are drawn. The frame that takes
/// the name down draws the overlay alone.
#[test]
fn a_remote_cursor_draws_the_overlay_alone() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let user_id = Id::<ambre_core::id::User>::from_bytes([7; 16]);
    let cursors = vec![crate::message::RemoteCursor {
        user_id,
        label: ambre_core::attributed_label(&user_id, None),
        at: at(4, 2),
        step: ambre_core::Seq::ZERO,
    }];
    let sent = rig.from_logic.try_send(UiEvent::Presence {
        document_id: Id::<Document>::mint(),
        event: TrameEvent::RemoteCursors { cursors },
    });
    assert!(sent.is_ok());
    let plan = |rig: &mut Rig| {
        rig.view.update();
        rig.view
            .plan_repaint(rig.clock.now(), ambre_canvas::HudTick::Idle)
    };
    for (ms, overlay) in [
        (0.0, ambre_canvas::LayerRepaint::Redraw),
        (2_999.0, ambre_canvas::LayerRepaint::Reuse),
        (3_000.0, ambre_canvas::LayerRepaint::Redraw),
        (3_100.0, ambre_canvas::LayerRepaint::Reuse),
    ] {
        rig.clock.set(ms);
        let plan = plan(&mut rig);
        assert_eq!(plan.overlay, overlay, "at {ms} ms");
        assert!(matches!(plan.content, ambre_canvas::ContentRepaint::Reuse));
    }
    assert!(rig.sent().is_empty(), "no window is read again");
}
