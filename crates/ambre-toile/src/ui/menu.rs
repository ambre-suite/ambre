// ambre-toile/src/ui/menu.rs
// ============================================================================ Command surface for
// the Toile right-click context menu (`toile-menus`). The host-visible half is three things. The
// `StaticKey<Commands>`s the menu contributes, and the pure selection scope descriptor the canvas view
// publishes to the DOM chrome. Then the pure `StaticKey<Commands> -> Vec<ToileCommand>` resolver the view
// applies against its local selection.
//
// Kept in the always-compiled `ui` module (not the wasm-only `chrome`) so it is host-unit-tested,
// exactly like `ui::find`. The wasm-only entry builder (icons + `MenuEntry` + separators) that
// consumes these lives in `chrome::menu`.
//
// Trame's context commands are parameterless, because the Logic thread tracks the active cell.
// Toile selection instead is UI-only state living in `ToileView` (`toile-selection`, and
// `ambre-spec-ui.md`). The Logic thread never sees it, so a menu `StaticKey<Commands>` cannot be turned into
// a `ToileCommand { ids: .. }` in the DOM shell. The shell forwards the bare `StaticKey<Commands>` into the
// view, which calls [`resolve_menu_command`] with its selection to build the real command(s).
//
// Everything here is pure and `cfg`-agnostic (no Leptos, no wasm), so it is host-unit-tested per
// `toile-menus`: each context-menu entry emits the expected command. The wasm-only entry builder
// (icons + separators) lives in `mod.rs`.
// ============================================================================

use crate::message::{
    AlignOp, DisplayElement, DisplayNode, DisplayViewport, ElementKind, Elements, LockState,
    NodeId, ReactionKind, ToileCommand, ZTarget,
};
use ambre_core::Count;
use ambre_core::Flag as _;
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Px};
use ambre_core::{Commands, StaticKey};
use kurbo::{Rect, Vec2};

use super::combine::Combinable;
use super::marks::Votable;

/// Diagonal offset, on each axis, of a duplicate so the copy is visibly
/// distinct from its source (`toile-clipboard`). The menu Duplicate and the
/// `Ctrl/Cmd+D` of the view both read it.
const DUPLICATE_NUDGE: Px<Board> = Px::<Board>::new(10.0);

/// The move of a duplicate from its source: [`DUPLICATE_NUDGE`] on each axis.
pub(crate) fn duplicate_delta() -> Vec2 {
    Vec2::new(DUPLICATE_NUDGE.get(), DUPLICATE_NUDGE.get())
}

// -- Command identities --------------------------------------------------------
// String-keyed ids (`ambre-commands`), one per menu entry. The identity is the
// string, so the shell can round-trip an id through a signal without carrying the
// `Command` table.

// The three clipboard intents carry the shared identity, not one of Toile's.
// A cut is the same command in every application, whether a menu entry, a
// toolbar button or the browser's own event raised it
// (`ambre-spec-commands.md`, `UI-THREAD-011`).

/// Cut the selection (copy + delete).
pub const CUT: StaticKey<Commands> = ambre_commands::shared::CUT;
/// Copy the selection to the shared clipboard.
pub const COPY: StaticKey<Commands> = ambre_commands::shared::COPY;
/// Paste the clipboard at the cursor / viewport center.
pub const PASTE: StaticKey<Commands> = ambre_commands::shared::PASTE;
/// Duplicate the selection in place with a small nudge.
pub const DUPLICATE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.edit.duplicate");
/// Delete the selection.
pub const DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.edit.delete");
/// Bind the selection into a group.
pub const GROUP: StaticKey<Commands> = StaticKey::<Commands>::new("toile.group.group");
/// Drop the selected group's binding.
pub const UNGROUP: StaticKey<Commands> = StaticKey::<Commands>::new("toile.group.ungroup");
/// Raise the selection to the top of the z-order.
pub const BRING_FRONT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.z.front");
/// Lower the selection to the bottom of the z-order.
pub const SEND_BACK: StaticKey<Commands> = StaticKey::<Commands>::new("toile.z.back");
/// Raise the selection one step.
pub const FORWARD: StaticKey<Commands> = StaticKey::<Commands>::new("toile.z.forward");
/// Lower the selection one step.
pub const BACKWARD: StaticKey<Commands> = StaticKey::<Commands>::new("toile.z.backward");
/// Lock the selection (skips hit-test / handles).
pub const LOCK: StaticKey<Commands> = StaticKey::<Commands>::new("toile.lock.lock");
/// Unlock the selection.
pub const UNLOCK: StaticKey<Commands> = StaticKey::<Commands>::new("toile.lock.unlock");

// -- Align and distribute (`toile-elements section 1.7`) ----------------
// Eight one-shot batches over the selection: six put every box on an edge or
// centre line of the selection's union box, two equalize the gaps between three
// or more. Nothing is persisted -- the result is a set of coordinates, and the
// coordinates are what converges.

/// Put every selected box on the left edge of the selection.
pub const ALIGN_LEFT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.left");
/// Centre every selected box on the vertical mid-line of the selection.
pub const ALIGN_HCENTER: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.hcenter");
/// Put every selected box on the right edge of the selection.
pub const ALIGN_RIGHT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.right");
/// Put every selected box on the top edge of the selection.
pub const ALIGN_TOP: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.top");
/// Centre every selected box on the horizontal mid-line of the selection.
pub const ALIGN_VCENTER: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.vcenter");
/// Put every selected box on the bottom edge of the selection.
pub const ALIGN_BOTTOM: StaticKey<Commands> = StaticKey::<Commands>::new("toile.align.bottom");
/// Equalize the horizontal gaps between three or more selected boxes.
pub const DISTRIBUTE_H: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.align.distribute_h");
/// Equalize the vertical gaps between three or more selected boxes.
pub const DISTRIBUTE_V: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.align.distribute_v");
/// Add the selection to the frame that contains it.
pub const ADD_TO_FRAME: StaticKey<Commands> = StaticKey::<Commands>::new("toile.frame.add");
/// Remove the selection from its containing frame.
pub const REMOVE_FROM_FRAME: StaticKey<Commands> = StaticKey::<Commands>::new("toile.frame.remove");
/// Open the text of the lone selected note or text (`CHROME-338`). A view
/// intent: the inline editor is the view's.
pub const EDIT_TEXT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.edit.text");
/// Make one note of each line of the lone selected note (`TOILE-UI-531`).
pub const SPLIT_LINES: StaticKey<Commands> = StaticKey::<Commands>::new("toile.note.split");
/// Select every element on the board (local, never synced).
pub const SELECT_ALL: StaticKey<Commands> = StaticKey::<Commands>::new("toile.selection.all");
/// Take the one selected frame out as a PNG image, clipped to its rect
/// (`toile-import-export`). Resolves to a board command the Logic thread
/// serves, and the converter thread rasterizes (`TOILE-IO-017`).
pub const EXPORT_FRAME_PNG: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.frame.export_png");

// -- Reactions ----------------------------------------------------------
// A minimal, fixed emoji set for the reaction affordance: each id sets the local
// user's reaction on every selected element, and a second press takes it back.
// The picker is intentionally small and hardcoded for the MVP; a full emoji
// browser is a later concern.
pub const REACT_THUMBSUP: StaticKey<Commands> = StaticKey::<Commands>::new("toile.react.thumbsup");
pub const REACT_HEART: StaticKey<Commands> = StaticKey::<Commands>::new("toile.react.heart");
pub const REACT_CHECK: StaticKey<Commands> = StaticKey::<Commands>::new("toile.react.check");
pub const REACT_PARTY: StaticKey<Commands> = StaticKey::<Commands>::new("toile.react.party");
/// The vote of the user for the selected note, which a second press takes back.
pub const VOTE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.vote");

/// The fixed emoji entries of the reaction picker, id + glyph, in display order.
pub const REACTION_EMOJI: &[(StaticKey<Commands>, ambre_bus::Emoji)] = &[
    (REACT_THUMBSUP, ambre_bus::Emoji::from_static("\u{1F44D}")), // thumbs up
    (
        REACT_HEART,
        ambre_bus::Emoji::from_static("\u{2764}\u{FE0F}"),
    ), // red heart
    (REACT_CHECK, ambre_bus::Emoji::from_static("\u{2705}")),     // check mark button
    (REACT_PARTY, ambre_bus::Emoji::from_static("\u{1F389}")),    // party popper
];

/// The rows of a user who cannot write, with nothing selected or an arrow
/// (`TOILE-UI-592`).
pub const READER: [StaticKey<Commands>; 3] = [
    SELECT_ALL,
    super::menu_bar::ZOOM_FIT,
    super::menu_bar::COMMENTS,
];

/// Every command the Toile context menu contributes to the registry.
pub const COMMANDS: &[StaticKey<Commands>] = &[
    CUT,
    COPY,
    PASTE,
    DUPLICATE,
    DELETE,
    GROUP,
    UNGROUP,
    BRING_FRONT,
    SEND_BACK,
    FORWARD,
    BACKWARD,
    LOCK,
    UNLOCK,
    ALIGN_LEFT,
    ALIGN_HCENTER,
    ALIGN_RIGHT,
    ALIGN_TOP,
    ALIGN_VCENTER,
    ALIGN_BOTTOM,
    DISTRIBUTE_H,
    DISTRIBUTE_V,
    ADD_TO_FRAME,
    REMOVE_FROM_FRAME,
    EXPORT_FRAME_PNG,
    SPLIT_LINES,
    SELECT_ALL,
    EDIT_TEXT,
    super::combine::UNITE,
    super::combine::INTERSECT,
    super::combine::SUBTRACT,
    super::combine::EXCLUDE,
    REACT_THUMBSUP,
    REACT_HEART,
    REACT_CHECK,
    REACT_PARTY,
    VOTE,
];

/// Pure descriptor of the current selection, published by the canvas view on a
/// right-click and consumed by the entry builder (`mod.rs`) to omit inapplicable
/// rows. That is the "greyed out when inapplicable" of `toile-menus`, realized as
/// omission, the Trame pattern. `Default` is the empty-canvas scope (Paste +
/// Select-All).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CtxScope {
    /// Where the right-click landed. On empty canvas only the clipboard
    /// applies.
    pub site: ClickSite,
    /// Number of selected elements. Two or more -> Group applies.
    pub count: Count<Elements>,
    /// A selected element is a group node -> Ungroup applies.
    pub groups: GroupHeld,
    /// The lock states the selection holds: Unlock applies to a locked one,
    /// Lock to an unlocked one.
    pub locks: LockMix,
    /// The frame that geometrically contains the whole selection (if any and not
    /// itself selected) -> Add to frame applies.
    pub containing_frame: Option<Id<Element>>,
    /// A selected element is held by a frame, whatever its box -> Remove from
    /// frame applies (`TOILE-UI-384`).
    pub framed: FrameHeld,
    /// Where a key opened the menu, on the board's canvas, or `None` for a
    /// pointer, whose own event names its point (`TOILE-UI-422`). The shell
    /// opens the menu there, and clears it once the menu closes.
    pub keyed: Option<ambre_core::Point<Px<ambre_core::View>>>,
    /// The selection is one frame alone -> Export frame as PNG applies.
    pub frame: Option<Id<Element>>,
    /// The selection is one chart -> the two pictures apply (`CHART-048`).
    pub chart: Charted,
    /// The selection is one note of two lines or more -> One note per line
    /// applies.
    pub lines: NoteLines,
    /// The lines of the selected arrows, when they are the whole selection
    /// (`TOILE-UI-560`).
    pub wire: Option<super::arrow::WireLook>,
    /// The link and the reactions of the selected elements, which their rows
    /// show (`TOILE-UI-563`).
    pub marks: super::marks::Marks,
    /// The selection holds two shapes to combine (`TOILE-UI-573`).
    pub combines: Combinable,
    /// The arrows selected, beside elements or alone.
    pub arrows: Count<Elements>,
    /// The Text entry opens a text (`CHROME-338`).
    pub text: Openable,
}

impl CtxScope {
    /// At least two elements selected -> Group applies.
    pub fn multi(&self) -> bool {
        self.count >= Count::<Elements>::new(2)
    }
}

ambre_core::define_flag! {
    /// Where a right-click landed: on empty canvas, or on a non-empty selection.
    pub enum ClickSite {
        Canvas,
        Selection,
    }

    /// Whether a selection holds a group node.
    pub enum GroupHeld {
        NoGroup,
        Group,
    }

    /// Whether a selection is one unlocked note of two lines or more, which
    /// can split into one note per line.
    pub enum NoteLines {
        Whole,
        Splits,
    }

    /// Whether a selection is one chart, locked or not.
    pub enum Charted {
        No,
        Yes,
    }

    /// Whether a selection is one object whose text the user can open.
    pub enum Openable {
        No,
        Yes,
    }

    /// Whether a frame holds any element of a selection.
    pub enum FrameHeld {
        Unframed,
        Framed,
    }
}

/// The lock states a selection holds. A selection can hold both, and each
/// side offers its own command (`TOILE-UI-366`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LockMix {
    /// No element read yet.
    #[default]
    Empty,
    /// Every element read is unlocked.
    Unlocked,
    /// Every element read is locked.
    Locked,
    /// Some elements are locked and some are not.
    Both,
}

impl LockMix {
    /// The mix once one more element, in lock state `lock`, is read.
    #[must_use]
    pub fn with(self, lock: LockState) -> Self {
        let locked = lock == LockState::Locked;
        match (self, locked) {
            (Self::Empty | Self::Unlocked, false) => Self::Unlocked,
            (Self::Empty | Self::Locked, true) => Self::Locked,
            _ => Self::Both,
        }
    }

    /// At least one element is locked -> Unlock applies.
    pub fn any_locked(self) -> bool {
        matches!(self, Self::Locked | Self::Both)
    }

    /// At least one element is unlocked -> Lock applies.
    pub fn any_unlocked(self) -> bool {
        matches!(self, Self::Unlocked | Self::Both)
    }
}

/// Find a selected element by id (linear over the selection's data, which the
/// Logic thread sends whole, off-screen included -- `TOILE-UI-134`).
fn find_element<'a>(
    elements: &'a [DisplayElement],
    id: &Id<Element>,
) -> Option<&'a DisplayElement> {
    elements.iter().find(|e| &e.id == id)
}

/// The one note `selection` holds, when a split makes two notes of it or more.
/// That is an unlocked note with two lines that hold a letter (`TOILE-UI-531`).
pub fn splittable<'a>(
    selection: &'a [Id<Element>],
    selected: &[DisplayElement],
) -> Option<&'a Id<Element>> {
    let [id] = selection else {
        return None;
    };
    let note = find_element(selected, id)?;
    let lines = note
        .geom
        .body()?
        .text()
        .lines()
        .filter(|line| !line.trim().is_empty());
    (note.kind == ElementKind::Sticky && note.locked == LockState::Unlocked && lines.count() > 1)
        .then_some(id)
}

/// The one chart `selection` holds, locked or not.
pub fn lone_chart<'a>(
    selection: &'a [Id<Element>],
    selected: &[DisplayElement],
) -> Option<&'a Id<Element>> {
    let [id] = selection else {
        return None;
    };
    (find_element(selected, id)?.kind == ElementKind::Chart).then_some(id)
}

/// True if `outer` fully contains `inner` (edges inclusive).
fn rect_contains_rect(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && outer.x1 >= inner.x1 && outer.y1 >= inner.y1
}

/// Classify the current selection into a [`CtxScope`] the entry builder consumes.
/// Pure: reads the selection's whole data (`selected`, off-screen included), the
/// selected ids a frame holds (`framed`), and the culled `DisplayViewport` for
/// the enclosing-frame scan. `group_scope` is accepted for symmetry with the
/// rest of the resolution path (frame lookups may later honor it); the
/// empty-canvas case ignores everything else.
pub fn ctx_scope_for(
    selection: &[Id<Element>],
    _group_scope: Option<&Id<Element>>,
    selected: &[DisplayElement],
    framed: &[Id<Element>],
    display: &DisplayViewport,
) -> CtxScope {
    if selection.is_empty() {
        return CtxScope::default();
    }

    let mut count = Count::<Elements>::ZERO;
    let mut groups = GroupHeld::NoGroup;
    let mut locks = LockMix::Empty;
    // Union of the selected elements' bounds, to find an enclosing frame.
    let mut union: Option<Rect> = None;

    for id in selection {
        let Some(elem) = find_element(selected, id) else {
            continue;
        };
        count = count.incremented();
        if elem.kind == ElementKind::Group {
            groups = GroupHeld::Group;
        }
        locks = locks.with(elem.locked);
        union = Some(match union {
            Some(u) => u.union(elem.bounds),
            None => elem.bounds,
        });
    }

    let containing_frame = union.and_then(|u| containing_frame(display, selection, u));
    let frame = match selection {
        [id] => find_element(selected, id)
            .filter(|e| e.kind == ElementKind::Frame)
            .map(|e| e.id.clone()),
        _ => None,
    };

    CtxScope {
        site: ClickSite::Selection,
        count,
        groups,
        locks,
        containing_frame,
        framed: FrameHeld::from_bool(selection.iter().any(|id| framed.contains(id))),
        keyed: None,
        frame,
        chart: Charted::from_bool(lone_chart(selection, selected).is_some()),
        lines: NoteLines::from_bool(splittable(selection, selected).is_some()),
        wire: None,
        marks: super::marks::Marks::default(),
        combines: Combinable::of(selection, selected),
        arrows: Count::ZERO,
        text: Openable::No,
    }
}

/// The top-most frame whose bounds fully contain `union` and which is not itself
/// part of the selection. `nodes` is back-to-front, so a reverse scan yields the
/// front-most (visually top) frame first.
fn containing_frame(
    display: &DisplayViewport,
    selection: &[Id<Element>],
    union: Rect,
) -> Option<Id<Element>> {
    display.nodes.iter().rev().find_map(|n| match n {
        DisplayNode::Element(e)
            if e.kind == ElementKind::Frame
                && !selection.contains(&e.id)
                && rect_contains_rect(e.bounds, union) =>
        {
            Some(e.id.clone())
        }
        _ => None,
    })
}

/// The context-menu rows for `scope`, as an ordered id list. A `None` is a
/// separator. Pure and host-tested; the wasm entry builder maps each id to an
/// iconed `MenuEntry`. A locked selection omits the entries that would move or
/// remove it (`TOILE-UI-126`): cut, delete, duplicate and the two z-order moves.
/// Past the clipboard, the rows are those of the mockup (`CHROME-216`).
pub fn context_menu_ids(scope: &CtxScope) -> Vec<Option<StaticKey<Commands>>> {
    let mut ids: Vec<Option<StaticKey<Commands>>> = Vec::new();

    // An arrow has no box, so its menu is its line, its caption, the paint
    // order and the deletion (`TOILE-UI-560`).
    if scope.wire.is_some() {
        ids.extend(super::arrow::LINES.map(Some));
        ids.push(None);
        ids.extend(super::arrow::HEADS.map(Some));
        ids.push(None);
        ids.extend([Some(EDIT_TEXT), Some(BRING_FRONT), Some(SEND_BACK)]);
        ids.extend([None, Some(DELETE)]);
        return ids;
    }
    if scope.site == ClickSite::Canvas {
        // Empty canvas: the clipboard alone, as the mockup draws it with
        // nothing selected. The entry builder shows cut and copy disabled
        // (`CHROME-216`).
        ids.extend([Some(CUT), Some(COPY), Some(PASTE)]);
        return ids;
    }
    let multi = scope.multi();
    let group = scope.groups == GroupHeld::Group;
    let framed = scope.framed == FrameHeld::Framed;
    let (any_locked, any_unlocked) = (scope.locks.any_locked(), scope.locks.any_unlocked());

    // Clipboard: a locked selection keeps copy and paste, and drops the cut
    // that removes it (`TOILE-UI-126`).
    if any_locked {
        ids.extend([Some(COPY), Some(PASTE)]);
    } else {
        ids.extend([Some(CUT), Some(COPY), Some(PASTE)]);
        // Duplicate and delete, the first group of the mockup.
        ids.push(None);
        ids.extend([Some(DUPLICATE), Some(DELETE)]);
    }

    // The link of one unlocked element, then the reactions (`TOILE-UI-563`). A
    // reaction is no change of the element, so a locked one takes it.
    ids.push(None);
    if !multi && !any_locked {
        ids.push(Some(super::menu_bar::LINK_SET));
    }
    ids.extend(REACTION_EMOJI.iter().map(|(id, _)| Some(*id)));
    if scope.marks.votable == Votable::Yes {
        ids.push(Some(VOTE));
    }

    // The arrangement, in the order of the mockup: the order, the grouping
    // and the lock. A locked selection omits the order (`TOILE-UI-126`), and
    // the grouping and the lock show the side that applies.
    ids.push(None);
    if !any_locked {
        ids.extend([Some(BRING_FRONT), Some(SEND_BACK)]);
    }
    // Group shows over any selection but a lone group, as the mockup draws
    // it. The entry builder disables it for one element, which forms no group
    // (`TOILE-UI-441`).
    if multi || !group {
        ids.push(Some(GROUP));
    }
    // The lock of a group holds its members in it (`TOILE-367`).
    if group && !any_locked {
        ids.push(Some(UNGROUP));
    }
    if any_unlocked {
        ids.push(Some(LOCK));
    }
    if any_locked {
        ids.push(Some(UNLOCK));
    }

    // Align and distribute: below two boxes there is no reference edge, below
    // three no interior gap.
    if multi {
        ids.push(None);
        ids.extend([
            Some(ALIGN_LEFT),
            Some(ALIGN_HCENTER),
            Some(ALIGN_RIGHT),
            Some(ALIGN_TOP),
            Some(ALIGN_VCENTER),
            Some(ALIGN_BOTTOM),
        ]);
        if scope.count >= Count::<Elements>::new(3) {
            ids.extend([Some(DISTRIBUTE_H), Some(DISTRIBUTE_V)]);
        }
    }

    // The four combinations, which the entry builder disables below two shapes
    // (`TOILE-UI-573`).
    if multi {
        ids.push(None);
        ids.extend(super::combine::ALL.map(Some));
    }

    // Frame membership. Adding needs a frame whose box holds the selection;
    // removing needs a frame that lists it, wherever its box now sits
    // (`TOILE-UI-384`).
    let add = scope.containing_frame.is_some();
    if add || framed {
        ids.push(None);
        if add {
            ids.push(Some(ADD_TO_FRAME));
        }
        if framed {
            ids.push(Some(REMOVE_FROM_FRAME));
        }
    }

    // A note of several lines makes one note of each.
    if scope.lines == NoteLines::Splits {
        ids.extend([None, Some(SPLIT_LINES)]);
    }

    // A chart alone leaves as a picture of itself, for a reader too.
    if scope.chart == Charted::Yes {
        ids.push(None);
        ids.extend(super::menu_bar::CHART_PICTURES.map(Some));
    }

    // A frame alone leaves as an image of itself.
    if scope.frame.is_some() {
        ids.push(None);
        ids.push(Some(EXPORT_FRAME_PNG));
    }

    ids
}

/// The command `Ctrl+Shift+G` sends: one ungroup over the whole selection, so
/// the gesture is one undo item (`TOILE-094`). The chord does not filter the
/// groups, since the selection payload may lag a click. Logic reads the
/// document itself and answers nothing for a non-group beside a group
/// (`TOILE-264`). An empty selection sends nothing. Pure, so the chord's
/// shape is host-tested here rather than through the key handler.
pub fn ungroup_chord(selection: &[Id<Element>]) -> Option<ToileCommand> {
    (!selection.is_empty()).then(|| ToileCommand::UngroupElements {
        groups: selection.to_vec(),
    })
}

/// Translate a menu `StaticKey<Commands>` into the `ToileCommand`(s) to emit against the
/// current selection. The single place a Toile menu id becomes command(s); pure
/// and host-tested (`toile-menus`). `PASTE` and `SELECT_ALL` are UI-only intents
/// handled in the view, so they return `Some(vec![])`. An id the resolver does
/// not know returns `None`, refused rather than passing as a view-only intent
/// (`TOILE-UI-152`).
pub fn resolve_menu_command(
    id: StaticKey<Commands>,
    selection: &[Id<Element>],
    _group_scope: Option<&Id<Element>>,
    selected: &[DisplayElement],
    display: &DisplayViewport,
) -> Option<Vec<ToileCommand>> {
    if let Some(sent) = super::combine::command_for(id, selection, selected) {
        return Some(sent);
    }
    let ids = || selection.to_vec();

    Some(match id {
        COPY => vec![ToileCommand::CopyElements {
            ids: ids(),
            ticket: None,
        }],
        // Cut = copy then delete; the queue preserves order, so the copy
        // captures the selection before the delete removes it (`toile-clipboard`).
        CUT => vec![
            ToileCommand::CopyElements {
                ids: ids(),
                ticket: None,
            },
            ToileCommand::CutElements { ids: ids() },
        ],
        DELETE => vec![ToileCommand::DeleteElements { ids: ids() }],
        DUPLICATE => vec![ToileCommand::DuplicateElements {
            ids: ids(),
            delta: duplicate_delta(),
        }],
        // One element forms no group: the entry is disabled, and its chord
        // sends nothing (`TOILE-UI-441`).
        GROUP if selection.len() < 2 => Vec::new(),
        GROUP => vec![ToileCommand::GroupElements { ids: ids() }],
        // One ungroup over every selected group node, so one undo item
        // (`TOILE-094`). A non-group id is skipped here, not left for Logic to
        // reject; a selection with no group sends nothing.
        UNGROUP => {
            let groups: Vec<Id<Element>> = selection
                .iter()
                .filter(|id| {
                    find_element(selected, id).is_some_and(|e| e.kind == ElementKind::Group)
                })
                .cloned()
                .collect();
            if groups.is_empty() {
                Vec::new()
            } else {
                vec![ToileCommand::UngroupElements { groups }]
            }
        }
        // One ReorderAll over the unified NodeId layer list: each selected
        // element moves in turn, as one undo item.
        BRING_FRONT => reorder_each(selection, ZTarget::Front),
        SEND_BACK => reorder_each(selection, ZTarget::Back),
        FORWARD => reorder_each(selection, ZTarget::Forward),
        BACKWARD => reorder_each(selection, ZTarget::Backward),
        LOCK => vec![ToileCommand::LockElements {
            ids: ids(),
            lock: crate::message::LockState::Locked,
        }],
        UNLOCK => vec![ToileCommand::LockElements {
            ids: ids(),
            lock: crate::message::LockState::Unlocked,
        }],
        // Align and distribute: one batch over the whole selection, whatever
        // the operation. Logic owns the arithmetic -- it holds the boxes, and
        // the culled display does not carry the ones off screen.
        ALIGN_LEFT => align(selection, AlignOp::Left),
        ALIGN_HCENTER => align(selection, AlignOp::HCenter),
        ALIGN_RIGHT => align(selection, AlignOp::Right),
        ALIGN_TOP => align(selection, AlignOp::Top),
        ALIGN_VCENTER => align(selection, AlignOp::VCenter),
        ALIGN_BOTTOM => align(selection, AlignOp::Bottom),
        DISTRIBUTE_H => align(selection, AlignOp::DistributeH),
        DISTRIBUTE_V => align(selection, AlignOp::DistributeV),
        // Frame membership. Add targets the frame that geometrically
        // holds the selection. Remove names no frame: the display carries no parent-frame
        // edge, so Logic takes each element out of the frame that really holds
        // it (`TOILE-UI-149`).
        ADD_TO_FRAME => add_to_frame(selection, selected, display),
        REMOVE_FROM_FRAME => vec![ToileCommand::RemoveFromFrames {
            ids: selection.to_vec(),
        }],
        // One frame alone: anything else sends nothing, and Logic checks the
        // kind again (`TOILE-IO-189`).
        EXPORT_FRAME_PNG => match selection {
            [id] if find_element(selected, id).is_some_and(|e| e.kind == ElementKind::Frame) => {
                vec![ToileCommand::export(crate::message::ToileExport::Png(
                    crate::message::PngScope::Frame(id.clone()),
                ))]
            }
            _ => Vec::new(),
        },
        SPLIT_LINES => splittable(selection, selected)
            .map(|id| ToileCommand::SplitNote { id: id.clone() })
            .into_iter()
            .collect(),
        // One toggle for the whole selection; the emoji glyph is looked up
        // from the fixed picker set.
        REACT_THUMBSUP | REACT_HEART | REACT_CHECK | REACT_PARTY => {
            let (_, emoji) = REACTION_EMOJI.iter().find(|(cid, _)| *cid == id)?;
            if selection.is_empty() {
                return Some(Vec::new());
            }
            vec![ToileCommand::ToggleReaction {
                targets: selection.to_vec(),
                kind: ReactionKind::Emoji(emoji.clone()),
            }]
        }
        // One note alone takes a vote (`TOILE-UI-581`).
        VOTE => match selection {
            [id] if find_element(selected, id).is_some_and(|e| e.kind == ElementKind::Sticky) => {
                vec![ToileCommand::ToggleReaction {
                    targets: vec![id.clone()],
                    kind: ReactionKind::Vote(crate::message::VoteWeight::ONE),
                }]
            }
            _ => Vec::new(),
        },
        // UI-only intents handled in the view.
        PASTE | SELECT_ALL | EDIT_TEXT => Vec::new(),
        // An id the resolver does not know is refused (`TOILE-UI-152`).
        _ => return None,
    })
}

/// The one align / distribute batch for the whole selection.
fn align(selection: &[Id<Element>], op: AlignOp) -> Vec<ToileCommand> {
    vec![ToileCommand::AlignElements {
        ids: selection.to_vec(),
        op,
    }]
}

/// One `ReorderAll` command for the whole selection, targeting `to`.
fn reorder_each(selection: &[Id<Element>], to: ZTarget) -> Vec<ToileCommand> {
    if selection.is_empty() {
        return Vec::new();
    }
    vec![ToileCommand::ReorderAll {
        nodes: selection.iter().cloned().map(NodeId::Element).collect(),
        to,
    }]
}

/// Build the `SetFrameChildren` command adding the selection to its containing
/// frame; empty when no enclosing frame exists.
fn add_to_frame(
    selection: &[Id<Element>],
    selected: &[DisplayElement],
    display: &DisplayViewport,
) -> Vec<ToileCommand> {
    let union = selection
        .iter()
        .filter_map(|id| find_element(selected, id).map(|e| e.bounds))
        .reduce(|a, b| a.union(b));
    let Some(union) = union else {
        return Vec::new();
    };
    let Some(frame) = containing_frame(display, selection, union) else {
        return Vec::new();
    };
    vec![ToileCommand::SetFrameChildren {
        frame,
        add: selection.to_vec(),
        remove: Vec::new(),
    }]
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
