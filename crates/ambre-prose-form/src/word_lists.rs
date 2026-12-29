//! Which Word list each item of a run stands in
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! A Word list holds one bullet or one number format per level, and counts a
//! level again after a paragraph of a shallower one. The page counts the
//! unbroken run of one numbering at one depth, whatever stands deeper. So an
//! item takes the list of its parent where that list draws its marker, and
//! another list where it does not. Its parent never moves with it, and the
//! numbers above it count on.

use std::collections::{BTreeMap, HashMap};

use ambre_core::Bounded;
use ambre_core::index::{Axis, Pos};
use ambre_docx::model::{
    Block, ListDepth, ListInstance, ListKind, ListMembership, MarkerText, WordId,
};

/// A paragraph of the run, by its place.
#[derive(PartialEq, Eq)]
enum Item {}

impl Axis for Item {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordRunItem");
}

/// What a level of a list draws. Two bullets of two characters are two
/// levels. Two numbers of one format are one, whatever stands around them:
/// the page counts them as one run.
type Drawn = (ListKind, Option<MarkerText>);

fn drawn(member: &ListMembership) -> Drawn {
    let marker = match member.kind {
        ListKind::Bullet => member.marker,
        ListKind::Numbered(_) => None,
    };
    (member.kind, marker)
}

/// The run open at one depth.
#[derive(Clone, Copy)]
struct Open {
    list: WordId<ListInstance>,
    drawn: Drawn,
    /// The last item of the run.
    at: Pos<Item>,
}

/// What a level of a list draws, and its last item.
type Levels = BTreeMap<(WordId<ListInstance>, Bounded<ListDepth>), (Drawn, Pos<Item>)>;

/// Put each item of `run` in its list. `mint` gives the id of a new one.
///
/// A block that is no item is skipped: it stands inside an item.
pub(crate) fn place(run: &mut [Block], mut mint: impl FnMut() -> WordId<ListInstance>) {
    let mut open: Vec<Option<Open>> = Vec::new();
    let mut levels = Levels::new();
    // The first list of the run that draws each bullet at each level.
    let mut bullets: HashMap<(Bounded<ListDepth>, Option<MarkerText>), WordId<ListInstance>> =
        HashMap::new();
    for (index, block) in run.iter_mut().enumerate() {
        let at = Pos::<Item>::from_usize(index);
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        let Some(member) = paragraph.list.as_mut() else {
            continue;
        };
        let depth = usize::from(member.level.get());
        open.truncate(depth + 1);
        open.resize(depth + 1, None);
        let drawn = drawn(member);
        let going = open
            .get(depth)
            .copied()
            .flatten()
            .filter(|run| run.drawn == drawn)
            .map(|run| run.list);
        let parent = depth
            .checked_sub(1)
            .and_then(|above| open.get(above).copied().flatten());
        let list = going
            .or_else(|| {
                parent
                    .filter(|parent| match levels.get(&(parent.list, member.level)) {
                        None => true,
                        // A number of the list counts again after its parent
                        // alone. A bullet counts nothing.
                        Some((held, last)) => {
                            *held == drawn && (member.kind == ListKind::Bullet || *last < parent.at)
                        }
                    })
                    .map(|parent| parent.list)
            })
            .or_else(|| {
                (member.kind == ListKind::Bullet)
                    .then(|| bullets.get(&(member.level, drawn.1)).copied())
                    .flatten()
            })
            .unwrap_or_else(&mut mint);
        member.list = list;
        if member.kind == ListKind::Bullet {
            bullets.entry((member.level, drawn.1)).or_insert(list);
        }
        levels.insert((list, member.level), (drawn, at));
        if let Some(slot) = open.get_mut(depth) {
            *slot = Some(Open { list, drawn, at });
        }
    }
}
