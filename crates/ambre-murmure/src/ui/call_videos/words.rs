//! What each tile shows besides its video: the picture it plays, the initials
//! and the name of its member, and the words of the region.

use super::{CallStage, FACE_BAND, FACE_GRID, FACE_SMALL, Layout, Placed, Tile, Who, Width};
use crate::ui::paint::{painter_px, surface_px};
use ambre_canvas::theme::{FONT_BODY, FONT_HERO, FONT_SMALL, FONT_XS};
use ambre_canvas::video::{Facing, Fit};
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{DisplayName, Px, Surface, Validated, VideoSlots, View};
use ambre_draw::Rect;

/// One picture the render runtime draws: its slot, its box, and the way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    /// The slot whose video it is.
    pub slot: Pos<VideoSlots>,
    /// The box it takes, its aspect kept inside.
    pub dest: Rect,
    /// Mirrored for the member's own camera, as sent for every other (`MURMURE-656`).
    pub facing: Facing,
    /// A face covers its box, and a shared screen shows whole inside it (`MURMURE-843`).
    pub fit: Fit,
}

/// The video of each slot the region shows, in its box, for the render runtime. The screen
/// comes first, then the picture of each tile that has one.
pub fn videos(placed: &Placed) -> Vec<Picture> {
    let screen = placed.screen.map(|(slot, dest)| Picture {
        slot,
        dest,
        facing: Facing::AsSent,
        fit: Fit::Contain,
    });
    let tiles = placed.tiles.iter().filter_map(|t| {
        let facing = match t.who {
            Who::Own => Facing::Mirrored,
            Who::Member(_) => Facing::AsSent,
        };
        t.video.map(|slot| Picture {
            slot,
            dest: t.picture,
            facing,
            fit: Fit::Cover,
        })
    });
    screen.into_iter().chain(tiles).collect()
}

/// The initials of `name`: the first letter of its first two words, in capitals. A name of no
/// letter gives none.
pub fn initials(name: Option<&Validated<DisplayName>>) -> String {
    initials_of(name.map(Validated::as_str).unwrap_or_default())
}

/// The initials of the words `text`: the first letter of its first two words, in capitals. The
/// mark of a space reads them too.
pub fn initials_of(text: &str) -> String {
    text.split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The words of the chip of a tile: the name of its member, or "You" on the own tile. A mark
/// shows the mute of the member (`MURMURE-685`). A member the page cannot name yet reads as a
/// participant.
pub fn label(who: Who, name: Option<&Validated<DisplayName>>) -> String {
    match who {
        Who::Member(_) => name
            .map_or(
                ambre_commands::tr!("A participant", "Un participant"),
                Validated::as_str,
            )
            .to_owned(),
        Who::Own => ambre_commands::tr!("You", "Vous").to_owned(),
    }
}

/// The first word of `name`, as the mockup names a member on a shared screen and on the follow
/// banner: `Ines` for `Ines Roux`. A name of one word stays whole. A name two members share
/// comes with the handle in parentheses, which the first word keeps: `Ines (1a2b3c4d)`. So the
/// screen and the banner tell apart the members the tiles do (`MURMURE-913`, audit `W734`).
pub fn first_name(name: &Validated<DisplayName>) -> Validated<DisplayName> {
    let whole = name.as_str();
    let (base, handle) = match whole.rsplit_once(" (") {
        Some((base, handle)) if handle.ends_with(')') => (base, Some(handle)),
        _ => (whole, None),
    };
    let Some(first) = base.split_whitespace().next() else {
        return name.clone();
    };
    let shown = match handle {
        Some(handle) => format!("{first} ({handle}"),
        None => first.to_owned(),
    };
    Validated::<DisplayName>::parse(&shown).unwrap_or_else(|_| name.clone())
}

/// Reads of `name_of` for each member of the region: the page's directory of the spaces.
pub type NameOf<'n> = &'n dyn Fn(Id<User>) -> Option<Validated<DisplayName>>;

/// Where the words of a [`Words`] sit in their box, and the ink they take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The initials of a tile without video, centred on its round face.
    Initials,
    /// The name of a tile on a chip at the left of its foot.
    Name,
    /// "You" on a chip at the right of the foot of the own tile, which the camera mirrors.
    Own,
    /// Whose screen the scene shows, on a chip at the left of the foot of its frame.
    Screen,
    /// The rank of the participants of the page among all of them, beside the dots.
    Pages,
}

/// One text the region draws in its box.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    /// What the text says.
    pub text: String,
    /// The box the text sits in: a face, a tile, a frame or the dots of the pages.
    pub inside: Rect,
    /// The size of its font.
    pub size: Px<View>,
    /// Where the text sits in its box, and its ink.
    pub said: Said,
}

/// The round face of a tile without video: its side and the size of its initials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    /// The member's own tile, which stays small.
    Small,
    /// A tile of the band or of the strip.
    Band,
    /// A tile of the fill grid.
    Grid,
}

impl Face {
    /// The face of `tile` in `layout` at `width`. A phone fills its call with one large tile
    /// and a strip of small ones, so the height of a tile there picks its face.
    pub(super) fn of(tile: &Tile, layout: Layout, width: Width) -> Self {
        let tall = painter_px(Px::<Surface>::new(tile.picture.height()));
        match (tile.who, layout, width) {
            (Who::Own, _, _) => Self::Small,
            (Who::Member(_), Layout::Grid | Layout::Scene, Width::Phone) => {
                if tall >= FACE_GRID * 2.0 {
                    Self::Grid
                } else {
                    Self::Small
                }
            }
            (Who::Member(_), Layout::Grid, Width::Wider) => Self::Grid,
            (Who::Member(_), Layout::Band, _) | (Who::Member(_), Layout::Scene, Width::Wider) => {
                Self::Band
            }
        }
    }

    /// The side of the round face.
    const fn side(self) -> Px<View> {
        match self {
            Self::Small => FACE_SMALL,
            Self::Band => FACE_BAND,
            Self::Grid => FACE_GRID,
        }
    }

    /// The size of the initials on the face.
    const fn font(self) -> Px<View> {
        match self {
            Self::Small => FONT_BODY,
            Self::Band => Px::<View>::new(22.0),
            Self::Grid => FONT_HERO,
        }
    }

    /// The round face in the middle of `picture`, no taller than half of it.
    pub(super) fn in_tile(self, picture: Rect) -> Rect {
        let tall = painter_px(Px::<Surface>::new(picture.height()));
        let side = surface_px(self.side().min(tall / 2.0)).get();
        let (cx, cy) = (picture.center().x, picture.center().y);
        let half = side / 2.0;
        Rect::new(cx - half, cy - half, cx + half, cy + half)
    }
}

/// The words beside the dots of the pages. They rank the first and the last participant of the
/// page, and count all of them (`MURMURE-654`).
fn pages_words(stage: &CallStage) -> String {
    let grid = stage.grid();
    let first = grid.off.before.len() + 1;
    let last = grid.off.before.len() + grid.shown.len();
    let all = grid.off.before.len() + grid.shown.len() + grid.off.after.len();
    ambre_commands::trf!(
        "{}\u{2013}{} of {}",
        "{}\u{2013}{} sur {}",
        first,
        last,
        all
    )
}

/// The texts of the region, in the order the paint draws them. Each tile with no picture gives
/// its initials, then each tile its name. The screen of a scene names whose it is, and the dots
/// of the pages name the participants of the page (`MURMURE-651`, `MURMURE-654`).
pub fn words(stage: &CallStage, placed: &Placed, name_of: NameOf<'_>) -> Vec<Words> {
    let mut out = Vec::new();
    for tile in &placed.tiles {
        let member = match tile.who {
            Who::Member(member) => Some(member),
            Who::Own => stage.own.member,
        };
        let name = member.and_then(name_of);
        let name = name.as_ref();
        if tile.video.is_none() {
            let face = Face::of(tile, placed.layout, stage.width);
            out.push(Words {
                text: initials(name),
                inside: face.in_tile(tile.picture),
                size: face.font(),
                said: Said::Initials,
            });
        }
        let said = match tile.who {
            Who::Member(_) => Said::Name,
            Who::Own => Said::Own,
        };
        out.push(Words {
            text: label(tile.who, name),
            inside: tile.frame,
            size: FONT_SMALL,
            said,
        });
    }
    if let Some((_, frame)) = placed.screen {
        let text = match stage.sharer.and_then(name_of) {
            Some(name) => {
                let first = first_name(&name);
                ambre_commands::trf!("{}'s screen", "\u{c9}cran de {}", first.as_str())
            }
            None => ambre_commands::tr!("A shared screen", "Un \u{e9}cran partag\u{e9}").to_owned(),
        };
        out.push(Words {
            text,
            inside: frame,
            size: FONT_SMALL,
            said: Said::Screen,
        });
    }
    if let Some(indicator) = placed.indicator {
        out.push(Words {
            text: pages_words(stage),
            inside: indicator,
            size: FONT_XS,
            said: Said::Pages,
        });
    }
    out.retain(|w| !w.text.is_empty());
    out
}
