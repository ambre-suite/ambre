use super::super::drawing::CHIP_OPACITY;
use super::super::drawing::HALO_OPACITY;
use super::super::drawing::Pen;
use super::super::drawing::paint;
use super::super::drawing::paint_marks;
use super::super::placing::band_height;
use super::super::placing::covers_composer;
use super::super::placing::place;
use super::super::placing::region_height;
use super::super::words::Picture;
use super::super::words::Said;
use super::super::words::first_name;
use super::super::words::initials;
use super::super::words::label;
use super::super::words::videos;
use super::super::words::words;
use super::*;
use crate::ui::call_controls::Microphone;
use ambre_canvas::TextCache;
use ambre_canvas::video::{Facing, Fit};
use ambre_core::SCREEN_SLOT;
use ambre_core::id::{Id, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{
    Bounded, DisplayName, Instant, MeterLevel, PageLoad, Px, Size, Validated, VideoSlots, View,
};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{Rect, peer_color};

fn px(v: f32) -> Px<View> {
    Px::<View>::new(v)
}

/// A band at `top`, `height` tall, in a region `width` wide.
fn band(top: f32, height: f32, width: f32) -> Band {
    Band {
        top: px(top),
        height: px(height),
        width: px(width),
    }
}

/// `count` other participants, the first `videos` of them with a video, in slot order.
fn stage(count: u32, videos: u32) -> CallStage {
    CallStage {
        others: (0..count)
            .map(|i| Participant {
                member: Id::<User>::mint(),
                video: (i < videos).then(|| Pos::<VideoSlots>::new(i)),
                voice: Voice::Quiet,
            })
            .collect(),
        page: Pos::<GridPages>::new(0),
        pinned: None,
        screen: None,
        sharer: None,
        own: Own {
            member: None,
            video: None,
            microphone: Microphone::Live,
        },
        fill: Fill::Band,
        width: Width::Wider,
    }
}

/// `MURMURE-657`: a filled call takes the whole height above the composer, its grid grows
/// with it, and a band takes its own height again. Out of a call, neither takes any.
#[test]
fn a_filled_call_takes_the_whole_height_above_the_composer() {
    let size = Size::new(px(1200.0), px(900.0));
    let composer = px(60.0);
    let mut shown = stage(4, 0);
    let band = region_height(size, composer, Some(&shown));
    assert_eq!(band, VIDEO_BAND);
    shown.fill = shown.fill.toggled();
    assert_eq!(shown.fill, Fill::Region);
    let filled = region_height(size, composer, Some(&shown));
    assert_eq!(filled, px(840.0));
    let small = members(&place(
        Band {
            top: px(0.0),
            height: band,
            width: size.width,
        },
        &shown,
    ));
    let large = members(&place(
        Band {
            top: px(0.0),
            height: filled,
            width: size.width,
        },
        &shown,
    ));
    assert!(large[0].frame.height() > small[0].frame.height() * 1.4);
    assert_eq!(shown.fill.toggled(), Fill::Band);
    assert_eq!(region_height(size, composer, None), Px::<View>::ZERO);
    assert_ne!(Fill::Band.verb(), Fill::Region.verb());
}

fn members(placed: &Placed) -> Vec<Tile> {
    placed
        .tiles
        .iter()
        .copied()
        .filter(|t| t.who != Who::Own)
        .collect()
}

/// The member of each tile of another participant, in the order of the tiles.
fn member_ids(placed: &Placed) -> Vec<Id<User>> {
    members(placed)
        .iter()
        .filter_map(|t| match t.who {
            Who::Member(member) => Some(member),
            Who::Own => None,
        })
        .collect()
}

fn own(placed: &Placed) -> Option<Tile> {
    placed.tiles.iter().copied().find(|t| t.who == Who::Own)
}

/// `MURMURE-621`: out of a call the band takes no height, and in one it never takes more
/// than its share of a short region. A call with no camera on still takes the band.
#[test]
fn no_call_takes_no_band_and_a_short_region_keeps_its_list() {
    let tall = Size::new(px(800.0), px(900.0));
    assert_eq!(band_height(tall, None), Px::<View>::ZERO);
    assert_eq!(band_height(tall, Some(&stage(1, 0))), VIDEO_BAND);
    assert_eq!(band_height(tall, Some(&stage(0, 0))), VIDEO_BAND);
    let short = Size::new(px(800.0), px(300.0));
    assert_eq!(band_height(short, Some(&stage(2, 2))), px(120.0));
    assert_eq!(
        place(band(0.0, 0.0, 800.0), &stage(2, 0)),
        Placed::default()
    );
}

/// Asserts the tiles of `placed` overlap none and stay inside the region `at`.
fn holds_its_tiles(at: Band, placed: &Placed) {
    let all = &placed.tiles;
    for (i, a) in all.iter().enumerate() {
        let f = a.frame;
        assert!(
            f.x0 >= 0.0 && f.x1 <= f64::from(at.width.get()) + 1e-3,
            "{f:?}"
        );
        let (top, bottom) = (at.top.get(), at.top.get() + at.height.get());
        assert!(
            f.y0 >= f64::from(top) - 1e-3 && f.y1 <= f64::from(bottom) + 1e-3,
            "{f:?}"
        );
        for b in all.iter().skip(i + 1) {
            assert!(
                f.intersect(b.frame).area() < 1e-6,
                "overlap {f:?} {:?}",
                b.frame
            );
        }
    }
}

/// The distinct tops of `tiles`: one per row.
fn rows_of(tiles: &[Tile]) -> Vec<i64> {
    let mut tops: Vec<i64> = tiles.iter().map(|t| t.frame.y0.round() as i64).collect();
    tops.sort_unstable();
    tops.dedup();
    tops
}

/// `MURMURE-651`: each participant of the page takes a tile, in the band and in the fill
/// grid, at either width. The tiles keep the order of the admission, with a video or not.
/// They keep the aspect of a camera, overlap none, and stay inside the region. The band holds
/// one row.
#[test]
fn each_participant_of_the_page_takes_a_tile() {
    for (fill, at) in [
        (Fill::Band, band(500.0, 180.0, 800.0)),
        (Fill::Region, band(0.0, 820.0, 1200.0)),
    ] {
        for width in [Width::Wider, Width::Phone] {
            let layout = Layout::of(fill, Subject::None, Subject::None);
            let size = layout.page_size(width).get();
            for count in 0..=size {
                let mut shown = stage(count, count / 2);
                (shown.fill, shown.width) = (fill, width);
                let placed = place(at, &shown);
                let tiles = members(&placed);
                assert_eq!(tiles.len(), shown.others.len(), "{fill:?} {width:?}");
                assert_eq!(placed.pager.previous, None, "one page shows no arrow");
                assert_eq!(placed.pager.next, None, "one page shows no arrow");
                if fill == Fill::Band {
                    assert!(rows_of(&tiles).len() <= 1, "the band holds one row");
                } else {
                    assert!(rows_of(&placed.tiles).len() <= 3, "three rows at most");
                }
                holds_its_tiles(at, &placed);
                // A video moves no tile: the order is that of the admission.
                let admitted: Vec<Id<User>> = shown.others.iter().map(|p| p.member).collect();
                assert_eq!(member_ids(&placed), admitted);
                // A phone draws no own tile in its band or its filled call (`MURMURE-830`,
                // `MURMURE-831`).
                assert_eq!(
                    own(&placed).is_some(),
                    width == Width::Wider,
                    "{fill:?} {width:?}"
                );
            }
        }
    }
}

/// `MURMURE-652`, `MURMURE-686`: on a wide desktop, the fill grid lays out nine others and
/// the own tile in four columns of three rows. The own tile takes the last cell, at the size
/// of each other tile. A phone fills its call otherwise.
#[test]
fn the_fill_grid_ends_on_the_own_tile_at_the_size_of_every_cell() {
    for (width, count, columns) in [(Width::Wider, 9, 4)] {
        let mut shown = stage(count, 4);
        (shown.fill, shown.width) = (Fill::Region, width);
        let at = match width {
            Width::Wider => band(0.0, 820.0, 1500.0),
            Width::Phone => band(0.0, 700.0, 390.0),
        };
        let placed = place(at, &shown);
        assert_eq!(shown.layout(), Layout::Grid);
        let last = placed
            .tiles
            .last()
            .copied()
            .unwrap_or_else(|| panic!("tiles"));
        assert_eq!(last.who, Who::Own, "the own tile is the last cell");
        for t in &placed.tiles {
            assert!((t.frame.width() - last.frame.width()).abs() < 1e-3, "{t:?}");
        }
        let first_row = rows_of(&placed.tiles)[0];
        let across = placed
            .tiles
            .iter()
            .filter(|t| t.frame.y0.round() as i64 == first_row)
            .count();
        assert_eq!(across, columns, "{width:?}");
        assert_eq!(rows_of(&placed.tiles).len(), 3, "{width:?}");
    }
}

/// `MURMURE-686`: the count of the tiles sets the columns of the fill grid, as the mockup
/// lays them, whatever the shape of the region. Two columns hold up to four tiles, three up to
/// six, four past six. A tall region keeps three columns for five tiles.
#[test]
fn the_fill_grid_takes_its_columns_from_the_count_of_its_tiles() {
    for (others, columns, rows) in [
        (1, 2, 1),
        (3, 2, 2),
        (4, 3, 2),
        (5, 3, 2),
        (7, 4, 2),
        (9, 4, 3),
    ] {
        for at in [band(0.0, 506.0, 1066.0), band(0.0, 820.0, 1180.0)] {
            let mut shown = stage(others, 0);
            shown.fill = Fill::Region;
            let placed = place(at, &shown);
            let first_row = rows_of(&placed.tiles)[0];
            let across = placed
                .tiles
                .iter()
                .filter(|t| t.frame.y0.round() as i64 == first_row)
                .count();
            assert_eq!(across, columns, "{others} others in {at:?}");
            assert_eq!(
                rows_of(&placed.tiles).len(),
                rows,
                "{others} others in {at:?}"
            );
        }
    }
}

/// `MURMURE-816`, `MURMURE-797`: the screen and the follow banner name a member by the first
/// word of their name, as the mockup does. A name of one word stays whole.
#[test]
fn a_shared_screen_and_the_banner_name_the_member_by_the_first_word() {
    let parse = |s: &str| Validated::<DisplayName>::parse(s).unwrap_or_else(|_| panic!("{s}"));
    assert_eq!(first_name(&parse("In\u{e8}s Roux")).as_str(), "In\u{e8}s");
    assert_eq!(first_name(&parse("Karim")).as_str(), "Karim");
    assert_eq!(first_name(&parse("Jean Paul Sartre")).as_str(), "Jean");
}

/// `MURMURE-913`: a name two members share comes with the handle, and the first word keeps it.
/// So the screen and the banner tell the two apart as the tiles do (audit `W734`).
#[test]
fn the_first_word_of_a_shared_name_keeps_its_handle() {
    let ines = Id::<User>::mint();
    let shared = ambre_core::attributed_label(
        &ines,
        Some(&Validated::<DisplayName>::parse("In\u{e8}s Roux").expect("a name")),
    );
    let handle = ambre_core::display_handle(&ines);
    assert_eq!(
        first_name(&shared).as_str(),
        format!("In\u{e8}s ({})", handle.as_str())
    );
    assert_eq!(
        label(Who::Member(ines), Some(&shared)),
        shared.as_str(),
        "the tile names the member as the member list does"
    );
}

/// `MURMURE-687`: widened, a received screen or a pin lays out the scene. The screen, else
/// the pinned tile, takes the region. The other tiles take a strip beside it, down its right
/// on a desktop and across its foot on a phone. On a desktop the own tile comes last, at the
/// size of each. A phone lays its own tile apart (`MURMURE-833`).
#[test]
fn a_screen_or_a_pin_widened_lays_out_the_scene() {
    for width in [Width::Wider, Width::Phone] {
        let at = match width {
            Width::Wider => band(0.0, 820.0, 1400.0),
            Width::Phone => band(0.0, 700.0, 390.0),
        };
        let mut shown = stage(3, 3);
        (shown.fill, shown.width) = (Fill::Region, width);
        shown.screen = Some(SCREEN_SLOT);
        assert_eq!(shown.layout(), Layout::Scene);
        let placed = place(at, &shown);
        if width == Width::Phone {
            let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
            for t in &placed.tiles {
                assert!(t.frame.y0 >= screen.y1 - 1e-3, "{t:?} {screen:?}");
            }
        } else {
            let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
            holds_its_tiles(at, &placed);
            let last = placed
                .tiles
                .last()
                .copied()
                .unwrap_or_else(|| panic!("tiles"));
            assert_eq!(last.who, Who::Own);
            for t in &placed.tiles {
                assert!(t.frame.height() < screen.height(), "{t:?}");
                assert!((t.frame.width() - last.frame.width()).abs() < 1e-3);
                match width {
                    Width::Wider => assert!(t.frame.x0 >= screen.x1 - 1e-3, "{t:?} {screen:?}"),
                    Width::Phone => assert!(t.frame.y0 >= screen.y1 - 1e-3, "{t:?} {screen:?}"),
                }
            }
        }
        // A pin with no screen takes the place of the screen.
        shown.screen = None;
        let bob = shown.others[1].member;
        shown.pinned = Some(bob);
        assert_eq!(shown.layout(), Layout::Scene);
        let placed = place(at, &shown);
        assert_eq!(placed.screen, None);
        let subject = placed.tiles[0];
        assert_eq!(subject.who, Who::Member(bob));
        for t in &placed.tiles[1..] {
            assert!(t.frame.height() < subject.frame.height(), "{t:?}");
        }
    }
}

/// A copy of `stage` under the phone width, with `fill`.
fn phone(mut shown: CallStage, fill: Fill) -> CallStage {
    (shown.fill, shown.width) = (fill, Width::Phone);
    shown
}

/// `MURMURE-830`, `MURMURE-834`: under the phone width, the band is 150 pixels tall. It lays
/// three tiles of one size across its width past margins of 8 pixels, and no own tile. Past
/// one page, its arrows lie over the ends of the row, inside the region.
#[test]
fn a_phone_band_lays_three_faces_across_its_width_and_no_own_tile() {
    let shown = phone(stage(5, 2), Fill::Band);
    let size = Size::new(px(390.0), px(748.0));
    assert_eq!(band_height(size, Some(&shown)), PHONE_BAND);
    let at = band(0.0, 150.0, 390.0);
    let placed = place(at, &shown);
    assert!(own(&placed).is_none(), "no own tile on a phone");
    let tiles = members(&placed);
    assert_eq!(tiles.len(), 3);
    let wide = (390.0 - 16.0 - 2.0 * f64::from(TILE_GAP.get())) / 3.0;
    for t in &tiles {
        assert!((t.frame.width() - wide).abs() < 0.5, "{t:?}");
        assert!((t.frame.height() - 134.0).abs() < 0.5, "{t:?}");
    }
    assert!((tiles[0].frame.x0 - 8.0).abs() < 0.5, "{:?}", tiles[0]);
    let next = placed.pager.next.unwrap_or_else(|| panic!("two pages"));
    assert!(
        next.frame.x1 <= 390.0 && next.frame.x0 >= tiles[2].frame.x0,
        "{next:?}"
    );
    holds_its_tiles(at, &placed);
}

/// `MURMURE-829`, `MURMURE-831`, `MURMURE-832`: under the phone width, a filled call shows
/// one participant large. A strip of three tiles of four by five lies under it, and no own
/// tile shows. The large one is the pinned one, else the one who speaks, else the first of the
/// page. The foot of the region stays free for the round call controls.
#[test]
fn a_filled_phone_shows_the_speaker_large_over_a_strip_of_three() {
    let at = band(0.0, 700.0, 390.0);
    let mut shown = phone(stage(6, 2), Fill::Region);
    assert!(covers_composer(&shown));
    assert!(!covers_composer(&phone(stage(6, 2), Fill::Band)));
    assert_eq!(shown.grid().shown.len(), 4, "a page of four");
    let placed = place(at, &shown);
    assert!(own(&placed).is_none(), "no own tile");
    assert_eq!(placed.tiles[0].who, Who::Member(shown.others[0].member));
    let big = placed.tiles[0].frame;
    let strip = &placed.tiles[1..];
    assert_eq!(strip.len(), 3);
    for t in strip {
        let aspect = t.frame.width() / t.frame.height();
        assert!((aspect - 0.8).abs() < 0.01, "{t:?}");
        assert!(t.frame.y0 >= big.y1, "{t:?} under {big:?}");
    }
    for t in &placed.tiles {
        assert!(
            t.frame.y1 <= f64::from(700.0 - PHONE_CONTROLS.get()) + 1e-3,
            "{t:?}"
        );
    }
    // The one who speaks takes the large tile; the others keep their order in the strip.
    shown.others[2].voice = Voice::Speaks;
    let placed = place(at, &shown);
    assert_eq!(placed.tiles[0].who, Who::Member(shown.others[2].member));
    let rest: Vec<Who> = placed.tiles[1..].iter().map(|t| t.who).collect();
    let want: Vec<Who> = [0, 1, 3]
        .iter()
        .map(|i| Who::Member(shown.others[*i].member))
        .collect();
    assert_eq!(rest, want);
    // A pin takes it from the speaker.
    shown.pinned = Some(shown.others[4].member);
    let placed = place(at, &shown);
    assert_eq!(placed.tiles[0].who, Who::Member(shown.others[4].member));
}

/// `MURMURE-833`: under the phone width, the scene lays the screen across its top at sixteen
/// by ten. A strip of three faces lies under it. The own tile of 96 by 128 lies under the
/// strip, at the right.
#[test]
fn a_phone_scene_frames_the_screen_over_a_strip_and_the_own_tile() {
    let at = band(0.0, 668.0, 390.0);
    let mut shown = phone(stage(5, 3), Fill::Region);
    shown.screen = Some(SCREEN_SLOT);
    let placed = place(at, &shown);
    let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
    assert!(
        (screen.width() / screen.height() - 1.6).abs() < 0.01,
        "{screen:?}"
    );
    let tiles = members(&placed);
    assert_eq!(tiles.len(), 3, "a strip of three");
    for t in &tiles {
        assert!(t.frame.y0 >= screen.y1, "{t:?}");
    }
    let mine = own(&placed).unwrap_or_else(|| panic!("the own tile"));
    assert!((mine.frame.width() - 96.0).abs() < 0.5, "{mine:?}");
    assert!((mine.frame.height() - 128.0).abs() < 0.5, "{mine:?}");
    assert!(
        (mine.frame.x1 - 382.0).abs() < 0.5,
        "at the right: {mine:?}"
    );
    assert!(
        mine.frame.y0 >= tiles[0].frame.y1,
        "under the strip: {mine:?}"
    );
    holds_its_tiles(at, &placed);
}

/// `MURMURE-688`: while a participant on another page speaks, the arrow toward that page is
/// marked. The paint fills it with the colour of the outline. The arrow away from it is
/// not marked.
#[test]
fn a_speaker_on_another_page_marks_the_arrow_toward_it() {
    let mut shown = stage(12, 0);
    shown.others[11].voice = Voice::Speaks;
    let at = band(0.0, 180.0, 1200.0);
    shown.page = Pos::<GridPages>::new(1);
    let placed = place(at, &shown);
    let previous = placed.pager.previous.unwrap_or_else(|| panic!("an arrow"));
    let next = placed.pager.next.unwrap_or_else(|| panic!("an arrow"));
    assert_eq!(previous.voice, Voice::Quiet, "page one is quiet");
    assert_eq!(next.voice, Voice::Speaks, "the speaker is on page three");
    shown.page = Pos::<GridPages>::new(2);
    let placed = place(at, &shown);
    let previous = placed.pager.previous.unwrap_or_else(|| panic!("an arrow"));
    assert_eq!(previous.voice, Voice::Quiet, "the speaker is on this page");
    shown.page = Pos::<GridPages>::new(0);
    let recorded = paint_of(&shown, at);
    let success = ambre_canvas::Theme::Light.chrome_palette().success;
    let next = place(at, &shown)
        .pager
        .next
        .unwrap_or_else(|| panic!("an arrow"));
    let marked = recorded.ops().iter().any(|op| {
        matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
            if *c == success && *bounds == next.frame)
    });
    assert!(
        marked,
        "the arrow toward the speaker takes the ring of a speaker"
    );
}

/// `MURMURE-692`, `MURMURE-694`: the first picture of a screen widens the call. A screen that
/// goes on leaves the band a member brought back, until another share starts.
#[test]
fn the_first_picture_of_a_screen_widens_the_call_once() {
    let (none, held) = (Subject::None, Subject::Held);
    assert_eq!(Fill::Band.after_screen(none, held), Fill::Region);
    assert_eq!(Fill::Region.after_screen(none, held), Fill::Region);
    assert_eq!(
        Fill::Band.after_screen(held, held),
        Fill::Band,
        "the band stays"
    );
    assert_eq!(Fill::Band.after_screen(held, none), Fill::Band);
    assert_eq!(Fill::Region.after_screen(held, none), Fill::Region);
    assert_eq!(Fill::Band.after_screen(none, none), Fill::Band);
}

/// `MURMURE-651`: a participant with no video shows its initials in its tile, and every tile
/// names its member in a strip under the picture.
#[test]
fn a_tile_without_video_shows_the_initials_and_each_tile_its_name() {
    let named = |text: &str| Validated::<DisplayName>::parse(text).ok();
    assert_eq!(initials(named("Ada Lovelace").as_ref()), "AL");
    assert_eq!(initials(named("ada").as_ref()), "A");
    assert_eq!(
        initials(named("jean-luc   picard de la barre").as_ref()),
        "JP"
    );
    assert_eq!(initials(named("(Bob) [Smith]").as_ref()), "BS");
    assert_eq!(initials(None), "");
    assert_eq!(label(Who::Member(Id::mint()), named("Ada").as_ref()), "Ada");
    assert_eq!(label(Who::Member(Id::mint()), None), "A participant");
    assert_eq!(label(Who::Own, named("Ada").as_ref()), "You");
    let shown = stage(2, 1);
    let placed = place(band(0.0, 180.0, 800.0), &shown);
    for tile in &placed.tiles {
        assert_eq!(tile.picture, tile.frame, "the picture takes the tile");
    }
    let names: HashMapNames = shown
        .others
        .iter()
        .enumerate()
        .map(|(i, p)| (p.member, ["Ada Lovelace", "Bob Kahn"][i]))
        .collect();
    let texts = painted_texts(&shown, &names);
    // Ada sends a video: her tile shows her name alone. Bob shows his initials and his name.
    assert!(texts.contains(&"Ada Lovelace".to_owned()), "{texts:?}");
    assert!(texts.contains(&"BK".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Bob Kahn".to_owned()), "{texts:?}");
    assert!(!texts.contains(&"AL".to_owned()), "{texts:?}");
}

type HashMapNames = std::collections::HashMap<Id<User>, &'static str>;

/// The text of each word the region of `stage` draws, in order.
fn painted_texts(stage: &CallStage, names: &HashMapNames) -> Vec<String> {
    let name_of = |member: Id<User>| {
        names
            .get(&member)
            .and_then(|n| Validated::<DisplayName>::parse(*n).ok())
    };
    let placed = place(band(0.0, 180.0, 800.0), stage);
    words(stage, &placed, &name_of)
        .into_iter()
        .map(|w| w.text)
        .collect()
}

/// A pen over the fonts the app ships, so each text shapes into glyphs.
fn paint_of(stage: &CallStage, at: Band) -> RecordingSurface {
    paint_with(stage, at, None)
}

/// [`paint_of`], with the faces of the avatars the tiles draw.
fn paint_with(
    stage: &CallStage,
    at: Band,
    faces: Option<&crate::ui::faces::Faces>,
) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    let mut font_cx = crate::ui::paint::tests::fonts();
    let mut cache = TextCache::new();
    let mut pen = Pen {
        font_cx: &mut font_cx,
        cache: &mut cache,
        palette: ambre_canvas::Theme::Light.palette(),
        chrome: ambre_canvas::Theme::Light.chrome_palette(),
        faces,
    };
    paint(&mut surface, &mut pen, Some(stage), at, &|_| None);
    paint_marks(&mut surface, &mut pen, Some(stage), at, &|_| None, None);
    surface
}

/// `MURMURE-865`: the tile under the pointer shows its pin button, and no other tile does.
#[test]
fn a_hovered_tile_shows_its_pin_button_alone() {
    let shown = stage(3, 3);
    let at = band(0.0, 180.0, 800.0);
    let placed = place(at, &shown);
    let tile = members(&placed)[0];
    let marks = |hover: Option<Point>| {
        let mut surface = RecordingSurface::new();
        let mut font_cx = crate::ui::paint::tests::fonts();
        let mut cache = TextCache::new();
        let mut pen = Pen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            palette: ambre_canvas::Theme::Light.palette(),
            chrome: ambre_canvas::Theme::Light.chrome_palette(),
            faces: None,
        };
        paint_marks(&mut surface, &mut pen, Some(&shown), at, &|_| None, hover);
        surface.ops().len()
    };
    let Who::Member(member) = tile.who else {
        panic!("a participant's tile");
    };
    assert_eq!(placed.hovered(Some(tile.frame.center())), Some(member));
    let own_tile = own(&placed).unwrap_or_else(|| panic!("an own tile"));
    assert_eq!(placed.hovered(Some(own_tile.frame.center())), None);
    // The button is one fill and one stroked glyph.
    assert_eq!(marks(Some(tile.frame.center())), marks(None) + 2);
    assert_eq!(marks(Some(own_tile.frame.center())), marks(None));
}

/// `MURMURE-684`, `MURMURE-685`: the member's own tile is small and apart from the grid, says "You", and
/// marks a mute.
#[test]
fn the_own_tile_is_small_and_marks_a_mute() {
    let mut shown = stage(3, 3);
    let at = band(0.0, 180.0, 800.0);
    let placed = place(at, &shown);
    let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
    for t in members(&placed) {
        assert!(mine.frame.height() < t.frame.height(), "{mine:?} {t:?}");
    }
    assert!(mine.frame.width() <= f64::from(OWN_WIDTH.get()) + 1e-6);
    let names = HashMapNames::new();
    assert!(painted_texts(&shown, &names).contains(&"You".to_owned()));
    let error = ambre_canvas::Theme::Light.chrome_palette().error;
    let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
    // The mark of a mute is a square in the ink of an error. It sits at the top left of the
    // own tile, with a white microphone struck out.
    let marks = |shown: &CallStage| {
        let ops = paint_of(shown, at).ops().to_vec();
        let badge = ops
            .iter()
            .any(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == error));
        let corner = Rect::new(
            mine.frame.x0,
            mine.frame.y0,
            mine.frame.center().x,
            mine.frame.center().y,
        );
        let glyph = ops.iter().any(|op| {
            matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                if *c == white && corner.contains(bounds.center()))
        });
        (badge, glyph)
    };
    assert_eq!(
        marks(&shown),
        (false, false),
        "a live microphone shows no mark"
    );
    shown.own.microphone = Microphone::Muted;
    assert_eq!(marks(&shown), (true, true), "a mute shows its mark");
    let texts = painted_texts(&shown, &names);
    assert!(texts.contains(&"You".to_owned()), "{texts:?}");
}

/// `MURMURE-656`: while the member's camera goes into the call, its own tile draws it
/// mirrored, and no initials. Every received video faces as sent. With the camera off, the
/// tile draws no picture and shows the initials.
#[test]
fn the_own_tile_draws_the_camera_mirrored_while_it_is_on() {
    let mut shown = stage(2, 2);
    shown.own.member = Some(Id::<User>::mint());
    let at = band(0.0, 180.0, 800.0);
    let off = videos(&place(at, &shown));
    assert!(off.iter().all(|p| p.facing == Facing::AsSent), "{off:?}");
    assert!(!off.iter().any(|p| p.slot == ambre_core::OWN_SLOT));
    shown.own.video = Some(ambre_core::OWN_SLOT);
    let placed = place(at, &shown);
    let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
    let on = videos(&placed);
    let mirrored: Vec<&Picture> = on.iter().filter(|p| p.facing == Facing::Mirrored).collect();
    assert_eq!(
        mirrored,
        vec![&Picture {
            slot: ambre_core::OWN_SLOT,
            dest: mine.picture,
            facing: Facing::Mirrored,
            fit: Fit::Cover,
        }]
    );
    let name = Validated::<DisplayName>::parse("Ada Lovelace").ok();
    let name_of = |_: Id<User>| name.clone();
    let texts: Vec<String> = words(&shown, &placed, &name_of)
        .into_iter()
        .filter(|w| w.said == Said::Initials)
        .map(|w| w.text)
        .collect();
    assert!(texts.is_empty(), "no initials over the camera: {texts:?}");
    shown.own.video = None;
    let placed = place(at, &shown);
    let initials: Vec<String> = words(&shown, &placed, &name_of)
        .into_iter()
        .map(|w| w.text)
        .collect();
    assert!(initials.contains(&"AL".to_owned()), "{initials:?}");
}

/// `MURMURE-654`: past the page size of its layout and its width, the region shows pages of
/// that size, in the order of the admission. The band holds five, or three on a phone. The
/// fill grid holds nine, a filled phone four, and the strip of the scene four, or three on a
/// phone (`MURMURE-829`). An arrow
/// turns to each other page, the turns stop at the ends, and a page past the last shows the
/// last.
#[test]
fn the_pages_take_the_size_of_their_layout_and_width() {
    let sizes = [
        (Fill::Band, None, Width::Wider, 5),
        (Fill::Band, None, Width::Phone, 3),
        (Fill::Region, None, Width::Wider, 9),
        (Fill::Region, None, Width::Phone, 4),
        (Fill::Region, Some(SCREEN_SLOT), Width::Wider, 4),
        (Fill::Region, Some(SCREEN_SLOT), Width::Phone, 3),
    ];
    for (fill, screen, width, size) in sizes {
        let mut twenty = stage(20, 3);
        (twenty.fill, twenty.screen, twenty.width) = (fill, screen, width);
        let order: Vec<Id<User>> = twenty.others.iter().map(|p| p.member).collect();
        assert_eq!(twenty.grid().shown, order[..size], "{fill:?} {width:?}");
        assert_eq!(
            twenty.grid().paging.pages,
            Len::<GridPages>::of(20_usize.div_ceil(size))
        );
        twenty.page = Pos::<GridPages>::new(1);
        assert_eq!(twenty.grid().shown, order[size..(2 * size).min(20)]);
    }
    let at = band(0.0, 180.0, 1200.0);
    let mut twenty = stage(20, 3);
    let order: Vec<Id<User>> = twenty.others.iter().map(|p| p.member).collect();
    let first = place(at, &twenty);
    assert_eq!(member_ids(&first), order[..5]);
    assert!(first.pager.previous.is_none(), "no page before the first");
    let next = first
        .pager
        .next
        .unwrap_or_else(|| panic!("an arrow to the next page"));
    assert_eq!(
        first.press_at(next.frame.center()),
        Some(CallPress::Turn(Turn::Next))
    );
    let paging = twenty.grid().paging;
    assert_eq!(paging.pages, Len::<GridPages>::new(4));
    assert_eq!(paging.turned(Turn::Previous), Pos::<GridPages>::new(0));
    twenty.page = paging.turned(Turn::Next);
    let second = place(at, &twenty);
    assert_eq!(member_ids(&second), order[5..10]);
    let previous = second
        .pager
        .previous
        .unwrap_or_else(|| panic!("an arrow to the page before"));
    assert_eq!(
        second.press_at(previous.frame.center()),
        Some(CallPress::Turn(Turn::Previous))
    );
    for t in &second.tiles {
        for (_, arrow) in second.pager.arrows() {
            assert!(
                t.frame.intersect(arrow.frame).area() < 1e-6,
                "{t:?} {arrow:?}"
            );
        }
    }
    twenty.page = Pos::<GridPages>::new(3);
    let last = place(at, &twenty);
    assert_eq!(member_ids(&last), order[15..]);
    assert!(last.pager.next.is_none(), "no page after the last");
    twenty.page = Pos::<GridPages>::new(7);
    assert_eq!(
        twenty.grid().paging.page,
        Pos::<GridPages>::new(3),
        "a page past the last shows the last"
    );
    let texts = painted_texts(&twenty, &HashMapNames::new());
    assert!(
        texts.contains(&"16\u{2013}20 of 20".to_owned()),
        "{texts:?}"
    );
    assert!(last.indicator.is_some(), "the dots of the pages");
    assert!(last.pager.previous.is_some(), "an arrow to the page before");
    assert_ne!(Turn::Previous.verb(), Turn::Next.verb());
}

/// `MURMURE-667`: the page asks for exactly the members whose tile the grid shows. It names
/// them in the order of its tiles, the pinned one first and large, nine at most. A pin of a member out of
/// the call pins nobody.
#[test]
fn the_choice_names_exactly_the_tiles_the_grid_shows() {
    let at = band(0.0, 180.0, 800.0);
    for count in [0, 1, 5, 9, 10, 17, 30] {
        let mut shown = stage(count, count / 3);
        let inside = shown.others.get(3).map(|p| p.member);
        for page in 0..4 {
            for pin in [None, inside, Some(Id::<User>::mint())] {
                shown.page = Pos::<GridPages>::new(page);
                shown.pinned = pin;
                let wanted = shown.wanted();
                assert_eq!(wanted.members, member_ids(&place(at, &shown)));
                assert!(wanted.members.len() <= 9, "{count}: {wanted:?}");
                assert_eq!(wanted.width, shown.width);
                let pinned = pin.filter(|m| shown.others.iter().any(|p| p.member == *m));
                assert_eq!(wanted.large, pinned);
                if pinned.is_some() {
                    assert_eq!(wanted.members.first().copied(), pinned);
                }
            }
        }
        // The pages together name each participant once.
        shown.pinned = None;
        let pages = shown.grid().paging.pages.get();
        let mut all = Vec::new();
        for page in 0..pages {
            shown.page = Pos::<GridPages>::new(page);
            all.extend(shown.wanted().members);
        }
        let admitted: Vec<Id<User>> = shown.others.iter().map(|p| p.member).collect();
        assert_eq!(all, admitted);
    }
}

/// `MURMURE-668`: in the band, a pinned participant takes a tile at the start of the row, on
/// every page. That tile is larger than each other tile, and the row beside it holds four. A press on
/// its pin button asks for the pin again, which unpins it. A press elsewhere on a tile, or on the
/// member's own tile, asks nothing.
#[test]
fn a_pinned_participant_stays_large_on_every_page() {
    for at in [band(0.0, 180.0, 800.0), band(0.0, 820.0, 1200.0)] {
        let mut shown = stage(20, 20);
        let ada = shown.others[12].member;
        shown.pinned = Some(ada);
        assert_eq!(shown.grid().paging.pages, Len::<GridPages>::new(5));
        for page in 0..5 {
            shown.page = Pos::<GridPages>::new(page);
            let placed = place(at, &shown);
            let tiles = members(&placed);
            let pinned = tiles[0];
            assert_eq!(pinned.who, Who::Member(ada));
            assert!(tiles.len() <= 5, "{} tiles", tiles.len());
            for t in &tiles[1..] {
                assert!(t.frame.height() < pinned.frame.height(), "{t:?} {pinned:?}");
                assert!(t.frame.x0 >= pinned.frame.x1, "{t:?} left of {pinned:?}");
                assert_ne!(t.who, Who::Member(ada));
            }
            let button = pinned
                .pin_button()
                .unwrap_or_else(|| panic!("a pin button"));
            assert_eq!(placed.press_at(button.center()), Some(CallPress::Pin(ada)));
            assert_eq!(placed.press_at(pinned.frame.center()), None);
            let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
            assert!(mine.pin_button().is_none());
            assert_eq!(placed.press_at(mine.frame.center()), None);
        }
    }
    // A sole other participant, pinned, shows large, and the grid beside it holds nothing.
    let mut one = stage(1, 1);
    one.pinned = one.others.first().map(|p| p.member);
    let placed = place(band(0.0, 180.0, 800.0), &one);
    assert_eq!(members(&placed).len(), 1);
    assert_eq!(one.grid().paging.pages, Len::<GridPages>::ONE);
}

/// `MURMURE-653`: a member stays outlined while its level passed the level of speech within
/// the hold, and the paint outlines its tile alone.
#[test]
fn a_member_who_speaks_is_outlined_for_the_hold() {
    let (ada, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let level = |v: f32| Bounded::<MeterLevel>::new(v).unwrap_or_else(|| panic!("{v}"));
    let at = |ms: f64| Instant::<PageLoad>::new(ms);
    let mut voices = Voices::default();
    voices.hear(ada, level(0.2), at(1_000.0));
    voices.hear(bob, level(0.001), at(1_000.0));
    assert_eq!(voices.of(ada, at(1_100.0)), Voice::Speaks);
    assert_eq!(voices.of(bob, at(1_100.0)), Voice::Quiet);
    assert_eq!(voices.of(ada, at(1_700.0)), Voice::Quiet);
    voices.hear(ada, level(0.05), at(1_650.0));
    assert_eq!(voices.of(ada, at(1_700.0)), Voice::Speaks);
    voices.clear();
    assert_eq!(voices.of(ada, at(1_700.0)), Voice::Quiet);

    let mut shown = stage(2, 0);
    if let Some(first) = shown.others.first_mut() {
        first.voice = Voice::Speaks;
    }
    let at = band(0.0, 180.0, 800.0);
    let placed = place(at, &shown);
    let surface = paint_of(&shown, at);
    let success = ambre_canvas::Theme::Light.chrome_palette().success;
    let outlined: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokePath {
                color: Some(c),
                bounds,
                ..
            } if *c == success => Some(*bounds),
            _ => None,
        })
        .collect();
    let speaker = placed
        .tiles
        .iter()
        .find(|t| t.voice == Voice::Speaks)
        .map(|t| t.frame);
    assert_eq!(outlined, speaker.into_iter().collect::<Vec<_>>());
    // `MURMURE-811`: a faint halo of the success ink rings the ring.
    let halo = success.with_alpha(HALO_OPACITY.get());
    let haloed = surface.ops().iter().any(|op| {
        matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
            if *c == halo && speaker.is_some_and(|s| bounds.contains(s.center())
                && bounds.width() > s.width()))
    });
    assert!(haloed, "the halo of the speaker");
}

/// `MURMURE-629`: a received screen takes a taller band, and a tile above the grid, taller
/// than each tile of a participant. That holds for every count, in a tall and a short region.
#[test]
fn a_screen_takes_a_tile_taller_than_each_camera_above_their_row() {
    for region in [
        Size::new(px(800.0), px(900.0)),
        Size::new(px(800.0), px(300.0)),
    ] {
        for count in 0..=9 {
            let mut shown = stage(count, count);
            let plain = band_height(region, Some(&shown));
            shown.screen = Some(SCREEN_SLOT);
            let height = band_height(region, Some(&shown));
            assert!(height > plain, "{height:?}");
            let at = band(100.0, height.get(), region.width.get());
            let placed = place(at, &shown);
            let (slot, screen) = placed
                .screen
                .unwrap_or_else(|| panic!("a tile for the screen"));
            assert_eq!(slot, SCREEN_SLOT);
            assert!(screen.x0 >= 0.0 && screen.x1 <= 800.0, "{screen:?}");
            assert!(screen.y0 >= 100.0, "{screen:?}");
            for t in &placed.tiles {
                assert!(screen.height() > t.frame.height(), "{screen:?} {t:?}");
                assert!(screen.y1 <= t.frame.y0, "the screen sits above {t:?}");
                assert!(t.frame.y1 <= 100.0 + f64::from(height.get()) + 1e-6);
            }
            assert_eq!(videos(&placed).first().map(|v| v.slot), Some(SCREEN_SLOT));
        }
    }
}

/// `MURMURE-620`: the paint draws the backdrop of the band, then one of each tile. The render
/// runtime gets the slot of each picture in the box above its name. Out of a call, it
/// paints nothing.
#[test]
fn the_band_places_each_slot_in_its_tile() {
    let shown = stage(2, 2);
    let at = band(400.0, 180.0, 800.0);
    let placed = place(at, &shown);
    let tiles = members(&placed);
    let picture = |slot: u32, dest: Rect| Picture {
        slot: Pos::new(slot),
        dest,
        facing: Facing::AsSent,
        fit: Fit::Cover,
    };
    assert_eq!(
        videos(&placed),
        vec![picture(0, tiles[0].picture), picture(1, tiles[1].picture)]
    );
    let surface = paint_of(&shown, at);
    let fills: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    // The stage, then the line at its foot. Each tile is a rounded path.
    assert_eq!(
        fills,
        vec![
            Rect::new(0.0, 400.0, 800.0, 580.0),
            Rect::new(0.0, 579.0, 800.0, 580.0)
        ]
    );
    let paths = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::FillPath { .. }))
        .count();
    assert!(paths >= placed.tiles.len(), "{paths} paths");
    // Each word shapes into glyphs: two names, each tile with a video.
    let runs = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::Glyphs { .. }))
        .count();
    assert!(
        runs >= words(&shown, &placed, &|_| None).len(),
        "{runs} runs"
    );
    let mut none = RecordingSurface::new();
    let mut font_cx = crate::ui::paint::tests::fonts();
    let mut cache = TextCache::new();
    let mut pen = Pen {
        font_cx: &mut font_cx,
        cache: &mut cache,
        palette: ambre_canvas::Theme::Light.palette(),
        chrome: ambre_canvas::Theme::Light.chrome_palette(),
        faces: None,
    };
    paint(&mut none, &mut pen, None, at, &|_| None);
    paint_marks(&mut none, &mut pen, None, at, &|_| None, None);
    assert!(none.ops().is_empty(), "no call paints no band");
}

/// The paint of `stage` in `at`: the grounds under the pictures, or the marks over them.
fn layer_of(stage: &CallStage, at: Band, layer: Layer) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    let mut font_cx = crate::ui::paint::tests::fonts();
    let mut cache = TextCache::new();
    let mut pen = Pen {
        font_cx: &mut font_cx,
        cache: &mut cache,
        palette: ambre_canvas::Theme::Light.palette(),
        chrome: ambre_canvas::Theme::Light.chrome_palette(),
        faces: None,
    };
    let ada = Validated::<DisplayName>::parse("Ada Lovelace").ok();
    let name_of = |_: Id<User>| ada.clone();
    match layer {
        Layer::Under => paint(&mut surface, &mut pen, Some(stage), at, &name_of),
        Layer::Over => paint_marks(&mut surface, &mut pen, Some(stage), at, &name_of, None),
    }
    surface
}

/// Which pass of the paint a test reads.
#[derive(Clone, Copy)]
enum Layer {
    Under,
    Over,
}

/// Whether `ops` fill a path in `color`.
fn fills_path(ops: &[DrawOp], color: ambre_draw::Color) -> bool {
    ops.iter()
        .any(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == color))
}

/// `MURMURE-808`: the band lays its tiles on the stage, centred across it. Each is as tall
/// as the band past its margins, and 200 pixels wide at most. Each tile is rounded on the
/// sunken ground. The own tile sits at the right end, on the foot of the row.
#[test]
fn the_band_lays_rounded_tiles_on_the_stage() {
    let at = band(0.0, 204.0, 1066.0);
    let shown = stage(4, 0);
    let placed = place(at, &shown);
    let tiles = members(&placed);
    assert_eq!(tiles.len(), 4);
    let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
    for t in &tiles {
        assert!(t.frame.width() <= 200.0 + 1e-3, "{t:?}");
        assert!((t.frame.y0 - 10.0).abs() < 1e-3, "{t:?}");
        assert!((t.frame.y1 - 188.0).abs() < 1e-3, "{t:?}");
        assert!(t.frame.x1 <= mine.frame.x0, "{t:?} {mine:?}");
    }
    let (left, right) = (tiles[0].frame.x0, tiles[3].frame.x1);
    let row_right = mine.frame.x0 - f64::from(TILE_GAP.get());
    assert!(
        ((left - 12.0) - (row_right - right)).abs() < 1e-3,
        "centred: {left} {right} {row_right}"
    );
    assert!(
        (mine.frame.y1 - tiles[0].frame.y1).abs() < 1e-3,
        "on the foot"
    );
    assert!(
        (mine.frame.x1 - (1066.0 - 12.0)).abs() < 1e-3,
        "at the right end"
    );
    let chrome = ambre_canvas::Theme::Light.chrome_palette();
    let under = layer_of(&shown, at, Layer::Under);
    assert_eq!(
        under.fill_colors().first(),
        Some(&chrome.stage),
        "the stage"
    );
    let grounds = under
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == chrome.surface_2))
        .count();
    assert_eq!(grounds, placed.tiles.len(), "one rounded ground per tile");
}

/// `MURMURE-809`: each tile names its member on a chip at the left of its foot. The own
/// tile says "You" on a chip at the right of its foot. The chips paint over the pictures,
/// never under them.
#[test]
fn each_tile_names_its_member_on_a_chip_over_its_picture() {
    let at = band(0.0, 204.0, 1066.0);
    let shown = stage(2, 2);
    let placed = place(at, &shown);
    let names: Vec<(Said, Rect)> = words(&shown, &placed, &|_| None)
        .into_iter()
        .filter(|w| matches!(w.said, Said::Name | Said::Own))
        .map(|w| (w.said, w.inside))
        .collect();
    let frames: Vec<(Said, Rect)> = placed
        .tiles
        .iter()
        .map(|t| {
            let said = if t.who == Who::Own {
                Said::Own
            } else {
                Said::Name
            };
            (said, t.frame)
        })
        .collect();
    assert_eq!(names, frames);
    let under = layer_of(&shown, at, Layer::Under);
    assert!(
        !under
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::Glyphs { .. })),
        "no name under the pictures"
    );
    let over = layer_of(&shown, at, Layer::Over);
    let ground = ambre_canvas::Theme::Light
        .palette()
        .shadow
        .with_alpha(CHIP_OPACITY.get());
    assert!(fills_path(over.ops(), ground), "a chip under each name");
    let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
    let runs: Vec<f64> = over
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                color: Some(c),
                transform,
                ..
            } if *c == white => Some(transform.translation().x),
            _ => None,
        })
        .collect();
    assert_eq!(runs.len(), placed.tiles.len(), "{runs:?}");
    let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
    let last = runs.last().copied().unwrap_or_default();
    assert!(last > mine.frame.center().x, "You at the right: {last}");
    for (x, t) in runs.iter().zip(members(&placed)) {
        assert!(*x < t.frame.center().x, "a name at the left: {x}");
    }
}

/// `MURMURE-837`: a name keeps one line on its chip, in a tile too narrow for it. The chip
/// clips it to the tile.
#[test]
fn a_name_keeps_one_line_in_a_narrow_tile() {
    let at = band(0.0, 150.0, 240.0);
    let shown = phone(stage(3, 3), Fill::Band);
    let over = layer_of(&shown, at, Layer::Over);
    let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
    let tops: Vec<f64> = over
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                color: Some(c),
                transform,
                ..
            } if *c == white => Some(transform.translation().y),
            _ => None,
        })
        .collect();
    assert_eq!(tops.len(), 3, "one run per name: {tops:?}");
    assert!(tops.iter().all(|y| (y - tops[0]).abs() < 1e-3), "{tops:?}");
}

/// `MURMURE-810`: a tile without video shows the initials of its member in the ink that reads
/// on its colour (`PROFILE-010`). They sit on a round face of the peer colour of the member,
/// in the middle of the tile.
#[test]
fn a_tile_without_video_shows_its_initials_on_a_round_face() {
    let at = band(0.0, 204.0, 1066.0);
    let mut shown = stage(2, 0);
    shown.own.member = Some(Id::<User>::mint());
    let placed = place(at, &shown);
    let under = layer_of(&shown, at, Layer::Under);
    for t in members(&placed) {
        let Who::Member(member) = t.who else {
            panic!("another participant");
        };
        assert!(fills_path(under.ops(), peer_color(&member)), "{t:?}");
    }
    let faces: Vec<Rect> = words(&shown, &placed, &|_| {
        Validated::<DisplayName>::parse("Ada Lovelace").ok()
    })
    .into_iter()
    .filter(|w| w.said == Said::Initials)
    .map(|w| w.inside)
    .collect();
    assert_eq!(faces.len(), placed.tiles.len());
    for (face, t) in faces.iter().zip(&placed.tiles) {
        assert!(
            (face.width() - face.height()).abs() < 1e-3,
            "round: {face:?}"
        );
        assert!(
            (face.center() - t.frame.center()).hypot() < 1e-3,
            "{face:?}"
        );
    }
    let ink = |who: Option<Id<User>>| {
        let [r, g, b] = who
            .map(|m| ambre_draw::peer_rgb(&m).initials_ink())
            .unwrap_or(ambre_core::Rgb::WHITE)
            .channels();
        ambre_draw::Color::from_rgba8(r, g, b, 255)
    };
    let bits = |c: ambre_draw::Color| u32::from_be_bytes(c.to_rgba8().to_u8_array());
    let mut drawn: Vec<u32> = under
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs { color: Some(c), .. } => Some(bits(*c)),
            _ => None,
        })
        .collect();
    let mut wanted: Vec<u32> = placed
        .tiles
        .iter()
        .map(|t| match t.who {
            Who::Member(member) => bits(ink(Some(member))),
            Who::Own => bits(ink(shown.own.member)),
        })
        .collect();
    drawn.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(drawn, wanted, "each face in the ink of its colour");
}

/// `MURMURE-814`: the fill grid fills the region past its margins, the cells of one size,
/// the last row from its left. The own tile takes the strong line.
#[test]
fn the_fill_grid_fills_the_region_from_the_left_of_its_last_row() {
    let at = band(0.0, 506.0, 1066.0);
    let mut shown = stage(4, 0);
    shown.fill = Fill::Region;
    let placed = place(at, &shown);
    assert_eq!(rows_of(&placed.tiles).len(), 2, "three by two");
    let first = placed.tiles[0].frame;
    let last = placed.tiles[4].frame;
    assert!(
        (placed.tiles[3].frame.x0 - first.x0).abs() < 1e-3,
        "the last row from the left"
    );
    let right = placed.tiles[2].frame.x1;
    assert!((first.x0 - 42.0).abs() < 1e-3, "{first:?}");
    assert!((right - (1066.0 - 42.0)).abs() < 1e-3, "{right}");
    assert!((first.y0 - 10.0).abs() < 1e-3 && (last.y1 - 488.0).abs() < 1e-3);
    let chrome = ambre_canvas::Theme::Light.chrome_palette();
    let under = layer_of(&shown, at, Layer::Under);
    let strong = under.ops().iter().any(|op| {
        matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
            if *c == chrome.border_strong && *bounds == last)
    });
    assert!(strong, "the own tile takes the strong line");
}

/// `MURMURE-815`: past one page, the grid shows a round arrow at each side it turns to. Its
/// foot holds a dot per page, the page shown in the accent. The rank of the participants of
/// the page sits beside the dots.
#[test]
fn the_pages_show_round_arrows_and_dots_with_the_rank_of_the_page() {
    let at = band(0.0, 506.0, 1066.0);
    let mut shown = stage(20, 0);
    shown.fill = Fill::Region;
    shown.page = Pos::<GridPages>::new(1);
    let placed = place(at, &shown);
    let indicator = placed.indicator.unwrap_or_else(|| panic!("the dots"));
    assert!((indicator.center().x - 533.0).abs() < 1e-3, "{indicator:?}");
    let pages: Vec<String> = words(&shown, &placed, &|_| None)
        .into_iter()
        .filter(|w| w.said == Said::Pages)
        .map(|w| w.text)
        .collect();
    assert_eq!(pages, ["10\u{2013}18 of 20"]);
    for (_, arrow) in placed.pager.arrows() {
        assert!(
            (arrow.frame.width() - arrow.frame.height()).abs() < 1e-3,
            "round"
        );
    }
    let chrome = ambre_canvas::Theme::Light.chrome_palette();
    let over = layer_of(&shown, at, Layer::Over);
    let count = |color| {
        over.ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == color))
            .count()
    };
    assert_eq!(count(chrome.accent), 1, "the page shown");
    assert_eq!(count(chrome.border_strong), 2, "the two other pages");
    shown.others.truncate(4);
    assert_eq!(place(at, &shown).indicator, None, "one page shows no dots");
}

/// `MURMURE-843`: each face covers its tile, and a shared screen shows whole inside its
/// frame.
#[test]
fn a_face_covers_its_tile_and_a_screen_shows_whole() {
    let at = band(0.0, 506.0, 1066.0);
    let mut shown = stage(4, 4);
    (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
    let placed = place(at, &shown);
    let on = videos(&placed);
    let (screens, faces): (Vec<&Picture>, Vec<&Picture>) =
        on.iter().partition(|p| p.slot == SCREEN_SLOT);
    assert_eq!(screens.len(), 1, "{on:?}");
    assert!(screens.iter().all(|p| p.fit == Fit::Contain), "{screens:?}");
    assert!(!faces.is_empty(), "{on:?}");
    assert!(faces.iter().all(|p| p.fit == Fit::Cover), "{faces:?}");
}

/// `MURMURE-816`: the scene sets the screen in a rounded frame, and a chip at the left of
/// its foot names whose screen it is.
#[test]
fn the_scene_frames_the_screen_and_names_whose_it_is() {
    let at = band(0.0, 506.0, 1066.0);
    let mut shown = stage(4, 0);
    (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
    let ines = shown.others[2].member;
    shown.sharer = Some(ines);
    let placed = place(at, &shown);
    let (_, frame) = placed.screen.unwrap_or_else(|| panic!("a screen"));
    let name_of = |m: Id<User>| {
        (m == ines)
            .then(|| Validated::<DisplayName>::parse("In\u{e8}s Roux").ok())
            .flatten()
    };
    let said: Vec<(String, Rect)> = words(&shown, &placed, &name_of)
        .into_iter()
        .filter(|w| w.said == Said::Screen)
        .map(|w| (w.text, w.inside))
        .collect();
    assert_eq!(said, [("In\u{e8}s's screen".to_owned(), frame)]);
    shown.sharer = None;
    let said: Vec<String> = words(&shown, &placed, &name_of)
        .into_iter()
        .filter(|w| w.said == Said::Screen)
        .map(|w| w.text)
        .collect();
    assert_eq!(said, ["A shared screen"]);
    let chrome = ambre_canvas::Theme::Light.chrome_palette();
    let under = layer_of(&shown, at, Layer::Under);
    let framed = under.ops().iter().any(|op| {
        matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
            if *c == chrome.border && *bounds == frame)
    });
    assert!(framed, "the frame of the screen");
    assert!(fills_path(under.ops(), chrome.surface), "on the surface");
}

/// `MURMURE-817`: on a desktop, the strip of the scene is 176 pixels wide at the right of
/// the screen. Its tiles take one size down its height, the own tile last.
#[test]
fn the_strip_of_the_scene_takes_its_tiles_down_its_height() {
    let at = band(0.0, 506.0, 1066.0);
    let mut shown = stage(4, 0);
    (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
    let placed = place(at, &shown);
    let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
    let tiles = &placed.tiles;
    assert_eq!(tiles.len(), 5);
    assert_eq!(tiles.last().map(|t| t.who), Some(Who::Own));
    for t in tiles {
        assert!((t.frame.width() - 176.0).abs() < 1e-3, "{t:?}");
        assert!((t.frame.x1 - (1066.0 - 10.0)).abs() < 1e-3, "{t:?}");
        assert!(t.frame.x0 > screen.x1, "{t:?}");
        assert!((t.frame.height() - tiles[0].frame.height()).abs() < 1e-3);
    }
    assert!((tiles[0].frame.y0 - 10.0).abs() < 1e-3);
    assert!((tiles[4].frame.y1 - 496.0).abs() < 1e-3);
}

/// `PROFILE-003`: a participant who set a picture shows it in the round face of a tile without
/// video. The tile of one who sends a video draws no face.
#[test]
fn a_tile_without_video_shows_the_picture_of_its_member() {
    use ambre_core::{Image, Payload};
    use ambre_draw::testing::DrawOp;
    let shown = stage(3, 1);
    let at = band(0.0, 180.0, 800.0);
    let mut faces = crate::ui::faces::Faces::default();
    for participant in &shown.others {
        faces.land(
            participant.member,
            Some(ambre_bus::AvatarFace {
                avatar: Id::mint(),
                size: ambre_core::Size::new(Px::<Image>::new(2), Px::<Image>::new(2)),
                pixels: Payload::new(vec![255; 16]),
            }),
        );
    }
    let pictures = |surface: &RecordingSurface| {
        surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::DrawImage { dest, .. } => Some(*dest),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(pictures(&paint_of(&shown, at)).is_empty());
    let drawn = pictures(&paint_with(&shown, at, Some(&faces)));
    // Two members send no video: each face is their picture, a square inside their tile.
    assert_eq!(drawn.len(), 2);
    let placed = place(at, &shown);
    for face in &drawn {
        assert!((face.width() - face.height()).abs() < 0.01);
        assert!(
            placed
                .tiles
                .iter()
                .any(|tile| tile.video.is_none() && tile.frame.contains(face.center()))
        );
    }
}
