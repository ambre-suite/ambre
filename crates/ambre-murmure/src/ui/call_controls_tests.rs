use super::*;

/// `MURMURE-779`, `MURMURE-780`: a channel with no call offers the call button. A live call
/// offers the join, which counts its members, and a call that ended gives the button back.
#[test]
fn a_live_call_offers_a_join_that_counts_its_members() {
    let (channel, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut calls = crate::LiveCalls::default();
    assert_eq!(CallOffer::of(&calls, channel), CallOffer::Start);
    let seated: Vec<_> = (0..3).map(|_| Id::<ambre_core::id::User>::mint()).collect();
    calls.answer(channel, &ambre_bus::CallMembers::Live(seated));
    assert_eq!(
        CallOffer::of(&calls, channel),
        CallOffer::Join(ambre_core::Count::new(3))
    );
    assert_eq!(
        CallOffer::of(&calls, other),
        CallOffer::Start,
        "another channel"
    );
    calls.answer(channel, &ambre_bus::CallMembers::Gone);
    assert_eq!(CallOffer::of(&calls, channel), CallOffer::Start);
}

/// `MURMURE-599`, `MURMURE-603`: a shown channel offers the call button. In the channel of
/// a call, mute and hang up take its place.
#[test]
fn a_channel_offers_the_call_button_and_a_call_offers_mute_and_hang_up_in_its_place() {
    let channel = Id::<Channel>::mint();
    assert_eq!(
        CallControls::of(CallPhase::Idle, Some(channel), None),
        CallControls::Start(channel)
    );
    assert_eq!(
        CallControls::of(CallPhase::Idle, None, None),
        CallControls::None
    );
    for shown in [Some(channel), None] {
        for microphone in [Microphone::Live, Microphone::Muted] {
            assert_eq!(
                CallControls::of(CallPhase::InCall(microphone), shown, shown),
                CallControls::During(microphone)
            );
        }
        // The button stays while the browser is asked for the microphone.
        assert_eq!(
            CallControls::of(CallPhase::Asking, shown, None),
            shown.map_or(CallControls::None, CallControls::Start)
        );
    }
}

/// `MURMURE-728`: while the page is in a call, the header of another channel, and a pane that
/// shows no channel, offer no call control. The call bubble holds them there.
#[test]
fn the_header_away_from_the_call_offers_no_call_control() {
    let (call, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    for microphone in [Microphone::Live, Microphone::Muted] {
        let phase = CallPhase::InCall(microphone);
        for shown in [Some(other), None] {
            assert_eq!(
                CallControls::of(phase, shown, Some(call)),
                CallControls::None
            );
            assert_eq!(
                crate::ui::call_float::Float::of(phase, Some(call), shown),
                crate::ui::call_float::Float::Shown,
                "the bubble holds them"
            );
        }
        assert_eq!(
            CallControls::of(phase, Some(call), Some(call)),
            CallControls::During(microphone)
        );
    }
}

/// `MURMURE-622`, `MURMURE-624`: a press opens the camera, a second stops it, and a press
/// while the browser is asked does nothing. The button reads pressed while the camera goes
/// into the call, and its name says what a press does.
#[test]
fn a_press_opens_the_camera_and_a_second_stops_it() {
    assert_eq!(Camera::default(), Camera::Off);
    assert_eq!(Camera::Off.press(), CameraPress::Open);
    assert_eq!(Camera::On.press(), CameraPress::Stop);
    assert_eq!(Camera::Asking.press(), CameraPress::Wait);
    assert!(Camera::On.sends());
    for camera in [
        Camera::Off,
        Camera::Asking,
        Camera::Refused(CameraRefusal::Blocked),
    ] {
        assert!(!camera.sends(), "{camera:?}");
        assert_eq!(camera.verb(), ambre_commands::CallVerb::CameraOn);
    }
    assert_eq!(Camera::On.verb(), ambre_commands::CallVerb::CameraOff);
}

/// `MURMURE-623`: a refused camera says why and that the call goes on, and a press may try
/// again. Each error the browser names tells the user why.
#[test]
fn a_refused_camera_says_why_and_keeps_the_call() {
    let cases = [
        ("NotAllowedError", CameraRefusal::Blocked),
        ("SecurityError", CameraRefusal::Blocked),
        ("NotFoundError", CameraRefusal::Missing),
        ("OverconstrainedError", CameraRefusal::Missing),
        ("NotReadableError", CameraRefusal::Unavailable),
        ("", CameraRefusal::Unavailable),
    ];
    for (name, refusal) in cases {
        assert_eq!(CameraRefusal::from_error_name(name), refusal, "{name}");
        let camera = Camera::Refused(refusal);
        assert_eq!(camera.refusal(), Some(refusal));
        assert_eq!(camera.press(), CameraPress::Open);
        assert!(
            refusal.notice().contains("goes on with its audio"),
            "{refusal:?}"
        );
    }
    assert_ne!(
        CameraRefusal::Blocked.notice(),
        CameraRefusal::Missing.notice()
    );
    assert_eq!(Camera::On.refusal(), None);
}

/// `MURMURE-602`: a refusal stays in view with the call button, so the user can try again.
/// Each error the browser names tells the user why.
#[test]
fn a_refusal_says_why_and_leaves_the_call_button() {
    let channel = Id::<Channel>::mint();
    let cases = [
        ("NotAllowedError", MicrophoneRefusal::Blocked),
        ("SecurityError", MicrophoneRefusal::Blocked),
        ("NotFoundError", MicrophoneRefusal::Missing),
        ("OverconstrainedError", MicrophoneRefusal::Missing),
        ("NotReadableError", MicrophoneRefusal::Unavailable),
        ("", MicrophoneRefusal::Unavailable),
    ];
    for (name, refusal) in cases {
        assert_eq!(MicrophoneRefusal::from_error_name(name), refusal, "{name}");
        let phase = CallPhase::Refused(refusal);
        assert_eq!(phase.refusal(), Some(refusal));
        assert!(phase.accepts_a_gesture());
        assert_eq!(
            CallControls::of(phase, Some(channel), None),
            CallControls::Start(channel)
        );
        assert!(refusal.notice().contains("did not start"), "{refusal:?}");
    }
    assert_ne!(
        MicrophoneRefusal::Blocked.notice(),
        MicrophoneRefusal::Missing.notice()
    );
    assert!(!CallPhase::Asking.accepts_a_gesture());
    assert!(!CallPhase::InCall(Microphone::Live).accepts_a_gesture());
    assert_eq!(Microphone::Live.toggled(), Microphone::Muted);
    assert_eq!(Microphone::Muted.toggled(), Microphone::Live);
}

/// `MURMURE-632`, `MURMURE-633`: a press asks for a screen, a second stops the share, and a
/// press while the browser is asked does nothing. The button reads pressed while a screen
/// goes into the call, and its name says what a press does.
#[test]
fn a_press_shares_the_screen_and_a_second_stops_it() {
    assert_eq!(Share::default(), Share::Off);
    assert_eq!(Share::Off.press(), SharePress::Open);
    assert_eq!(Share::On.press(), SharePress::Stop);
    assert_eq!(Share::Asking.press(), SharePress::Wait);
    assert!(Share::On.sends());
    for share in [
        Share::Off,
        Share::Asking,
        Share::TakenOver,
        Share::Refused(ShareRefusal::Refused),
    ] {
        assert!(!share.sends(), "{share:?}");
        assert_eq!(share.verb(), ambre_commands::CallVerb::ShareScreen);
    }
    assert_eq!(Share::On.verb(), ambre_commands::CallVerb::StopSharing);
    assert_eq!(Share::On.notice(), None);
}

/// `MURMURE-634`: a refused or a cancelled capture says why no screen is shared, and a press
/// may try again. Each error the browser names tells the user why.
#[test]
fn a_refused_screen_says_why_and_a_press_tries_again() {
    let cases = [
        ("NotAllowedError", ShareRefusal::Refused),
        ("SecurityError", ShareRefusal::Refused),
        ("NotFoundError", ShareRefusal::Missing),
        ("NotReadableError", ShareRefusal::Unavailable),
        ("InvalidStateError", ShareRefusal::Unavailable),
        ("", ShareRefusal::Unavailable),
    ];
    for (name, refusal) in cases {
        assert_eq!(ShareRefusal::from_error_name(name), refusal, "{name}");
        let share = Share::Refused(refusal);
        assert_eq!(share.notice(), Some(refusal.notice()));
        assert_eq!(share.press(), SharePress::Open);
        assert!(
            refusal.notice().starts_with("Screen not shared"),
            "{refusal:?}"
        );
    }
    assert_ne!(
        ShareRefusal::Refused.notice(),
        ShareRefusal::Missing.notice()
    );
    assert_ne!(
        ShareRefusal::Missing.notice(),
        ShareRefusal::Unavailable.notice()
    );
}

/// `MURMURE-630`: the screen of another member stops a share that goes on, and the header
/// says that another member shares. A page that shares nothing, or whose pick is still open,
/// stays as it is.
#[test]
fn another_screen_takes_over_a_share_and_the_header_says_so() {
    assert_eq!(Share::On.on_another_screen(), Share::TakenOver);
    for share in [
        Share::Off,
        Share::Asking,
        Share::TakenOver,
        Share::Refused(ShareRefusal::Missing),
    ] {
        assert_eq!(share.on_another_screen(), share);
    }
    assert_eq!(
        Share::TakenOver.notice(),
        Some("Another member shares the screen now")
    );
    assert_eq!(Share::TakenOver.press(), SharePress::Open);
}
