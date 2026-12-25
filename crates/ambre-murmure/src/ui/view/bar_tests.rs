use super::*;
use crate::ui::commands::{EDIT, REACT, REPLY, bar_actions};
use crate::ui::paint::EDGE;
use crate::ui::view::BAR_TALL;

/// One turn of the frame loop at `now`, with the faces of the page. Answers
/// whether it painted.
fn turn(view: &mut MurmureView, now: f64) -> bool {
    view.update();
    let plan = view.plan_repaint(Instant::<PageLoad>::new(now), ambre_canvas::HudTick::Idle);
    let full = matches!(plan.content, ContentRepaint::Full);
    if full {
        let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
        view.paint_content(&mut RecordingSurface::new(), &mut font_cx, &mut cache, None);
    }
    full
}

fn point(view: &mut MurmureView, y: f32) {
    let _ = view.handle_input(&InputEvent::PointerMove {
        at: pointer(200.0, y),
    });
}

/// The bars shown or hidden since the last call.
fn bars(page: &Page) -> Vec<Option<RowBar>> {
    std::mem::take(&mut *page.row_bars.borrow_mut())
}

/// The texts of the messages of those bars, empty for a bar hidden.
fn texts(page: &Page) -> Vec<String> {
    bars(page)
        .into_iter()
        .map(|bar| bar.map(|bar| bar.target.text).unwrap_or_default())
        .collect()
}

/// A channel painted with four messages: two of the signed-in member, the
/// second under the header of the first, then two of another.
fn four() -> (Page, Id<Channel>, Id<Segment>, Vec<MessageView>) {
    let mut page = page();
    let (me, bob) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let channel = Id::<Channel>::mint();
    let segment = Id::<Segment>::mint();
    let messages: Vec<_> = [(me, "a"), (me, "b"), (bob, "c"), (bob, "d")]
        .into_iter()
        .enumerate()
        .map(|(i, (who, text))| message(who, Instant::<Authored>::new(i as u64), text))
        .collect();
    let event = MurmureEvent::Messages {
        segment,
        messages: messages.clone(),
    };
    send(&page, channel, event);
    page.pane.set(MurmurePane::channel(channel));
    assert!(turn(&mut page.view, 0.0));
    turn(&mut page.view, 0.0);
    let _ = reads(&page);
    (page, channel, segment, messages)
}

/// `MURMURE-935`, `MURMURE-936`: the bar shows once the pointer rests on a
/// message, for that message. It lies off the text of the message, and a move
/// inside the row moves nothing. Another row takes it after a rest of its
/// own. No frame of it paints, and no command leaves.
#[test]
fn the_bar_shows_over_the_message_the_pointer_rests_on() {
    let (mut page, ..) = four();
    let y = middle_of(&page.view, 1);
    point(&mut page.view, y);
    for now in [10.0, 60.0, 129.0] {
        assert!(!turn(&mut page.view, now));
        assert!(
            bars(&page).is_empty(),
            "the pointer has not rested at {now}"
        );
    }
    assert!(!turn(&mut page.view, 130.0));
    let [Some(bar)] = &bars(&page)[..] else {
        panic!("one bar");
    };
    assert_eq!(
        (bar.region, bar.target.text.as_str()),
        (Region::Channel, "b")
    );
    let me = page.me.get();
    let actions: Vec<_> = bar_actions(&bar.target, me).collect();
    assert_eq!(actions, [REACT, REPLY, EDIT]);
    let row = shown(&page.view).rows[1];
    assert_eq!(bar.corner.x, page.view.size.width - EDGE);
    assert_eq!(bar.corner.y + BAR_TALL, row.body);

    point(&mut page.view, y + 2.0);
    assert!(!turn(&mut page.view, 140.0));
    assert!(bars(&page).is_empty(), "the bar stays where it is");

    let y = middle_of(&page.view, 2);
    point(&mut page.view, y);
    turn(&mut page.view, 150.0);
    turn(&mut page.view, 200.0);
    assert_eq!(texts(&page), [""], "the bar of the other row leaves first");
    turn(&mut page.view, 320.0);
    let [Some(bar)] = &bars(&page)[..] else {
        panic!("one bar");
    };
    let actions: Vec<_> = bar_actions(&bar.target, me).collect();
    assert_eq!(actions, [REACT, REPLY], "no edit of another's message");
    assert!(page.commands.try_recv().is_err());
}

/// `MURMURE-936`: with no room over the first row, its bar hangs under it.
#[test]
fn a_bar_with_no_room_over_its_row_hangs_under_it() {
    let (mut page, ..) = four();
    let row = shown(&page.view).rows[0];
    page.view.last.as_mut().expect("a paint").rows[0].body = BAR_TALL - Px::new(1.0);
    point(&mut page.view, row.bounds.bottom.get() - 1.0);
    turn(&mut page.view, 0.0);
    turn(&mut page.view, 120.0);
    let [Some(bar)] = &bars(&page)[..] else {
        panic!("one bar");
    };
    assert_eq!(bar.corner.y, row.bounds.bottom);
}

/// `MURMURE-937`: a pointer on its way over the rows meets no bar, so a press
/// on the line above reaches what it aims at.
#[test]
fn a_pointer_on_its_way_meets_no_bar() {
    let (mut page, ..) = four();
    let bottom = shown(&page.view).rows[3].bounds.bottom.get();
    let mut now = 0.0;
    for step in 0..60 {
        point(
            &mut page.view,
            bottom - 1.0 - step as f32 * (bottom - 2.0) / 60.0,
        );
        for _ in 0..6 {
            now += 16.0;
            turn(&mut page.view, now);
        }
    }
    assert!(bars(&page).is_empty(), "six frames on each point, no rest");
}

/// `MURMURE-938`: the bar leaves as the list starts to move, before the next
/// frame, and comes back once the list rests. It leaves with the pointer, a
/// finger, a selection and the channel.
#[test]
fn the_bar_leaves_with_a_scroll_a_drag_and_the_pointer() {
    let (mut page, channel, _) = long_channel(200);
    turn(&mut page.view, 0.0);
    turn(&mut page.view, 0.0);
    let mut now = 0.0;
    let mut show = |page: &mut Page| {
        now += 1_000.0;
        page.clock.set(Instant::<PageLoad>::new(now));
        point(&mut page.view, 100.0);
        for wait in [0.0, 60.0, 120.0] {
            turn(&mut page.view, now + wait);
        }
        assert_eq!(texts(page), ["hello"]);
        now += 200.0;
        now
    };
    let at = show(&mut page);
    wheel(&mut page, -40.0, 0, Instant::<PageLoad>::new(at));
    assert_eq!(texts(&page), [""], "before any frame");
    turn(&mut page.view, at + 16.0);
    turn(&mut page.view, at + 100.0);
    assert!(bars(&page).is_empty(), "the list has not rested");
    turn(&mut page.view, at + 400.0);
    turn(&mut page.view, at + 520.0);
    assert_eq!(texts(&page), ["hello"], "the pointer never moved");

    page.left.set(Pointing::Left);
    turn(&mut page.view, at + 530.0);
    turn(&mut page.view, at + 700.0);
    assert_eq!(texts(&page), [""], "gone with the pointer");
    page.left.set(Pointing::Over);

    let at = show(&mut page);
    page.view
        .touch_down(pointer(10.0, 100.0), Instant::<PageLoad>::new(at));
    turn(&mut page.view, at + 200.0);
    assert_eq!(texts(&page), [""], "a finger shows none");
    page.view.touch_up(Instant::<PageLoad>::new(at + 210.0));

    let at = show(&mut page);
    let press = InputEvent::PointerDown {
        at: pointer(200.0, 100.0),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&press);
    point(&mut page.view, 101.0);
    turn(&mut page.view, at + 10.0);
    turn(&mut page.view, at + 200.0);
    assert_eq!(texts(&page), [""], "a selection shows none");
    let release = InputEvent::PointerUp {
        at: pointer(200.0, 101.0),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&release);
    turn(&mut page.view, at + 210.0);
    turn(&mut page.view, at + 600.0);
    let _ = bars(&page);

    let at = show_again(&mut page, at + 1_000.0);
    page.pane.set(MurmurePane::channel(Id::<Channel>::mint()));
    turn(&mut page.view, at);
    assert_eq!(texts(&page), [""], "the bar of {channel:?} left with it");
}

/// Rest the pointer on a row until its bar shows.
fn show_again(page: &mut Page, now: f64) -> f64 {
    point(&mut page.view, 130.0);
    for wait in [0.0, 16.0, 140.0] {
        turn(&mut page.view, now + wait);
    }
    let _ = bars(page);
    now + 150.0
}

/// `MURMURE-939`: a message that changes keeps its bar, which acts on the
/// message as it reads now. A message that moves away from the pointer loses
/// it.
#[test]
fn the_bar_follows_the_write_of_its_message() {
    let (mut page, channel, segment, mut messages) = four();
    let y = middle_of(&page.view, 1);
    point(&mut page.view, y);
    turn(&mut page.view, 0.0);
    turn(&mut page.view, 120.0);
    assert_eq!(texts(&page), ["b"]);

    messages[1].text = "b, edited".to_owned();
    let event = MurmureEvent::Messages {
        segment,
        messages: messages.clone(),
    };
    send(&page, channel, event);
    turn(&mut page.view, 130.0);
    turn(&mut page.view, 146.0);
    assert_eq!(texts(&page), ["b, edited"], "and it never left");
}

/// `MURMURE-935`: the bar shows over the focused message too, the pointer
/// away, and leaves it for the composer.
#[test]
fn the_bar_shows_over_the_focused_message() {
    let (mut page, ..) = four();
    let at = Instant::<PageLoad>::new(0.0);
    assert!(key(&mut page, Key::ArrowUp, ModifierKeys::NONE, at));
    assert!(key(&mut page, Key::ArrowUp, ModifierKeys::NONE, at));
    for now in [0.0, 16.0, 200.0] {
        turn(&mut page.view, now);
    }
    assert_eq!(texts(&page), ["c"]);
    press_composer(&mut page);
    turn(&mut page.view, 210.0);
    turn(&mut page.view, 226.0);
    assert_eq!(texts(&page), [""]);
}
