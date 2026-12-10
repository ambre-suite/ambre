//! Where each tile of the video region goes (`MURMURE-651`). The height of the
//! region is read here, and the place of each tile in the band, the grid,
//! the scene or the phone layout.
use super::{
    ARROW_DOWN, ARROW_SIDE, Area, Arrow, Axis2, BAND_FOOT, BAND_SHARE, BAND_TILE, BESIDE_PINNED,
    Band, CAMERA_ROW_SHARE, CallStage, Fill, GRID_FOOT, Grid, GridPages, INDICATOR_TALL, Layout,
    MARGIN, OWN_HEIGHT, OWN_SHARE, OWN_WIDTH, PAGER_ROOM, PHONE_BAND, PHONE_CONTROLS, PHONE_MARGIN,
    PHONE_OWN_ASPECT, PHONE_OWN_WIDTH, PHONE_SCREEN_ASPECT, PHONE_STRIP_ASPECT, PINNED_SHARE,
    Pager, Participant, Placed, SCREEN_BAND, SCREEN_BAND_SHARE, SIDE, STRIP_GAP, STRIP_WIDTH,
    TILE_ASPECT, TILE_GAP, Tile, Tiles, Turn, VIDEO_BAND, Voice, Who, Width,
};
use crate::ui::paint::{painter_px, view_rect};
use ambre_core::id::{Id, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{Count, Px, Size, Surface, VideoSlots, View};
use ambre_draw::Rect;

/// The height of the band in a region of `size` that shows `stage`: none out of a call
/// (`MURMURE-621`).
pub fn band_height(size: Size<Px<View>>, stage: Option<&CallStage>) -> Px<View> {
    let Some(stage) = stage else {
        return Px::<View>::ZERO;
    };
    if stage.screen.is_some() {
        return SCREEN_BAND.min(size.height * SCREEN_BAND_SHARE);
    }
    let band = match stage.width {
        Width::Phone => PHONE_BAND,
        Width::Wider => VIDEO_BAND,
    };
    band.min(size.height * BAND_SHARE)
}

/// Whether the call of `stage` takes the place of the composer. A filled call does so under the
/// phone width, and its round call controls sit at the foot of the region (`MURMURE-832`).
#[must_use]
pub fn covers_composer(stage: &CallStage) -> bool {
    stage.width == Width::Phone && stage.layout() != Layout::Band
}

/// The height of the video region in a region of `size`, whose composer takes `composer`. A
/// filled call takes the whole height above the composer (`MURMURE-657`), and a band its own.
pub fn region_height(
    size: Size<Px<View>>,
    composer: Px<View>,
    stage: Option<&CallStage>,
) -> Px<View> {
    match stage.map(|s| s.fill) {
        Some(Fill::Region) => (size.height - composer).max(Px::<View>::ZERO),
        Some(Fill::Band) | None => band_height(size, stage),
    }
}

/// How cells may lie: in one row, or in three rows at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lanes {
    /// One row: the band and the strip of a narrow scene.
    Row,
    /// The fill grid: two columns up to four tiles, three up to six, four past six, as the
    /// mockup lays them (`MURMURE-686`).
    Grid,
}

/// Where each thing of `stage` lies in the region `at`, by its layout.
pub fn place(at: Band, stage: &CallStage) -> Placed {
    if at.height <= Px::<View>::ZERO {
        return Placed::default();
    }
    let area = Area {
        left: Px::<View>::ZERO,
        top: at.top,
        width: at.width,
        height: at.height,
    };
    let grid = stage.grid();
    let layout = stage.layout();
    // A filled call of a phone keeps its foot for the round call controls (`MURMURE-832`).
    let area = match (stage.width, layout) {
        (Width::Phone, Layout::Grid | Layout::Scene) => Area {
            height: (area.height - PHONE_CONTROLS).max(Px::<View>::ZERO),
            ..area
        },
        _ => area,
    };
    let placed = match (layout, stage.width) {
        (Layout::Band, _) => place_band(area, stage, &grid),
        (Layout::Grid, Width::Wider) => place_grid(area, stage, &grid),
        (Layout::Grid, Width::Phone) => {
            let shown = shown_of(stage, &grid);
            let speaker = shown
                .iter()
                .find(|p| p.voice == Voice::Speaks)
                .or(shown.first())
                .copied();
            place_speaker(area, stage, &grid, speaker)
        }
        (Layout::Scene, _) => place_scene(area, stage, &grid),
    };
    Placed { layout, ..placed }
}

/// The band: a row of tiles above the list, a received screen above the row
/// (`MURMURE-629`). The own tile takes the right end, smaller, on the foot of the row
/// (`MURMURE-684`). A pinned participant takes a larger tile at the start of the row
/// (`MURMURE-668`). Past one page, an arrow takes each end of the row, and the dots of the
/// pages its foot (`MURMURE-654`).
fn place_band(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    // A phone draws the band of its mockup: a row of three across the width. The own tile
    // stays out, so the faces of the others take its room (`MURMURE-830`).
    let (inner, cap) = match stage.width {
        Width::Wider => (area.inset(MARGIN, MARGIN + SIDE, BAND_FOOT), BAND_TILE),
        Width::Phone => (
            area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN),
            area.width,
        ),
    };
    let (screen, people) = match stage.screen {
        Some(slot) => {
            let row = inner.height * CAMERA_ROW_SHARE;
            let screen = Area {
                height: (inner.height - row - TILE_GAP).max(Px::<View>::ZERO),
                ..inner
            };
            let people = Area {
                top: inner.bottom() - row,
                height: row,
                ..inner
            };
            (Some((slot, screen.rect())), people)
        }
        None => (None, inner),
    };
    let (own_frame, row) = match stage.width {
        Width::Wider => own_corner(people),
        Width::Phone => (None, people),
    };
    let mut tiles = Vec::new();
    let (row, widest) = match grid.pinned.and_then(|m| stage.participant(m)) {
        Some(pinned) => {
            let (frame, rest) = pinned_side(row);
            let widest = frame.map(|f| painter_px(Px::<Surface>::new(f.width())) * BESIDE_PINNED);
            if let Some(frame) = frame {
                tiles.push(tile(
                    Who::Member(pinned.member),
                    frame,
                    pinned.video,
                    pinned.voice,
                ));
            }
            (rest, widest)
        }
        None => (row, None),
    };
    let (pager, row, indicator) = pager(row, stage, grid, Axis2::Across);
    let shown = shown_of(stage, grid);
    // Beside a pinned tile, each tile stays smaller than it, both ways.
    let (widest, row) = match widest {
        Some(w) => {
            let tall = (w / TILE_ASPECT).min(row.height);
            let row = Area {
                top: row.top + (row.height - tall) / 2.0,
                height: tall,
                ..row
            };
            (w.min(cap), row)
        }
        None => (cap, row),
    };
    let frames = row_cells(row, Count::<Tiles>::of(shown.len()), widest);
    tiles.extend(
        shown
            .iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    if let Some(frame) = own_frame {
        tiles.push(tile(Who::Own, frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen,
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The fill grid: the tiles of the page, then the own tile in the last cell, at the size of every
/// cell. The count of the tiles sets the columns, and the cells fill the region
/// (`MURMURE-652`, `MURMURE-686`).
fn place_grid(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    let inner = area.inset(MARGIN, MARGIN + SIDE, GRID_FOOT);
    // The grid keeps the room of the arrows on one page too, so a turn moves no tile.
    let (pager, _, indicator) = pager(inner, stage, grid, Axis2::Across);
    let area = inner.inset(Px::<View>::ZERO, PAGER_ROOM, Px::<View>::ZERO);
    let shown = shown_of(stage, grid);
    let frames = cells(area, Count::<Tiles>::of(shown.len() + 1), Lanes::Grid);
    let mut tiles: Vec<Tile> = shown
        .iter()
        .zip(&frames)
        .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice))
        .collect();
    if let Some(frame) = frames.get(shown.len()) {
        tiles.push(tile(Who::Own, *frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The scene: the screen, else the pinned tile, across the region in a frame. A strip of faces
/// sits beside it, or under it on a phone, the own tile last (`MURMURE-687`, `MURMURE-652`).
fn place_scene(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    if stage.width == Width::Phone {
        return match stage.screen {
            Some(slot) => place_phone_screen(area, stage, grid, slot),
            None => {
                let pinned = grid.pinned.and_then(|m| stage.participant(m));
                place_speaker(area, stage, grid, pinned)
            }
        };
    }
    let inner = area.inset(MARGIN, MARGIN, MARGIN);
    let side = STRIP_WIDTH.min(inner.width * OWN_SHARE);
    let subject = Area {
        width: (inner.width - side - TILE_GAP).max(Px::<View>::ZERO),
        ..inner
    };
    let strip = Area {
        left: inner.right() - side,
        width: side,
        ..inner
    };
    let axis = Axis2::Down;
    let mut tiles = Vec::new();
    let screen = match stage.screen {
        Some(slot) => Some((slot, subject.rect())),
        None => {
            if let Some(pinned) = grid.pinned.and_then(|m| stage.participant(m)) {
                tiles.push(tile(
                    Who::Member(pinned.member),
                    subject.rect(),
                    pinned.video,
                    pinned.voice,
                ));
            }
            None
        }
    };
    let (pager, strip, indicator) = pager(strip, stage, grid, axis);
    let shown = shown_of(stage, grid);
    let frames = strip_cells(strip, Count::<Tiles>::of(shown.len() + 1), axis);
    tiles.extend(
        shown
            .iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    if let Some(frame) = frames.get(shown.len()) {
        tiles.push(tile(Who::Own, *frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen,
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The filled call of a phone, as its mockup draws it: `subject` large across the region. A
/// strip of three faces under it holds the other tiles of the page. The own tile shows nowhere, so
/// the faces of the others take its room. The subject is the pinned participant, else the one
/// who speaks, else the first of the page (`MURMURE-831`).
fn place_speaker(
    area: Area,
    stage: &CallStage,
    grid: &Grid,
    subject: Option<Participant>,
) -> Placed {
    let inner = area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN);
    let rest: Vec<Participant> = shown_of(stage, grid)
        .into_iter()
        .filter(|p| subject.is_none_or(|s| s.member != p.member))
        .collect();
    let strip_tall = phone_strip_tall(inner.width);
    let (big, strip) = if rest.is_empty() && grid.paging.pages <= Len::<GridPages>::ONE {
        (inner, None)
    } else {
        let strip = Area {
            top: inner.bottom() - strip_tall,
            height: strip_tall,
            ..inner
        };
        let big = Area {
            height: (inner.height - strip_tall - STRIP_GAP).max(Px::<View>::ZERO),
            ..inner
        };
        (big, Some(strip))
    };
    let mut tiles = Vec::new();
    if let Some(s) = subject {
        tiles.push(tile(Who::Member(s.member), big.rect(), s.video, s.voice));
    }
    let Some(strip) = strip else {
        return Placed {
            tiles,
            ..Placed::default()
        };
    };
    let (pager, strip, indicator) = pager(strip, stage, grid, Axis2::Across);
    let frames = phone_strip(strip, Count::<Tiles>::of(rest.len()));
    tiles.extend(
        rest.iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    Placed {
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The scene of a phone with a received screen, as its mockup draws it. The screen lies across
/// the top at sixteen by ten, with a strip of three faces under it. The own tile lies under the
/// strip, at the right (`MURMURE-833`).
fn place_phone_screen(area: Area, stage: &CallStage, grid: &Grid, slot: Pos<VideoSlots>) -> Placed {
    let inner = area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN);
    let screen = Area {
        height: (inner.width / PHONE_SCREEN_ASPECT).min(inner.height),
        ..inner
    };
    let strip = Area {
        top: screen.bottom() + STRIP_GAP,
        height: phone_strip_tall(inner.width)
            .min((inner.bottom() - screen.bottom() - STRIP_GAP).max(Px::<View>::ZERO)),
        ..inner
    };
    let (pager, row, indicator) = pager(strip, stage, grid, Axis2::Across);
    let shown = shown_of(stage, grid);
    let frames = phone_strip(row, Count::<Tiles>::of(shown.len()));
    let mut tiles: Vec<Tile> = shown
        .iter()
        .zip(&frames)
        .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice))
        .collect();
    let own_top = strip.bottom() + STRIP_GAP;
    let own_tall = PHONE_OWN_WIDTH / PHONE_OWN_ASPECT;
    if own_top + own_tall <= inner.bottom() {
        let right = inner.right();
        let frame = view_rect(right - PHONE_OWN_WIDTH, own_top, right, own_top + own_tall);
        tiles.push(tile(Who::Own, frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen: Some((slot, screen.rect())),
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The height of the strip of a phone across `width`: three tiles of four by five and their
/// gaps.
fn phone_strip_tall(width: Px<View>) -> Px<View> {
    phone_strip_wide(width) / PHONE_STRIP_ASPECT
}

/// The width of a tile of the strip of a phone across `width`.
fn phone_strip_wide(width: Px<View>) -> Px<View> {
    ((width - STRIP_GAP * 2.0) / 3.0).max(Px::<View>::ZERO)
}

/// `count` tiles of the strip of a phone in `area`, from its left. Each tile takes a third of
/// the strip, and its whole height.
fn phone_strip(area: Area, count: Count<Tiles>) -> Vec<Rect> {
    let wide = phone_strip_wide(area.width);
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if wide <= Px::<View>::ZERO || area.height <= Px::<View>::ZERO {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let x = area.left + (wide + STRIP_GAP) * f32::from(i);
            view_rect(x, area.top, x + wide, area.bottom())
        })
        .collect()
}

/// The participants of the tiles of the page, in its order.
fn shown_of(stage: &CallStage, grid: &Grid) -> Vec<Participant> {
    grid.shown
        .iter()
        .filter_map(|m| stage.participant(*m))
        .collect()
}

/// The tile of a pinned participant at the left of `area`, and the area the row keeps beside
/// it (`MURMURE-668`).
fn pinned_side(area: Area) -> (Option<Rect>, Area) {
    let side = Area {
        width: area.width * PINNED_SHARE,
        ..area
    };
    let frame = cells(side, Count::<Tiles>::new(1), Lanes::Row)
        .first()
        .copied();
    let taken = frame.map_or(Px::<View>::ZERO, |f| {
        painter_px(Px::<Surface>::new(f.x1)) - area.left + TILE_GAP
    });
    let rest = Area {
        left: area.left + taken,
        width: (area.width - taken).max(Px::<View>::ZERO),
        ..area
    };
    (frame, rest)
}

/// The arrows of more than one page at each end of `area` along `axis`. It answers them, the
/// area the tiles keep between them, and the box of the dots of the pages. An arrow shows while
/// it turns to another page (`MURMURE-654`). A member who speaks on those pages marks it
/// (`MURMURE-688`).
fn pager(area: Area, stage: &CallStage, grid: &Grid, axis: Axis2) -> (Pager, Area, Option<Rect>) {
    let paging = grid.paging;
    let room = match axis {
        Axis2::Across => area.width,
        Axis2::Down => area.height,
    };
    let reserved = match axis {
        Axis2::Across => PAGER_ROOM,
        Axis2::Down => ARROW_DOWN + STRIP_GAP,
    };
    if paging.pages <= Len::<GridPages>::ONE || room <= reserved * 2.0 {
        let pager = Pager {
            axis,
            ..Pager::default()
        };
        return (pager, area, None);
    }
    let (previous, next, rest) = match axis {
        Axis2::Across => {
            let middle = area.top + area.height / 2.0;
            let (top, bottom) = (middle - ARROW_SIDE / 2.0, middle + ARROW_SIDE / 2.0);
            // A phone lays its arrows over the ends of its row, so its three faces keep the
            // width of the mockup (`MURMURE-834`).
            let (left, right, rest) = match stage.width {
                Width::Wider => (
                    area.left - SIDE,
                    area.right() + SIDE,
                    area.inset(Px::<View>::ZERO, PAGER_ROOM, Px::<View>::ZERO),
                ),
                Width::Phone => (area.left + SIDE, area.right() - SIDE, area),
            };
            (
                view_rect(left, top, left + ARROW_SIDE, bottom),
                view_rect(right - ARROW_SIDE, top, right, bottom),
                rest,
            )
        }
        Axis2::Down => (
            view_rect(area.left, area.top, area.right(), area.top + ARROW_DOWN),
            view_rect(
                area.left,
                area.bottom() - ARROW_DOWN,
                area.right(),
                area.bottom(),
            ),
            area.inset(reserved, Px::<View>::ZERO, reserved),
        ),
    };
    let arrow = |frame: Rect, members: &[Id<User>]| Arrow {
        frame,
        voice: stage.speaks_among(members),
    };
    let pager = Pager {
        previous: (paging.turned(Turn::Previous) != paging.page)
            .then(|| arrow(previous, &grid.off.before)),
        next: (paging.turned(Turn::Next) != paging.page).then(|| arrow(next, &grid.off.after)),
        axis,
    };
    // The dots sit on the foot of the tiles, centred across them. A strip keeps none.
    let indicator = (axis == Axis2::Across).then(|| {
        let middle = area.left + area.width / 2.0;
        let wide = INDICATOR_TALL * 6.0;
        let foot = area.bottom();
        view_rect(
            middle - wide / 2.0,
            foot - INDICATOR_TALL / 2.0,
            middle + wide / 2.0,
            foot + INDICATOR_TALL / 2.0,
        )
    });
    (pager, rest, indicator)
}

/// The tile of `who` in `frame`: its picture takes the whole tile, under its name chip.
fn tile(who: Who, frame: Rect, video: Option<Pos<VideoSlots>>, voice: Voice) -> Tile {
    Tile {
        who,
        frame,
        picture: frame,
        video,
        voice,
    }
}

/// The member's own tile, at the bottom right of `area`, and the area the row keeps beside it.
fn own_corner(area: Area) -> (Option<Rect>, Area) {
    let width = OWN_WIDTH
        .min(area.width * OWN_SHARE)
        .min(area.height * (OWN_WIDTH / OWN_HEIGHT));
    let height = width * (OWN_HEIGHT / OWN_WIDTH);
    if width <= Px::<View>::ZERO || height <= Px::<View>::ZERO {
        return (None, area);
    }
    let (right, bottom) = (area.right(), area.bottom());
    let frame = view_rect(right - width, bottom - height, right, bottom);
    let row = Area {
        width: (area.width - width - TILE_GAP).max(Px::<View>::ZERO),
        ..area
    };
    (Some(frame), row)
}

/// `count` tiles across `area`, each as tall as the row and `widest` wide at most, centred
/// across it: the row of the band.
fn row_cells(area: Area, count: Count<Tiles>, widest: Px<View>) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let n = f32::from(count);
    let width = ((area.width - TILE_GAP * (n - 1.0)) / n).min(widest);
    if width <= Px::<View>::ZERO || area.height <= Px::<View>::ZERO {
        return Vec::new();
    }
    let line = width * n + TILE_GAP * (n - 1.0);
    let left = area.left + (area.width - line) / 2.0;
    (0..count)
        .map(|i| {
            let x = left + (width + TILE_GAP) * f32::from(i);
            view_rect(x, area.top, x + width, area.bottom())
        })
        .collect()
}

/// `count` tiles of the strip of a scene, along `axis`, each of one size, filling the strip.
fn strip_cells(area: Area, count: Count<Tiles>, axis: Axis2) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let n = f32::from(count);
    let along = match axis {
        Axis2::Down => area.height,
        Axis2::Across => area.width,
    };
    let step = (along - STRIP_GAP * (n - 1.0)) / n;
    if step <= Px::<View>::ZERO {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let at = (step + STRIP_GAP) * f32::from(i);
            match axis {
                Axis2::Down => {
                    view_rect(area.left, area.top + at, area.right(), area.top + at + step)
                }
                Axis2::Across => view_rect(
                    area.left + at,
                    area.top,
                    area.left + at + step,
                    area.bottom(),
                ),
            }
        })
        .collect()
}

/// `count` cells inside `area`, row by row, within `lanes`. In a row, the cells take the count of
/// columns that gives the largest picture of a camera. A cell of a row keeps the aspect of a camera
/// and sits centred. The fill grid takes its columns from the count of its tiles. Its cells then
/// fill the area, the last row from its left.
fn cells(area: Area, count: Count<Tiles>, lanes: Lanes) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let gap = TILE_GAP.get();
    let fit = |columns: u16| {
        let rows = count.div_ceil(columns);
        let (c, r) = (f32::from(columns), f32::from(rows));
        let across = (area.width.get() - (c - 1.0) * gap) / c;
        let down = (area.height.get() - (r - 1.0) * gap) / r;
        (across.min(down * TILE_ASPECT), columns, rows)
    };
    let chosen = match lanes {
        Lanes::Row => (1..=count)
            .filter(|columns| count.div_ceil(*columns) == 1)
            .map(fit)
            .max_by(|a, b| a.0.total_cmp(&b.0)),
        // The count of the tiles sets the columns, as the mockup does: the cells keep one shape
        // whatever the size of the window (`MURMURE-686`).
        Lanes::Grid => Some(fit(match count {
            1 => 1,
            2..=4 => 2,
            5 | 6 => 3,
            _ => 4,
        })),
    };
    let Some((largest, columns, rows)) = chosen else {
        return Vec::new();
    };
    let (c, r) = (f32::from(columns), f32::from(rows));
    let (width, height) = match lanes {
        Lanes::Grid => (
            (area.width.get() - (c - 1.0) * gap) / c,
            (area.height.get() - (r - 1.0) * gap) / r,
        ),
        Lanes::Row => (largest, largest / TILE_ASPECT),
    };
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let block = r * height + (r - 1.0) * gap;
    let top = area.top.get() + (area.height.get() - block) / 2.0;
    (0..count)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let left = match lanes {
                Lanes::Grid => area.left.get(),
                Lanes::Row => {
                    let in_row = f32::from((count - row * columns).min(columns));
                    let line = in_row * width + (in_row - 1.0) * gap;
                    area.left.get() + (area.width.get() - line) / 2.0
                }
            };
            let x = left + f32::from(column) * (width + gap);
            let y = top + f32::from(row) * (height + gap);
            view_rect(
                Px::<View>::new(x),
                Px::<View>::new(y),
                Px::<View>::new(x + width),
                Px::<View>::new(y + height),
            )
        })
        .collect()
}
